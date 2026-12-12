//! Migration of the shortcuts from  to their own file.

use std::collections::HashSet;
use std::path::Path;

use toml_edit::DocumentMut;

use super::completion::{
    SectionBlock, default_keybindings_text, normalize_legacy_documentation, section_blocks,
};
use super::{ConfigEdit, comment_body, keybinding_option_lines};
use crate::config::DEFAULT_KEYBINDINGS;

/// What moving the `[keybindings]` section out of `config.toml` changes.
#[derive(Debug)]
pub(crate) struct KeybindingsMigration {
    /// The new text of `config.toml`: no `[keybindings]` section nor generated block.
    pub(crate) config: String,
    /// The new text of `keybindings.toml` when at least one shortcut was merged into it.
    pub(crate) keybindings: Option<String>,
    /// An active section holding shortcuts was found (a commented block alone is not).
    pub(crate) moved: bool,
}

/// Moves the shortcuts of an active `[keybindings]` section of `config.toml` into
/// `keybindings_text` (the text of `keybindings.toml`, `None` when the file is missing) and
/// removes that section and the generated commented block from `config.toml`. A shortcut
/// already active in `keybindings.toml` is not replaced. `None` means there is nothing to
/// do, or that a file is not valid TOML (neither is ever rewritten then).
pub(crate) fn migrate_keybindings(
    config_text: &str,
    keybindings_text: Option<&str>,
    keybindings_file: &Path,
) -> Option<KeybindingsMigration> {
    let legacy = normalize_legacy_documentation(config_text);
    let text = legacy.as_deref().unwrap_or(config_text);
    // Invalid TOML is never rewritten; loading the file reports the error.
    text.parse::<DocumentMut>().ok()?;
    let blocks: Vec<SectionBlock> = section_blocks(text)
        .into_iter()
        .filter(|block| block.name == "keybindings")
        .collect();
    if blocks.is_empty() {
        return None;
    }

    let generated = GeneratedKeybindingLines::new();
    let mut entries: Vec<(String, toml_edit::Value, String)> = Vec::new();
    let mut config = String::with_capacity(text.len());
    let mut cursor = 0;
    for block in &blocks {
        config.push_str(&text[cursor..block.start]);
        cursor = block.end;
        let body = &text[block.start..block.end];
        let leftover = if block.active {
            // As above: an invalid section is left as it is.
            let document = body.parse::<DocumentMut>().ok()?;
            let table = document.get("keybindings")?.as_table()?;
            for (key, item) in table {
                let value = item.as_value()?;
                let (key_node, _) = table.get_key_value(key)?;
                let prefix = key_node
                    .leaf_decor()
                    .prefix()
                    .and_then(toml_edit::RawString::as_str)
                    .unwrap_or_default();
                entries.push((key.to_owned(), value.clone(), generated.strip(prefix)));
            }
            generated.strip(document.trailing().as_str().unwrap_or_default())
        } else {
            let header = body.split_inclusive('\n').next().unwrap_or_default();
            generated.strip(&body[header.len()..])
        };
        if !leftover.trim().is_empty() {
            config.push_str(&leftover);
        }
    }
    config.push_str(&text[cursor..]);

    let mut merged = None;
    if !entries.is_empty() {
        let destination = keybindings_text.map_or_else(default_keybindings_text, str::to_owned);
        // Same for `keybindings.toml`, whose loading reports the error.
        let mut edit = ConfigEdit::parse(&destination, keybindings_file).ok()?;
        let mut added = false;
        for (key, value, prefix) in &entries {
            let present = edit
                .document
                .get("keybindings")
                .and_then(toml_edit::Item::as_table_like)
                .is_some_and(|table| table.contains_key(key));
            if present {
                continue;
            }
            // A `keybindings` that is not a table is an invalid file too.
            edit.set(&["keybindings", key], value.clone()).ok()?;
            if prefix.contains('#')
                && let Some(mut node) = edit
                    .document
                    .get_mut("keybindings")
                    .and_then(toml_edit::Item::as_table_mut)
                    .and_then(|table| table.key_mut(key))
            {
                node.leaf_decor_mut().set_prefix(prefix.clone());
            }
            added = true;
        }
        if added {
            merged = Some(edit.to_string());
        }
    }

    Some(KeybindingsMigration {
        config,
        keybindings: merged,
        moved: !entries.is_empty(),
    })
}

/// Documentation line Graphene generated above `window.restore_session`.
const RESTORE_SESSION_DOCUMENTATION: &str = "Save the windows, their tabs and panes";

/// Replaces `window.restore_session` with `window.startup` (`true` gives `"session"`,
/// `false` gives `"fresh"`), and removes the key with its generated documentation,
/// active or commented. A `startup` already set is kept. `None` means there is nothing
/// to do, or that the file is not valid TOML (it is never rewritten then).
pub(crate) fn migrate_restore_session(config_text: &str) -> Option<String> {
    let mut document = config_text.parse::<DocumentMut>().ok()?;
    let mut changed = false;
    if let Some(window) = document
        .get_mut("window")
        .and_then(toml_edit::Item::as_table_like_mut)
        && let Some((key, item)) = window.get_key_value("restore_session")
    {
        // The comments of the user above the key stay, on the new one.
        let prefix = key
            .leaf_decor()
            .prefix()
            .and_then(toml_edit::RawString::as_str)
            .unwrap_or_default()
            .to_owned();
        let restore = item.as_bool();
        window.remove("restore_session");
        changed = true;
        // An invalid value was off, like a missing one.
        if !window.contains_key("startup") {
            let mode = if restore == Some(true) {
                "session"
            } else {
                "fresh"
            };
            window.insert("startup", toml_edit::value(mode));
            if let Some(mut key) = window.key_mut("startup") {
                key.leaf_decor_mut().set_prefix(prefix);
            }
        }
    }
    let text = if changed {
        document.to_string()
    } else {
        config_text.to_owned()
    };
    let kept: String = text
        .split_inclusive('\n')
        .filter(|line| !is_restore_session_comment(line))
        .collect();
    (changed || kept != text).then_some(kept)
}

/// Whether `line` is a comment Graphene generated for `window.restore_session`.
fn is_restore_session_comment(line: &str) -> bool {
    let trimmed = line.trim();
    let Some(body) = comment_body(trimmed) else {
        return false;
    };
    body.starts_with(RESTORE_SESSION_DOCUMENTATION)
        || matches!(body, "restore_session = false" | "restore_session = true")
}

/// The lines Graphene generates in `config.toml` for the shortcuts: the `##`
/// documentation and one commented line per default shortcut.
pub(super) struct GeneratedKeybindingLines {
    pub(super) documentation: HashSet<String>,
    pub(super) shortcuts: HashSet<String>,
}

impl GeneratedKeybindingLines {
    pub(super) fn new() -> Self {
        Self {
            documentation: DEFAULT_KEYBINDINGS
                .lines()
                .filter(|line| line.trim_start().starts_with("##"))
                .filter_map(comment_body)
                .map(str::to_owned)
                .collect(),
            shortcuts: keybinding_option_lines()
                .into_iter()
                .map(|option| option.line)
                .collect(),
        }
    }

    pub(super) fn is_generated(&self, line: &str) -> bool {
        let trimmed = line.trim();
        let Some(body) = comment_body(trimmed) else {
            return false;
        };
        (trimmed.starts_with("##") && self.documentation.contains(body))
            || self.shortcuts.contains(body)
    }

    /// `text` without its generated lines.
    pub(super) fn strip(&self, text: &str) -> String {
        text.split_inclusive('\n')
            .filter(|line| !self.is_generated(line))
            .collect()
    }
}

#[cfg(test)]
mod tests {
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
}
