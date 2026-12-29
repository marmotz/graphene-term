//! What the help remembers between launches: `help.json` in the state directory, with
//! the width and the shade of the help panel, whether the first steps window was shown and the tips
//! already seen. A missing or unreadable file means nothing remembered: the unreadable one is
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
    /// Whether the first steps window was shown once.
    pub onboarding_seen: bool,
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
    /// first steps window seen in either, the tips seen in either.
    pub fn merge(&mut self, newer: &HelpState) {
        if newer.panel_width.is_some() {
            self.panel_width = newer.panel_width;
        }
        if newer.panel_shade.is_some() {
            self.panel_shade = newer.panel_shade;
        }
        self.onboarding_seen |= newer.onboarding_seen;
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
mod tests;
