//! Shells reached from the integrated one, through `ssh` or a sub-shell wrapper: the
//! levels of the timeline, and the signals that drive them.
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
//! The wrappers of `shell-integration/sub/`, which start a shell typed in an integrated
//! one (also through `sudo`, `su` or a container), announce it instead with
//!
//! ```text
//! ESC ] 6973 ; <token> ; shell-mode ; <id> ; <local | container> ; <name, base64> ; <shell token> ST
//! ```
//!
//! which asks nothing; `enter` and `leave` follow as for `ssh`. A `local` shell runs on
//! the machine of the shell which started it: its blocks keep that host, none on this
//! machine, and their paths stay clickable.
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
use crate::timeline::{BlockId, Phase, Status, Timeline, content_rows, detach};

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

/// What announcing a connection did.
enum Announced {
    Recorded,
    /// Its id or token is already recorded; `true` when both are, as when replayed.
    Known(bool),
    NoRoom,
}

/// Where the shell of a level runs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LevelKind {
    /// A host reached by `ssh`.
    #[default]
    Remote,
    /// The machine of the shell which started it.
    Local,
    /// A container: its files are not those of the machine which started it.
    Container,
}

/// A connection announced by `ssh-mode`, or a shell by `shell-mode`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    id: u64,
    /// The token given to the host.
    token: String,
    /// The connection it was opened from, `None` from the local shell.
    parent: Option<u64>,
    /// `user@host`, or the name of the shell of a sub-shell.
    host: String,
    /// The name typed for the host, without user nor port; `None` in the layouts and
    /// from the wrappers which predate it.
    #[serde(default)]
    alias: Option<String>,
    /// The command line which ran `ssh`, to reconnect; `None` when the shell sent none,
    /// when it is too long, and in the older layouts.
    #[serde(default)]
    command: Option<String>,
    #[serde(default)]
    kind: LevelKind,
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
            .field("kind", &self.kind)
            .field("home", &self.home)
            .field("closed", &self.closed)
            .finish_non_exhaustive()
    }
}

/// A shell the pane is in, above the one Graphene started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Level {
    /// The number of the connection, from its `enter` signal.
    pub id: u64,
    /// `user@host`, or the name of a sub-shell.
    pub host: Arc<str>,
    /// The name typed for the host, as announced by `ssh-mode`.
    pub alias: Option<Arc<str>>,
    pub kind: LevelKind,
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
        b"shell-mode" => Some(Signal::ShellMode {
            id: number(field()?)?,
            kind: match field()? {
                b"local" => LevelKind::Local,
                b"container" => LevelKind::Container,
                _ => return None,
            },
            name: host(field()?)?,
            token: connection_token(field()?)?,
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
    /// The remote shell the pane is in, the innermost one of nested connections, local
    /// sub-shells aside.
    pub fn remote(&self) -> Option<&Level> {
        self.levels
            .iter()
            .rfind(|level| level.kind != LevelKind::Local)
    }

    /// The host of the blocks drawn now, `None` on this machine.
    pub(super) fn block_host(&self) -> Option<Arc<str>> {
        self.remote().map(|level| level.host.clone())
    }

    /// The `user@host` of the connection `id`, or of the one it was opened from for a
    /// local sub-shell; `None` on this machine.
    fn effective_host(&self, id: u64) -> Option<Arc<str>> {
        let mut link = self.link(id)?;
        while link.kind == LevelKind::Local {
            link = self.link(link.parent?)?;
        }
        Some(link.host.as_str().into())
    }

    /// The directory told by the integration of the innermost shell: it is also that of
    /// the local sub-shells' enclosing host, for the title.
    pub(super) fn level_directory(&mut self, path: &str) {
        for level in self.levels.iter_mut().rev() {
            path.clone_into(&mut level.cwd);
            if level.kind != LevelKind::Local {
                return;
            }
        }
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
            .filter(move |link| link.kind != LevelKind::Local && link.host == host)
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

    /// Where the shell of the connection `id` runs.
    pub(super) fn link_kind(&self, id: u64) -> LevelKind {
        self.link(id).map(|link| link.kind).unwrap_or_default()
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
            | Signal::SshMode { .. }
            | Signal::ShellMode { .. } => self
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
            from: link.parent.and_then(|parent| self.effective_host(parent)),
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
        let Some(parent) = self.parent_of(origin) else {
            return;
        };
        if let Some(token) = token {
            match self.open_link_for(id, token, parent, host.clone(), LevelKind::Remote) {
                Announced::Recorded => {
                    self.withdraw_reconnects();
                    self.current.connection = Some(id);
                    let command = Some(self.current.command.clone())
                        .filter(|command| !command.is_empty() && command.len() <= MAX_COMMAND_LEN);
                    if let Some(link) = self.links.last_mut() {
                        link.alias = alias;
                        link.command = command;
                    }
                }
                // The block of a connection already recorded, replayed.
                Announced::Known(replayed) => {
                    if replayed {
                        self.current.connection = Some(id);
                        self.withdraw_reconnects();
                    }
                    return;
                }
                // Even without room to record it: `ssh` runs all the same.
                Announced::NoRoom => {
                    self.withdraw_reconnects();
                    return;
                }
            }
        } else if parent.is_some() {
            // Only a shell opened before connection tokens announces none.
            return;
        } else {
            self.current.remote_output = true;
            self.withdraw_reconnects();
        }
        let from = parent.and_then(|parent| self.effective_host(parent));
        self.ssh_events
            .push(SshEvent::ModeRequest { id, host, from });
    }

    /// A `shell-mode` sent with the token of `origin`: records the sub-shell, which may
    /// then enter. Ignored like an `ssh-mode`.
    pub(super) fn announce_shell(
        &mut self,
        origin: &Origin,
        id: u64,
        kind: LevelKind,
        name: String,
        token: String,
    ) {
        if let Some(parent) = self.parent_of(origin) {
            self.open_link_for(id, token, parent, name, kind);
        }
    }

    /// The connection the shell of `origin` is in, `Some(None)` for the local one;
    /// `None` for a token without an open connection.
    fn parent_of(&self, origin: &Origin) -> Option<Option<u64>> {
        match origin {
            Origin::Local => Some(None),
            Origin::Connection(token) => self.open_link(token).map(|link| Some(link.id)),
        }
    }

    /// Records the connection `id`, which is given `token`, and marks the current block
    /// when what it shows is from elsewhere.
    fn open_link_for(
        &mut self,
        id: u64,
        token: String,
        parent: Option<u64>,
        host: String,
        kind: LevelKind,
    ) -> Announced {
        let elsewhere = kind != LevelKind::Local;
        let mut taken = self
            .links
            .iter()
            .filter(|link| link.id == id || link.token == token)
            .peekable();
        if taken.peek().is_some() {
            let replayed = taken.any(|link| link.id == id && link.token == token);
            self.current.remote_output |= elsewhere && replayed;
            return Announced::Known(replayed);
        }
        self.current.remote_output |= elsewhere;
        if self.links.len() >= MAX_LINKS && !self.forget_link() {
            return Announced::NoRoom;
        }
        self.links.push(Link {
            id,
            token,
            parent,
            host,
            alias: None,
            command: None,
            kind,
            home: None,
            closed: false,
        });
        Announced::Recorded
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
            self.current.host = self.block_host();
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
                kind: link.kind,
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
        self.current.host = self.block_host();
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
        let sub_shell = self.levels[depth].kind != LevelKind::Remote;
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
        } else if !sub_shell || self.current.editing || content_rows(term.grid()) > 0 {
            let status = match status {
                Some(SSH_FAILED) if !sub_shell => Status::Failure(SSH_FAILED),
                _ => Status::Empty,
            };
            self.finish_prompt(term, status, offset);
        } else {
            // Its last command ended before it exited, as fish tells for `exit`:
            // nothing is left to close.
            self.current.host = self.block_host();
        }
        if let Some(block) = self.block_mut(closed) {
            block.reconnect = reconnect;
        }
    }
}

#[cfg(test)]
mod tests;
