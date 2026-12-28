use super::*;
use crate::config::edit::tests::{remove_temporary_config, temporary_config};

fn prune_one(
    path: &Path,
    kind: PruneKind,
    confirm: impl FnMut(&[String]) -> bool,
) -> anyhow::Result<PruneOutcome> {
    Ok(prune_files(&[(kind, path)], confirm)?.outcome)
}

/// Both files of a configuration folder, with the given contents (`None` = absent).
fn temporary_pair(config: Option<&str>, keybindings: Option<&str>) -> (PathBuf, PathBuf, PathBuf) {
    let (directory, config_path) = temporary_config(config);
    let keybindings_path = directory.join("keybindings.toml");
    if let Some(contents) = keybindings {
        fs::write(&keybindings_path, contents).unwrap();
    }
    (directory, config_path, keybindings_path)
}

fn prune_pair(
    config: &Path,
    keybindings: &Path,
    confirm: impl FnMut(&[String]) -> bool,
) -> anyhow::Result<PruneReport> {
    prune_files(
        &[
            (PruneKind::Config, config),
            (PruneKind::Keybindings, keybindings),
        ],
        confirm,
    )
}

#[test]
fn prune_lists_unknown_keys_of_both_files_and_asks_once() {
    let (directory, config, keybindings) = temporary_pair(
        Some("language = \"fr\"\nfuture_root = 1\n"),
        Some("[keybindings]\n\"Ctrl+Alt+T\" = \"new_tab\"\n[future]\nvalue = 1\n"),
    );
    let mut asked = 0;
    let report = prune_pair(&config, &keybindings, |keys| {
        asked += 1;
        assert_eq!(
            keys,
            &["config.toml: future_root", "keybindings.toml: future"]
        );
        true
    })
    .unwrap();
    assert_eq!(asked, 1);
    assert_eq!(
        report.outcome,
        PruneOutcome::Pruned(vec![
            "config.toml: future_root".into(),
            "keybindings.toml: future".into()
        ])
    );
    let config_text = fs::read_to_string(&config).unwrap();
    assert!(config_text.contains("language = \"fr\"") && !config_text.contains("future_root"));
    let keybindings_text = fs::read_to_string(&keybindings).unwrap();
    assert!(keybindings_text.contains("\"Ctrl+Alt+T\" = \"new_tab\""));
    assert!(!keybindings_text.contains("future") && !keybindings_text.contains("value"));
    remove_temporary_config(directory);
}

#[test]
fn prune_prunes_a_single_file_when_only_it_has_unknown_keys() {
    let (directory, config, keybindings) = temporary_pair(
        Some("language = \"fr\"\n"),
        Some("[keybindings]\n[future]\nvalue = 1\n"),
    );
    let config_before = fs::read_to_string(&config).unwrap();
    let report = prune_pair(&config, &keybindings, |keys| {
        assert_eq!(keys, &["keybindings.toml: future"]);
        true
    })
    .unwrap();
    assert!(matches!(report.outcome, PruneOutcome::Pruned(_)));
    assert_eq!(fs::read_to_string(&config).unwrap(), config_before);
    assert!(!fs::read_to_string(&keybindings).unwrap().contains("future"));
    remove_temporary_config(directory);
}

#[test]
fn prune_refusal_leaves_both_files_untouched() {
    let config_text = "future_root = 1\n";
    let keybindings_text = "[keybindings]\n[future]\nvalue = 1\n";
    let (directory, config, keybindings) =
        temporary_pair(Some(config_text), Some(keybindings_text));
    let report = prune_pair(&config, &keybindings, |_| false).unwrap();
    assert!(matches!(report.outcome, PruneOutcome::Declined(keys) if keys.len() == 2));
    assert_eq!(fs::read_to_string(&config).unwrap(), config_text);
    assert_eq!(fs::read_to_string(&keybindings).unwrap(), keybindings_text);
    remove_temporary_config(directory);
}

#[test]
fn prune_creates_the_missing_keybindings_file_from_its_template() {
    let (directory, config, keybindings) = temporary_pair(Some("language = \"fr\"\n"), None);
    let report = prune_pair(&config, &keybindings, |_| {
        panic!("nothing to prune must not ask")
    })
    .unwrap();
    assert_eq!(report.created, vec![keybindings.clone()]);
    assert_eq!(report.outcome, PruneOutcome::NothingToPrune);
    assert_eq!(
        fs::read_to_string(&keybindings).unwrap(),
        default_keybindings_text()
    );
    remove_temporary_config(directory);
}

#[test]
fn prune_never_removes_a_moved_keybindings_section_from_config() {
    let original = "language = \"fr\"\n[keybindings]\n\"Ctrl+Alt+T\" = \"new_tab\"\n";
    let (directory, config, keybindings) = temporary_pair(Some(original), Some("[keybindings]\n"));
    let report = prune_pair(&config, &keybindings, |_| {
        panic!("moved section is not unknown")
    })
    .unwrap();
    assert_eq!(report.outcome, PruneOutcome::NothingToPrune);
    assert_eq!(fs::read_to_string(&config).unwrap(), original);
    remove_temporary_config(directory);
}

#[test]
fn prune_does_not_touch_any_file_when_one_is_invalid_toml() {
    let config_text = "future_root = 1\n";
    let (directory, config, keybindings) =
        temporary_pair(Some(config_text), Some("[keybindings\n"));
    assert!(prune_pair(&config, &keybindings, |_| panic!("must not ask")).is_err());
    assert_eq!(fs::read_to_string(&config).unwrap(), config_text);
    remove_temporary_config(directory);
}

#[test]
fn prune_removes_only_unknown_root_and_nested_keys() {
    let (directory, path) = temporary_config(Some(
        "language = \"fr\"\nfuture_root_option = \"preserve until confirmed\"\n[font]\nsize = \"invalid-but-known\"\nfuture_font_option = 12\n[plugin]\nfuture_plugin_option = true\n[window]\nwidth = 1024\n",
    ));
    let outcome = prune_one(&path, PruneKind::Config, |keys| {
        assert_eq!(
            keys,
            &[
                "config.toml: font.future_font_option",
                "config.toml: future_root_option",
                "config.toml: plugin"
            ]
        );
        true
    })
    .unwrap();
    assert_eq!(
        outcome,
        PruneOutcome::Pruned(vec![
            "config.toml: font.future_font_option".to_owned(),
            "config.toml: future_root_option".to_owned(),
            "config.toml: plugin".to_owned()
        ])
    );
    let updated = fs::read_to_string(&path).unwrap();
    assert!(updated.contains("language = \"fr\""));
    assert!(updated.contains("size = \"invalid-but-known\""));
    assert!(updated.contains("width = 1024"));
    assert!(!updated.contains("config.toml: future_root_option"));
    assert!(!updated.contains("future_font_option"));
    assert!(!updated.contains("[plugin]"));
    remove_temporary_config(directory);
}

#[test]
fn prune_refusal_does_not_modify_the_file() {
    let original = "[font]\nfuture_option = 1\nsize = 16\n";
    let (directory, path) = temporary_config(Some(original));
    let outcome = prune_one(&path, PruneKind::Config, |keys| {
        assert_eq!(keys, &["config.toml: font.future_option"]);
        false
    })
    .unwrap();
    assert_eq!(
        outcome,
        PruneOutcome::Declined(vec!["config.toml: font.future_option".into()])
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
    remove_temporary_config(directory);
}

#[test]
fn prune_confirmation_yes_removes_keys_and_preserves_inline_known_values() {
    let original = "font = { size = \"invalid-but-known\", future_option = 1 }\n";
    let (directory, path) = temporary_config(Some(original));
    let outcome = prune_one(&path, PruneKind::Config, |keys| {
        assert_eq!(keys, &["config.toml: font.future_option"]);
        true
    })
    .unwrap();
    assert_eq!(
        outcome,
        PruneOutcome::Pruned(vec!["config.toml: font.future_option".into()])
    );
    let updated = fs::read_to_string(&path).unwrap();
    assert!(updated.contains("size = \"invalid-but-known\""));
    assert!(!updated.contains("future_option"));
    updated.parse::<DocumentMut>().unwrap();
    remove_temporary_config(directory);
}

#[test]
fn prune_removes_unknown_nested_table_contents_without_touching_parent_settings() {
    let original = "[font]\nsize = 17\n[font.future]\nvalue = 1\n[window]\nwidth = 900\n";
    let (directory, path) = temporary_config(Some(original));
    let outcome = prune_one(&path, PruneKind::Config, |keys| {
        assert_eq!(keys, &["config.toml: font.future"]);
        true
    })
    .unwrap();
    assert_eq!(
        outcome,
        PruneOutcome::Pruned(vec!["config.toml: font.future".into()])
    );
    let updated = fs::read_to_string(&path).unwrap();
    assert!(updated.contains("size = 17"));
    assert!(updated.contains("width = 900"));
    assert!(!updated.contains("[font.future]"));
    assert!(!updated.contains("value = 1"));
    updated.parse::<DocumentMut>().unwrap();
    remove_temporary_config(directory);
}

/// `text` without the key `unknown` of the nested section `keybindings.nested`: the
/// parser of `config.toml` does not look into `[keybindings]`, so it accepts the rest.
fn pruned_nested(text: &str) -> String {
    pruned_text(&PrunePlan {
        path: Path::new("config.toml"),
        kind: PruneKind::Config,
        text: text.to_owned(),
        unknown: vec![crate::config::UnknownConfigKey {
            section: Some("keybindings.nested".to_owned()),
            key: "unknown".to_owned(),
            path: "keybindings.nested.unknown".to_owned(),
            whole_section: false,
        }],
    })
    .unwrap()
}

#[test]
fn prune_removes_an_unknown_key_of_a_nested_table() {
    assert_eq!(
        pruned_nested("[keybindings]\nunknown = 0\n[keybindings.nested]\nunknown = 1\nknown = 2\n"),
        "[keybindings]\nunknown = 0\n[keybindings.nested]\nknown = 2\n"
    );
}

#[test]
fn prune_removes_an_unknown_key_of_a_nested_inline_table() {
    assert_eq!(
        pruned_nested("[keybindings]\nnested = { known = 2, unknown = 1 }\n"),
        "[keybindings]\nnested = { known = 2}\n"
    );
    assert_eq!(
        pruned_nested("keybindings = { nested = { unknown = 1, known = 2 } }\n"),
        "keybindings = { nested = {known = 2 } }\n"
    );
}

#[test]
fn prune_removes_the_unknown_keys_of_a_provider() {
    let (directory, path) = temporary_config(Some(
        "[ai.providers.my-api]\ntype = \"codex\" # kept\nfuture = 1\n",
    ));
    let outcome = prune_one(&path, PruneKind::Config, |keys| {
        assert_eq!(keys, &["config.toml: ai.providers.my-api.future"]);
        true
    })
    .unwrap();
    assert!(matches!(outcome, PruneOutcome::Pruned(_)));
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "[ai.providers.my-api]\ntype = \"codex\" # kept\n"
    );
    remove_temporary_config(directory);
}

#[test]
fn prune_removes_the_unknown_keys_of_the_rate_limit() {
    for (original, expected) in [
        (
            "[notifications.rate_limit]\nburst_count = 2\nx = 1\n",
            "[notifications.rate_limit]\nburst_count = 2\n",
        ),
        (
            "[notifications]\nrate_limit.x = 1\nrate_limit.burst_count = 2\n",
            "[notifications]\nrate_limit.burst_count = 2\n",
        ),
        (
            "[notifications]\nrate_limit = { x = 1, burst_count = 2 }\n",
            "[notifications]\nrate_limit = {burst_count = 2 }\n",
        ),
    ] {
        let (directory, path) = temporary_config(Some(original));
        let outcome = prune_one(&path, PruneKind::Config, |_| true).unwrap();
        assert_eq!(
            outcome,
            PruneOutcome::Pruned(vec!["config.toml: notifications.rate_limit.x".into()])
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), expected);
        remove_temporary_config(directory);
    }
}

#[test]
fn prune_leaves_the_file_untouched_on_a_dotted_key_of_an_inline_table() {
    for original in [
        "notifications = { rate_limit.x = 1 }\n",
        "notifications = { rate_limit.x = 1, program = false }\n",
        "notifications = { program = false, rate_limit.x = 1 }\n",
        "notifications = { rate_limit.x = 1, rate_limit.burst_count = 2 }\n",
    ] {
        let (directory, path) = temporary_config(Some(original));
        assert!(prune_one(&path, PruneKind::Config, |_| true).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
        remove_temporary_config(directory);
    }
}

#[test]
fn prune_creates_completed_default_file_when_missing_without_confirmation() {
    let (directory, path) = temporary_config(None);
    let report = prune_files(&[(PruneKind::Config, &path)], |_| {
        panic!("default creation must not ask")
    })
    .unwrap();
    assert_eq!(report.created, vec![path.clone()]);
    assert_eq!(report.outcome, PruneOutcome::NothingToPrune);
    let contents = fs::read_to_string(&path).unwrap();
    assert!(!contents.contains("keybindings"));
    assert!(contents.parse::<DocumentMut>().is_ok());
    remove_temporary_config(directory);
}

#[test]
fn invalid_toml_is_never_changed_or_confirmed() {
    let original = "[font\nsize = 12\n";
    let (directory, path) = temporary_config(Some(original));
    assert!(
        prune_one(&path, PruneKind::Config, |_| panic!(
            "invalid TOML must not ask"
        ))
        .is_err()
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
    remove_temporary_config(directory);
}

#[test]
fn no_unknown_keys_does_not_ask_for_confirmation() {
    let original = "language = \"fr\"\n";
    let (directory, path) = temporary_config(Some(original));
    assert_eq!(
        prune_one(&path, PruneKind::Config, |_| panic!(
            "nothing to prune must not ask"
        ))
        .unwrap(),
        PruneOutcome::NothingToPrune
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
    remove_temporary_config(directory);
}

#[test]
fn theme_unlocked_is_a_known_key() {
    let original = "[theme]\nunlocked = [\"phosphor-crt\"]\n";
    let (directory, path) = temporary_config(Some(original));
    assert_eq!(
        prune_one(&path, PruneKind::Config, |keys| panic!(
            "theme.unlocked must not be pruned: {keys:?}"
        ))
        .unwrap(),
        PruneOutcome::NothingToPrune
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
    remove_temporary_config(directory);
}

#[test]
fn prune_keeps_the_mode_tables() {
    let text = "[keybindings]\n[modes.git]\n\"S\" = \"split_down, exit\"\n[future]\nvalue = 1\n";
    let (directory, config, keybindings) = temporary_pair(Some(""), Some(text));
    let report = prune_pair(&config, &keybindings, |keys| {
        assert_eq!(keys, &["keybindings.toml: future"]);
        true
    })
    .unwrap();
    assert!(matches!(report.outcome, PruneOutcome::Pruned(_)));
    let text = fs::read_to_string(&keybindings).unwrap();
    assert!(text.contains("[modes.git]") && !text.contains("future"));
    fs::remove_dir_all(directory).unwrap();
}
