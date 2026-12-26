//! Remote sessions opened through `ssh`: the levels of the timeline, and the signals
//! that drive them.
//!
//! The `ssh` wrapper and the script it runs on the remote host send, with the session
//! token ([`crate::timeline::signals`]):
//!
//! ```text
//! ESC ] 6973 ; <token> ; ssh-mode ; <id> ; <user@host, base64> ST
//! ESC ] 6973 ; <token> ; enter ; <id> ; <user@host, base64> ; <home, base64> ST
//! ESC ] 6973 ; <token> ; leave ; <id> ; <ssh exit status> ST
//! ESC ] 6973 ; <token> ; cwd ; <directory, base64> ST
//! ESC ] 6973 ; <token> ; unsupported ; <user@host, base64> ; <reason, base64> ST
//! ```
//!
//! `id` is a number the wrapper draws for each connection: it pairs `enter` and
//! `leave`, so a connection that never opened a level cannot close the one below it.

use std::time::Instant;

use std::sync::Arc;

use alacritty_terminal::event::EventListener;
use alacritty_terminal::term::Term;

use crate::timeline::signals::{Signal, decode_base64};
use crate::timeline::{Phase, Status, Timeline, detach};

/// Longest directory carried by a `cwd` signal, in bytes (`PATH_MAX` on Linux); a
/// longer one is ignored.
pub(super) const MAX_DIRECTORY_LEN: usize = 4096;

/// A remote shell the pane is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Level {
    /// The number of the connection, from its `enter` signal.
    pub id: u64,
    /// `user@host`.
    pub host: Arc<str>,
    /// The home directory on the host.
    pub home: String,
    /// The current directory on the host, from the last `cwd` signal; empty before it.
    pub cwd: String,
}

/// Something the UI thread has to act on, queued like
/// [`PaneNotice`](crate::timeline::PaneNotice).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SshEvent {
    /// The wrapper asks which integration mode applies to `host`, and waits for the
    /// answer on its terminal.
    ModeRequest { id: u64, host: String },
    /// No command blocks on `host`.
    Unsupported { host: String, reason: String },
}

/// Parses the signal `kind` with the fields `value`; `None` for an unknown kind or
/// invalid fields.
pub(super) fn parse(kind: &[u8], value: &[u8]) -> Option<Signal> {
    let mut fields = value.split(|&byte| byte == b';');
    // A missing field drops the signal, except the status of `leave`.
    let mut field = || fields.next();
    match kind {
        b"ssh-mode" => Some(Signal::SshMode {
            id: number(field()?)?,
            host: host(field()?)?,
        }),
        b"enter" => Some(Signal::Enter {
            id: number(field()?)?,
            host: host(field()?)?,
            home: text(field()?)?,
        }),
        b"leave" => Some(Signal::Leave {
            id: number(field()?)?,
            status: field().and_then(number),
        }),
        b"cwd" => Some(Signal::Cwd {
            path: text(field()?)
                .filter(|path| !path.is_empty() && path.len() <= MAX_DIRECTORY_LEN)?,
        }),
        b"unsupported" => Some(Signal::Unsupported {
            host: host(field()?)?,
            reason: text(field()?)?,
        }),
        _ => None,
    }
}

fn number<T: std::str::FromStr>(field: &[u8]) -> Option<T> {
    std::str::from_utf8(field).ok()?.parse().ok()
}

fn text(field: &[u8]) -> Option<String> {
    decode_base64(field).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// A `user@host` field: never empty, and drawn as it is, so without control characters.
fn host(field: &[u8]) -> Option<String> {
    let mut host = text(field)?;
    host.retain(|c| !c.is_control());
    (!host.is_empty()).then_some(host)
}

impl Timeline {
    /// The remote shell the pane is in, the innermost one of nested connections.
    pub fn remote(&self) -> Option<&Level> {
        self.levels.last()
    }

    /// Takes the events queued since the last call, oldest first.
    pub fn take_ssh_events(&mut self) -> Vec<SshEvent> {
        std::mem::take(&mut self.ssh_events)
    }

    /// The remote shell is ready: the running `ssh` command ends here, and the next
    /// blocks belong to the host. Ignored at the prompt.
    pub(super) fn enter<L: EventListener>(
        &mut self,
        term: &mut Term<L>,
        level: Level,
        offset: u64,
    ) {
        if self.current.phase != Phase::Running {
            return;
        }
        self.levels.push(level);
        self.progress = None;
        let output = detach(term, self.scrollback);
        self.finish(term, output, Status::Success, offset);
        self.evict();
    }

    /// The connection `id` ended with `status`: its level closes, with the levels
    /// opened inside it, whose own `leave` is lost when the outer connection drops.
    /// Ignored for a connection that opened no level.
    pub(super) fn leave<L: EventListener>(
        &mut self,
        term: &mut Term<L>,
        id: u64,
        status: Option<i32>,
        offset: u64,
        now: Instant,
    ) {
        let Some(depth) = self.levels.iter().rposition(|level| level.id == id) else {
            return;
        };
        self.levels.truncate(depth);
        self.progress = None;
        if self.current.phase == Phase::Running {
            // The remote shell exited without its `end`: only Graphene timed it.
            self.current.duration = self.current.duration.or_else(|| self.current.measured(now));
            let output = detach(term, self.scrollback);
            self.finish(term, output, Status::from_signal(status), offset);
            self.evict();
        } else {
            self.finish_prompt(term, Status::Empty, offset);
        }
    }
}

#[cfg(test)]
mod tests;
