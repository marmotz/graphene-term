use std::fs;
use std::path::PathBuf;

use super::*;
use crate::theme::edit;

fn temp_file(dir: &str, name: &str, contents: impl AsRef<[u8]>) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "graphene-theme-import-{dir}-{}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join(name);
    fs::write(&file, contents).unwrap();
    file
}

fn remove(file: &std::path::Path) {
    fs::remove_dir_all(file.parent().unwrap()).unwrap();
}

fn rgb(value: u32) -> Rgb {
    Rgb {
        r: (value >> 16) as u8,
        g: (value >> 8) as u8,
        b: value as u8,
    }
}

#[test]
fn the_format_follows_the_extension_then_the_lines() {
    let files = [
        (
            "Dark.ITERMCOLORS",
            "<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>Background Color</key>\
             <dict><key>Red Component</key><real>0</real><key>Green Component</key>\
             <real>0</real><key>Blue Component</key><real>1</real></dict></dict></plist>",
        ),
        ("dark.toml", "[colors.primary]\nbackground = \"#0000ff\"\n"),
        (
            "dark.conf",
            "map ctrl+= change_font_size all +1\nbackground #0000ff\n",
        ),
        ("Dark Ghostty", "# a comment\nbackground = 0000ff\n"),
    ];
    for (name, contents) in files {
        let file = temp_file("formats", name, contents);
        let imported = import(&file).unwrap();
        assert_eq!(imported.palette.background, rgb(0x0000ff), "{name}");
        assert!(imported.warnings.is_empty(), "{name}: {imported:?}");
        remove(&file);
    }
}

#[test]
fn the_name_is_the_file_name_without_extension_nor_leading_dot() {
    let file = temp_file("name", ".My Theme.conf", "\u{feff}background #000000\n");
    assert_eq!(import(&file).unwrap().name, "My Theme");
    remove(&file);
}

#[test]
fn a_file_without_background_nor_foreground_is_refused() {
    let file = temp_file("no-colors", "notes", "color1 #ff0000\n");
    assert!(matches!(import(&file), Err(ImportError::NoColors)));
    remove(&file);
}

#[test]
fn a_missing_too_large_or_binary_file_is_refused() {
    let file = temp_file("refused", "big", vec![b'#'; MAX_SIZE as usize + 1]);
    assert!(matches!(import(&file), Err(ImportError::TooLarge)));
    fs::write(&file, [0xff, 0xfe, 0x00]).unwrap();
    assert!(matches!(import(&file), Err(ImportError::Read(_))));
    assert!(matches!(
        import(&file.with_file_name("absent")),
        Err(ImportError::Read(_))
    ));
    remove(&file);
}

#[test]
fn an_imported_theme_is_read_back_as_the_same_palette() {
    let file = temp_file(
        "round-trip",
        "mine.conf",
        "background #101010\nforeground #e0e0e0\ncolor1 #cc0000\n",
    );
    let imported = import(&file).unwrap();
    let config = file.parent().unwrap();

    edit::create(config, &imported.name, &imported.palette, false).unwrap();

    let (palette, errors) = crate::theme::load("mine", Some(config));
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(palette, imported.palette);
    remove(&file);
}

#[test]
fn hexadecimal_colors_are_accepted_in_every_usual_form() {
    for text in ["#aabbcc", "aabbcc", "0xAABBCC", "#abc"] {
        assert_eq!(parse_color(text), Some(rgb(0xaabbcc)), "{text}");
    }
    for text in ["abc", "red", "#aabbccdd", "oklch(0.5 0.1 200)", "#éé", ""] {
        assert_eq!(parse_color(text), None, "{text}");
    }
}

#[test]
fn special_values_are_absent_and_unsupported_ones_are_reported() {
    let mut source = Source::default();
    source.set_text(Slot::Cursor, "cursor", "none");
    source.set_text(Slot::SelectionForeground, "text", "CellForeground");
    source.set_text(Slot::Ansi(200), "color200", "red");
    assert!(source.warnings.is_empty());
    source.set_text(Slot::Foreground, "foreground", "'gray'");
    assert_eq!(source.foreground, None);
    assert_eq!(
        source.warnings,
        [Warning::UnsupportedColor {
            key: "foreground".to_owned(),
            value: "gray".to_owned()
        }]
    );
}

/// The Kitty theme `Night Owl.conf` of the folder of `test`, and a configuration folder
/// next to it.
fn install_fixture(test: &str) -> (PathBuf, PathBuf) {
    let source = temp_file(
        test,
        "Night Owl.conf",
        "foreground #ffffff\nbackground #000000\ncursor red\n",
    );
    let config = source.with_file_name("config");
    let _ = fs::remove_dir_all(&config);
    (source, config)
}

#[test]
fn install_saves_a_user_theme_named_after_the_file() {
    let (source, config) = install_fixture("saves");
    let installed = install(&config, &source, None, false).unwrap();
    assert_eq!(installed.name, "Night Owl");
    assert_eq!(installed.file, config.join("themes/Night Owl.toml"));
    assert_eq!(installed.warnings.len(), 1);
    let text = fs::read_to_string(installed.file).unwrap();
    assert!(text.contains("foreground = \"#ffffff\""), "{text}");
    assert!(
        !config.join("config.toml").exists(),
        "the theme is not selected"
    );
    remove(&source);
}

#[test]
fn install_refuses_a_taken_name_without_replace() {
    let (source, config) = install_fixture("taken");
    let file = install(&config, &source, Some("mine"), false).unwrap().file;
    fs::write(&file, "# kept\n").unwrap();
    let error = install(&config, &source, Some("mine"), false).unwrap_err();
    assert!(
        error.contains("`mine`") && error.contains("--replace"),
        "{error}"
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), "# kept\n");

    install(&config, &source, Some("mine"), true).unwrap();
    assert_ne!(fs::read_to_string(&file).unwrap(), "# kept\n");
    remove(&source);
}

#[test]
fn install_refuses_a_built_in_or_invalid_name_even_with_replace() {
    let (source, config) = install_fixture("built-in");
    for name in ["graphene-day", "a/b", ""] {
        let error = install(&config, &source, Some(name), true).unwrap_err();
        assert!(
            error.ends_with("use --name to pick another name"),
            "{error}"
        );
    }
    assert!(!config.join("themes").exists());
    remove(&source);
}

#[test]
fn install_reports_the_file_it_cannot_import() {
    let (source, config) = install_fixture("unreadable");
    let missing = source.with_file_name("missing.conf");
    let error = install(&config, &missing, None, false).unwrap_err();
    assert!(error.starts_with("cannot import ") && error.contains("missing.conf"));
    remove(&source);
}
