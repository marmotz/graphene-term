use std::path::PathBuf;

use super::*;

/// A scratch copy of `name` holding `text`.
fn scratch(test: &str, name: &str, text: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("graphene-unknown-{test}-{}", std::process::id()));
    let file = dir.join(name);
    fs::create_dir_all(file.parent().expect("a file in a folder")).expect("scratch folder");
    fs::write(&file, text).expect("scratch file");
    file
}

/// Removes `key` from `name` holding `before`, and returns the new text.
fn removed(test: &str, name: &str, before: &str, key: &str) -> String {
    let file = scratch(test, name, before);
    assert!(
        errors(&file, before)
            .iter()
            .any(|error| error.key.as_deref() == Some(key)),
        "{key} is not reported: {:?}",
        errors(&file, before)
    );
    assert_eq!(remove_unknown_key(&file, key), Ok(true));
    fs::read_to_string(&file).expect("scratch file")
}

#[test]
fn removes_a_key_and_keeps_the_comments() {
    let after = removed(
        "key",
        "config.toml",
        "# Font\n[font]\n# Points\nsize = 12 # big\nsise = 3\nfamily = \"mono\"\n",
        "font.sise",
    );
    assert_eq!(
        after,
        "# Font\n[font]\n# Points\nsize = 12 # big\nfamily = \"mono\"\n"
    );
}

#[test]
fn removes_a_multiline_value_and_a_dotted_key() {
    let after = removed(
        "multiline",
        "config.toml",
        "[font]\nold = [\n  1,\n  2,\n]\nsize = 12\n",
        "font.old",
    );
    assert_eq!(after, "[font]\nsize = 12\n");
    let after = removed(
        "dotted",
        "config.toml",
        "old.a = 1\nlanguage = \"en\"\nold.b = 2\n",
        "old",
    );
    assert_eq!(after, "language = \"en\"\n");
}

#[test]
fn removes_a_whole_section_written_in_several_places() {
    let after = removed(
        "section",
        "config.toml",
        "[old]\n# gone with it\na = 1\n\n[font]\nsize = 12\n\n# kept\n[old.sub]\nb = 2\n",
        "old",
    );
    assert_eq!(after, "\n[font]\nsize = 12\n\n# kept\n");
}

#[test]
fn removes_an_implicit_section_and_an_array_of_tables() {
    let after = removed(
        "implicit",
        "config.toml",
        "[old.sub]\nb = 2\n[font]\nsize = 12\n",
        "old",
    );
    assert_eq!(after, "[font]\nsize = 12\n");
    let after = removed(
        "tables",
        "config.toml",
        "[[old]]\na = 1\n[[old]]\na = 2\n[font]\nsize = 12\n",
        "old",
    );
    assert_eq!(after, "[font]\nsize = 12\n");
}

#[test]
fn removes_an_entry_of_an_inline_table() {
    let after = removed(
        "inline",
        "config.toml",
        "font = { size = 12, sise = 3 }\n",
        "font.sise",
    );
    assert_eq!(after, "font = { size = 12}\n");
}

#[test]
fn removes_a_key_of_an_open_rule_in_both_forms() {
    let after = removed(
        "open-inline",
        "config.toml",
        "[links]\nopen = [\n  { extensions = [\"md\"], command = \"a\" },\n  { extensions = [\"rs\"], bad = 1, command = \"b\" },\n]\n",
        "links.open[1].bad",
    );
    assert!(
        after.contains("{ extensions = [\"rs\"],command = \"b\" }"),
        "{after}"
    );
    let after = removed(
        "open-tables",
        "config.toml",
        "[[links.open]]\nextensions = [\"md\"]\ncommand = \"a\"\n\"a.b\" = 1\n",
        "links.open[0].\"a.b\"",
    );
    assert_eq!(
        after,
        "[[links.open]]\nextensions = [\"md\"]\ncommand = \"a\"\n"
    );
}

#[test]
fn removes_a_key_of_a_rule_a_hint_pattern_and_an_ai_model() {
    let after = removed(
        "rules",
        "config.toml",
        "[[profiles.rules]]\nprofile = \"a\"\nwhen = \"host = x\"\n[[profiles.rules]]\nprofile = \"b\"\nold = 1\nwhen = \"host = y\"\n",
        "profiles.rules[1].old",
    );
    assert!(!after.contains("old"), "{after}");
    let after = removed(
        "hints",
        "config.toml",
        "[[hints.patterns]]\nname = \"a\"\nregex = \"b\"\nold = 1\n",
        "hints.patterns[0].old",
    );
    assert!(!after.contains("old"), "{after}");
    let after = removed(
        "models",
        "config.toml",
        "[ai.providers.x]\ntype = \"openai\"\nmodel = \"m\"\nmodels = [{ name = \"m\", old = 1 }]\n",
        "ai.providers.x.models[0].old",
    );
    assert!(after.contains("models = [{ name = \"m\"}]"), "{after}");
}

#[test]
fn removes_a_key_of_keybindings_toml() {
    let after = removed(
        "keybindings",
        "keybindings.toml",
        "old = true\n[keybindings]\n\"F7\" = \"copy\"\n",
        "old",
    );
    assert_eq!(after, "[keybindings]\n\"F7\" = \"copy\"\n");
}

#[test]
fn removes_a_key_of_a_trigger() {
    let before = "[[trigger]]\nname = \"a\"\npattern = \"b\"\n\n[[trigger]]\nname = \"c\"\nshout = true\npattern = \"d\"\n";
    let after = removed("trigger", "triggers.toml", before, "trigger[1].shout");
    assert_eq!(after, before.replace("shout = true\n", ""));
}

#[test]
fn removes_a_key_of_a_theme() {
    let after = removed(
        "theme",
        "themes/mine.toml",
        "[colors]\nbackground = \"#000000\"\n\"a.b\" = \"#000000\"\n",
        "colors.\"a.b\"",
    );
    assert_eq!(after, "[colors]\nbackground = \"#000000\"\n");
}

#[test]
fn removes_a_section_of_a_theme_named_like_the_configuration() {
    let after = removed(
        "theme-name",
        "themes/config.toml",
        "[old]\na = 1\n[ui]\n",
        "old",
    );
    assert_eq!(after, "[ui]\n");
}

#[test]
fn removes_a_key_of_a_profile() {
    let after = removed(
        "profile",
        "profiles/work.toml",
        "theme = \"x\"\n[font]\nwieght = 1\n",
        "font.wieght",
    );
    assert_eq!(after, "theme = \"x\"\n[font]\n");
}

#[test]
fn a_key_no_longer_unknown_leaves_the_file_untouched() {
    let text = "[font]\nsize = 12\n";
    let file = scratch("gone", "config.toml", text);
    assert_eq!(remove_unknown_key(&file, "font.sise"), Ok(false));
    assert_eq!(remove_unknown_key(&file, "font.size"), Ok(false));
    assert_eq!(fs::read_to_string(&file).expect("scratch file"), text);
}

#[test]
fn a_missing_file_is_not_created() {
    let file = scratch("missing", "config.toml", "").with_file_name("keybindings.toml");
    assert_eq!(remove_unknown_key(&file, "old"), Ok(false));
    assert!(!file.exists());
}

#[test]
fn splits_quoted_and_indexed_paths() {
    let step = |name: &str, index| Step {
        name: name.to_owned(),
        index,
    };
    assert_eq!(
        steps("trigger[6].\"a.\\\"b\""),
        Some(vec![step("trigger", Some(6)), step("a.\"b", None)])
    );
    for invalid in ["", "a.", "a[x]", "\"a", "a[1]b"] {
        assert_eq!(steps(invalid), None, "{invalid}");
    }
}
