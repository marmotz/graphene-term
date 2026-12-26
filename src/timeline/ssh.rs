//! Remote sessions opened through `ssh`: the levels of the timeline, and the signals
//! that drive them.
//!
//! The `ssh` wrapper and the script it runs on the remote host send
//! ([`crate::timeline::signals`]):
//!
//! ```text
//! ESC ] 6973 ; <token> ; ssh-mode ; <id> ; <user@host, base64> ; <connection token> ST
//! ESC ] 6973 ; <token> ; enter ; <id> ; <user@host, base64> ; <home, base64> ST
//! ESC ] 6973 ; <token> ; leave ; <id> ; <ssh exit status> ST
//! ESC ] 6973 ; <token> ; cwd ; <directory, base64> ST
//! ESC ] 6973 ; <token> ; unsupported ; <user@host, base64> ; <reason, base64> ST
//! ```
//!
//! `id` is a number the wrapper draws for each connection: it pairs `enter` and
//! `leave`, so a connection that never opened a level cannot close the one below it.
//!
//! The wrapper draws a token for each connection and only gives that one to the host:
//! `ssh-mode` and `leave` carry the token of the shell running `ssh`, what the host
//! sends carries the connection token. The timeline records the connections and ignores
//! what a token may not do ([`Timeline::permits`]): the signals of a host only act on
//! its connection and those opened from it.

use std::time::Instant;

use std::sync::Arc;

use alacritty_terminal::event::EventListener;
use alacritty_terminal::term::Term;

use crate::timeline::signals::{Origin, Signal, decode_base64};
use crate::timeline::{Phase, Status, Timeline, detach};

/// Longest directory carried by a `cwd` signal, in bytes (`PATH_MAX` on Linux); a
/// longer one is ignored.
pub(super) const MAX_DIRECTORY_LEN: usize = 4096;

/// Length of a connection token: 16 random bytes, in hexadecimal.
const TOKEN_LEN: usize = 32;

/// Longest reason of an `unsupported` signal kept, in characters.
pub(super) const MAX_REASON_LEN: usize = 64;

/// A connection announced by `ssh-mode`.
#[derive(Debug)]
pub(super) struct Link {
    id: u64,
    /// The token given to the host.
    token: String,
    /// The connection it was opened from, `None` from the local shell.
    parent: Option<u64>,
    /// `user@host`.
    host: Arc<str>,
    /// Ended by a `leave`: its token is worth nothing anymore.
    closed: bool,
}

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
            token: match field() {
                Some(token) => Some(connection_token(token)?),
                None => None,
            },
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
            reason: reason(field()?)?,
        }),
        _ => None,
    }
}

/// A connection token field, `None` for anything else.
pub(super) fn connection_token(field: &[u8]) -> Option<String> {
    let valid = field.len() == TOKEN_LEN
        && field
            .iter()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
    valid.then(|| String::from_utf8_lossy(field).into_owned())
}

/// The reason of `unsupported`, text of the host shown in a banner: bounded, without
/// control characters.
fn reason(field: &[u8]) -> Option<String> {
    let reason = text(field)?;
    Some(
        reason
            .chars()
            .filter(|c| !c.is_control())
            .take(MAX_REASON_LEN)
            .collect(),
    )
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

    /// The connection whose token is `token`, unless it ended.
    fn open_link(&self, token: &str) -> Option<&Link> {
        self.links
            .iter()
            .find(|link| !link.closed && link.token == token)
    }

    /// The `user@host` of the connection `id`, as announced by `ssh-mode`.
    pub(super) fn link_host(&self, id: u64) -> Option<Arc<str>> {
        let link = self.links.iter().find(|link| link.id == id)?;
        Some(Arc::clone(&link.host))
    }

    /// The `user@host` of the open connection whose token is `token`.
    pub(super) fn token_host(&self, token: &str) -> Option<Arc<str>> {
        self.open_link(token).map(|link| Arc::clone(&link.host))
    }

    /// Whether the connection `id` is `ancestor`, or was opened from it.
    fn descends(&self, mut id: u64, ancestor: u64) -> bool {
        // A parent is always recorded before its children: no cycle.
        while id != ancestor {
            let link = self.links.iter().find(|link| link.id == id);
            let Some(parent) = link.and_then(|link| link.parent) else {
                return false;
            };
            id = parent;
        }
        true
    }

    /// Whether the token of `origin` may send `signal`. The local one may do anything;
    /// a connection one only acts on its connection and those opened from it, and never
    /// on the local variables.
    pub(super) fn permits(&self, origin: &Origin, signal: &Signal) -> bool {
        let Origin::Connection(token) = origin else {
            return true;
        };
        let Some(link) = self.open_link(token) else {
            return false;
        };
        match signal {
            // Once, for its own connection.
            Signal::Enter { id, .. } => {
                *id == link.id && !self.levels.iter().any(|level| level.id == *id)
            }
            // The end of its own connection is for the shell which opened it to tell.
            Signal::Leave { id, .. } => *id != link.id && self.descends(*id, link.id),
            Signal::Unsupported { .. } => true,
            Signal::Env { .. } => false,
            Signal::Start { .. }
            | Signal::Duration { .. }
            | Signal::End { .. }
            | Signal::Cancel
            | Signal::Prompt { .. }
            | Signal::Stashed
            | Signal::Cwd { .. }
            | Signal::SshMode { .. } => self
                .levels
                .last()
                .is_some_and(|level| self.descends(level.id, link.id)),
        }
    }

    /// An `ssh-mode` sent with the token of `origin`: records the connection and queues
    /// the request. Ignored when `id` or `token` is already that of a connection, a
    /// repeated announce included.
    pub(super) fn request_mode(
        &mut self,
        origin: &Origin,
        id: u64,
        host: String,
        token: Option<String>,
    ) {
        let parent = match origin {
            Origin::Local => None,
            Origin::Connection(token) => match self.open_link(token) {
                Some(link) => Some(link.id),
                None => return,
            },
        };
        if let Some(token) = token {
            if self
                .links
                .iter()
                .any(|link| link.id == id || link.token == token)
            {
                return;
            }
            self.links.push(Link {
                id,
                token,
                parent,
                host: host.as_str().into(),
                closed: false,
            });
        } else if parent.is_some() {
            // Only a shell opened before connection tokens announces none.
            return;
        }
        self.ssh_events.push(SshEvent::ModeRequest { id, host });
    }

    /// Ends the connection `id` and those opened from it.
    fn close_links(&mut self, id: u64) {
        let mut ended = vec![id];
        // Parents come first.
        for link in &mut self.links {
            if link.id == id || link.parent.is_some_and(|parent| ended.contains(&parent)) {
                link.closed = true;
                ended.push(link.id);
            }
        }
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
    /// Their tokens are worth nothing anymore. No level closes for a connection that
    /// opened none.
    pub(super) fn leave<L: EventListener>(
        &mut self,
        term: &mut Term<L>,
        id: u64,
        status: Option<i32>,
        offset: u64,
        now: Instant,
    ) {
        self.close_links(id);
        let Some(depth) = self
            .levels
            .iter()
            .position(|level| self.descends(level.id, id))
        else {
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
