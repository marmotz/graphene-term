//! History of the finished blocks, kept on disk in a database encrypted with a key of
//! the system keychain: [`key`] gets the key, [`store`] reads and writes the database,
//! [`policy`] tells what is recorded, [`mask`] hides its secrets and [`writer`] records it
//! on a thread of its own. [`reader`] reads it back for the history window.
//! Every call to the keychain or the database blocks: none runs on the UI thread.

pub mod key;
mod mask;
pub mod policy;
pub mod reader;
pub mod replay;
pub mod store;
pub mod writer;

pub use mask::mask_text;

use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::config;
use crate::timeline::export::Span;
use crate::timeline::export::ansi::render_line;

/// Folder of the history inside the state directory.
const HISTORY_DIR: &str = "history";

/// Identifies a finished command, so that the same one, read again from the journal of a
/// pane, is not recorded twice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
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
    /// The pane closed while the command ran: it has no status.
    pub interrupted: bool,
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

/// A block which just finished, as the timeline hands it to the writer: its lines are
/// still styled, so that they can be worked on before they become text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finished {
    /// Session token of the pane.
    pub token: String,
    /// Its end was read again from the journal of the pane: recorded only when new, see
    /// [`policy::replay_admitted`].
    pub replayed: bool,
    /// See [`Record::interrupted`].
    pub interrupted: bool,
    /// The `time` signal of the shell, `None` when it cannot read its clock.
    pub shell_time: Option<SystemTime>,
    /// The `duration` signal of the shell.
    pub shell_duration: Option<Duration>,
    /// See [`Record::date`].
    pub date: SystemTime,
    pub duration: Option<Duration>,
    pub exit_code: Option<i32>,
    pub command: String,
    pub directory: Option<PathBuf>,
    pub host: Option<String>,
    pub header: Vec<Vec<Span>>,
    pub output: Vec<Vec<Span>>,
}

impl Finished {
    /// The fingerprint of the command: the same when the journal of its pane is replayed.
    /// Only what the shell said goes in, but for the date of a shell which gives no time,
    /// whose blocks are only recorded live: a replayed one without a time is dropped.
    pub fn fingerprint(&self) -> Fingerprint {
        let mut hash = Sha256::new();
        // Each field with its length, so that no two commands give the same bytes.
        let mut field = |bytes: &[u8]| {
            hash.update((bytes.len() as u64).to_le_bytes());
            hash.update(bytes);
        };
        field(self.token.as_bytes());
        match self.shell_time {
            Some(time) => {
                field(b"shell");
                field(&since_epoch(time).as_secs().to_le_bytes());
            }
            None => {
                field(b"window");
                field(&since_epoch(self.date).as_millis().to_le_bytes());
            }
        }
        field(self.command.as_bytes());
        field(
            &self
                .exit_code
                .map_or_else(Vec::new, |code| code.to_le_bytes().to_vec()),
        );
        field(&self.shell_duration.map_or_else(Vec::new, |duration| {
            duration.as_millis().to_le_bytes().to_vec()
        }));
        Fingerprint(hash.finalize().into())
    }

    /// What the database keeps of the block, its secrets masked.
    pub fn into_record(mut self) -> Record {
        // Before masking: what the shell said identifies the command.
        let fingerprint = self.fingerprint();
        mask::mask(&mut self);
        let text: Vec<String> = self.output.iter().map(|line| plain(line)).collect();
        Record {
            fingerprint,
            date: self.date,
            duration: self.duration,
            exit_code: self.exit_code,
            interrupted: self.interrupted,
            command: self.command,
            directory: self.directory,
            host: self.host,
            header: styled(&self.header),
            output: styled(&self.output),
            text: text.join("\n"),
        }
    }
}

fn since_epoch(date: SystemTime) -> Duration {
    date.duration_since(UNIX_EPOCH).unwrap_or_default()
}

fn styled(lines: &[Vec<Span>]) -> String {
    let lines: Vec<String> = lines.iter().map(|line| render_line(line)).collect();
    lines.join("\n")
}

fn plain(line: &[Span]) -> String {
    let text: String = line.iter().map(|span| span.text.as_str()).collect();
    text.trim_end().to_owned()
}

/// The folder of the history, `None` when no state directory can be resolved.
pub fn history_dir() -> Option<PathBuf> {
    config::state_dir().map(|dir| dir.join(HISTORY_DIR))
}

#[cfg(test)]
mod tests;
