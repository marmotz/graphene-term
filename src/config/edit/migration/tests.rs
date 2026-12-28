use super::*;

fn migrate(config: &str, keybindings: Option<&str>) -> Option<KeybindingsMigration> {
    migrate_keybindings(config, keybindings, Path::new("keybindings.toml"))
}

#[test]
fn restore_session_becomes_the_startup_mode() {
    for (value, mode) in [("true", "session"), ("false", "fresh")] {
        let text = format!(
            "[window]\n## Save the windows, their tabs and panes, and reopen them.\nrestore_session = {value}\nwidth = 9\n"
        );
        assert_eq!(
            migrate_restore_session(&text).unwrap(),
            format!("[window]\nwidth = 9\nstartup = \"{mode}\"\n")
        );
    }
}

#[test]
fn restore_session_keeps_the_startup_already_set_and_the_user_comment() {
    assert_eq!(
        migrate_restore_session("[window]\nstartup = \"picker\"\nrestore_session = true\n")
            .unwrap(),
        "[window]\nstartup = \"picker\"\n"
    );
    assert_eq!(
        migrate_restore_session("[window]\n# mine\nrestore_session = true\n").unwrap(),
        "[window]\n# mine\nstartup = \"session\"\n"
    );
}

#[test]
fn the_commented_restore_session_block_goes_away() {
    let text = "# [window]\n## Save the windows, their tabs and panes, and reopen them at the next launch (true or false). Read at launch only.\n# restore_session = false\n# on_close = \"ask\"\n";
    assert_eq!(
        migrate_restore_session(text).unwrap(),
        "# [window]\n# on_close = \"ask\"\n"
    );
}

#[test]
fn nothing_to_migrate_without_restore_session() {
    assert_eq!(migrate_restore_session("[window]\nwidth = 9\n"), None);
    assert_eq!(
        migrate_restore_session("[window\nrestore_session = true"),
        None
    );
}

#[test]
fn migration_cuts_the_section_and_keeps_the_neighbours() {
    let migration = migrate(
        "[font]\nsize = 9\n\n[keybindings]\n# why\n\"F7\" = \"copy\"\n\n[updates]\ncheck = false\n",
        Some("[keybindings]\n"),
    )
    .unwrap();
    assert_eq!(
        migration.config,
        "[font]\nsize = 9\n\n[updates]\ncheck = false\n"
    );
    assert_eq!(
        migration.keybindings.as_deref(),
        Some("[keybindings]\n# why\nF7 = \"copy\"\n")
    );
    assert!(migration.moved);
}

#[test]
fn migration_of_a_commented_block_alone_changes_nothing_else() {
    let block: String = DEFAULT_KEYBINDINGS
        .lines()
        .filter(|line| line.starts_with("##"))
        .map(|line| format!("{line}\n"))
        .collect();
    let migration = migrate(
        &format!("[font]\nsize = 9\n\n# [keybindings]\n{block}\n# [updates]\n"),
        None,
    )
    .unwrap();
    assert_eq!(migration.config, "[font]\nsize = 9\n\n# [updates]\n");
    assert_eq!(migration.keybindings, None);
    assert!(!migration.moved);
}

#[test]
fn migration_needs_a_keybindings_block() {
    assert!(migrate("[font]\nsize = 9\n", None).is_none());
}

#[test]
fn migration_skips_invalid_toml() {
    assert!(migrate("[keybindings\n", None).is_none());
    assert!(migrate("[keybindings]\n\"F7\" = \"copy\"\n", Some("[oops")).is_none());
}
