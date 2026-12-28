use crate::input::platform::Platform;
use std::path::Path;

use super::*;

#[test]
fn completion_adds_all_documented_options() {
    let completed = complete_defaults("").unwrap().unwrap();
    for option in option_lines() {
        assert!(
            !option.documentation.is_empty(),
            "missing documentation for option: {:?}",
            option
        );
        assert_eq!(
            option.documentation.len(),
            1,
            "duplicate help lines for option: {:?}",
            option
        );
        assert!(
            completed.contains(&format!("# {}\n", option.line)),
            "missing generated option: {:?}",
            option
        );
        for documentation in &option.documentation {
            assert!(
                completed.contains(&format!("## {documentation}\n")),
                "missing documentation for generated option: {:?}",
                option
            );
        }
    }
    assert!(!completed.contains("keybindings"));
    assert!(commented_options(&completed).contains(&(None, "language".to_owned())));
    assert_eq!(complete_defaults(&completed).unwrap(), None);
}

/// The options of a table and of a table nested in it.
fn nested_options() -> Vec<OptionLine> {
    [("a", "key"), ("a.b", "first"), ("a.b", "second")]
        .map(|(section, key)| OptionLine {
            section: Some(section.to_owned()),
            key: key.to_owned(),
            line: format!("{key} = 1"),
            documentation: vec![format!("Help of {key}.")],
        })
        .to_vec()
}

#[test]
fn completion_adds_a_missing_nested_table_once() {
    let original = "[a]\n## Help of key.\nkey = 3\n";
    let completed = complete_with(original, nested_options(), &[])
        .unwrap()
        .unwrap();
    assert_eq!(
        completed,
        format!(
            "{original}\n# [a.b]\n## Help of first.\n# first = 1\n## Help of second.\n# second = 1\n"
        )
    );
    assert_eq!(
        complete_with(&completed, nested_options(), &[]).unwrap(),
        None
    );
}

#[test]
fn completion_does_not_repeat_an_active_option_of_a_nested_table() {
    for original in [
        "[a]\nkey = 3\n[a.b]\nfirst = 2\n",
        "[a]\nkey = 3\nb = { first = 2 }\n",
        "[a]\nkey = 3\nb.first = 2\n",
    ] {
        let completed = complete_with(original, nested_options(), &[])
            .unwrap()
            .unwrap();
        assert!(!completed.contains("# first"), "{completed}");
        assert_eq!(completed.matches("# second = 1\n").count(), 1);
        assert_eq!(
            complete_with(&completed, nested_options(), &[]).unwrap(),
            None
        );
    }
}

#[test]
fn a_file_without_the_rate_limit_gets_it_once() {
    let defaults = default_file_text();
    let (before, rest) = defaults
        .split_once("# [notifications.rate_limit]\n")
        .unwrap();
    let (_, after) = rest.split_once("\n\n").unwrap();
    let original = format!("{before}{after}").replace("# [notifications]", "[notifications]");
    let updated = complete_defaults(&original).unwrap().unwrap();
    assert_eq!(updated.matches("# [notifications.rate_limit]\n").count(), 1);
    assert_eq!(updated.matches("# burst_count = 5\n").count(), 1);
    assert_eq!(updated.matches("# per_second = 1.0\n").count(), 1);
    assert_eq!(complete_defaults(&updated).unwrap(), None);
}

#[test]
fn an_active_rate_limit_option_is_not_repeated() {
    let original = "[notifications.rate_limit]\nburst_count = 2\n";
    let updated = complete_defaults(original).unwrap().unwrap();
    assert!(!updated.contains("# burst_count"));
    assert_eq!(updated.matches("# per_second = 1.0\n").count(), 1);
    assert_eq!(updated.matches("[notifications.rate_limit]").count(), 1);
    assert_eq!(complete_defaults(&updated).unwrap(), None);
}

#[test]
fn a_file_with_a_provider_gets_the_assistant_options_once() {
    let original = "[ai.providers.work]\ntype = \"codex\"\n";
    let updated = complete_defaults(original).unwrap().unwrap();
    assert!(updated.contains(original), "{updated}");
    assert_eq!(updated.matches("# [ai]\n").count(), 1);
    assert_eq!(updated.matches("# provider = \"\"\n").count(), 1);
    assert_eq!(complete_defaults(&updated).unwrap(), None);
}

#[test]
fn keybindings_completion_adds_documentation_and_default_shortcuts() {
    for platform in [Platform::Linux, Platform::Mac] {
        let completed = complete_keybindings_for(platform, "").unwrap().unwrap();
        for documentation in keybinding_documentation() {
            assert!(completed.contains(&format!("## {documentation}\n")));
        }
        assert_eq!(completed.matches("[keybindings]").count(), 1);
        for (key, action) in crate::input::keybindings::defaults(platform) {
            assert!(completed.contains(&format!("# {key:?} = {:?}\n", action.id())));
        }
        assert_eq!(
            complete_keybindings_for(platform, &completed).unwrap(),
            None
        );
    }
}

#[test]
fn the_commented_shortcuts_follow_the_platform() {
    let linux = complete_keybindings_for(Platform::Linux, "")
        .unwrap()
        .unwrap();
    let mac = complete_keybindings_for(Platform::Mac, "")
        .unwrap()
        .unwrap();

    assert!(linux.contains("# \"Ctrl+Shift+T\" = \"new_tab\"\n"));
    assert!(!linux.contains("\"Cmd+T\""));
    assert!(mac.contains("# \"Cmd+T\" = \"new_tab\"\n"));
    assert!(!mac.contains("\"Ctrl+Shift+T\" = \"new_tab\""));
}

#[test]
fn default_keybindings_text_is_complete_with_an_active_header() {
    let text = default_keybindings_text();
    assert_eq!(complete_keybindings_defaults(&text).unwrap(), None);
    assert_eq!(text.matches("\n[keybindings]\n").count(), 1);
    assert!(text.starts_with("## Each string shortcut key maps"));
    assert!(text.contains("## Example: `\"Ctrl+Alt+T\" = \"new_tab\"` adds a shortcut.\n"));
    let (keybindings, errors, unknown) = crate::config::Config::parse_keybindings(
        &text,
        &crate::config::Config::default(),
        Path::new("keybindings.toml"),
    );
    assert!(keybindings.keybindings.is_empty());
    assert!(errors.is_empty());
    assert!(unknown.is_empty());
}

#[test]
fn keybindings_completion_keeps_user_shortcuts_and_adds_missing_documentation() {
    let original =
        "# mine\n[keybindings]\n\"Ctrl+Alt+T\" = \"new_tab\"\n\"Ctrl+Shift+C\" = \"none\"\n";
    let updated = complete_keybindings_for(Platform::Linux, original)
        .unwrap()
        .unwrap();
    assert!(updated.starts_with("# mine\n[keybindings]\n## Each string shortcut key maps"));
    assert!(updated.contains("\"Ctrl+Alt+T\" = \"new_tab\"\n"));
    // An active shortcut is not repeated as a commented default.
    assert!(!updated.contains("# \"Ctrl+Shift+C\" = \"copy\""));
    assert!(updated.contains("# \"Ctrl+Shift+V\" = \"paste\""));
    assert_eq!(updated.matches("## Allowed actions:").count(), 1);
    assert_eq!(
        complete_keybindings_for(Platform::Linux, &updated).unwrap(),
        None
    );
}

#[test]
fn active_and_commented_options_custom_values_and_unknown_keys_are_preserved() {
    let original = "# user's note\nlanguage = \"fr\"\n[font]\nsize = 18\n# family = \"Custom Font\"\n[plugin]\nvalue = 42\n";
    let updated = complete_defaults(original).unwrap().unwrap();
    assert!(updated.starts_with("# user's note\n"));
    assert_eq!(updated.matches("# family = \"Custom Font\"").count(), 1);
    assert_eq!(updated.matches("language = \"fr\"").count(), 1);
    assert_eq!(updated.matches("size = 18").count(), 1);
    assert_eq!(updated.matches("[plugin]").count(), 1);
    assert!(updated.contains("value = 42"));
    assert!(!updated.contains("# size = 14.0"));
}

#[test]
fn commented_binding_is_not_duplicated_or_replaced() {
    let original = "# [keybindings]\n# \"Ctrl+Shift+C\" = \"copy\"\n";
    let updated = complete_defaults(original).unwrap().unwrap();
    assert_eq!(updated.matches("\"Ctrl+Shift+C\" = \"copy\"").count(), 1);
    assert_eq!(updated.matches("# [keybindings]").count(), 1);
    assert!(updated.contains("# \"Ctrl+Shift+C\" = \"copy\"\n"));
}

#[test]
fn missing_options_are_inserted_into_existing_sections_without_duplicate_headers() {
    let original = concat!(
        "[window]\n",
        "# width = 960\n",
        "background_opacity = 0.9\n",
        "# [scrollback]\n",
        "# lines = 10000\n",
        "[cursor]\n",
        "# \"shape = \"block\"\n",
        "blinking = true\n",
    );

    let updated = complete_defaults(original).unwrap().unwrap();

    assert_eq!(updated.matches("[window]").count(), 1);
    assert_eq!(updated.matches("# [window]").count(), 0);
    assert_eq!(updated.matches("# startup_mode = \"default\"").count(), 1);
    assert!(
        updated.find("# startup_mode = \"default\"").unwrap()
            < updated.find("# [scrollback]").unwrap()
    );
    assert_eq!(updated.matches("[cursor]").count(), 1);
    assert_eq!(updated.matches("# [cursor]").count(), 0);
    assert_eq!(updated.matches("# shape = \"block\"").count(), 1);
    assert!(updated.contains("background_opacity = 0.9"));
    assert!(updated.contains("blinking = true"));
    assert!(updated.parse::<DocumentMut>().is_ok());
    assert_eq!(complete_defaults(&updated).unwrap(), None);
}

#[test]
fn root_options_are_inserted_before_the_first_section() {
    let original = "[window]\nwidth = 900\n";
    let updated = complete_defaults(original).unwrap().unwrap();

    assert!(updated.find("# language = \"auto\"").unwrap() < updated.find("[window]").unwrap());
    assert_eq!(updated.matches("[window]").count(), 1);
    assert!(updated.contains("width = 900"));
}

#[test]
fn absent_sections_get_one_commented_header() {
    let original = "[window]\nwidth = 900\n";
    let updated = complete_defaults(original).unwrap().unwrap();

    assert_eq!(updated.matches("# [font]").count(), 1);
    assert_eq!(updated.matches("# [updates]").count(), 1);
    assert!(updated.contains("# family = \"\""));
    assert!(updated.contains("# check = true"));
}

#[test]
fn existing_keybinding_sections_get_one_shared_help_block() {
    let updated = complete_keybindings_defaults("# [keybindings]\n")
        .unwrap()
        .unwrap();

    assert_eq!(updated.matches("# [keybindings]").count(), 1);
    assert!(updated.contains("## Each string shortcut key maps to one string action name."));
    assert!(updated.contains("## Allowed actions: \"none\", \"copy\", \"paste\""));
    assert!(!updated.contains("## Type: string."));
    assert_eq!(
        updated.matches("## Each string shortcut key maps").count(),
        1
    );
    assert_eq!(updated.matches("## Allowed actions:").count(), 1);
}

#[test]
fn existing_active_and_commented_settings_get_concise_help() {
    let active = concat!(
        "[window]\n",
        "background_opacity = 0.9\n",
        "[cursor]\n",
        "blinking = true\n",
    );
    let updated = complete_defaults(active).unwrap().unwrap();
    assert!(updated.contains(
            "## Default background opacity: 0.0 transparent to 1.0 opaque; needs a compositor. Explicit cell backgrounds, selection and cursor stay opaque; block cards are translucent.\nbackground_opacity = 0.9\n"
        ));
    assert!(updated.contains(
            "## Cursor blinking: true or false. Applications can still change this (DECSCUSR).\nblinking = true\n"
        ));
    assert!(updated.contains("background_opacity = 0.9"));
    assert!(updated.contains("blinking = true"));
    assert_eq!(complete_defaults(&updated).unwrap(), None);

    let commented = concat!(
        "# [window]\n",
        "# background_opacity = 1.0\n",
        "# [cursor]\n",
        "# blinking = false\n",
    );
    let updated = complete_defaults(commented).unwrap().unwrap();
    assert!(updated.contains(
            "## Default background opacity: 0.0 transparent to 1.0 opaque; needs a compositor. Explicit cell backgrounds, selection and cursor stay opaque; block cards are translucent.\n# background_opacity = 1.0\n"
        ));
    assert!(updated.contains(
            "## Cursor blinking: true or false. Applications can still change this (DECSCUSR).\n# blinking = false\n"
        ));
}

#[test]
fn help_containing_an_equal_sign_is_not_duplicated() {
    let commented = concat!("# [font]\n", "# features = \"\"\n");
    let updated = complete_defaults(commented).unwrap().unwrap();
    assert_eq!(
        updated.matches("## OpenType features").count(),
        1,
        "{updated}"
    );
    assert_eq!(complete_defaults(&updated).unwrap(), None);

    let active = concat!("[font]\n", "features = \"zero\"\n");
    let updated = complete_defaults(active).unwrap().unwrap();
    assert_eq!(
        updated.matches("## OpenType features").count(),
        1,
        "{updated}"
    );
    assert!(updated.contains("features = \"zero\"\n"));
    assert_eq!(complete_defaults(&updated).unwrap(), None);
}

#[test]
fn inline_table_settings_get_concise_help_without_rewriting_values() {
    let original = "window = { background_opacity = 0.9 }\n";
    let updated = complete_defaults(original).unwrap().unwrap();

    assert!(updated.starts_with("## Default background opacity: 0.0 transparent to 1.0 opaque; needs a compositor. Explicit cell backgrounds, selection and cursor stay opaque; block cards are translucent.\nwindow = { background_opacity = 0.9 }\n"));
    assert_eq!(updated.matches("background_opacity = 0.9").count(), 1);
    assert!(updated.parse::<DocumentMut>().is_ok());
}

#[test]
fn template_documents_ranges_and_finite_values_concisely() {
    let options = option_lines();
    for (section, key, expected) in [
        (
            None,
            "language",
            "Allowed values: \"auto\", \"en-US\", \"en-GB\", \"fr\", \"fr-CA\"",
        ),
        (
            Some("window"),
            "startup_mode",
            "Startup mode: \"default\" (configured size), \"maximized\", or \"remember\" (last closed window size/state).",
        ),
        (
            Some("cursor"),
            "shape",
            "Cursor shape: \"block\", \"beam\" or \"underline\".",
        ),
        (
            Some("tabs"),
            "position",
            "Tab bar position: \"top\", \"bottom\", \"left\", \"right\".",
        ),
        (
            Some("updates"),
            "interval",
            "Check interval: \"auto\", \"6h\", \"12h\", \"24h\", \"2d\", \"3d\" or \"1w\"; \"auto\" is 6h for dev builds, 24h for stable builds.",
        ),
    ] {
        let option = options
            .iter()
            .find(|option| option.section.as_deref() == section && option.key == key)
            .unwrap();
        assert!(
            option
                .documentation
                .iter()
                .any(|line| line.contains(expected)),
            "missing finite values for {section:?}.{key}: {:?}",
            option.documentation
        );
    }
}

#[test]
fn legacy_duplicate_help_is_replaced_with_concise_comments() {
    let original = concat!(
        "## Interface language: \"auto\" (follows LANG), \"en\", \"fr\".\n",
        "## Type: string. Allowed values: \"auto\" (follows LANG), \"en\", \"fr\".\n",
        "language = \"fr\"\n",
        "# [font]\n",
        "## Font family name. Empty: the system monospace font.\n",
        "## Type: string. Empty uses the system monospace font.\n",
        "# family = \"\"\n",
        "## Type: user-specific plugin note.\n",
        "[plugin]\n",
        "value = 42\n",
    );

    let updated = complete_defaults(original).unwrap().unwrap();

    assert!(!updated.contains("follows LANG"));
    assert_eq!(
        updated
            .matches("## Allowed values: \"auto\", \"en\", \"fr\".")
            .count(),
        1
    );
    assert_eq!(updated.matches("fc-list : family").count(), 1);
    assert!(!updated.contains("## Type: string."));
    assert!(updated.contains("## Type: user-specific plugin note."));
    assert!(updated.contains("language = \"fr\""));
    assert!(updated.contains("# family = \"\""));
}

#[test]
fn legacy_keybinding_help_is_replaced_in_keybindings_file() {
    let original = concat!(
        "# [keybindings]\n",
        "## Type: string shortcut key mapped to a string action.\n",
        "## \"Keys\" = \"action\". The action \"none\" disables a default shortcut, so the key goes\n",
        "## to the shell. Keys: modifiers Ctrl, Shift, Alt, Super joined with \"+\", then a key\n",
        "## name (PageUp, F5, Insert, Left...) or one character. Letters ignore case; Shift is\n",
        "## ignored for other characters (\"Ctrl++\"). Alt+digit uses the digit row on any layout.\n",
        "## Actions: copy, paste, scroll_page_up, scroll_page_down, scroll_to_top,\n",
        "## command_palette. Example: \"Ctrl+Alt+T\" = \"new_tab\" adds a shortcut;\n",
        "## Type: user-specific plugin note.\n",
        "\"F7\" = \"copy\"\n",
    );

    let updated =
        complete_keybindings_defaults(&original.replace("# [keybindings]", "[keybindings]"))
            .unwrap()
            .unwrap();

    assert!(!updated.contains("## Type: string shortcut"));
    assert!(!updated.contains("## Actions:"));
    assert!(!updated.contains("\"Keys\" = \"action\""));
    assert_eq!(updated.matches("## Allowed actions:").count(), 1);
    assert!(updated.contains("## Type: user-specific plugin note."));
    assert!(updated.contains("\"F7\" = \"copy\""));
}

#[test]
fn invalid_toml_is_rejected_without_a_replacement() {
    assert!(complete_defaults("[font\nsize = 12\n").is_err());
    assert!(complete_defaults("[cursor]\nshape = \"unterminated\n").is_err());
}

#[test]
fn the_commented_modes_of_the_default_file_are_the_shipped_ones() {
    let text = default_keybindings_text();
    let start = text.find("# [modes.resize]").expect("modes");
    let uncommented: String = text[start..]
        .lines()
        .map(|line| line.trim_start_matches("# "))
        .collect::<Vec<_>>()
        .join("\n");
    let (tables, errors, unknown) = crate::config::Config::parse_keybindings(
        &uncommented,
        &crate::config::Config::default(),
        Path::new("keybindings.toml"),
    );
    assert_eq!((errors, unknown.len()), (vec![], 0));
    for &(name, keys) in crate::input::keybindings::DEFAULT_MODES {
        let expected = keys
            .iter()
            .map(|&(key, value)| (key.to_owned(), value.to_owned()))
            .collect();
        assert_eq!(tables.modes[name], expected, "{name}");
    }
}
