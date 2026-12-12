//! Profiles: named sets of pane settings, one file each in `profiles/` of the config
//! directory, read key by key like `config.toml`.

use std::path::{Path, PathBuf};

use alacritty_terminal::vte::ansi::Rgb;
use toml::de::{DeTable, DeValue};
use toml::{Spanned, de::ValueDeserializer};

use serde::Deserialize;

use super::error::{ConfigError, ConfigErrorKind, key_path};
use super::reader::Reader;
use super::{MAX_FONT_SIZE, MIN_FONT_SIZE};
use crate::i18n::{ConfigMsg, ValueError};
use crate::theme::{self, ColorKey};

/// Folder of the configuration directory holding the profiles.
pub const PROFILES_DIR: &str = "profiles";

/// Font size of a profile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FontSize {
    /// A size in points.
    Absolute(f32),
    /// Points added to `font.size` of `config.toml` (`"+2"`, `"-1"`).
    Relative(f32),
}

/// The `[font]` table of a profile.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProfileFont {
    pub family: Option<String>,
    pub size: Option<FontSize>,
}

/// A profile. Every key is optional: what it leaves out keeps the global behaviour.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Profile {
    /// The program run instead of the shell, then its arguments.
    pub command: Option<Vec<String>>,
    /// Starting directory, `~` expanded.
    pub cwd: Option<PathBuf>,
    /// Variables added to the environment of the program, by name.
    pub env: Vec<(String, String)>,
    pub theme: Option<String>,
    pub font: ProfileFont,
    /// Colors replacing those of the theme, keyed like a theme file.
    pub colors: Vec<(ColorKey, Rgb)>,
}

/// File of the profile `name`, `<config_dir>/profiles/<name>.toml`; `None` for a name
/// that would point outside the profiles directory.
pub fn file(config_dir: &Path, name: &str) -> Option<PathBuf> {
    let plain = !name.is_empty() && !name.contains(['/', '\\']) && !name.starts_with('.');
    plain.then(|| config_dir.join(PROFILES_DIR).join(format!("{name}.toml")))
}

/// Names of the profiles of `config_dir`, sorted. The folder is optional.
pub fn list(config_dir: &Path) -> Vec<String> {
    toml_names(&config_dir.join(PROFILES_DIR))
}

/// Names of the `.toml` files of `dir`, without their extension, sorted; hidden files
/// are left out, and a missing folder holds none.
pub(super) fn toml_names(dir: &Path) -> Vec<String> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            if error.kind() != std::io::ErrorKind::NotFound {
                log::warn!("cannot list {}: {error}", dir.display());
            }
            return Vec::new();
        }
    };
    let mut names: Vec<String> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().is_some_and(|ext| ext == "toml"))
        .filter_map(|path| path.file_stem()?.to_str().map(str::to_owned))
        .filter(|name| !name.starts_with('.'))
        .collect();
    names.sort();
    names
}

/// The profile `name` and the errors of its file; `None` when there is no such file or
/// it cannot be read.
pub fn load(
    config_dir: &Path,
    name: &str,
    home: Option<&Path>,
) -> Option<(Profile, Vec<ConfigError>)> {
    let file = file(config_dir, name)?;
    match std::fs::read_to_string(&file) {
        Ok(text) => Some(parse(&text, &file, home)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => {
            log::warn!("cannot read {}: {error}", file.display());
            None
        }
    }
}

/// The profile a new pane takes: `requested` when given, else `default`. A name without
/// a profile is logged and gives none.
pub fn resolve(
    config_dir: Option<&Path>,
    requested: Option<&str>,
    default: Option<&str>,
    home: Option<&Path>,
) -> Option<(String, Profile)> {
    let name = requested.or(default)?;
    let found = config_dir.and_then(|dir| load(dir, name, home));
    if found.is_none() {
        log::warn!("profile `{name}` not found");
    }
    found.map(|(profile, _)| (name.to_owned(), profile))
}

/// The errors of every profile file, and the one of a `default` that has no file.
pub fn check(config_dir: &Path, default: Option<&str>, home: Option<&Path>) -> Vec<ConfigError> {
    let mut errors = Vec::new();
    let names = list(config_dir);
    for name in &names {
        match load(config_dir, name, home) {
            Some((profile, found)) => {
                errors.extend(found);
                if let Some(theme) = profile.theme.as_deref() {
                    for error in check_theme(config_dir, name, theme) {
                        // Two profiles may name the same faulty theme.
                        if !errors.contains(&error) {
                            errors.push(error);
                        }
                    }
                }
            }
            None => {
                if let Some(file) = file(config_dir, name) {
                    errors.push(ConfigError::read(file, ConfigMsg::CannotRead(name.clone())));
                }
            }
        }
    }
    if let Some(default) = default.filter(|default| !names.iter().any(|name| name == default)) {
        errors.push(ConfigError {
            file: config_dir.join(super::CONFIG_FILE),
            line: None,
            key: Some("profiles.default".to_owned()),
            kind: ConfigErrorKind::InvalidValue,
            detail: Box::new(ConfigMsg::UnknownProfile(default.to_owned())),
        });
    }
    errors
}

/// The errors of the theme `name` uses: those of its file, or the one of a theme that
/// does not exist.
fn check_theme(config_dir: &Path, profile: &str, name: &str) -> Vec<ConfigError> {
    if theme::exists(name, Some(config_dir)) {
        return theme::load(name, Some(config_dir)).1;
    }
    file(config_dir, profile)
        .into_iter()
        .map(|file| ConfigError {
            file,
            line: None,
            key: Some("theme".to_owned()),
            kind: ConfigErrorKind::InvalidValue,
            detail: Box::new(ConfigMsg::UnknownProfileTheme(name.to_owned())),
        })
        .collect()
}

/// Parses a profile file. An invalid or unknown key is reported and ignored, the rest
/// applies; a TOML syntax error gives an empty profile.
pub fn parse(text: &str, file: &Path, home: Option<&Path>) -> (Profile, Vec<ConfigError>) {
    let mut reader = Reader {
        text,
        file,
        errors: Vec::new(),
        unknown_keys: Vec::new(),
    };
    let mut profile = Profile::default();
    let root = match DeTable::parse(text) {
        Ok(root) => root.into_inner(),
        Err(error) => {
            reader.error(
                error.span(),
                None,
                ConfigErrorKind::Syntax,
                ConfigMsg::Syntax(error.message().trim_end().to_owned()),
            );
            return (profile, reader.errors);
        }
    };

    for (key, value) in root.iter() {
        let name = key.get_ref().as_ref();
        match name {
            "command" => reader.set(
                value,
                &[name],
                name,
                &mut profile.command,
                &None,
                |command: Vec<String>| {
                    if command.first().is_some_and(|program| !program.is_empty()) {
                        super::reader::Checked::Valid(Some(command))
                    } else {
                        super::reader::Checked::Invalid(ValueError::NotEmpty)
                    }
                },
            ),
            "cwd" => reader.set(
                value,
                &[name],
                name,
                &mut profile.cwd,
                &None,
                |cwd: String| {
                    if cwd.is_empty() {
                        super::reader::Checked::Invalid(ValueError::NotEmpty)
                    } else {
                        super::reader::Checked::Valid(Some(expand_home(&cwd, home)))
                    }
                },
            ),
            "theme" => reader.set(
                value,
                &[name],
                name,
                &mut profile.theme,
                &None,
                |theme: String| {
                    super::reader::Checked::Valid(Some(theme).filter(|theme| !theme.is_empty()))
                },
            ),
            "env" | "font" | "colors" | "ui" => {
                let DeValue::Table(table) = value.get_ref() else {
                    invalid(
                        &mut reader,
                        value,
                        &[name],
                        ConfigMsg::MustBeTable(name.to_owned()),
                    );
                    continue;
                };
                match name {
                    "env" => read_env(&mut reader, table, &mut profile.env),
                    "font" => read_font(&mut reader, table, &mut profile.font),
                    _ => read_colors(&mut reader, &[name], table, &mut profile.colors),
                }
            }
            _ => reader.unknown_key(
                None,
                name,
                matches!(value.get_ref(), DeValue::Table(_)),
                Some(key.span()),
            ),
        }
    }
    // Keys are visited in alphabetical order: report errors in file order.
    reader.errors.sort_by_key(|error| error.line);
    (profile, reader.errors)
}

/// `path` with a leading `~` replaced by `home`.
pub(super) fn expand_home(path: &str, home: Option<&Path>) -> PathBuf {
    match (path.strip_prefix('~'), home) {
        (Some(""), Some(home)) => home.to_path_buf(),
        (Some(rest), Some(home)) if rest.starts_with('/') => home.join(&rest[1..]),
        _ => PathBuf::from(path),
    }
}

/// Reports the value of the key `segments` as rejected with `detail`.
pub(super) fn invalid(
    reader: &mut Reader<'_>,
    value: &Spanned<DeValue<'_>>,
    segments: &[&str],
    detail: ConfigMsg,
) {
    reader.error(
        Some(value.span()),
        Some(key_path(segments)),
        ConfigErrorKind::InvalidValue,
        detail,
    );
}

/// The string of `value`, else an error for the key `segments`.
pub(super) fn string(
    reader: &mut Reader<'_>,
    value: &Spanned<DeValue<'_>>,
    segments: &[&str],
) -> Option<String> {
    match String::deserialize(ValueDeserializer::from(value.clone())) {
        Ok(text) => Some(text),
        Err(error) => {
            let detail = ConfigMsg::InvalidValue {
                path: segments.join("."),
                reason: ValueError::Detail(error.message().trim_end().to_owned()),
            };
            invalid(reader, value, segments, detail);
            None
        }
    }
}

pub(super) fn read_env(
    reader: &mut Reader<'_>,
    table: &DeTable<'_>,
    env: &mut Vec<(String, String)>,
) {
    for (key, value) in table.iter() {
        let name = key.get_ref().as_ref();
        let segments = ["env", name];
        if name.is_empty() || name.contains(['=', '\0']) {
            let detail = ConfigMsg::InvalidValue {
                path: segments.join("."),
                reason: ValueError::VariableName,
            };
            invalid(reader, value, &segments, detail);
        } else if let Some(text) = string(reader, value, &segments) {
            env.push((name.to_owned(), text));
        }
    }
}

fn read_font(reader: &mut Reader<'_>, table: &DeTable<'_>, font: &mut ProfileFont) {
    for (key, value) in table.iter() {
        let name = key.get_ref().as_ref();
        let segments = ["font", name];
        match name {
            "family" => {
                font.family = string(reader, value, &segments).filter(|family| !family.is_empty());
            }
            "size" => font.size = read_size(reader, value),
            _ => reader.unknown_key(
                Some("font"),
                name,
                matches!(value.get_ref(), DeValue::Table(_)),
                Some(key.span()),
            ),
        }
    }
}

/// `font.size`: a number of points in the bounds of `config.toml`, or a signed string
/// relative to it.
fn read_size(reader: &mut Reader<'_>, value: &Spanned<DeValue<'_>>) -> Option<FontSize> {
    let size = match value.get_ref() {
        DeValue::String(text) => text
            .strip_prefix('+')
            .map(|number| (number, 1.0))
            .or_else(|| text.strip_prefix('-').map(|number| (number, -1.0)))
            .and_then(|(number, sign)| {
                let number: f32 = number.parse().ok()?;
                (0.0..=MAX_FONT_SIZE)
                    .contains(&number)
                    .then_some(FontSize::Relative(sign * number))
            }),
        _ => f32::deserialize(ValueDeserializer::from(value.clone()))
            .ok()
            .filter(|size| (MIN_FONT_SIZE..=MAX_FONT_SIZE).contains(size))
            .map(FontSize::Absolute),
    };
    if size.is_none() {
        let detail = ConfigMsg::InvalidValue {
            path: "font.size".to_owned(),
            reason: ValueError::FontSize {
                min: MIN_FONT_SIZE.into(),
                max: MAX_FONT_SIZE.into(),
            },
        };
        invalid(reader, value, &["font", "size"], detail);
    }
    size
}

/// The colors of `[colors]` and `[ui]`, on the keys of a theme file.
fn read_colors(
    reader: &mut Reader<'_>,
    prefix: &[&str],
    table: &DeTable<'_>,
    colors: &mut Vec<(ColorKey, Rgb)>,
) {
    for (key, value) in table.iter() {
        let name = key.get_ref().as_ref();
        let segments: Vec<&str> = prefix.iter().copied().chain([name]).collect();
        if let DeValue::Table(table) = value.get_ref()
            && matches!(segments.as_slice(), ["colors", "normal" | "bright"])
        {
            read_colors(reader, &segments, table, colors);
            continue;
        }
        let Some(color_key) = ColorKey::from_path(&segments) else {
            reader.unknown_key(
                Some(&prefix.join(".")),
                name,
                matches!(value.get_ref(), DeValue::Table(_)),
                Some(key.span()),
            );
            continue;
        };
        let path = segments.join(".");
        let reason = match value.get_ref() {
            DeValue::String(text) => match theme::parse_color(text) {
                Some(color) => {
                    colors.push((color_key, color));
                    continue;
                }
                None => ValueError::NotAColor(text.to_string()),
            },
            _ => ValueError::ColorNotString,
        };
        invalid(
            reader,
            value,
            &segments,
            ConfigMsg::InvalidValue { path, reason },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Lang;

    fn parse_text(text: &str) -> (Profile, Vec<ConfigError>) {
        parse(
            text,
            Path::new("/c/profiles/prod.toml"),
            Some(Path::new("/home/u")),
        )
    }

    fn keys(errors: &[ConfigError]) -> Vec<&str> {
        errors.iter().filter_map(|e| e.key.as_deref()).collect()
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("graphene-profiles-{name}-{}", std::process::id()));
        std::fs::create_dir_all(dir.join(PROFILES_DIR)).unwrap();
        dir
    }

    #[test]
    fn every_key_is_read() {
        let (profile, errors) = parse_text(
            r##"
command = ["ssh", "prod"]
cwd = "~/work/api"
theme = "dracula"

[env]
AWS_PROFILE = "prod"

[font]
family = "JetBrains Mono"
size = 14

[colors]
background = "#3b0000"

[colors.normal]
red = "#ff0000"

[ui]
pane_border = "#00ff00"
"##,
        );
        assert_eq!(errors, vec![]);
        assert_eq!(
            profile.command,
            Some(vec!["ssh".to_owned(), "prod".to_owned()])
        );
        assert_eq!(profile.cwd, Some(PathBuf::from("/home/u/work/api")));
        assert_eq!(profile.theme.as_deref(), Some("dracula"));
        assert_eq!(profile.env, [("AWS_PROFILE".to_owned(), "prod".to_owned())]);
        assert_eq!(profile.font.family.as_deref(), Some("JetBrains Mono"));
        assert_eq!(profile.font.size, Some(FontSize::Absolute(14.0)));
        let colors: Vec<ColorKey> = profile.colors.iter().map(|(key, _)| *key).collect();
        assert_eq!(
            colors,
            [
                ColorKey::Background,
                ColorKey::NormalRed,
                ColorKey::PaneBorder
            ]
        );
    }

    #[test]
    fn a_relative_size_keeps_its_sign() {
        for (text, size) in [("\"+2\"", 2.0), ("\"-1.5\"", -1.5)] {
            let (profile, errors) = parse_text(&format!("[font]\nsize = {text}"));
            assert_eq!(errors, vec![]);
            assert_eq!(profile.font.size, Some(FontSize::Relative(size)), "{text}");
        }
    }

    #[test]
    fn an_invalid_key_is_reported_and_the_rest_applies() {
        let (profile, errors) = parse_text(
            r##"
command = []
cwd = 3
theme = "dracula"
shell = "zsh"

[env]
A = 1
"B=C" = "x"
D = "ok"

[font]
size = "2"

[colors]
background = "red"
nope = "#000000"
"##,
        );
        assert_eq!(profile.command, None);
        assert_eq!(profile.cwd, None);
        assert_eq!(profile.theme.as_deref(), Some("dracula"));
        assert_eq!(profile.env, [("D".to_owned(), "ok".to_owned())]);
        assert_eq!(profile.font.size, None);
        assert!(profile.colors.is_empty());
        assert_eq!(
            keys(&errors),
            [
                "command",
                "cwd",
                "shell",
                "env.A",
                "env.\"B=C\"",
                "font.size",
                "colors.background",
                "colors.nope"
            ]
        );
        assert!(errors.iter().all(|e| e.line.is_some()));
        for error in &errors {
            assert!(error.text(Lang::Fr).to_string().starts_with("prod.toml:"));
        }
    }

    #[test]
    fn an_absolute_size_out_of_bounds_is_refused() {
        for size in ["2", "100", "\"+x\"", "true"] {
            let (profile, errors) = parse_text(&format!("[font]\nsize = {size}"));
            assert_eq!(profile.font.size, None, "{size}");
            assert_eq!(keys(&errors), ["font.size"], "{size}");
        }
    }

    #[test]
    fn a_syntax_error_gives_an_empty_profile() {
        let (profile, errors) = parse_text("theme = \"a\"\ncommand = [");
        assert_eq!(profile, Profile::default());
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].kind, ConfigErrorKind::Syntax);
    }

    #[test]
    fn the_folder_lists_its_toml_files_by_name() {
        let dir = temp_dir("list");
        for name in ["b.toml", "a.toml", "notes.txt", ".hidden.toml"] {
            std::fs::write(dir.join(PROFILES_DIR).join(name), "").unwrap();
        }
        assert_eq!(list(&dir), ["a", "b"]);
        assert!(list(&dir.join("missing")).is_empty());
        assert_eq!(file(&dir, "../a"), None);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_requested_profile_wins_over_the_default() {
        let dir = temp_dir("resolve");
        let folder = dir.join(PROFILES_DIR);
        std::fs::write(folder.join("work.toml"), "theme = \"w\"").unwrap();
        std::fs::write(folder.join("prod.toml"), "theme = \"p\"").unwrap();
        let resolve = |requested, default| {
            resolve(Some(&dir), requested, default, None).map(|(name, _)| name)
        };
        assert_eq!(resolve(Some("prod"), Some("work")).as_deref(), Some("prod"));
        assert_eq!(resolve(None, Some("work")).as_deref(), Some("work"));
        assert_eq!(resolve(None, None), None);
        // A missing profile does not fall back to another one.
        assert_eq!(resolve(Some("gone"), Some("work")), None);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn check_reports_the_files_and_an_unknown_default() {
        let dir = temp_dir("check");
        std::fs::write(dir.join(PROFILES_DIR).join("work.toml"), "nope = 1").unwrap();
        let errors = check(&dir, Some("gone"), None);
        assert_eq!(keys(&errors), ["nope", "profiles.default"]);
        assert_eq!(check(&dir, Some("work"), None).len(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn check_reports_an_unknown_theme_and_the_errors_of_a_theme_once() {
        let dir = temp_dir("check-theme");
        let profiles = dir.join(PROFILES_DIR);
        std::fs::write(profiles.join("a.toml"), "theme = \"nope\"").unwrap();
        std::fs::write(profiles.join("b.toml"), "theme = \"mine\"").unwrap();
        std::fs::write(profiles.join("c.toml"), "theme = \"mine\"").unwrap();
        std::fs::write(profiles.join("d.toml"), "theme = \"gruvbox-dark\"").unwrap();
        std::fs::create_dir_all(dir.join("themes")).unwrap();
        std::fs::write(
            dir.join("themes/mine.toml"),
            "[colors]\nbackground = \"red\"",
        )
        .unwrap();

        let errors = check(&dir, None, None);

        assert_eq!(keys(&errors), ["theme", "colors.background"]);
        assert_eq!(errors[0].file, profiles.join("a.toml"));
        assert_eq!(errors[1].file, dir.join("themes/mine.toml"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
