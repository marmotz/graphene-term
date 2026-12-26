//! Update check state, shared by every Graphene instance: `update.json` in the state
//! directory. Errors are only logged: a missing or unreadable file means "never checked".

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::Release;
use crate::config;
use crate::platform::atomic_file;

/// Name of the state file inside the state directory.
pub const STATE_FILE: &str = "update.json";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    /// Unix time of the last successful check, `0` when never checked.
    #[serde(default)]
    pub last_check: u64,
    /// Newest release found by the last check.
    #[serde(default)]
    pub latest: Option<Release>,
    /// Tag the user chose to ignore.
    #[serde(default)]
    pub ignored: Option<String>,
    /// Highest version (`major.minor.patch`) a Graphene instance has started, so that
    /// the first launch of a newer one can show what changed. `None` before the first
    /// launch of a version that records it.
    #[serde(default)]
    pub seen: Option<String>,
}

/// `update.json` in the state directory ([`config::state_dir`]).
pub fn path() -> Option<PathBuf> {
    config::state_dir().map(|dir| dir.join(STATE_FILE))
}

impl State {
    /// Reads the state file. A missing, unreadable or corrupt file gives the default
    /// state; only the last two are logged.
    pub fn load(file: &Path) -> State {
        atomic_file::read_json(file).unwrap_or_default()
    }

    /// Writes the state file through a temporary file renamed over it, so that another
    /// instance never reads a partial file.
    pub fn save(&self, file: &Path) -> io::Result<()> {
        atomic_file::write_json(file, self)
    }
}

/// Records `tag` as the ignored version in the state `file`, keeping the other fields.
pub fn ignore(file: &Path, tag: &str) -> io::Result<()> {
    let mut state = State::load(file);
    state.ignored = Some(tag.to_owned());
    state.save(file)
}

#[cfg(test)]
mod tests;
