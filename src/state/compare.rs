//! What the comparison tabs remember: `compare.json` in the state directory. Errors are
//! only logged: a missing or unreadable file means "nothing remembered".

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::config;
use crate::platform::atomic_file;

/// Name of the file inside the state directory.
pub const COMPARE_FILE: &str = "compare.json";

/// How a comparison lays out its two sides.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ViewMode {
    /// One column, the removed lines above the added ones.
    #[default]
    Unified,
    /// The older side on the left, the newer one on the right.
    SideBySide,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CompareState {
    /// The view chosen last.
    pub view: ViewMode,
    /// Whether dates, durations and identifiers are left out of the comparisons.
    pub ignore_noise: bool,
}

/// `compare.json` in the state directory ([`config::state_dir`]).
pub fn path() -> Option<PathBuf> {
    config::state_dir().map(|dir| dir.join(COMPARE_FILE))
}

impl CompareState {
    /// Reads `file`: a missing, unreadable or corrupt one gives the default.
    pub fn load(file: &Path) -> CompareState {
        atomic_file::read_json(file).unwrap_or_default()
    }

    /// Writes `file` through a temporary file renamed over it.
    pub fn save(&self, file: &Path) -> io::Result<()> {
        atomic_file::write_json(file, self)
    }
}

#[cfg(test)]
mod tests;
