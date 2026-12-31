use super::*;

fn temp_dir(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("graphene-theme-edit-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join(theme::THEMES_DIR)).unwrap();
    dir
}

fn write_theme(dir: &Path, name: &str, text: &str) -> PathBuf {
    let file = theme::user_file(dir, name).unwrap();
    fs::write(&file, text).unwrap();
    file
}

fn rgb(value: u32) -> Rgb {
    Rgb {
        r: (value >> 16) as u8,
        g: (value >> 8) as u8,
        b: value as u8,
    }
}

const PARTIAL: &str = "# My theme.\n\n[colors]\n# Main text.\nforeground = \"#111111\" # mine\n\n[colors.normal]\nred = \"#aa0000\"\n";

#[test]
fn set_color_only_changes_the_edited_key() {
    let dir = temp_dir("set-color");
    let file = write_theme(&dir, "mine", PARTIAL);

    set_color(&dir, "mine", ColorKey::NormalRed, Some(rgb(0x12ab34))).unwrap();

    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        PARTIAL.replace("#aa0000", "#12ab34")
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn set_color_adds_a_missing_key_and_keeps_the_others() {
    let dir = temp_dir("set-color-missing");
    let file = write_theme(&dir, "mine", PARTIAL);

    set_color(&dir, "mine", ColorKey::PaneBorder, Some(rgb(0x010203))).unwrap();

    let text = fs::read_to_string(&file).unwrap();
    assert!(text.starts_with(PARTIAL), "{text}");
    let (palette, errors) = theme::load("mine", Some(&dir));
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(palette.ui.pane_border, rgb(0x010203));
    assert_eq!(palette.foreground, rgb(0x111111));
    // Absent keys stay absent: still inherited from the default theme.
    assert!(!text.contains("background"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn set_color_none_writes_an_empty_selection_foreground() {
    let dir = temp_dir("set-color-none");
    let file = write_theme(
        &dir,
        "mine",
        "[colors]\nselection_foreground = \"#ffffff\"\n",
    );

    set_color(&dir, "mine", ColorKey::SelectionForeground, None).unwrap();

    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "[colors]\nselection_foreground = \"\"\n"
    );
    let (palette, _) = theme::load("mine", Some(&dir));
    assert_eq!(palette.selection_foreground, None);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn set_color_fails_on_a_built_in_theme() {
    let dir = temp_dir("set-color-built-in");

    let error = set_color(&dir, "graphene-day", ColorKey::Foreground, Some(rgb(0))).unwrap_err();

    assert_eq!(error.kind, ConfigErrorKind::Read);
    assert!(theme::user_file(&dir, "graphene-day").is_some_and(|file| !file.exists()));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn duplicate_of_a_partial_user_theme_is_complete_and_keeps_its_comments() {
    let dir = temp_dir("duplicate-partial");
    write_theme(&dir, "mine", PARTIAL);

    duplicate(&dir, "mine", "copy").unwrap();

    let text = fs::read_to_string(theme::user_file(&dir, "copy").unwrap()).unwrap();
    assert!(
        text.starts_with(
            "# My theme.\n\n[colors]\n# Main text.\nforeground = \"#111111\" # mine\n"
        ),
        "{text}"
    );
    let edit = ConfigEdit::parse(&text, Path::new("copy.toml")).unwrap();
    for key in ColorKey::ALL {
        assert!(holds_valid_color(&edit, key), "{key:?} missing in\n{text}");
    }
    assert_eq!(
        theme::load("copy", Some(&dir)).0,
        theme::load("mine", Some(&dir)).0
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn duplicate_replaces_an_invalid_color_with_its_effective_value() {
    let dir = temp_dir("duplicate-invalid");
    write_theme(&dir, "mine", "[colors]\nforeground = \"blue\"\n");

    duplicate(&dir, "mine", "copy").unwrap();

    let (palette, errors) = theme::load("copy", Some(&dir));
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(palette.foreground, theme::default_palette().foreground);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn duplicate_of_a_third_party_built_in_keeps_its_licence_and_palette() {
    let dir = temp_dir("duplicate-built-in");

    duplicate(&dir, "solarized-dark", "my-solarized").unwrap();

    let text = fs::read_to_string(theme::user_file(&dir, "my-solarized").unwrap()).unwrap();
    let source = theme::built_in("solarized-dark").unwrap();
    let header: String = source
        .lines()
        .take_while(|line| line.starts_with('#') || line.is_empty())
        .map(|line| format!("{line}\n"))
        .collect();
    assert!(header.contains("Copyright"));
    assert!(text.starts_with(&header), "{text}");
    let (copy, errors) = theme::load("my-solarized", Some(&dir));
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(copy, theme::load("solarized-dark", None).0);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn duplicate_of_a_graphene_built_in_drops_its_description() {
    let dir = temp_dir("duplicate-graphene");

    duplicate(&dir, "graphene-night", "my-night").unwrap();

    let text = fs::read_to_string(theme::user_file(&dir, "my-night").unwrap()).unwrap();
    assert!(text.starts_with("[colors]\n"), "{text}");
    assert!(!text.contains("built-in theme"), "{text}");
    let (copy, errors) = theme::load("my-night", Some(&dir));
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(copy, theme::load("graphene-night", None).0);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn only_a_leading_comment_block_without_licence_is_dropped() {
    assert_eq!(
        without_description("# About\n#\n\n[colors]\n# kept\nforeground = \"#000000\"\n"),
        "[colors]\n# kept\nforeground = \"#000000\"\n"
    );
    let licensed = "# Theme\n# Copyright (c) 2011 Someone\n\n[colors]\n";
    assert_eq!(without_description(licensed), licensed);
    assert_eq!(without_description("[colors]\n"), "[colors]\n");
}

#[test]
fn duplicate_creates_the_themes_directory() {
    let dir = temp_dir("duplicate-no-dir");
    fs::remove_dir_all(dir.join(theme::THEMES_DIR)).unwrap();

    duplicate(&dir, "graphene-night", "copy").unwrap();

    assert!(theme::user_file(&dir, "copy").unwrap().is_file());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn duplicate_refuses_an_existing_target() {
    let dir = temp_dir("duplicate-exists");
    write_theme(&dir, "mine", PARTIAL);
    let target = write_theme(&dir, "other", "# Keep me.\n");

    let error = duplicate(&dir, "mine", "other").unwrap_err();

    assert_eq!(error.kind, ConfigErrorKind::Write);
    assert_eq!(fs::read_to_string(target).unwrap(), "# Keep me.\n");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn duplicate_of_an_unknown_theme_fails() {
    let dir = temp_dir("duplicate-unknown");

    let error = duplicate(&dir, "nope", "copy").unwrap_err();

    assert_eq!(error.kind, ConfigErrorKind::Read);
    assert!(!theme::user_file(&dir, "copy").unwrap().exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rename_moves_the_file() {
    let dir = temp_dir("rename");
    let source = write_theme(&dir, "mine", PARTIAL);

    rename(&dir, "mine", "renamed").unwrap();

    assert!(!source.exists());
    assert_eq!(
        fs::read_to_string(theme::user_file(&dir, "renamed").unwrap()).unwrap(),
        PARTIAL
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rename_refuses_an_existing_target() {
    let dir = temp_dir("rename-exists");
    let source = write_theme(&dir, "mine", PARTIAL);
    let target = write_theme(&dir, "other", "# Keep me.\n");

    let error = rename(&dir, "mine", "other").unwrap_err();

    assert_eq!(error.kind, ConfigErrorKind::Write);
    assert_eq!(fs::read_to_string(source).unwrap(), PARTIAL);
    assert_eq!(fs::read_to_string(target).unwrap(), "# Keep me.\n");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn invalid_names_are_refused() {
    let dir = temp_dir("invalid-names");
    write_theme(&dir, "mine", PARTIAL);

    for name in ["../escape", ".hidden", "a/b", ""] {
        assert_eq!(
            duplicate(&dir, "mine", name).unwrap_err().kind,
            ConfigErrorKind::InvalidValue,
            "{name}"
        );
        assert_eq!(
            rename(&dir, "mine", name).unwrap_err().kind,
            ConfigErrorKind::InvalidValue,
            "{name}"
        );
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn delete_removes_the_file() {
    let dir = temp_dir("delete");
    let file = write_theme(&dir, "mine", PARTIAL);

    delete(&dir, "mine").unwrap();

    assert!(!file.exists());
    assert_eq!(
        delete(&dir, "mine").unwrap_err().kind,
        ConfigErrorKind::Write
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn create_writes_every_color_in_a_new_themes_folder() {
    let dir = temp_dir("create");
    fs::remove_dir_all(dir.join(theme::THEMES_DIR)).unwrap();
    let mut palette = theme::default_palette().clone();
    palette.selection_foreground = Some(rgb(0x010203));

    let file = create(&dir, "mine", &palette, false).unwrap();

    assert_eq!(Some(&file), theme::user_file(&dir, "mine").as_ref());
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.starts_with("# Imported into Graphene Term.\n\n[colors]\n"));
    assert_eq!(text.matches(" = ").count(), ColorKey::ALL.len());
    let (read, errors) = theme::load("mine", Some(&dir));
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(read, palette);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn create_only_replaces_a_user_theme_when_asked() {
    let dir = temp_dir("create-replace");
    let file = write_theme(&dir, "mine", PARTIAL);
    let palette = theme::default_palette();

    let result = create(&dir, "mine", palette, false);
    assert!(
        matches!(result, Err(CreateError::Taken(Conflict::User))),
        "{result:?}"
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), PARTIAL);

    create(&dir, "mine", palette, true).unwrap();
    assert_ne!(fs::read_to_string(&file).unwrap(), PARTIAL);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn create_refuses_the_name_of_a_built_in_or_hidden_theme() {
    let dir = temp_dir("create-built-in");
    let palette = theme::default_palette();
    for name in ["graphene-day", theme::HIDDEN[0].0] {
        let result = create(&dir, name, palette, true);
        assert!(
            matches!(result, Err(CreateError::Taken(Conflict::BuiltIn))),
            "{result:?}"
        );
        assert!(!theme::user_file(&dir, name).unwrap().exists());
    }
    // A user file of that name already hides the built-in theme: it can be replaced.
    write_theme(&dir, "graphene-day", PARTIAL);
    assert_eq!(conflict(&dir, "graphene-day"), Some(Conflict::User));
    create(&dir, "graphene-day", palette, true).unwrap();
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn create_refuses_an_empty_name_or_one_leaving_the_themes_folder() {
    let dir = temp_dir("create-name");
    let palette = theme::default_palette();
    for (name, expected) in [
        ("", NameError::Empty),
        ("../out", NameError::Invalid),
        (".hidden", NameError::Invalid),
    ] {
        let result = create(&dir, name, palette, true);
        assert!(
            matches!(result, Err(CreateError::Name(error)) if error == expected),
            "{name}"
        );
    }
    fs::remove_dir_all(dir).unwrap();
}
