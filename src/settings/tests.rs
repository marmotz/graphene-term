use super::*;
use crate::config;
use model::Value;

#[test]
fn the_themes_folder_is_created_before_it_is_opened() {
    let config_dir = std::env::temp_dir().join(format!(
        "graphene-settings-themes-dir-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&config_dir);
    std::fs::create_dir_all(&config_dir).unwrap();

    let dir = themes_dir(&config_dir).unwrap();
    assert_eq!(dir, config_dir.join(theme::THEMES_DIR));
    assert!(dir.is_dir());
    // An existing folder is kept.
    assert_eq!(themes_dir(&config_dir).unwrap(), dir);
    let _ = std::fs::remove_dir_all(&config_dir);
}

#[test]
fn changes_are_written_in_one_write_keeping_the_file() {
    let dir = std::env::temp_dir().join(format!("graphene-settings-write-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(config::CONFIG_FILE);
    std::fs::write(
        &file,
        "# mine\n[theme]\nname = \"gruvbox-dark\"\nlight = \"x\"\n",
    )
    .unwrap();
    let path = |segments: &[&str]| segments.iter().map(|s| (*s).to_owned()).collect();
    write_changes(
        &dir,
        &[
            Change::Set(path(&["font", "size"]), Value::Float(16.0)),
            Change::Remove(path(&["theme", "light"])),
        ],
    )
    .unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.starts_with("# mine\n"), "{text}");
    assert!(!text.contains("light"), "{text}");
    let (config, errors) = Config::parse(&text, &Config::default(), &file);
    assert_eq!(errors, vec![]);
    assert_eq!(config.font.size, 16.0);
    assert_eq!(config.theme.name, "gruvbox-dark");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn font_ligatures_and_features_are_written_to_the_file() {
    let dir = std::env::temp_dir().join(format!(
        "graphene-settings-font-features-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(config::CONFIG_FILE);
    let path = |segments: &[&str]| segments.iter().map(|s| (*s).to_owned()).collect();
    write_changes(
        &dir,
        &[
            Change::Set(path(&["font", "ligatures"]), Value::Bool(false)),
            Change::Set(
                path(&["font", "features"]),
                Value::Text("ss01 -calt".into()),
            ),
        ],
    )
    .unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    let (config, errors) = Config::parse(&text, &Config::default(), &file);
    assert_eq!(errors, vec![]);
    assert!(!config.font.ligatures);
    assert_eq!(config.font.features.to_string(), "ss01 -calt");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn unlocking_the_hidden_theme_writes_a_config_that_loads_it() {
    let dir = std::env::temp_dir().join(format!("graphene-settings-unlock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(config::CONFIG_FILE);
    std::fs::write(&file, "[theme]\nname = \"gruvbox-dark\"\n").unwrap();
    let (config, _) = Config::parse(
        &std::fs::read_to_string(&file).unwrap(),
        &Config::default(),
        &file,
    );
    let model = SettingsModel::new(
        &config,
        &model::LoadErrors::default(),
        None,
        crate::theme::appearance::Appearance::Dark,
    );
    write_changes(&dir, &model.unlock_hidden_theme()).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    let (config, errors) = Config::parse(&text, &Config::default(), &file);
    assert_eq!(errors, vec![]);
    assert_eq!(config.theme.name, crate::easter_eggs::HIDDEN_THEME);
    assert_eq!(
        config.theme.unlocked,
        vec![crate::easter_eggs::HIDDEN_THEME]
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn escape_alone_pressed_leaves_the_tab() {
    let escape = Key::Named(NamedKey::Escape);
    let none = ModifiersState::empty();
    assert!(leaves_on_escape(&escape, ElementState::Pressed, none));
    assert!(!leaves_on_escape(&escape, ElementState::Released, none));
    assert!(!leaves_on_escape(
        &escape,
        ElementState::Pressed,
        ModifiersState::SHIFT
    ));
    assert!(!leaves_on_escape(
        &Key::Named(NamedKey::Enter),
        ElementState::Pressed,
        none
    ));
}

#[test]
fn a_change_that_fails_is_an_error() {
    let dir = std::env::temp_dir().join(format!("graphene-settings-fail-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(config::CONFIG_FILE);
    std::fs::write(&file, "font = 3\n").unwrap();
    let error = write_changes(
        &dir,
        &[Change::Set(
            vec!["font".into(), "size".into()],
            Value::Float(16.0),
        )],
    )
    .unwrap_err();
    assert_eq!(error.key.as_deref(), Some("font"));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "font = 3\n");
    std::fs::remove_dir_all(&dir).unwrap();
}

fn temporary_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("graphene-settings-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn path(segments: &[&str]) -> Vec<String> {
    segments.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn shortcuts_go_to_keybindings_toml_and_the_rest_to_config_toml() {
    let dir = temporary_dir("split");
    std::fs::write(
        dir.join(config::CONFIG_FILE),
        "# mine\n[font]\nsize = 12.0\n",
    )
    .unwrap();
    std::fs::write(
        dir.join(config::KEYBINDINGS_FILE),
        "# keys\n[keybindings]\n\"Ctrl+Alt+Y\" = \"new_tab\"\n",
    )
    .unwrap();
    write_changes(
        &dir,
        &[
            Change::Set(path(&["font", "size"]), Value::Float(16.0)),
            Change::Set(
                path(&["keybindings", "Ctrl+Alt+T"]),
                Value::Text("new_tab".into()),
            ),
            Change::Remove(path(&["keybindings", "Ctrl+Alt+Y"])),
        ],
    )
    .unwrap();

    let config_text = std::fs::read_to_string(dir.join(config::CONFIG_FILE)).unwrap();
    assert!(config_text.starts_with("# mine\n"), "{config_text}");
    assert!(!config_text.contains("keybindings"), "{config_text}");
    assert!(config_text.contains("size = 16.0"), "{config_text}");
    let keys_text = std::fs::read_to_string(dir.join(config::KEYBINDINGS_FILE)).unwrap();
    assert!(keys_text.starts_with("# keys\n"), "{keys_text}");
    assert!(
        keys_text.contains("\"Ctrl+Alt+T\" = \"new_tab\""),
        "{keys_text}"
    );
    assert!(!keys_text.contains("Ctrl+Alt+Y"), "{keys_text}");
    assert!(!keys_text.contains("size"), "{keys_text}");

    let (config, errors) = config::reload_from(&dir, &Config::default());
    assert_eq!(errors, vec![]);
    assert_eq!(config.font.size, 16.0);
    assert_eq!(
        config.keybindings.get("Ctrl+Alt+T").map(String::as_str),
        Some("new_tab")
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_shortcut_change_leaves_config_toml_alone() {
    let dir = temporary_dir("only-shortcuts");
    std::fs::write(dir.join(config::CONFIG_FILE), "font = 3\n").unwrap();
    write_changes(
        &dir,
        &[Change::Set(
            path(&["keybindings", "Ctrl+Alt+T"]),
            Value::Text("new_tab".into()),
        )],
    )
    .unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.join(config::CONFIG_FILE)).unwrap(),
        "font = 3\n"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_missing_shortcuts_file_starts_from_its_template() {
    let dir = temporary_dir("missing-keybindings");
    write_changes(
        &dir,
        &[Change::Set(
            path(&["keybindings", "Ctrl+Alt+Y"]),
            Value::Text("new_tab".into()),
        )],
    )
    .unwrap();
    let text = std::fs::read_to_string(dir.join(config::KEYBINDINGS_FILE)).unwrap();
    let template = config::edit::default_keybindings_text();
    let header = template.split("\n[keybindings]\n").next().unwrap();
    assert!(text.starts_with(header), "{text}");
    assert!(text.contains("\n# \"Copy\" = \"copy\"\n"), "{text}");
    assert!(text.contains("\"Ctrl+Alt+Y\" = \"new_tab\""), "{text}");
    assert!(!dir.join(config::CONFIG_FILE).exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn modes_are_added_renamed_and_removed_keeping_the_comments() {
    let dir = temporary_dir("modes");
    let file = dir.join(config::KEYBINDINGS_FILE);
    let read = || std::fs::read_to_string(&file).unwrap();
    let template = config::edit::default_keybindings_text();
    std::fs::write(&file, &template).unwrap();
    let comments = |text: &str| {
        text.lines()
            .filter(|line| line.starts_with('#'))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };

    write_changes(&dir, &[Change::AddTable(path(&["modes", "git"]))]).unwrap();
    let text = read();
    assert!(text.contains("\n[modes.git]\n"), "{text}");
    assert!(!text.contains("\n[modes]\n"), "{text}");
    assert_eq!(comments(&text), comments(&template));

    let set = |key: &[&str], value: &str| Change::Set(path(key), Value::Text(value.into()));
    write_changes(
        &dir,
        &[
            set(&["keybindings", "F7"], "switch_mode:git"),
            set(&["keybindings", "F8"], "switch_mode:gitx"),
            Change::AddTable(path(&["modes", "gitx"])),
            set(&["modes", "gitx", "G"], "switch_mode:git, exit"),
            set(&["modes", "git", "C"], "copy"),
            Change::RenameMode {
                from: "git".into(),
                to: "vcs".into(),
            },
        ],
    )
    .unwrap();
    let (config, errors) = config::reload_from(&dir, &Config::default());
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(config.modes["vcs"]["C"], "copy");
    assert!(!config.modes.contains_key("git"));
    assert_eq!(config.modes["gitx"]["G"], "switch_mode:vcs, exit");
    assert_eq!(config.keybindings["F7"], "switch_mode:vcs");
    assert_eq!(config.keybindings["F8"], "switch_mode:gitx");

    // The last key removed keeps the mode; removing the mode keeps the comments.
    write_changes(&dir, &[Change::Remove(path(&["modes", "vcs", "C"]))]).unwrap();
    assert!(read().contains("[modes.vcs]"), "{}", read());
    write_changes(
        &dir,
        &[
            Change::Remove(path(&["modes", "vcs"])),
            Change::Remove(path(&["modes", "gitx"])),
        ],
    )
    .unwrap();
    let text = read();
    assert!(!text.contains("\n[modes"), "{text}");
    assert_eq!(comments(&text), comments(&template));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_keybindings_table_stays_after_the_last_shortcut_is_removed() {
    let dir = temporary_dir("last-shortcut");
    write_changes(
        &dir,
        &[Change::Set(
            path(&["keybindings", "Ctrl+Alt+Y"]),
            Value::Text("new_tab".into()),
        )],
    )
    .unwrap();
    write_changes(
        &dir,
        &[Change::Remove(path(&["keybindings", "Ctrl+Alt+Y"]))],
    )
    .unwrap();
    let text = std::fs::read_to_string(dir.join(config::KEYBINDINGS_FILE)).unwrap();
    assert!(text.contains("\n[keybindings]\n"), "{text}");
    assert!(!text.contains("Ctrl+Alt+Y\" ="), "{text}");
    let (_, errors) = config::reload_from(&dir, &Config::default());
    assert!(
        errors
            .iter()
            .all(|e| e.kind != crate::config::ConfigErrorKind::Syntax),
        "{errors:?}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

fn theme_name(name: &str) -> Change {
    Change::Set(path(&["theme", "name"]), Value::Text(name.into()))
}

#[test]
fn a_copy_is_written_before_the_configuration_points_to_it() {
    let dir = temporary_dir("theme-duplicate");
    std::fs::write(dir.join(config::CONFIG_FILE), "# mine\n").unwrap();
    let (next, result) = write_edits(
        &dir,
        theme::DEFAULT_THEME,
        &[],
        &[(vec![theme_name("copy")], ThemeOp::Duplicate("copy".into()))],
    );
    result.unwrap();
    assert_eq!(next.as_deref(), Some("copy"));
    assert!(dir.join("themes/copy.toml").is_file());
    let (config, errors) = config::reload_from(&dir, &Config::default());
    assert_eq!(errors, vec![]);
    assert_eq!(config.theme.name, "copy");
    assert_eq!(
        theme::load("copy", Some(&dir)).0,
        theme::load(theme::DEFAULT_THEME, None).0
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn theme_operations_follow_a_rename() {
    let dir = temporary_dir("theme-rename");
    std::fs::create_dir_all(dir.join("themes")).unwrap();
    std::fs::write(dir.join("themes/mine.toml"), "# kept\n[colors]\n").unwrap();
    let green = alacritty_terminal::vte::ansi::Rgb { r: 0, g: 255, b: 0 };
    let (next, result) = write_edits(
        &dir,
        "mine",
        &[],
        &[
            (vec![theme_name("ours")], ThemeOp::Rename("ours".into())),
            (
                vec![],
                ThemeOp::SetColor(theme::ColorKey::Cursor, Some(green)),
            ),
        ],
    );
    result.unwrap();
    assert_eq!(next.as_deref(), Some("ours"));
    assert!(!dir.join("themes/mine.toml").exists());
    let text = std::fs::read_to_string(dir.join("themes/ours.toml")).unwrap();
    assert!(text.starts_with("# kept\n"), "{text}");
    assert!(text.contains("cursor = \"#00ff00\""), "{text}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_theme_file_that_cannot_be_written_leaves_the_configuration_alone() {
    let dir = temporary_dir("theme-fail");
    std::fs::write(dir.join(config::CONFIG_FILE), "# mine\n").unwrap();
    // A built-in theme has no file to delete.
    let (next, result) = write_edits(
        &dir,
        theme::DEFAULT_THEME,
        &[],
        &[(vec![theme_name("gruvbox-dark")], ThemeOp::Delete)],
    );
    assert!(result.is_err());
    assert_eq!(next, None);
    assert_eq!(
        std::fs::read_to_string(dir.join(config::CONFIG_FILE)).unwrap(),
        "# mine\n"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_invalid_shortcuts_file_is_left_untouched() {
    let dir = temporary_dir("invalid-keybindings");
    std::fs::write(dir.join(config::KEYBINDINGS_FILE), "[keybindings\n").unwrap();
    let error = write_changes(
        &dir,
        &[Change::Set(
            path(&["keybindings", "Ctrl+Alt+T"]),
            Value::Text("new_tab".into()),
        )],
    )
    .unwrap_err();
    assert_eq!(error.kind, crate::config::ConfigErrorKind::Syntax);
    assert_eq!(
        std::fs::read_to_string(dir.join(config::KEYBINDINGS_FILE)).unwrap(),
        "[keybindings\n"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

fn palette_with_cursor(cursor: alacritty_terminal::vte::ansi::Rgb) -> Palette {
    let mut palette = theme::default_palette().clone();
    palette.cursor = cursor;
    palette
}

#[test]
fn the_preview_is_sent_while_it_changes_then_ends_on_the_active_theme() {
    use alacritty_terminal::vte::ansi::Rgb;
    let green = palette_with_cursor(Rgb { r: 0, g: 255, b: 0 });
    let blue = palette_with_cursor(Rgb { r: 0, g: 0, b: 255 });
    let active = || palette_with_cursor(Rgb { r: 1, g: 2, b: 3 });
    let mut preview = LivePreview::default();
    assert_eq!(preview.update(None, active), None);
    assert_eq!(
        preview.update(Some(green.clone()), active),
        Some(green.clone())
    );
    // An event that does not change the color sends nothing.
    assert_eq!(preview.update(Some(green.clone()), active), None);
    assert_eq!(preview.update(Some(blue.clone()), active), Some(blue));
    // The picker closed: the active theme as loaded, once.
    assert_eq!(preview.update(None, active), Some(active()));
    assert_eq!(preview.update(None, active), None);
}

#[test]
fn a_trigger_change_is_written_and_read_back() {
    let dir = temporary_dir("triggers");
    std::fs::write(dir.join(config::TRIGGERS_FILE), "# mine\n").unwrap();
    TriggerOp::EnablePreset(crate::timeline::triggers::TriggerPreset::Password)
        .write(&dir)
        .unwrap();
    let (config, errors) = config::reload_from(&dir, &Config::default());
    assert_eq!(errors, vec![]);
    assert_eq!(config.triggers.len(), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn unknown_keys_are_deleted_from_their_files_and_a_failure_is_shown() {
    let dir = std::env::temp_dir().join(format!(
        "graphene-settings-unknown-keys-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let themes = dir.join(theme::THEMES_DIR);
    std::fs::create_dir_all(&themes).unwrap();
    let file = dir.join(config::CONFIG_FILE);
    std::fs::write(&file, "# mine\ncolour = 1\n[font]\nsize = 16.0\n").unwrap();
    let theme_file = themes.join("mine.toml");
    std::fs::write(&theme_file, "[colors]\nglow = \"#ffffff\"\n").unwrap();
    let (config, errors) = config::reload_from(&dir, &Config::default());
    let (_, theme_errors) = theme::load("mine", Some(&dir));
    let load_errors = LoadErrors {
        config: errors,
        theme: theme_errors,
        ..LoadErrors::default()
    };
    let mut model = SettingsModel::new(&config, &load_errors, Some(dir.clone()), Appearance::Dark);
    let listed = |model: &SettingsModel| -> Vec<(PathBuf, String)> {
        model
            .unknown_keys()
            .iter()
            .map(|unknown| (unknown.file.to_owned(), unknown.key.to_owned()))
            .collect()
    };
    let removals = listed(&model);
    assert_eq!(removals.len(), 2, "{removals:?}");

    remove_unknown_keys(&dir, &mut model, &removals);
    assert_eq!(listed(&model), []);
    assert_eq!(model.write_error(), None);
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "# mine\n[font]\nsize = 16.0\n"
    );
    assert!(
        !std::fs::read_to_string(&theme_file)
            .unwrap()
            .contains("glow")
    );

    // A file that cannot be read back: nothing is removed, the failure is shown.
    let broken = dir.join(theme::THEMES_DIR).join("folder.toml");
    std::fs::create_dir_all(&broken).unwrap();
    remove_unknown_keys(&dir, &mut model, &[(broken, "colors.glow".to_owned())]);
    assert!(model.write_error().is_some());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn turning_the_history_on_waits_for_it_to_be_able_to_record() {
    let other = Change::Set(path(&["history", "max_age_days"]), model::Value::Integer(7));
    let off = Change::Set(path(&["history", "enabled"]), model::Value::Bool(false));
    let mut changes = vec![other.clone(), off.clone()];
    assert!(!take_history_activation(&mut changes));
    assert_eq!(changes, [other.clone(), off]);

    let mut changes = vec![history_activation(), other.clone()];
    assert!(take_history_activation(&mut changes));
    assert_eq!(changes, [other]);
}

#[test]
fn the_history_is_turned_on_in_config_toml() {
    let dir = temporary_dir("history-on");

    enable_history(&dir).unwrap();

    let (config, errors) = config::reload_from(&dir, &Config::default());
    assert!(errors.is_empty(), "{errors:?}");
    assert!(config.history.enabled);
    std::fs::remove_dir_all(&dir).unwrap();
}
