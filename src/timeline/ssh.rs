//! Remote sessions opened through `ssh`: the levels of the timeline, and the signals
//! that drive them.
//!
//! The `ssh` wrapper and the script it runs on the remote host send
//! ([`crate::timeline::signals`]):
//!
//! ```text
//! ESC ] 6973 ; <token> ; ssh-mode ; <id> ; <user@host, base64> ; <connection token> ; <alias, base64> ST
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
//!
//! The window layout keeps the connections of a pane ([`Link`]): the output replayed on
//! a reattach may start after their `ssh-mode` and `enter`, and the levels are then
//! rebuilt from them ([`Timeline::restore_links`]).

use std::fmt;
use std::time::Instant;

use std::sync::Arc;

use alacritty_terminal::event::EventListener;
use alacritty_terminal::term::Term;
use serde::{Deserialize, Serialize};

use crate::timeline::signals::{Origin, Signal, decode_base64};
use crate::timeline::{BlockId, Phase, Status, Timeline, detach};

/// Longest directory carried by a `cwd` signal, in bytes (`PATH_MAX` on Linux); a
/// longer one is ignored.
pub(super) const MAX_DIRECTORY_LEN: usize = 4096;

/// Length of a connection token: 16 random bytes, in hexadecimal.
const TOKEN_LEN: usize = 32;

/// Longest reason of an `unsupported` signal kept, in characters.
pub(super) const MAX_REASON_LEN: usize = 64;

/// Longest `user@host`, or alias, kept, in characters.
pub(super) const MAX_HOST_LEN: usize = 512;

/// Most connections recorded for a pane: a host announces as many as it wants, and they
/// are all saved in the window layout.
pub(super) const MAX_LINKS: usize = 64;

/// Longest command line kept to reconnect, in bytes; a longer one is not cut, which
/// would run another command, but left out.
pub(super) const MAX_COMMAND_LEN: usize = 4096;

/// The exit status of `ssh` when the connection failed or dropped.
const SSH_FAILED: i32 = 255;

/// The offer to run again the `ssh` of a connection which failed or dropped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reconnect {
    /// The command line which ran `ssh`.
    pub command: String,
    /// `user@host` of the shell it was typed in, `None` for the local one.
    pub from: Option<Arc<str>>,
}

/// A connection announced by `ssh-mode`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    id: u64,
    /// The token given to the host.
    token: String,
    /// The connection it was opened from, `None` from the local shell.
    parent: Option<u64>,
    /// `user@host`.
    host: String,
    /// The name typed for the host, without user nor port; `None` in the layouts and
    /// from the wrappers which predate it.
    #[serde(default)]
    alias: Option<String>,
    /// The command line which ran `ssh`, to reconnect; `None` when the shell sent none,
    /// when it is too long, and in the older layouts.
    #[serde(default)]
    command: Option<String>,
    /// The home directory on the host, from `enter`; `None` before it.
    home: Option<String>,
    /// Ended by a `leave`: its token is worth nothing anymore.
    closed: bool,
}

/// Without the token nor the command line, which must not reach the logs.
impl fmt::Debug for Link {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Link")
            .field("id", &self.id)
            .field("parent", &self.parent)
            .field("host", &self.host)
            .field("alias", &self.alias)
            .field("home", &self.home)
            .field("closed", &self.closed)
            .finish_non_exhaustive()
    }
}

/// A remote shell the pane is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Level {
    /// The number of the connection, from its `enter` signal.
    pub id: u64,
    /// `user@host`.
    pub host: Arc<str>,
    /// The name typed for the host, as announced by `ssh-mode`.
    pub alias: Option<Arc<str>>,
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
    /// `from` is the `user@host` of the connection asking, `None` for the local shell.
    ModeRequest {
        id: u64,
        host: String,
        from: Option<Arc<str>>,
    },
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
            // The integration does not depend on it: an invalid one is left out.
            alias: field().and_then(host),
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
/// control or invisible characters.
fn reason(field: &[u8]) -> Option<String> {
    let reason = text(field)?;
    Some(
        reason
            .chars()
            .filter(|&c| !c.is_control() && !is_invisible(c))
            .take(MAX_REASON_LEN)
            .collect(),
    )
}

/// Whether `c` draws nothing, or changes the order of what surrounds it (the bidirectional
/// controls): a name carrying one could read as another.
fn is_invisible(c: char) -> bool {
    matches!(
        c,
        '\u{ad}'
            | '\u{34f}'
            | '\u{61c}'
            | '\u{115f}'..='\u{1160}'
            | '\u{17b4}'..='\u{17b5}'
            | '\u{180b}'..='\u{180f}'
            | '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{3164}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}'
            | '\u{ffa0}'
            | '\u{fff0}'..='\u{fffb}'
            | '\u{e0000}'..='\u{e0fff}'
    )
}

fn number<T: std::str::FromStr>(field: &[u8]) -> Option<T> {
    std::str::from_utf8(field).ok()?.parse().ok()
}

fn text(field: &[u8]) -> Option<String> {
    decode_base64(field).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// A `user@host` field: never empty, drawn as it is and saved with the connection, so
/// bounded and without control or invisible characters.
fn host(field: &[u8]) -> Option<String> {
    let mut host = text(field)?;
    host.retain(|c| !c.is_control() && !is_invisible(c));
    if let Some((end, _)) = host.char_indices().nth(MAX_HOST_LEN) {
        host.truncate(end);
    }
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

    /// The home directories the connections to `host`, a `user@host`, entered, the ended
    /// ones included.
    pub fn remote_homes<'a>(&'a self, host: &'a str) -> impl Iterator<Item = &'a str> {
        self.links
            .iter()
            .filter(move |link| link.host == host)
            .filter_map(|link| link.home.as_deref())
    }

    /// The connection whose token is `token`, unless it ended.
    fn open_link(&self, token: &str) -> Option<&Link> {
        self.links
            .iter()
            .find(|link| !link.closed && link.token == token)
    }

    fn link(&self, id: u64) -> Option<&Link> {
        self.links.iter().find(|link| link.id == id)
    }

    /// The `user@host` of the connection `id`, as announced by `ssh-mode`.
    pub(super) fn link_host(&self, id: u64) -> Option<Arc<str>> {
        self.link(id).map(|link| link.host.as_str().into())
    }

    /// The name typed for the host of the connection `id`, as announced by `ssh-mode`.
    pub(super) fn link_alias(&self, id: u64) -> Option<Arc<str>> {
        self.link(id)?.alias.as_deref().map(Into::into)
    }

    /// The `user@host` of the open connection whose token is `token`.
    pub(super) fn token_host(&self, token: &str) -> Option<Arc<str>> {
        self.open_link(token).map(|link| link.host.as_str().into())
    }

    /// Whether the connection `id` is `ancestor`, or was opened from it.
    fn descends(&self, mut id: u64, ancestor: u64) -> bool {
        // A parent is always recorded before its children: no cycle.
        while id != ancestor {
            let Some(parent) = self.link(id).and_then(|link| link.parent) else {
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
            Signal::Time { .. }
            | Signal::Start { .. }
            | Signal::Duration { .. }
            | Signal::End { .. }
            | Signal::Cancel
            | Signal::Prompt { .. }
            | Signal::Stashed
            | Signal::Entered { .. }
            | Signal::Cwd { .. }
            | Signal::SshMode { .. } => self
                .levels
                .last()
                .is_some_and(|level| self.descends(level.id, link.id)),
        }
    }

    /// The offer to reconnect the connection `id`, which ended with `status`.
    pub(super) fn reconnect_offer(&self, id: u64, status: Option<i32>) -> Option<Reconnect> {
        if status != Some(SSH_FAILED) {
            return None;
        }
        let link = self.link(id)?;
        Some(Reconnect {
            command: link.command.clone()?,
            from: link.parent.and_then(|parent| self.link_host(parent)),
        })
    }

    /// The last finished block offering to reconnect, and its offer: the only one with
    /// the button.
    pub fn offered_reconnect(&self) -> Option<(BlockId, &Reconnect)> {
        self.blocks
            .iter()
            .rev()
            .find_map(|block| Some((block.id, block.reconnect.as_ref()?)))
    }

    /// A new connection is announced: the earlier ones are not to be reconnected.
    fn withdraw_reconnects(&mut self) {
        for block in &mut self.blocks {
            block.reconnect = None;
        }
    }

    /// An `ssh-mode` sent with the token of `origin`: records the connection and the
    /// command line running it, marks the current block as running it and showing remote
    /// output, withdraws the earlier offers to reconnect and queues the request. Ignored
    /// when `id` or `token` is already that of a connection; a repeated announce, as
    /// replayed, only marks the block and withdraws the offers.
    pub(super) fn request_mode(
        &mut self,
        origin: &Origin,
        id: u64,
        host: String,
        token: Option<String>,
        alias: Option<String>,
    ) {
        let parent = match origin {
            Origin::Local => None,
            Origin::Connection(token) => match self.open_link(token) {
                Some(link) => Some(link.id),
                None => return,
            },
        };
        if let Some(token) = token {
            let mut taken = self
                .links
                .iter()
                .filter(|link| link.id == id || link.token == token)
                .peekable();
            if taken.peek().is_some() {
                // The block of a connection already recorded, replayed.
                if taken.any(|link| link.id == id && link.token == token) {
                    self.current.remote_output = true;
                    self.current.connection = Some(id);
                    self.withdraw_reconnects();
                }
                return;
            }
            // Even without room to record it: `ssh` runs all the same.
            self.current.remote_output = true;
            self.withdraw_reconnects();
            if self.links.len() >= MAX_LINKS && !self.forget_link() {
                return;
            }
            self.current.connection = Some(id);
            let command = Some(self.current.command.clone())
                .filter(|command| !command.is_empty() && command.len() <= MAX_COMMAND_LEN);
            self.links.push(Link {
                id,
                token,
                parent,
                host: host.clone(),
                alias,
                command,
                home: None,
                closed: false,
            });
        } else if parent.is_some() {
            // Only a shell opened before connection tokens announces none.
            return;
        } else {
            self.current.remote_output = true;
            self.withdraw_reconnects();
        }
        let from = parent.and_then(|parent| self.link_host(parent));
        self.ssh_events
            .push(SshEvent::ModeRequest { id, host, from });
    }

    /// Drops the oldest ended connection which no other one was opened from, to make
    /// room for a new one. `false` when there is none.
    fn forget_link(&mut self) -> bool {
        let ended = |link: &Link| {
            link.closed
                || self
                    .restored_closed
                    .as_ref()
                    .is_some_and(|closed| closed.contains(&link.id))
        };
        let unused = self.links.iter().position(|link| {
            ended(link)
                && !self.levels.iter().any(|level| level.id == link.id)
                && !self.links.iter().any(|child| child.parent == Some(link.id))
        });
        unused.map(|index| self.links.remove(index)).is_some()
    }

    /// The connections of the pane, for the window layout.
    pub fn saved_links(&self) -> Vec<Link> {
        let mut links = self.links.clone();
        // A replay holds the ended ones open until it is over.
        if let Some(closed) = &self.restored_closed {
            for link in &mut links {
                link.closed |= closed.contains(&link.id);
            }
        }
        links
    }

    /// Gives back the connections saved by [`Timeline::saved_links`], before the replay
    /// of the pane's output, which may start after their `ssh-mode` and `enter`. All are
    /// open until the replay ends ([`Timeline::set_replaying`]), for it may hold the
    /// output of those which ended since.
    pub fn restore_links(&mut self, links: Vec<Link>) {
        let closed = links.iter().filter(|link| link.closed);
        self.restored_closed = Some(closed.map(|link| link.id).collect());
        self.links = links;
        for link in &mut self.links {
            link.closed = false;
        }
    }

    /// Ends a replayed range the server kept apart: its remote shells say nothing about
    /// what follows.
    pub fn end_kept_range(&mut self) {
        self.levels.clear();
        // Even for the block opened where the range ends.
        self.current.host = None;
    }

    /// Ends the replay of the restored connections: those which had ended are closed
    /// again, and the pane is back in the remote shell of the last one still open.
    pub(super) fn end_restore(&mut self) {
        let Some(closed) = self.restored_closed.take() else {
            return;
        };
        for id in closed {
            self.close_links(id);
        }
        let gone = self
            .levels
            .iter()
            .position(|level| self.link(level.id).is_some_and(|link| link.closed));
        if let Some(depth) = gone {
            self.levels.truncate(depth);
            self.current.host = self.levels.last().map(|level| level.host.clone());
        }
        let entered = self
            .links
            .iter()
            .rfind(|link| !link.closed && link.home.is_some());
        if let Some(id) = entered.map(|link| link.id) {
            self.rebuild_levels(id);
        }
    }

    /// While the restored connections are replayed, opens again the levels `signal`
    /// comes from, whose `enter` may be before the start of the replay.
    pub(super) fn rebuild_for(&mut self, origin: &Origin, signal: &Signal) {
        if self.restored_closed.is_none() {
            return;
        }
        let signer = match origin {
            Origin::Local => None,
            Origin::Connection(token) => match self.open_link(token) {
                Some(link) => Some((link.id, link.parent)),
                None => return,
            },
        };
        let id = match (signal, signer) {
            // Its own level is what it opens.
            (Signal::Enter { id, .. }, Some((own, parent))) if *id == own => parent,
            (Signal::Leave { id, .. }, None) => Some(*id),
            (Signal::Leave { id, .. }, Some((own, _))) => {
                (*id != own && self.descends(*id, own)).then_some(*id)
            }
            // Sent without a level.
            (Signal::Unsupported { .. } | Signal::Env { .. } | Signal::Enter { .. }, _) => None,
            (_, signer) => signer.map(|(own, _)| own),
        };
        if let Some(id) = id {
            self.rebuild_levels(id);
        }
    }

    /// Opens the levels of the connection `id` and of those it was opened from, unless
    /// one of them ended or never entered.
    fn rebuild_levels(&mut self, id: u64) {
        if self.levels.iter().any(|level| level.id == id) {
            return;
        }
        let mut chain = Vec::new();
        let mut next = Some(id);
        while let Some(id) = next {
            let Some(link) = self.link(id).filter(|link| !link.closed) else {
                return;
            };
            let Some(home) = &link.home else {
                return;
            };
            chain.push(Level {
                id,
                host: link.host.as_str().into(),
                alias: link.alias.as_deref().map(Into::into),
                home: home.clone(),
                cwd: String::new(),
            });
            next = link.parent;
        }
        chain.reverse();
        let common = self
            .levels
            .iter()
            .zip(&chain)
            .take_while(|(open, wanted)| open.id == wanted.id)
            .count();
        self.levels.truncate(common);
        self.levels.extend(chain.drain(common..));
        // The current block is drawn by that shell.
        self.current.host = self.levels.last().map(|level| level.host.clone());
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
    /// Returns whether a block was finished, the one of the local or remote command
    /// which connected: the caller evicts once done with it.
    pub(super) fn enter<L: EventListener>(
        &mut self,
        term: &mut Term<L>,
        level: Level,
        offset: u64,
    ) -> bool {
        if self.current.phase != Phase::Running {
            return false;
        }
        if let Some(link) = self.links.iter_mut().find(|link| link.id == level.id) {
            link.home = Some(level.home.clone()).filter(|home| home.len() <= MAX_DIRECTORY_LEN);
        }
        self.levels.push(level);
        self.progress = None;
        let output = detach(term, self.scrollback);
        self.finish(term, output, Status::Success, offset);
        true
    }

    /// The connection `id` ended with `status`: its level closes, with the levels
    /// opened inside it, whose own `leave` is lost when the outer connection drops.
    /// Their tokens are worth nothing anymore. No level closes for a connection that
    /// opened none. A failed or dropped one leaves the offer to reconnect on the block
    /// it closes, which also keeps the message of `ssh` at the prompt.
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
        let reconnect = self.reconnect_offer(id, status);
        let closed = self.current.id;
        // A nesting on that host is over, its running block ending below.
        self.marks.forget_nesting();
        if self.current.phase == Phase::Running {
            // The remote shell exited without its `end`: only Graphene timed it.
            self.current.duration = self.current.duration.or_else(|| self.current.measured(now));
            let output = detach(term, self.scrollback);
            self.finish(term, output, Status::from_signal(status), offset);
            self.evict();
        } else {
            let status = match status {
                Some(SSH_FAILED) => Status::Failure(SSH_FAILED),
                _ => Status::Empty,
            };
            self.finish_prompt(term, status, offset);
        }
        if let Some(block) = self.block_mut(closed) {
            block.reconnect = reconnect;
        }
    }
}

#[cfg(test)]
mod tests;
