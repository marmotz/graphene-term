use std::path::PathBuf;

use alacritty_terminal::vte::ansi::Rgb;

use crate::config::Config;
use crate::settings::model::{LoadErrors, SettingsModel, ThemeOp};
use crate::theme::appearance::Appearance;
use crate::theme::edit::{Conflict, CreateError};
use crate::theme::import::{ImportError, Warning};
use crate::theme::{self, ColorKey};

const RED: Rgb = Rgb { r: 255, g: 0, b: 0 };
const GREEN: Rgb = Rgb { r: 0, g: 255, b: 0 };
const BACKGROUND: Rgb = Rgb {
    r: 0x12,
    g: 0x34,
    b: 0x56,
};

/// A config directory with the user theme `mine` and a Kitty file `ocean.conf`.
fn setup(name: &str) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("graphene-draft-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("themes")).unwrap();
    std::fs::write(
        dir.join("themes/mine.toml"),
        "[colors]\nforeground = \"#ffffff\"\n",
    )
    .unwrap();
    let file = dir.join("ocean.conf");
    std::fs::write(
        &file,
        "background #123456\nforeground #eeeeee\ncolor1 red\n",
    )
    .unwrap();
    (dir, file)
}

fn model(dir: &std::path::Path) -> SettingsModel {
    SettingsModel::new(
        &Config::default(),
        &LoadErrors::default(),
        Some(dir.to_owned()),
        Appearance::DARK,
    )
}

fn theme_files(dir: &std::path::Path) -> usize {
    std::fs::read_dir(dir.join("themes")).unwrap().count()
}

#[test]
fn an_imported_theme_is_edited_and_previewed_without_writing() {
    let (dir, file) = setup("preview");
    let mut m = model(&dir);
    assert_eq!(m.live_preview(None), None);

    assert_eq!(m.import_theme(&file).unwrap(), "ocean");
    assert_eq!(m.edited_theme(), "ocean");
    assert_eq!(m.edited_palette().background, BACKGROUND);
    assert!(!m.edited_is_built_in());
    assert!(matches!(
        m.draft().unwrap().warnings[..],
        [Warning::UnsupportedColor { .. }]
    ));
    // Shown though it is not the active theme, with the color being picked.
    assert_eq!(m.live_preview(None).unwrap().background, BACKGROUND);
    let picked = m.live_preview(Some((ColorKey::Cursor, GREEN))).unwrap();
    assert_eq!(picked.cursor, GREEN);

    let mut ops = vec![((), ThemeOp::SetColor(ColorKey::Background, Some(RED)))];
    m.take_draft_colors(&mut ops);
    assert!(ops.is_empty());
    assert_eq!(m.edited_palette().background, RED);
    assert_eq!(theme_files(&dir), 1);

    // A reload keeps it.
    m.refresh(&Config::default(), &LoadErrors::default(), Appearance::DARK);
    assert_eq!(m.edited_theme(), "ocean");

    m.cancel_draft();
    assert_eq!(m.draft(), None);
    assert_eq!(m.edited_theme(), theme::DEFAULT_THEME);
    assert!(m.edited_is_built_in());
    assert_eq!(m.live_preview(None), None);
    assert_eq!(theme_files(&dir), 1);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn without_a_draft_the_color_changes_stay_for_the_file() {
    let (dir, _) = setup("no-draft");
    let mut m = model(&dir);
    let mut ops = vec![((), ThemeOp::SetColor(ColorKey::Background, Some(RED)))];
    m.take_draft_colors(&mut ops);
    assert_eq!(ops.len(), 1);
    assert!(m.save_draft("x", false).is_ok());
    assert_eq!(theme_files(&dir), 1);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn saving_adds_the_theme_without_activating_it() {
    let (dir, file) = setup("save");
    let mut m = model(&dir);
    m.import_theme(&file).unwrap();
    m.save_draft("sea", false).unwrap();
    assert_eq!(m.draft(), None);
    assert_eq!(m.edited_theme(), "sea");
    assert_eq!(m.edited_palette().background, BACKGROUND);
    assert_eq!(m.active_theme(), theme::DEFAULT_THEME);
    assert!(m.theme_choices().iter().any(|name| name == "sea"));
    assert!(!dir.join("config.toml").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_taken_name_keeps_the_draft_until_replaced_or_renamed() {
    let (dir, file) = setup("taken");
    let mut m = model(&dir);
    m.import_theme(&file).unwrap();
    assert!(matches!(
        m.save_draft("mine", false),
        Err(CreateError::Taken(Conflict::User))
    ));
    for replace in [false, true] {
        assert!(matches!(
            m.save_draft("graphene-day", replace),
            Err(CreateError::Taken(Conflict::BuiltIn))
        ));
    }
    assert!(matches!(m.save_draft("", false), Err(CreateError::Name(_))));
    assert!(m.draft().is_some());
    m.save_draft("mine", true).unwrap();
    assert_eq!(m.edited_palette().background, BACKGROUND);
    assert_eq!(theme_files(&dir), 1);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_file_which_is_no_theme_leaves_the_editor_as_it_was() {
    let (dir, file) = setup("refused");
    std::fs::write(&file, "font_size 12\n").unwrap();
    let mut m = model(&dir);
    assert!(matches!(m.import_theme(&file), Err(ImportError::NoColors)));
    assert_eq!(m.draft(), None);
    assert_eq!(m.edited_theme(), theme::DEFAULT_THEME);
    std::fs::remove_dir_all(dir).unwrap();
}
