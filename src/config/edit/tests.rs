use super::*;
use std::path::PathBuf;

pub(super) fn temporary_config(contents: Option<&str>) -> (PathBuf, PathBuf) {
    // A clock alone is not unique: macOS has a coarse one, so parallel
    // tests can read the same value and end up sharing a directory.
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let unique = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let directory = std::env::temp_dir().join(format!(
        "graphene-prune-test-{}-{unique}",
        std::process::id()
    ));
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join("config.toml");
    if let Some(contents) = contents {
        fs::write(&path, contents).unwrap();
    }
    (directory, path)
}

pub(super) fn remove_temporary_config(directory: PathBuf) {
    fs::remove_dir_all(directory).unwrap();
}

fn edit(text: &str) -> ConfigEdit {
    ConfigEdit::parse(text, Path::new("config.toml")).unwrap()
}

fn parse_config(text: &str) -> crate::config::Config {
    let (config, errors) = crate::config::Config::parse(
        text,
        &crate::config::Config::default(),
        Path::new("config.toml"),
    );
    assert_eq!(errors, Vec::new());
    config
}

/// The lines of `after` that are not in `before`.
fn added_lines(before: &str, after: &str) -> Vec<String> {
    let mut remaining: Vec<&str> = before.lines().collect();
    after
        .lines()
        .filter(|line| match remaining.iter().position(|old| old == line) {
            Some(index) => {
                remaining.remove(index);
                false
            }
            None => true,
        })
        .map(str::to_owned)
        .collect()
}

#[test]
fn set_on_the_default_file_keeps_every_comment_and_only_adds_the_key() {
    let defaults = default_file_text();
    let mut config = edit(&defaults);
    config.set(&["font", "size"], 16.0).unwrap();
    let text = config.to_string();

    assert!(text.starts_with(&defaults), "{text}");
    assert_eq!(added_lines(&defaults, &text), ["[font]", "size = 16.0"]);
    assert_eq!(parse_config(&text).font.size, 16.0);
}

#[test]
fn set_on_the_root_keeps_every_comment() {
    let defaults = default_file_text();
    let mut config = edit(&defaults);
    config.set(&["language"], "fr").unwrap();
    let text = config.to_string();

    assert_eq!(added_lines(&defaults, &text), ["language = \"fr\""]);
    assert_eq!(parse_config(&text).language, crate::config::Language::Fr);
}

#[test]
fn set_on_an_existing_key_keeps_its_comments() {
    let mut config =
        edit("# Fonts.\n[font]\n# Bigger.\nsize = 12.0 # was 14\nfamily = \"Iosevka\"\n");
    config.set(&["font", "size"], 18.0).unwrap();
    assert_eq!(
        config.to_string(),
        "# Fonts.\n[font]\n# Bigger.\nsize = 18.0 # was 14\nfamily = \"Iosevka\"\n"
    );
}

#[test]
fn set_adds_a_key_to_an_existing_section() {
    let mut config = edit("[font]\nfamily = \"Iosevka\"\n\n[window]\npadding = 4\n");
    config.set(&["font", "size"], 18.0).unwrap();
    assert_eq!(
        config.to_string(),
        "[font]\nfamily = \"Iosevka\"\nsize = 18.0\n\n[window]\npadding = 4\n"
    );
}

#[test]
fn set_creates_a_missing_nested_table() {
    for (original, expected) in [
        ("", "[a]\n\n[a.b]\nkey = 2\n"),
        ("[a]\nother = 1\n", "[a]\nother = 1\n\n[a.b]\nkey = 2\n"),
        (
            "a = { b = { other = 1 } }\n",
            "a = { b = { other = 1 , key = 2 } }\n",
        ),
    ] {
        let mut config = edit(original);
        config.set(&["a", "b", "key"], 2).unwrap();
        let text = config.to_string();
        assert_eq!(text, expected);
        assert_eq!(
            edit(&text)
                .value(&["a", "b", "key"])
                .and_then(toml_edit::Value::as_integer),
            Some(2)
        );
    }
}

#[test]
fn commented_keys_reads_a_nested_section() {
    assert_eq!(
        commented_keys(Some("a.b"), "key = 1"),
        Some(vec!["key".to_owned()])
    );
    assert_eq!(commented_keys(Some("a.b"), "Some help."), None);
}

#[test]
fn set_quotes_a_keybinding_key() {
    let mut config = edit("");
    config
        .set(&["keybindings", "Ctrl+Alt+T"], "new_tab")
        .unwrap();
    let text = config.to_string();
    assert_eq!(text, "[keybindings]\n\"Ctrl+Alt+T\" = \"new_tab\"\n");
    let (keybindings, errors, _) = crate::config::Config::parse_keybindings(
        &text,
        &crate::config::Config::default(),
        Path::new("keybindings.toml"),
    );
    assert_eq!(errors, Vec::new());
    assert_eq!(
        keybindings
            .keybindings
            .get("Ctrl+Alt+T")
            .map(String::as_str),
        Some("new_tab")
    );
}

#[test]
fn set_under_a_value_is_an_error() {
    let mut config = edit("font = 3\n");
    let error = config.set(&["font", "size"], 18.0).unwrap_err();
    assert_eq!(error.key.as_deref(), Some("font"));
    assert_eq!(error.kind, ConfigErrorKind::InvalidValue);
    assert_eq!(config.to_string(), "font = 3\n");
}

#[test]
fn remove_drops_a_key_and_an_emptied_keybindings_table() {
    let mut config = edit("[font]\nsize = 12.0\n\n[keybindings]\n\"Ctrl+X\" = \"copy\"\n");
    config.remove(&["keybindings", "Ctrl+X"]);
    assert_eq!(config.to_string(), "[font]\nsize = 12.0\n");
    config.remove(&["font", "size"]);
    assert_eq!(config.to_string(), "[font]\n");
}

#[test]
fn remove_keeps_a_commented_keybindings_table() {
    let text = "# My shortcuts.\n[keybindings]\n\"Ctrl+X\" = \"copy\"\n";
    let mut config = edit(text);
    config.remove(&["keybindings", "Ctrl+X"]);
    assert_eq!(config.to_string(), "# My shortcuts.\n[keybindings]\n");
}

#[test]
fn remove_of_a_missing_key_changes_nothing() {
    let text = "# Note.\n[font]\nsize = 12.0\n";
    let mut config = edit(text);
    config.remove(&["window", "padding"]);
    config.remove(&["font", "family"]);
    assert_eq!(config.to_string(), text);
}

#[test]
fn parse_rejects_invalid_toml() {
    let error = ConfigEdit::parse("[font]\nsize = = 1\n", Path::new("config.toml")).unwrap_err();
    assert_eq!(error.kind, ConfigErrorKind::Syntax);
    assert_eq!(error.line, Some(2));
    assert_eq!(error.key, None);
}

#[test]
fn write_starts_from_the_defaults_when_the_file_is_missing() {
    let (directory, path) = temporary_config(None);
    write(&path, default_file_text, |config| {
        config.set(&["font", "size"], 20.0)
    })
    .unwrap();

    let text = fs::read_to_string(&path).unwrap();
    assert!(text.starts_with(&default_file_text()));
    assert_eq!(parse_config(&text).font.size, 20.0);
    assert_eq!(fs::read_dir(&directory).unwrap().count(), 1);
    remove_temporary_config(directory);
}

#[test]
fn write_reads_the_file_again_and_keeps_hand_edits() {
    let (directory, path) = temporary_config(Some("# Mine.\n[font]\nsize = 12.0\n"));
    write(&path, default_file_text, |config| {
        config.set(&["window", "padding"], 4)
    })
    .unwrap();
    fs::write(
        &path,
        "# Mine.\n[font]\nsize = 13.0\n[window]\npadding = 4\n",
    )
    .unwrap();
    write(&path, default_file_text, |config| {
        config.set(&["cursor", "blinking"], true)
    })
    .unwrap();

    let text = fs::read_to_string(&path).unwrap();
    assert_eq!(
        text,
        "# Mine.\n[font]\nsize = 13.0\n[window]\npadding = 4\n\n[cursor]\nblinking = true\n"
    );
    let config = parse_config(&text);
    assert_eq!(config.font.size, 13.0);
    assert!(config.cursor.blinking);
    remove_temporary_config(directory);
}

#[test]
fn write_existing_fails_on_a_missing_file() {
    let (directory, path) = temporary_config(None);
    let error = write_existing(&path, |config| config.set(&["font", "size"], 20.0)).unwrap_err();
    assert_eq!(error.kind, ConfigErrorKind::Read);
    assert!(!path.exists());
    remove_temporary_config(directory);
}

#[test]
fn write_existing_edits_only_the_given_key() {
    let (directory, path) = temporary_config(Some("# Mine.\n[font]\nsize = 12.0 # big\n"));
    write_existing(&path, |config| config.set(&["font", "size"], 13.0)).unwrap();
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "# Mine.\n[font]\nsize = 13.0 # big\n"
    );
    remove_temporary_config(directory);
}

#[test]
fn value_reads_a_nested_key() {
    let config = edit("[colors.normal]\nred = \"#ff0000\"\n");
    assert_eq!(
        config
            .value(&["colors", "normal", "red"])
            .and_then(toml_edit::Value::as_str),
        Some("#ff0000")
    );
    assert!(config.value(&["colors", "normal", "blue"]).is_none());
    assert!(config.value(&["colors", "normal"]).is_none());
    assert!(config.value(&["ui", "pane_border"]).is_none());
}

#[test]
fn write_leaves_an_invalid_file_untouched() {
    let (directory, path) = temporary_config(Some("[font\n"));
    let error = write(&path, default_file_text, |config| {
        config.set(&["font", "size"], 20.0)
    })
    .unwrap_err();
    assert_eq!(error.kind, ConfigErrorKind::Syntax);
    assert_eq!(fs::read_to_string(&path).unwrap(), "[font\n");
    remove_temporary_config(directory);
}

#[test]
fn write_keeps_the_file_when_the_change_fails() {
    let (directory, path) = temporary_config(Some("font = 3\n"));
    let error = write(&path, default_file_text, |config| {
        config.set(&["font", "size"], 20.0)
    })
    .unwrap_err();
    assert_eq!(error.kind, ConfigErrorKind::InvalidValue);
    assert_eq!(fs::read_to_string(&path).unwrap(), "font = 3\n");
    remove_temporary_config(directory);
}

#[test]
fn creating_a_file_makes_its_folder_and_never_overwrites() {
    let (directory, _) = temporary_config(None);
    let file = directory.join("profiles/work.toml");

    create(&file, "first").unwrap();
    let error = create(&file, "second").unwrap_err();

    assert_eq!(error.kind, ConfigErrorKind::Write);
    assert_eq!(error.file, file);
    assert_eq!(fs::read_to_string(&file).unwrap(), "first");
    remove_temporary_config(directory);
}

#[test]
fn renaming_a_file_never_overwrites() {
    let (directory, _) = temporary_config(None);
    let [source, taken, free] =
        ["source.toml", "taken.toml", "free.toml"].map(|name| directory.join(name));
    fs::write(&source, "source").unwrap();
    fs::write(&taken, "taken").unwrap();

    let error = rename_file(&source, &taken).unwrap_err();

    assert_eq!(error.kind, ConfigErrorKind::Write);
    assert_eq!(error.file, taken);
    assert_eq!(fs::read_to_string(&source).unwrap(), "source");
    assert_eq!(fs::read_to_string(&taken).unwrap(), "taken");

    rename_file(&source, &free).unwrap();

    assert!(!source.exists());
    assert_eq!(fs::read_to_string(&free).unwrap(), "source");
    remove_temporary_config(directory);
}
