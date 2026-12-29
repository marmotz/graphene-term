//! What goes in the history, pure.

use std::path::Path;
use std::time::SystemTime;

use crate::config::HistoryConfig;
use crate::config::profiles::expand_home;
use crate::timeline::Status;

/// What the policy reads of a block which just finished.
#[derive(Debug, Clone, Copy)]
pub struct Candidate<'a> {
    pub status: Status,
    pub command: &'a str,
    /// Its end was read again from the journal of its pane.
    pub replayed: bool,
    /// The shell said when it started.
    pub timed: bool,
    /// The window knows the session token of the pane: a layout lost says neither it
    /// nor which commands were private.
    pub known_pane: bool,
}

/// Whether the block can be recorded at all: a command which ran. One replayed also needs
/// what tells that it is new, see [`replay_admitted`]. The settings of the user then
/// decide, see [`admitted`].
pub fn recordable(candidate: &Candidate<'_>) -> bool {
    let ran = matches!(
        candidate.status,
        Status::Success | Status::Failure(_) | Status::Unknown
    );
    ran && !candidate.command.trim().is_empty()
        && (!candidate.replayed || (candidate.timed && candidate.known_pane))
}

/// Whether a replayed command started at `started`, by the clock of its shell, can be
/// recorded: after the history was last turned on (`activated`) and last wholly erased
/// (`erased`), and not so long ago that it was purged (`expired`). Nothing tells without
/// the date of the activation.
pub fn replay_admitted(
    started: SystemTime,
    activated: Option<SystemTime>,
    erased: Option<SystemTime>,
    expired: SystemTime,
) -> bool {
    activated.is_some_and(|activated| started > activated)
        && erased.is_none_or(|erased| started > erased)
        && started > expired
}

/// Whether `rules` let a command be recorded: run here or on a listed host, outside the
/// excluded commands and directories. `host` is `user@host` for a remote shell, and
/// `home` what a leading `~` of an excluded directory stands for.
pub fn admitted(
    rules: &HistoryConfig,
    command: &str,
    directory: Option<&Path>,
    host: Option<&str>,
    home: Option<&Path>,
) -> bool {
    let listed = host.is_none_or(|host| rules.hosts.iter().any(|allowed| allowed == host));
    let command = command.trim();
    listed
        && !rules
            .exclude_commands
            .iter()
            .any(|pattern| matches(pattern, command))
        && !directory.is_some_and(|directory| {
            rules
                .exclude_directories
                .iter()
                .any(|excluded| directory.starts_with(expand_home(excluded, home)))
        })
}

/// Whether the whole of `text` matches `pattern`, where `*` stands for any text.
fn matches(pattern: &str, text: &str) -> bool {
    let mut parts = pattern.split('*');
    let first = parts.next().unwrap_or_default();
    let Some(mut rest) = text.strip_prefix(first) else {
        return false;
    };
    let Some(last) = parts.next_back() else {
        // No `*`: the pattern is the whole line.
        return rest.is_empty();
    };
    for part in parts {
        let Some(at) = rest.find(part) else {
            return false;
        };
        rest = &rest[at + part.len()..];
    }
    rest.ends_with(last)
}

#[cfg(test)]
mod tests;
