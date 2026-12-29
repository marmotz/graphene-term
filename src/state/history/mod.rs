//! History of the finished blocks, kept on disk in a database encrypted with a key of
//! the system keychain: [`key`] gets the key, [`store`] reads and writes the database.
//! Every call blocks (keychain prompt, disk): none runs on the UI thread.

pub mod key;
pub mod store;

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use crate::config;

/// Folder of the history inside the state directory.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used once blocks are recorded in the history")
)]
const HISTORY_DIR: &str = "history";

/// Identifies a finished command, so that the same one, read again from the journal of a
/// pane, is not recorded twice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Fingerprint(pub [u8; 32]);

/// A finished block, as the history keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub fingerprint: Fingerprint,
    /// When the command started, kept to the millisecond.
    pub date: SystemTime,
    /// Kept to the millisecond.
    pub duration: Option<Duration>,
    /// `None` when the shell gave no status.
    pub exit_code: Option<i32>,
    pub command: String,
    pub directory: Option<PathBuf>,
    /// `user@host` of a remote shell, `None` for a local one.
    pub host: Option<String>,
    /// Prompt and typed command, as text with SGR sequences.
    pub header: String,
    /// Output, as text with SGR sequences.
    pub output: String,
    /// Output as plain text: what a search reads, with the command.
    pub text: String,
}

/// The folder of the history, `None` when no state directory can be resolved.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used once blocks are recorded in the history")
)]
pub fn history_dir() -> Option<PathBuf> {
    config::state_dir().map(|dir| dir.join(HISTORY_DIR))
}

#[cfg(test)]
mod tests;
