//! Running a command again on each file change: what the watch is doing (pure). The
//! files are watched by [`files`]; the [`Timeline`](crate::timeline::Timeline) tells when
//! a run starts and ends, and the pane runs the command when [`State::due`] says so.

pub mod files;

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::timeline::{BlockId, Status};

/// How long a requested run may take to start before it is given up, so a shell which
/// never ran it does not hold the next ones back.
const START_DELAY: Duration = Duration::from_secs(5);

/// Tells the events of one watch from those of the one it replaced.
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// Why a watch ended without the user asking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// The watched directory was removed or renamed.
    DirectoryGone,
    /// The system refused more file watches.
    Limit,
    /// The files could not be watched.
    Failed(String),
    /// The screen was cleared.
    Cleared,
    /// The shell entered or left a remote host.
    HostChanged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Idle,
    /// The command was sent to the shell since this instant.
    Requested(Instant),
    Running,
}

/// A watch of one pane.
#[derive(Debug, Clone)]
pub struct State {
    id: u64,
    /// The command line run on each change.
    command: String,
    /// Where it runs, `None` when the shell never told the directory of the block.
    directory: Option<PathBuf>,
    /// The watched directory.
    root: PathBuf,
    /// The block carrying the indicator: the watched one, then the last run.
    shown: BlockId,
    /// The block of the last run, which the next one replaces; never the watched block.
    last_run: Option<BlockId>,
    phase: Phase,
    /// Files changed since the last run was requested.
    pending: bool,
    /// Whether the last run, or the watched block, succeeded.
    succeeded: Option<bool>,
}

impl State {
    /// A watch of `root` running `command` of block `origin`, which ended with
    /// `status`, in `directory`. The first run is due at once.
    pub fn new(
        origin: BlockId,
        command: String,
        directory: Option<PathBuf>,
        root: PathBuf,
        status: Status,
    ) -> Self {
        Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            command,
            directory,
            root,
            shown: origin,
            last_run: None,
            phase: Phase::Idle,
            pending: true,
            succeeded: succeeded(status),
        }
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn command(&self) -> &str {
        &self.command
    }

    pub fn directory(&self) -> Option<&PathBuf> {
        self.directory.as_ref()
    }

    pub fn root(&self) -> &PathBuf {
        &self.root
    }

    /// The block carrying the indicator.
    pub fn shown(&self) -> BlockId {
        self.shown
    }

    /// Watched files changed: any number of changes before the next run give one.
    pub fn changed(&mut self) {
        self.pending = true;
    }

    /// Whether the command is to run now, the shell being able to take it.
    pub fn due(&self, now: Instant) -> bool {
        let free = match self.phase {
            Phase::Idle => true,
            Phase::Requested(since) => now.saturating_duration_since(since) >= START_DELAY,
            Phase::Running => false,
        };
        free && self.pending
    }

    /// The command was sent to the shell at `now`.
    pub fn requested(&mut self, now: Instant) {
        self.phase = Phase::Requested(now);
        self.pending = false;
    }

    /// A command started in block `block`: the requested run when there is one. Returns
    /// the block of the run before, which this one replaces.
    pub fn started(&mut self, block: BlockId) -> Option<BlockId> {
        if !matches!(self.phase, Phase::Requested(_)) {
            return None;
        }
        self.phase = Phase::Running;
        self.shown = block;
        self.last_run.replace(block)
    }

    /// The running command ended with `status`. `None` when it was not a run of the
    /// watch, else whether the result changed between success and failure.
    pub fn ended(&mut self, status: Status) -> Option<bool> {
        if self.phase != Phase::Running {
            return None;
        }
        self.phase = Phase::Idle;
        let Some(now) = succeeded(status) else {
            return Some(false);
        };
        Some(
            self.succeeded
                .replace(now)
                .is_some_and(|before| before != now),
        )
    }
}

/// Whether `status` is a success, `None` when it tells neither way.
fn succeeded(status: Status) -> Option<bool> {
    match status {
        Status::Success => Some(true),
        Status::Failure(_) => Some(false),
        Status::Unknown | Status::Cancelled | Status::Empty | Status::Running => None,
    }
}

#[cfg(test)]
mod tests;
