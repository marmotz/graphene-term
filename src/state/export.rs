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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportState {
    /// Format of the last export.
    pub format: Format,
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
mod tests {
    use super::*;

    #[test]
    fn the_last_format_is_read_back_and_markdown_comes_first() {
        let dir =
            std::env::temp_dir().join(format!("graphene-export-state-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join(EXPORT_FILE);
        assert_eq!(ExportState::load(&file).format, Format::Markdown);
        ExportState {
            format: Format::Png,
        }
        .save(&file)
        .unwrap();
        assert_eq!(ExportState::load(&file).format, Format::Png);
        std::fs::write(&file, "nonsense").unwrap();
        assert_eq!(ExportState::load(&file).format, Format::Markdown);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
