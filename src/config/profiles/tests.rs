use super::*;
use crate::config::{FaceChoice, FaceStyle, FontFace};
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
    let dir = std::env::temp_dir().join(format!("graphene-profiles-{name}-{}", std::process::id()));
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
    let resolve =
        |requested, default| resolve(Some(&dir), requested, default, None).map(|(name, _)| name);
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

#[test]
fn line_height_and_letter_spacing_are_read_within_their_bounds() {
    let (profile, errors) = parse_text("[font]\nline_height = 1.5\nletter_spacing = -2");
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(profile.font.line_height, Some(1.5));
    assert_eq!(profile.font.letter_spacing, Some(-2.0));
    let (profile, errors) = parse_text("[font]\nline_height = 3\nletter_spacing = \"wide\"");
    assert_eq!(profile.font.line_height, None);
    assert_eq!(profile.font.letter_spacing, None);
    assert_eq!(keys(&errors), ["font.line_height", "font.letter_spacing"]);
    assert_eq!(
        errors[0].message(Lang::EnUs).to_string(),
        "invalid value for `font.line_height`: a number from 1 to 2"
    );
}

#[test]
fn a_fallback_list_is_read_and_may_be_empty() {
    let (profile, errors) = parse_text("[font]\nfallback = [\"A\", \" \", \"B\"]");
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(
        profile.font.fallback,
        Some(vec!["A".to_owned(), "B".to_owned()])
    );
    let (profile, _) = parse_text("[font]\nfallback = []");
    assert_eq!(profile.font.fallback, Some(Vec::new()));
    let (profile, errors) = parse_text("[font]\nfallback = 3");
    assert_eq!(profile.font.fallback, None);
    assert_eq!(keys(&errors), ["font.fallback"]);
}

#[test]
fn a_profile_reads_the_bold_and_italic_keys_and_ignores_an_unreadable_style() {
    let (profile, errors) = parse_text(
        "[font]\nbold_family = \"Hack\"\nitalic_style = \"Heavy\"\nbold_italic_style = \"Black Italic\"",
    );
    assert_eq!(keys(&errors), ["font.italic_style"]);
    let faces = &profile.font.faces;
    assert_eq!(faces[FontFace::Bold].family.as_deref(), Some("Hack"));
    assert_eq!(faces[FontFace::Italic], FaceChoice::default());
    assert_eq!(
        faces[FontFace::BoldItalic].style,
        FaceStyle::parse("Black Italic")
    );
}

#[test]
fn a_tab_color_is_a_name_or_a_hex_color() {
    let (profile, errors) = parse_text("tab_color = \"red\"\n");
    assert_eq!(errors, []);
    assert_eq!(
        profile.tab_color.map(|color| color.to_string()).as_deref(),
        Some("red")
    );
    let (profile, errors) = parse_text("tab_color = \"#102030\"\n");
    assert_eq!(errors, []);
    assert_eq!(
        profile.tab_color.map(|color| color.to_string()).as_deref(),
        Some("#102030")
    );
    let (profile, errors) = parse_text("tab_color = \"\"\n");
    assert_eq!((profile.tab_color, errors), (None, Vec::new()));
    for text in ["tab_color = \"pink\"\n", "tab_color = 3\n"] {
        let (profile, errors) = parse_text(text);
        assert_eq!(profile.tab_color, None, "{text}");
        assert_eq!(keys(&errors), ["tab_color"], "{text}");
    }
}
