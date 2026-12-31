//! Profiles: named sets of pane settings, one file each in `profiles/` of the config
//! directory, read key by key like `config.toml`.

use std::path::{Path, PathBuf};

use alacritty_terminal::vte::ansi::Rgb;
use toml::de::{DeTable, DeValue};
use toml::{Spanned, de::ValueDeserializer};

use serde::Deserialize;

use super::error::{ConfigError, ConfigErrorKind, key_path};
use super::reader::{Reader, parse_root};
use super::{
    FaceChoices, FontFace, MAX_FONT_SIZE, MAX_LETTER_SPACING, MAX_LINE_HEIGHT, MIN_FONT_SIZE,
    MIN_LETTER_SPACING, MIN_LINE_HEIGHT,
};
use crate::i18n::{ConfigMsg, ValueError};
use crate::theme::tab_color::TabColor;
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
    pub line_height: Option<f32>,
    /// In logical pixels.
    pub letter_spacing: Option<f32>,
    /// Replaces `font.fallback`, never adds to it.
    pub fallback: Option<Vec<String>>,
    /// The keys of the bold, italic and bold italic faces the profile sets.
    pub faces: FaceChoices,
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
    /// Color of the tabs whose active pane takes this profile.
    pub tab_color: Option<TabColor>,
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
    let root = match parse_root(text) {
        Ok(root) => root,
        Err((span, detail)) => {
            reader.error(span, None, ConfigErrorKind::Syntax, *detail);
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
            "tab_color" => reader.set(
                value,
                &[name],
                name,
                &mut profile.tab_color,
                &None,
                |text: String| {
                    if text.is_empty() {
                        return super::reader::Checked::Valid(None);
                    }
                    match text.parse() {
                        Ok(color) => super::reader::Checked::Valid(Some(color)),
                        Err(_) => super::reader::Checked::Invalid(ValueError::NotATabColor(text)),
                    }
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
pub(crate) fn expand_home(path: &str, home: Option<&Path>) -> PathBuf {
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
            "line_height" => {
                let bounds = (MIN_LINE_HEIGHT, MAX_LINE_HEIGHT);
                font.line_height = read_number(reader, value, &segments, bounds);
            }
            "letter_spacing" => {
                let bounds = (MIN_LETTER_SPACING, MAX_LETTER_SPACING);
                font.letter_spacing = read_number(reader, value, &segments, bounds);
            }
            "fallback" => reader.set(
                value,
                &segments,
                "font.fallback",
                &mut font.fallback,
                &None,
                |families: Vec<String>| {
                    super::reader::Checked::Valid(Some(super::values::family_list(families)))
                },
            ),
            "bold_family" | "italic_family" | "bold_italic_family" => {
                let face = FontFace::ALL.into_iter().find(|f| f.family_key() == name);
                if let Some(face) = face {
                    font.faces[face].family =
                        string(reader, value, &segments).filter(|family| !family.is_empty());
                }
            }
            "bold_style" | "italic_style" | "bold_italic_style" => {
                if let Some(face) = FontFace::ALL.into_iter().find(|f| f.style_key() == name) {
                    reader.set(
                        value,
                        &segments,
                        &format!("font.{name}"),
                        &mut font.faces[face].style,
                        &None,
                        super::options::read_face_style,
                    );
                }
            }
            _ => reader.unknown_key(
                Some("font"),
                name,
                matches!(value.get_ref(), DeValue::Table(_)),
                Some(key.span()),
            ),
        }
    }
}

/// The number of the key `segments`, refused outside the bounds of `config.toml`.
fn read_number(
    reader: &mut Reader<'_>,
    value: &Spanned<DeValue<'_>>,
    segments: &[&str],
    (min, max): (f32, f32),
) -> Option<f32> {
    let number = f32::deserialize(ValueDeserializer::from(value.clone()))
        .ok()
        .filter(|number| (min..=max).contains(number));
    if number.is_none() {
        let detail = ConfigMsg::InvalidValue {
            path: segments.join("."),
            reason: ValueError::NumberRange {
                min: super::reader::number(min),
                max: super::reader::number(max),
            },
        };
        invalid(reader, value, segments, detail);
    }
    number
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
mod tests;
