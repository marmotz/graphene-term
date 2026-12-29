//! What goes in the history, pure.

use crate::timeline::Status;

/// What the policy reads of a block which just finished.
#[derive(Debug, Clone, Copy)]
pub struct Candidate<'a> {
    pub status: Status,
    pub command: &'a str,
    /// `user@host` of a remote shell, `None` for a local one.
    pub host: Option<&'a str>,
    /// Its end was read again from the journal of its pane.
    pub replayed: bool,
}

/// Whether the block is recorded: a local command which ran while its window watched.
pub fn recordable(candidate: &Candidate<'_>) -> bool {
    let ran = matches!(
        candidate.status,
        Status::Success | Status::Failure(_) | Status::Unknown
    );
    ran && !candidate.command.trim().is_empty() && candidate.host.is_none() && !candidate.replayed
}

#[cfg(test)]
mod tests;
