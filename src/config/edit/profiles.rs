//! The changes the settings tab makes to profiles: their files in `profiles/`, and the
//! `[[profiles.rules]]` of `config.toml`. Comments and layout of the files are kept.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, TableLike};

use super::{ConfigEdit, default_file_text, rename_shortcuts, write, write_error, write_existing};
use crate::config::error::{ConfigError, ConfigErrorKind};
use crate::config::{CONFIG_FILE, layouts, profiles};
use crate::i18n::ConfigMsg;
use crate::input::keybindings::Launch;

/// A rule as written in `config.toml`; a key the rule lacks is empty.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuleEntry {
    pub profile: String,
    pub when: String,
}

/// A value of a profile file.
#[derive(Debug, Clone, PartialEq)]
pub enum ProfileValue {
    Text(String),
    Float(f64),
    List(Vec<String>),
}

impl From<ProfileValue> for toml_edit::Value {
    fn from(value: ProfileValue) -> Self {
        match value {
            ProfileValue::Text(text) => text.into(),
            ProfileValue::Float(number) => number.into(),
            ProfileValue::List(items) => {
                toml_edit::Value::Array(items.into_iter().collect::<toml_edit::Array>())
            }
        }
    }
}

/// One change to the profiles or to the rules.
#[derive(Debug, Clone, PartialEq)]
pub enum ProfileOp {
    /// Creates an empty profile file.
    Create(String),
    /// Copies a profile file to a new name.
    Duplicate {
        from: String,
        to: String,
    },
    /// Renames a profile file, and the default profile, the rules, the layouts and the
    /// shortcuts naming it.
    Rename {
        from: String,
        to: String,
    },
    /// Deletes a profile file; a `profiles.default` naming it is removed.
    Delete(String),
    /// Sets the key at `path` of a profile file, `None` removing it.
    Set {
        name: String,
        path: Vec<String>,
        value: Option<ProfileValue>,
    },
    /// Appends a rule, of the lowest priority.
    AddRule(RuleEntry),
    SetRuleProfile {
        index: usize,
        profile: String,
    },
    SetRuleWhen {
        index: usize,
        when: String,
    },
    /// Swaps a rule with the one before it (`up`) or after it.
    MoveRule {
        index: usize,
        up: bool,
    },
    RemoveRule(usize),
}

impl ProfileOp {
    /// Writes the change to the files of the config directory `dir`.
    pub fn write(&self, dir: &Path) -> Result<(), ConfigError> {
        match self {
            Self::Create(name) => create(&profile_file(dir, name)?, ""),
            Self::Duplicate { from, to } => {
                let source = profile_file(dir, from)?;
                let text = std::fs::read_to_string(&source).map_err(|error| {
                    ConfigError::read(source, ConfigMsg::CannotRead(error.to_string()))
                })?;
                create(&profile_file(dir, to)?, &text)
            }
            Self::Rename { from, to } => rename(dir, from, to),
            Self::Delete(name) => delete(dir, name),
            Self::Set { name, path, value } => {
                let file = profile_file(dir, name)?;
                let path: Vec<&str> = path.iter().map(String::as_str).collect();
                write_existing(&file, |edit| {
                    match value {
                        Some(value) => edit.set(&path, value.clone())?,
                        None => edit.remove(&path),
                    }
                    Ok(())
                })
            }
            Self::AddRule(entry) => edit_rules(dir, |rules, trailing| {
                let mut table = Table::new();
                table.insert("profile", toml_edit::value(entry.profile.as_str()));
                table.insert("when", toml_edit::value(entry.when.as_str()));
                if let Some(trailing) = trailing {
                    table.decor_mut().set_prefix(format!("{trailing}\n"));
                } else if !rules.is_empty() {
                    table.decor_mut().set_prefix("\n");
                }
                rules.push(table);
            }),
            Self::SetRuleProfile { index, profile } => set_rule(dir, *index, "profile", profile),
            Self::SetRuleWhen { index, when } => set_rule(dir, *index, "when", when),
            Self::MoveRule { index, up } => {
                let other = if *up {
                    index.checked_sub(1)
                } else {
                    Some(index + 1)
                };
                edit_rules(dir, |rules, _| {
                    if let Some(other) = other {
                        swap(rules, *index, other);
                    }
                })
            }
            Self::RemoveRule(index) => edit_rules(dir, |rules, _| {
                if *index < rules.len() {
                    rules.remove(*index);
                }
            }),
        }
    }
}

/// The rules of the `config.toml` of `dir`, in the order of the file; none when the file
/// is missing or cannot be parsed.
pub fn read_rules(dir: &Path) -> Vec<RuleEntry> {
    let file = dir.join(CONFIG_FILE);
    let Ok(text) = std::fs::read_to_string(&file) else {
        // A missing file has no rule; a read error is reported by the configuration load.
        return Vec::new();
    };
    let Ok(document) = text.parse::<DocumentMut>() else {
        // Reported by the configuration load.
        return Vec::new();
    };
    let Some(item) = document
        .get("profiles")
        .and_then(Item::as_table_like)
        .and_then(|profiles| profiles.get("rules"))
    else {
        return Vec::new();
    };
    let Ok(rules) = item.clone().into_array_of_tables() else {
        return Vec::new();
    };
    let text = |rule: &Table, key: &str| {
        rule.get(key)
            .and_then(Item::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    rules
        .iter()
        .map(|rule| RuleEntry {
            profile: text(rule, "profile"),
            when: text(rule, "when"),
        })
        .collect()
}

fn profile_file(dir: &Path, name: &str) -> Result<PathBuf, ConfigError> {
    profiles::file(dir, name).ok_or_else(|| {
        ConfigError::read(
            dir.join(profiles::PROFILES_DIR),
            ConfigMsg::CannotRead(name.to_owned()),
        )
    })
}

/// Writes `text` to the new file `file`; an existing file is never overwritten.
fn create(file: &Path, text: &str) -> Result<(), ConfigError> {
    let result = (|| {
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::File::create_new(file)?.write_all(text.as_bytes())
    })();
    result.map_err(|error| write_error(file, &error))
}

fn rename(dir: &Path, from: &str, to: &str) -> Result<(), ConfigError> {
    let source = profile_file(dir, from)?;
    let target = profile_file(dir, to)?;
    if target.exists() {
        return Err(write_error(
            &target,
            &std::io::Error::from(std::io::ErrorKind::AlreadyExists),
        ));
    }
    std::fs::rename(&source, &target).map_err(|error| write_error(&source, &error))?;
    rename_in_config(dir, from, to)?;
    rename_in_layouts(dir, from, to)?;
    let launches = [Launch::NewTab, Launch::SplitRight, Launch::SplitDown]
        .map(|launch| (launch(from.to_owned()), launch(to.to_owned())));
    rename_shortcuts(dir, &launches)
}

/// Points `profiles.default` and the rules naming `from` to `to`.
fn rename_in_config(dir: &Path, from: &str, to: &str) -> Result<(), ConfigError> {
    let named_by_default = default_profile(dir).as_deref() == Some(from);
    let named_by_rules = read_rules(dir).iter().any(|rule| rule.profile == from);
    if !named_by_default && !named_by_rules {
        return Ok(());
    }
    write(&dir.join(CONFIG_FILE), default_file_text, |edit| {
        if named_by_default {
            edit.set(&["profiles", "default"], to)?;
        }
        if named_by_rules {
            let file = edit.file.clone();
            with_rules(&file, edit.document_mut(), |rules, _| {
                for rule in rules.iter_mut() {
                    if rule.get("profile").and_then(Item::as_str) == Some(from) {
                        set_string(rule, "profile", to);
                    }
                }
            })?;
        }
        Ok(())
    })
}

/// Points the panes of the layouts using the profile `from` to `to`.
fn rename_in_layouts(dir: &Path, from: &str, to: &str) -> Result<(), ConfigError> {
    for name in layouts::list(dir) {
        let Some(file) = layouts::file(dir, &name) else {
            continue;
        };
        // An unreadable or faulty layout is left as it is; its errors are reported when
        // it is opened.
        let Some(mut edit) = std::fs::read_to_string(&file)
            .ok()
            .and_then(|text| ConfigEdit::parse(&text, &file).ok())
        else {
            continue;
        };
        if !rename_in_table(edit.document_mut().as_table_mut(), from, to) {
            continue;
        }
        write_existing(&file, |edit| {
            rename_in_table(edit.document_mut().as_table_mut(), from, to);
            Ok(())
        })?;
    }
    Ok(())
}

/// Replaces the `profile = from` keys of `table` and of the tables under it, except the
/// variables of `env`; returns whether one was found.
fn rename_in_table(table: &mut dyn TableLike, from: &str, to: &str) -> bool {
    let mut found = false;
    for (key, item) in table.iter_mut() {
        if key.get() == "profile" && item.as_str() == Some(from) {
            if let Some(value) = item.as_value_mut() {
                let decor = value.decor().clone();
                *value = to.into();
                *value.decor_mut() = decor;
                found = true;
            }
        } else if key.get() == "env" {
            continue;
        } else if let Some(tables) = item.as_array_of_tables_mut() {
            for child in tables.iter_mut() {
                found |= rename_in_table(child, from, to);
            }
        } else if let Some(child) = item.as_table_like_mut() {
            found |= rename_in_table(child, from, to);
        }
    }
    found
}

fn delete(dir: &Path, name: &str) -> Result<(), ConfigError> {
    let file = profile_file(dir, name)?;
    std::fs::remove_file(&file).map_err(|error| write_error(&file, &error))?;
    if default_profile(dir).as_deref() != Some(name) {
        return Ok(());
    }
    write(&dir.join(CONFIG_FILE), default_file_text, |edit| {
        edit.remove(&["profiles", "default"]);
        Ok(())
    })
}

/// `profiles.default` as written in the `config.toml` of `dir`.
fn default_profile(dir: &Path) -> Option<String> {
    let file = dir.join(CONFIG_FILE);
    // A missing or faulty file names no profile; its errors are reported by the load.
    let text = std::fs::read_to_string(&file).ok()?;
    let edit = ConfigEdit::parse(&text, &file).ok()?;
    edit.value(&["profiles", "default"])?
        .as_str()
        .map(str::to_owned)
}

fn edit_rules(
    dir: &Path,
    change: impl FnOnce(&mut ArrayOfTables, Option<String>),
) -> Result<(), ConfigError> {
    write(&dir.join(CONFIG_FILE), default_file_text, |edit| {
        let file = edit.file.clone();
        with_rules(&file, edit.document_mut(), change)
    })
}

/// Runs `change` on the rules of `document`, created when missing. An inline array
/// becomes `[[profiles.rules]]` tables. `change` also gets the trailing text of the
/// document when the rules are appended after it.
fn with_rules(
    file: &Path,
    document: &mut DocumentMut,
    change: impl FnOnce(&mut ArrayOfTables, Option<String>),
) -> Result<(), ConfigError> {
    let not_a_table = || ConfigError {
        file: file.to_path_buf(),
        line: None,
        key: Some("profiles.rules".to_owned()),
        kind: ConfigErrorKind::InvalidValue,
        detail: Box::new(ConfigMsg::MustBeTable("profiles.rules".to_owned())),
    };
    let mut trailing = None;
    if !document.contains_key("profiles") {
        let mut profiles = Table::new();
        profiles.set_implicit(true);
        document.insert("profiles", Item::Table(profiles));
        // Appended after everything, so the trailing commented defaults stay above.
        let text = document.trailing().as_str().unwrap_or_default().to_owned();
        if !text.is_empty() {
            trailing = Some(text);
            document.set_trailing("");
        }
    }
    let profiles = document
        .get_mut("profiles")
        .and_then(Item::as_table_like_mut)
        .ok_or_else(not_a_table)?;
    if !profiles.contains_key("rules") {
        profiles.insert("rules", Item::ArrayOfTables(ArrayOfTables::new()));
    }
    let item = profiles.get_mut("rules").ok_or_else(not_a_table)?;
    if !item.is_array_of_tables() {
        match std::mem::take(item).into_array_of_tables() {
            Ok(rules) => *item = Item::ArrayOfTables(rules),
            Err(other) => {
                *item = other;
                return Err(not_a_table());
            }
        }
    }
    let rules = item.as_array_of_tables_mut().ok_or_else(not_a_table)?;
    change(rules, trailing);
    Ok(())
}

fn set_rule(dir: &Path, index: usize, key: &str, text: &str) -> Result<(), ConfigError> {
    edit_rules(dir, |rules, _| {
        if let Some(rule) = rules.get_mut(index) {
            set_string(rule, key, text);
        }
    })
}

/// Sets the string `key` of `table`, keeping the comments around an existing value.
fn set_string(table: &mut Table, key: &str, text: &str) {
    let mut value = toml_edit::Value::from(text);
    match table.get_mut(key).and_then(Item::as_value_mut) {
        Some(existing) => {
            *value.decor_mut() = existing.decor().clone();
            *existing = value;
        }
        None => {
            table.insert(key, Item::Value(value));
        }
    }
}

/// Swaps two rules, each keeping its comments; the tables are written by position, so
/// they exchange theirs.
fn swap(rules: &mut ArrayOfTables, first: usize, second: usize) {
    let (Some(a), Some(b)) = (rules.get(first).cloned(), rules.get(second).cloned()) else {
        return;
    };
    let (mut a, mut b) = (a, b);
    let positions = (a.position(), b.position());
    a.set_position(positions.1);
    b.set_position(positions.0);
    rules.replace(first, b);
    rules.replace(second, a);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    fn temporary(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "graphene-edit-profiles-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn config(dir: &Path) -> String {
        std::fs::read_to_string(dir.join(CONFIG_FILE)).unwrap()
    }

    fn rule(profile: &str, when: &str) -> RuleEntry {
        RuleEntry {
            profile: profile.to_owned(),
            when: when.to_owned(),
        }
    }

    fn set(name: &str, path: &[&str], value: Option<ProfileValue>) -> ProfileOp {
        ProfileOp::Set {
            name: name.to_owned(),
            path: path.iter().map(|key| (*key).to_owned()).collect(),
            value,
        }
    }

    #[test]
    fn profile_files_are_created_edited_copied_and_deleted() {
        let dir = temporary("files");
        ProfileOp::Create("work".into()).write(&dir).unwrap();
        assert!(ProfileOp::Create("work".into()).write(&dir).is_err());
        let file = dir.join("profiles/work.toml");
        std::fs::write(&file, "# mine\ntheme = \"a\" # kept\n").unwrap();
        for op in [
            set("work", &["theme"], Some(ProfileValue::Text("b".into()))),
            set(
                "work",
                &["command"],
                Some(ProfileValue::List(vec!["ssh".into(), "prod".into()])),
            ),
            set("work", &["env", "A"], Some(ProfileValue::Text("1".into()))),
            set("work", &["font", "size"], Some(ProfileValue::Float(14.0))),
            set(
                "work",
                &["colors", "normal", "red"],
                Some(ProfileValue::Text("#ff0000".into())),
            ),
        ] {
            op.write(&dir).unwrap();
        }
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.starts_with("# mine\ntheme = \"b\" # kept\n"), "{text}");
        let (profile, errors) = profiles::parse(&text, &file, None);
        assert_eq!(errors, []);
        assert_eq!(profile.command, Some(vec!["ssh".into(), "prod".into()]));
        assert_eq!(profile.env, [("A".to_owned(), "1".to_owned())]);
        assert_eq!(profile.colors.len(), 1);

        set("work", &["env", "A"], None).write(&dir).unwrap();
        ProfileOp::Duplicate {
            from: "work".into(),
            to: "copy".into(),
        }
        .write(&dir)
        .unwrap();
        assert_eq!(profiles::list(&dir), ["copy", "work"]);
        ProfileOp::Delete("copy".into()).write(&dir).unwrap();
        assert_eq!(profiles::list(&dir), ["work"]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn renaming_and_deleting_follow_the_default_profile_and_the_rules() {
        let dir = temporary("rename");
        std::fs::write(
            dir.join(CONFIG_FILE),
            "[profiles]\ndefault = \"a\" # main\n\n[[profiles.rules]]\nprofile = \"a\"\nwhen = 'user == \"root\"'\n",
        )
        .unwrap();
        ProfileOp::Create("a".into()).write(&dir).unwrap();
        ProfileOp::Create("other".into()).write(&dir).unwrap();
        let rename = |from: &str, to: &str| ProfileOp::Rename {
            from: from.to_owned(),
            to: to.to_owned(),
        };
        assert!(rename("a", "other").write(&dir).is_err());
        rename("a", "b").write(&dir).unwrap();
        assert!(
            config(&dir).contains("default = \"b\" # main"),
            "{}",
            config(&dir)
        );
        assert_eq!(read_rules(&dir), [rule("b", "user == \"root\"")]);
        ProfileOp::Delete("b".into()).write(&dir).unwrap();
        assert!(!config(&dir).contains("default"), "{}", config(&dir));
        // The rule stays: its expression is the user's.
        assert_eq!(read_rules(&dir).len(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn renaming_a_profile_follows_the_layouts_and_the_shortcuts() {
        let dir = temporary("rename-references");
        ProfileOp::Create("a".into()).write(&dir).unwrap();
        std::fs::create_dir_all(dir.join("layouts")).unwrap();
        std::fs::write(
            dir.join("layouts/dev.toml"),
            "[[tab]]\n[tab.split]\ndirection = \"right\"\n\n[tab.split.first]\nprofile = \"a\" # kept\n\n[tab.split.second]\nprofile = \"other\"\nenv = { profile = \"a\" }\n\n[[tab]]\npane = { profile = \"a\" }\n",
        )
        .unwrap();
        std::fs::write(dir.join("layouts/broken.toml"), "[[tab]\n").unwrap();
        std::fs::write(
            dir.join("keybindings.toml"),
            "[keybindings]\n\"Ctrl+Alt+A\" = \"new_tab_profile:a\"\n\"Ctrl+Alt+B\" = \"split_right_profile:a\"\n\"Ctrl+Alt+C\" = \"split_down_profile:a\"\n\"Ctrl+Alt+D\" = \"open_layout:a\"\n",
        )
        .unwrap();
        ProfileOp::Rename {
            from: "a".into(),
            to: "b".into(),
        }
        .write(&dir)
        .unwrap();
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap();
        let layout = read("layouts/dev.toml");
        assert!(layout.contains("profile = \"b\" # kept"), "{layout}");
        assert!(layout.contains("pane = { profile = \"b\" }"), "{layout}");
        assert!(layout.contains("env = { profile = \"a\" }"), "{layout}");
        assert_eq!(read("layouts/broken.toml"), "[[tab]\n");
        let keys = read("keybindings.toml");
        for action in ["new_tab", "split_right", "split_down"] {
            assert!(keys.contains(&format!("{action}_profile:b")), "{keys}");
        }
        assert!(keys.contains("open_layout:a"), "{keys}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rules_are_added_edited_reordered_and_removed_keeping_comments() {
        let dir = temporary("rules");
        std::fs::write(
            dir.join(CONFIG_FILE),
            "[font]\nsize = 12\n\n# first\n[[profiles.rules]]\nprofile = \"a\"\nwhen = 'user == \"a\"' # why\n\n# second\n[[profiles.rules]]\nprofile = \"b\"\nwhen = 'user == \"b\"'\n\n[window]\npadding = 4\n",
        )
        .unwrap();
        ProfileOp::MoveRule { index: 1, up: true }
            .write(&dir)
            .unwrap();
        let text = config(&dir);
        assert!(
            text.find("# second").unwrap() < text.find("# first").unwrap(),
            "{text}"
        );
        assert!(
            text.find("# first").unwrap() < text.find("[window]").unwrap(),
            "{text}"
        );
        assert_eq!(read_rules(&dir)[0].profile, "b");
        ProfileOp::MoveRule {
            index: 0,
            up: false,
        }
        .write(&dir)
        .unwrap();
        assert_eq!(read_rules(&dir)[0].profile, "a");
        // Out of range: nothing moves.
        ProfileOp::MoveRule { index: 0, up: true }
            .write(&dir)
            .unwrap();
        ProfileOp::SetRuleWhen {
            index: 0,
            when: "user == \"z\"".into(),
        }
        .write(&dir)
        .unwrap();
        ProfileOp::SetRuleProfile {
            index: 1,
            profile: "c".into(),
        }
        .write(&dir)
        .unwrap();
        ProfileOp::AddRule(rule("d", "host == \"x\""))
            .write(&dir)
            .unwrap();
        assert!(config(&dir).contains("# why"), "{}", config(&dir));
        assert_eq!(
            read_rules(&dir),
            [
                rule("a", "user == \"z\""),
                rule("c", "user == \"b\""),
                rule("d", "host == \"x\""),
            ]
        );
        ProfileOp::RemoveRule(1).write(&dir).unwrap();
        assert_eq!(read_rules(&dir).len(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_first_rule_goes_after_the_commented_defaults_and_is_read() {
        let dir = temporary("first-rule");
        ProfileOp::AddRule(rule("a", "user == \"root\""))
            .write(&dir)
            .unwrap();
        let text = config(&dir);
        assert!(text.starts_with(&default_file_text()), "{text}");
        let (parsed, errors) = Config::parse(&text, &Config::default(), &dir.join(CONFIG_FILE));
        assert_eq!(errors, []);
        assert_eq!(parsed.profiles.rules.len(), 1);

        std::fs::write(
            dir.join(CONFIG_FILE),
            "[profiles]\nrules = [{ profile = \"a\", when = 'user == \"a\"' }]\n",
        )
        .unwrap();
        ProfileOp::AddRule(rule("b", "user == \"b\""))
            .write(&dir)
            .unwrap();
        assert_eq!(read_rules(&dir).len(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
