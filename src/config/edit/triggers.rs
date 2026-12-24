//! The changes the settings tab makes to `triggers.toml`: one `[[trigger]]` entry added,
//! replaced or removed by its place in the file. Comments of the other entries are kept.

use std::path::Path;

use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, Value};

use super::{ConfigEdit, write};
use crate::config::error::{ConfigError, ConfigErrorKind};
use crate::config::{TRIGGERS_FILE, TriggerConfig};
use crate::i18n::ConfigMsg;
use crate::timeline::triggers::TriggerPreset;

/// The key holding the entries.
const KEY: &str = "trigger";

/// One change to `triggers.toml`. An `index` is the place of an entry among the
/// `[[trigger]]` ones ([`TriggerConfig::index`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TriggerOp {
    /// Appends a trigger of the user.
    #[cfg_attr(not(test), expect(dead_code, reason = "used by the trigger editor"))]
    Add(Box<TriggerConfig>),
    /// Writes the keys of a trigger of the user over the entry `index`.
    #[cfg_attr(not(test), expect(dead_code, reason = "used by the trigger editor"))]
    Replace {
        index: usize,
        trigger: Box<TriggerConfig>,
    },
    Remove(usize),
    SetEnabled {
        index: usize,
        enabled: bool,
    },
    /// Turns a built-in trigger on: its first entry is enabled again, or one is added.
    EnablePreset(TriggerPreset),
    /// Turns a built-in trigger off: an entry changing its actions is kept with
    /// `enabled = false`, one without is removed.
    DisablePreset(TriggerPreset),
}

impl TriggerOp {
    /// Writes the change to the `triggers.toml` of `dir`, creating it when missing.
    pub fn write(&self, dir: &Path) -> Result<(), ConfigError> {
        let file = dir.join(TRIGGERS_FILE);
        write(&file, String::new, |edit| self.apply(edit))
    }

    fn apply(&self, edit: &mut ConfigEdit) -> Result<(), ConfigError> {
        let file = edit.file.clone();
        let document = edit.document_mut();
        match self {
            Self::Add(trigger) => {
                let mut table = Table::new();
                fill(&mut table, trigger);
                push(&file, document, table)
            }
            Self::Replace { index, trigger } => {
                if let Some(table) = entries(&file, document)?.get_mut(*index) {
                    fill(table, trigger);
                }
                Ok(())
            }
            Self::Remove(index) => {
                remove(&file, document, *index)?;
                Ok(())
            }
            Self::SetEnabled { index, enabled } => {
                if let Some(table) = entries(&file, document)?.get_mut(*index) {
                    set_enabled(table, *enabled);
                }
                Ok(())
            }
            Self::EnablePreset(preset) => {
                let rules = entries(&file, document)?;
                if let Some(table) = rules.iter_mut().find(|table| is_preset(table, *preset)) {
                    set_enabled(table, true);
                    return Ok(());
                }
                let mut table = Table::new();
                set(&mut table, "preset", preset.id());
                push(&file, document, table)
            }
            Self::DisablePreset(preset) => {
                // From the last one, so a removal keeps the places before it.
                for index in (0..entries(&file, document)?.len()).rev() {
                    let rules = entries(&file, document)?;
                    let Some(table) = rules.get_mut(index) else {
                        continue;
                    };
                    if !is_preset(table, *preset) {
                        continue;
                    }
                    if table
                        .iter()
                        .any(|(key, _)| !matches!(key, "preset" | "enabled"))
                    {
                        set_enabled(table, false);
                    } else {
                        remove(&file, document, index)?;
                    }
                }
                Ok(())
            }
        }
    }
}

/// The `[[trigger]]` entries of `document`, created when missing. An inline array becomes
/// `[[trigger]]` tables.
fn entries<'a>(
    file: &Path,
    document: &'a mut DocumentMut,
) -> Result<&'a mut ArrayOfTables, ConfigError> {
    let not_a_table = || ConfigError {
        file: file.to_path_buf(),
        line: None,
        key: Some(KEY.to_owned()),
        kind: ConfigErrorKind::InvalidValue,
        detail: Box::new(ConfigMsg::MustBeTable(KEY.to_owned())),
    };
    if !document.contains_key(KEY) {
        document.insert(KEY, Item::ArrayOfTables(ArrayOfTables::new()));
    }
    let item = document.get_mut(KEY).ok_or_else(not_a_table)?;
    if !item.is_array_of_tables() {
        match std::mem::take(item).into_array_of_tables() {
            Ok(tables) => *item = Item::ArrayOfTables(tables),
            Err(other) => {
                *item = other;
                return Err(not_a_table());
            }
        }
    }
    item.as_array_of_tables_mut().ok_or_else(not_a_table)
}

/// Appends `table` after everything, the comments ending the file included.
fn push(file: &Path, document: &mut DocumentMut, mut table: Table) -> Result<(), ConfigError> {
    let trailing = document.trailing().as_str().unwrap_or_default().to_owned();
    let first = entries(file, document)?.is_empty();
    if !trailing.is_empty() {
        table.decor_mut().set_prefix(format!("{trailing}\n"));
        document.set_trailing("");
    } else if !first {
        table.decor_mut().set_prefix("\n");
    }
    entries(file, document)?.push(table);
    Ok(())
}

/// Removes the entry `index` with the comment right above it. A comment block followed by
/// a blank line, such as the header of the file, stays.
fn remove(file: &Path, document: &mut DocumentMut, index: usize) -> Result<(), ConfigError> {
    let tables = entries(file, document)?;
    if index >= tables.len() {
        return Ok(());
    }
    let prefix = tables
        .get(index)
        .and_then(|table| table.decor().prefix())
        .and_then(|raw| raw.as_str())
        .unwrap_or_default();
    let kept = prefix
        .rfind("\n\n")
        .map(|end| prefix[..end + 2].to_owned())
        .filter(|header| header.contains('#'));
    tables.remove(index);
    let Some(kept) = kept else {
        return Ok(());
    };
    if let Some(next) = tables.get_mut(index) {
        let own = next
            .decor()
            .prefix()
            .and_then(|raw| raw.as_str())
            .unwrap_or_default()
            .trim_start_matches('\n')
            .to_owned();
        next.decor_mut().set_prefix(format!("{kept}{own}"));
    } else {
        let trailing = document.trailing().as_str().unwrap_or_default().to_owned();
        document.set_trailing(format!("{}{trailing}", kept.trim_end_matches('\n')) + "\n");
    }
    Ok(())
}

fn is_preset(table: &Table, preset: TriggerPreset) -> bool {
    table.get("preset").and_then(Item::as_str) == Some(preset.id())
}

/// Enabled is the default: the key is only written to turn a trigger off.
fn set_enabled(table: &mut Table, enabled: bool) {
    if enabled {
        table.remove("enabled");
    } else {
        set(table, "enabled", false);
    }
}

/// Sets `key`, keeping the comments of its value.
fn set(table: &mut Table, key: &str, value: impl Into<Value>) {
    let mut value = value.into();
    if let Some(existing) = table.get_mut(key).and_then(Item::as_value_mut) {
        *value.decor_mut() = existing.decor().clone();
        *existing = value;
    } else {
        table.insert(key, Item::Value(value));
    }
}

/// Writes the keys of the user trigger `trigger` to `table`, the ones at their default
/// removed.
fn fill(table: &mut Table, trigger: &TriggerConfig) {
    set(table, "name", trigger.name.as_str());
    set(table, "pattern", trigger.pattern.as_str());
    let flag = |table: &mut Table, key: &str, on: bool| {
        if on {
            set(table, key, true);
        } else {
            table.remove(key);
        }
    };
    flag(table, "regex", trigger.regex);
    flag(table, "case_sensitive", trigger.case_sensitive);
    match trigger.highlight {
        Some(mode) => {
            set(table, "highlight", mode.name());
            set(table, "color", trigger.color.name());
        }
        None => {
            table.remove("highlight");
            table.remove("color");
        }
    }
    flag(table, "notify", trigger.notify);
    flag(table, "bookmark", trigger.bookmark);
    set_enabled(table, trigger.enabled);
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::config::parse_triggers;
    use crate::timeline::triggers::{HighlightMode, TriggerColor};

    fn dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "graphene-trigger-edit-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn run(name: &str, before: &str, ops: &[TriggerOp]) -> String {
        let dir = dir(name);
        if !before.is_empty() {
            std::fs::write(dir.join(TRIGGERS_FILE), before).unwrap();
        }
        for op in ops {
            op.write(&dir).unwrap();
        }
        let text = std::fs::read_to_string(dir.join(TRIGGERS_FILE)).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        let (_, errors) = parse_triggers(&text);
        assert_eq!(errors, vec![], "{text}");
        text
    }

    fn trigger(name: &str) -> Box<TriggerConfig> {
        Box::new(TriggerConfig {
            preset: None,
            name: name.to_owned(),
            pattern: "done".to_owned(),
            regex: false,
            case_sensitive: false,
            highlight: Some(HighlightMode::Line),
            color: TriggerColor::Green,
            notify: true,
            bookmark: false,
            enabled: true,
            index: 0,
        })
    }

    const FILE: &str = "# My triggers.\n\n# first\n[[trigger]]\nname = \"a\"\npattern = \"a\"\n\n\
        # second\n[[trigger]]\nname = \"b\"\npattern = \"b\" # keep\n";

    #[test]
    fn a_trigger_is_added_after_the_others_and_to_a_missing_file() {
        let text = run("add-missing", "", &[TriggerOp::Add(trigger("x"))]);
        assert_eq!(
            text,
            "[[trigger]]\nname = \"x\"\npattern = \"done\"\nhighlight = \"line\"\n\
             color = \"green\"\nnotify = true\n"
        );
        let text = run("add", FILE, &[TriggerOp::Add(trigger("x"))]);
        assert!(text.starts_with(FILE), "{text}");
        assert_eq!(parse_triggers(&text).0.len(), 3);
    }

    #[test]
    fn an_added_trigger_follows_the_comments_ending_the_file() {
        let text = run(
            "add-trailing",
            "# only a comment\n",
            &[TriggerOp::Add(trigger("x"))],
        );
        assert!(text.starts_with("# only a comment\n"), "{text}");
    }

    #[test]
    fn a_replaced_trigger_keeps_the_comments() {
        let mut replacement = trigger("renamed");
        replacement.enabled = false;
        replacement.highlight = None;
        let text = run(
            "replace",
            FILE,
            &[TriggerOp::Replace {
                index: 1,
                trigger: replacement,
            }],
        );
        assert!(text.contains("# first\n"), "{text}");
        assert!(text.contains("# second\n"), "{text}");
        assert!(text.contains("pattern = \"done\" # keep"), "{text}");
        let (triggers, _) = parse_triggers(&text);
        assert_eq!(triggers[1].name, "renamed");
        assert!(!triggers[1].enabled);
        assert!(!text.contains("color"), "{text}");
    }

    #[test]
    fn a_removed_trigger_takes_its_comment_and_leaves_the_header() {
        let text = run("remove-first", FILE, &[TriggerOp::Remove(0)]);
        assert!(text.starts_with("# My triggers.\n\n# second\n"), "{text}");
        assert!(!text.contains("# first"), "{text}");

        let text = run("remove-last", FILE, &[TriggerOp::Remove(1)]);
        assert!(!text.contains("# second"), "{text}");
        assert!(text.contains("# My triggers."), "{text}");

        let text = run(
            "remove-all",
            FILE,
            &[TriggerOp::Remove(1), TriggerOp::Remove(0)],
        );
        assert!(text.contains("# My triggers."), "{text}");
        assert!(!text.contains("[[trigger]]"), "{text}");
    }

    #[test]
    fn a_trigger_is_turned_off_and_on_by_its_enabled_key() {
        let off = TriggerOp::SetEnabled {
            index: 0,
            enabled: false,
        };
        let text = run("off", FILE, std::slice::from_ref(&off));
        assert!(!parse_triggers(&text).0[0].enabled);
        let on = TriggerOp::SetEnabled {
            index: 0,
            enabled: true,
        };
        assert_eq!(run("on", FILE, &[off, on]), FILE);
    }

    #[test]
    fn a_built_in_trigger_without_override_is_added_then_removed() {
        let enable = TriggerOp::EnablePreset(TriggerPreset::Errors);
        let text = run("preset-on", "", std::slice::from_ref(&enable));
        assert_eq!(text, "[[trigger]]\npreset = \"errors\"\n");
        let disable = TriggerOp::DisablePreset(TriggerPreset::Errors);
        let text = run("preset-off", "", &[enable, disable]);
        assert!(!text.contains("errors"), "{text}");
    }

    #[test]
    fn a_built_in_trigger_with_overrides_is_disabled_and_enabled_again() {
        let before = "[[trigger]]\npreset = \"errors\"\nnotify = true\n";
        let disable = TriggerOp::DisablePreset(TriggerPreset::Errors);
        let text = run("override-off", before, std::slice::from_ref(&disable));
        assert!(text.contains("enabled = false"), "{text}");
        assert!(text.contains("notify = true"), "{text}");
        let enable = TriggerOp::EnablePreset(TriggerPreset::Errors);
        assert_eq!(run("override-on", before, &[disable, enable]), before);
    }

    #[test]
    fn a_file_that_is_not_toml_is_left_untouched() {
        let dir = dir("broken");
        std::fs::write(dir.join(TRIGGERS_FILE), "[[trigger]\n").unwrap();
        let error = TriggerOp::Remove(0).write(&dir).unwrap_err();
        assert_eq!(error.kind, ConfigErrorKind::Syntax);
        assert_eq!(
            std::fs::read_to_string(dir.join(TRIGGERS_FILE)).unwrap(),
            "[[trigger]\n"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
