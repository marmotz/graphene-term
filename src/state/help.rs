//! What the help remembers between launches: `help.json` in the state directory, with
//! the width and the shade of the help panel, whether the welcome page was shown and the tips already
//! seen. A missing or unreadable file means nothing remembered: the unreadable one is
//! logged.
//!
//! The quick terminal runs in another process and writes the same file: every save
//! reads the file again and merges it with what this process knows (see
//! [`HelpState::merge`]), so that neither erases what the other noted.

use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::config;
use crate::help::theme::Shade;
use crate::platform::atomic_file;

/// Name of the file inside the state directory.
pub const HELP_FILE: &str = "help.json";

/// The content of `help.json`. A key missing from the file takes its default.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct HelpState {
    /// Width of the help panel, in logical points; `None` until it is resized.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub panel_width: Option<f32>,
    /// Shade of the help panel chosen with its button; `None` follows the terminal's
    /// theme.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub panel_shade: Option<Shade>,
    /// Whether the welcome page was shown once.
    pub welcome_seen: bool,
    /// Identifiers of the tips already shown.
    pub tips_seen: BTreeSet<String>,
}

/// `help.json` in the state directory ([`config::state_dir`]).
pub fn path() -> Option<PathBuf> {
    config::state_dir().map(|dir| dir.join(HELP_FILE))
}

impl HelpState {
    /// Reads `file`. A missing file, or an unreadable or corrupt one (logged), gives
    /// the default state.
    pub fn load(file: &Path) -> HelpState {
        atomic_file::read_json(file).unwrap_or_default()
    }

    /// Adds `newer` to this state: its width and its shade when it has them, the
    /// welcome page seen in either, the tips seen in either.
    pub fn merge(&mut self, newer: &HelpState) {
        if newer.panel_width.is_some() {
            self.panel_width = newer.panel_width;
        }
        if newer.panel_shade.is_some() {
            self.panel_shade = newer.panel_shade;
        }
        self.welcome_seen |= newer.welcome_seen;
        self.tips_seen.extend(newer.tips_seen.iter().cloned());
    }

    /// Writes this state to `file`, merged into what the file holds now (see
    /// [`Self::merge`]), through a temporary file renamed over it. Returns the state
    /// written.
    pub fn save(&self, file: &Path) -> io::Result<HelpState> {
        let mut merged = Self::load(file);
        merged.merge(self);
        atomic_file::write_json(file, &merged)?;
        Ok(merged)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("graphene-help-state-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            TempDir(dir)
        }

        fn file(&self) -> PathBuf {
            self.0.join("graphene").join(HELP_FILE)
        }

        fn write(&self, text: &str) -> PathBuf {
            let file = self.file();
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, text).unwrap();
            file
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn tips(ids: &[&str]) -> BTreeSet<String> {
        ids.iter().map(|&id| id.to_owned()).collect()
    }

    #[test]
    fn a_missing_file_remembers_nothing() {
        let dir = TempDir::new("missing");
        assert_eq!(HelpState::load(&dir.file()), HelpState::default());
    }

    #[test]
    fn a_corrupt_file_remembers_nothing() {
        let dir = TempDir::new("corrupt");
        let file = dir.write("{ not json");
        assert_eq!(HelpState::load(&file), HelpState::default());
    }

    #[test]
    fn missing_keys_take_their_default() {
        let dir = TempDir::new("partial");
        let file = dir.write(r#"{ "welcome_seen": true }"#);
        assert_eq!(
            HelpState::load(&file),
            HelpState {
                welcome_seen: true,
                ..HelpState::default()
            }
        );
    }

    #[test]
    fn the_saved_state_reads_back() {
        let dir = TempDir::new("round-trip");
        let state = HelpState {
            panel_width: Some(420.0),
            panel_shade: Some(Shade::Light),
            welcome_seen: true,
            tips_seen: tips(&["split", "palette"]),
        };
        assert_eq!(state.save(&dir.file()).unwrap(), state);
        assert_eq!(HelpState::load(&dir.file()), state);
    }

    #[test]
    fn saving_keeps_what_the_other_process_noted() {
        let dir = TempDir::new("merge");
        let file = dir.write(
            r#"{ "panel_width": 300.0, "panel_shade": "dark", "welcome_seen": true, "tips_seen": ["split"] }"#,
        );
        let ours = HelpState {
            panel_width: Some(500.0),
            panel_shade: None,
            welcome_seen: false,
            tips_seen: tips(&["palette"]),
        };
        let written = ours.save(&file).unwrap();
        assert_eq!(
            written,
            HelpState {
                panel_width: Some(500.0),
                panel_shade: Some(Shade::Dark),
                welcome_seen: true,
                tips_seen: tips(&["palette", "split"]),
            }
        );
        assert_eq!(HelpState::load(&file), written);
    }

    #[test]
    fn a_state_without_width_keeps_the_width_of_the_file() {
        let mut state = HelpState {
            panel_width: Some(300.0),
            ..HelpState::default()
        };
        state.merge(&HelpState::default());
        assert_eq!(state.panel_width, Some(300.0));
    }

    #[test]
    fn the_shade_chosen_last_wins_and_is_written_in_lowercase() {
        let dir = TempDir::new("shade");
        let mut state = HelpState {
            panel_shade: Some(Shade::Dark),
            ..HelpState::default()
        };
        state.merge(&HelpState {
            panel_shade: Some(Shade::Light),
            ..HelpState::default()
        });
        assert_eq!(state.panel_shade, Some(Shade::Light));
        state.merge(&HelpState::default());
        assert_eq!(state.panel_shade, Some(Shade::Light));
        state.save(&dir.file()).unwrap();
        let text = std::fs::read_to_string(dir.file()).unwrap();
        assert!(text.contains(r#""panel_shade": "light""#), "{text}");
        // Never chosen, the key is not written.
        let none = TempDir::new("no-shade");
        HelpState::default().save(&none.file()).unwrap();
        let text = std::fs::read_to_string(none.file()).unwrap();
        assert!(!text.contains("panel_shade"), "{text}");
    }
}
