//! What the export window remembers: `export.json` in the state directory. Errors are
//! only logged: a missing or unreadable file means "nothing remembered".

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::config;
use crate::platform::atomic_file;
use crate::timeline::export::Format;

/// Name of the file inside the state directory.
pub const EXPORT_FILE: &str = "export.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExportState {
    /// Format of the last export.
    pub format: Format,
    /// Whether the last export hid the detected secrets.
    pub mask_secrets: bool,
    /// Whether the last export hid the user, the machine and the home directory.
    pub mask_identity: bool,
}

impl Default for ExportState {
    fn default() -> Self {
        Self {
            format: Format::default(),
            mask_secrets: true,
            mask_identity: false,
        }
    }
}

/// `export.json` in the state directory ([`config::state_dir`]).
pub fn path() -> Option<PathBuf> {
    config::state_dir().map(|dir| dir.join(EXPORT_FILE))
}

impl ExportState {
    /// Reads `file`: a missing, unreadable or corrupt one gives the default.
    pub fn load(file: &Path) -> ExportState {
        atomic_file::read_json(file).unwrap_or_default()
    }

    /// Writes `file` through a temporary file renamed over it.
    pub fn save(&self, file: &Path) -> io::Result<()> {
        atomic_file::write_json(file, self)
    }
}

#[cfg(test)]
mod tests;
