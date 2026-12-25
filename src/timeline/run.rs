//! A command line Graphene runs for the user (the **Execute** button of the assistant),
//! leaving what is typed at the prompt (pure).
//!
//! The command is not sent at once: the shell is first asked to put the typed line
//! aside, and the command goes only when it answers `stashed`. A shell which does not
//! answer (a binding removed, a continuation line) gets nothing to run. zsh and fish put
//! the line back by themselves at the next prompt; bash asks for it with
//! `prompt;restore`, answered once readline reads.

use std::time::{Duration, Instant};

/// How long the shell has to answer: past it, a late answer runs nothing.
const ANSWER_DELAY: Duration = Duration::from_secs(2);

/// What to write to the PTY next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineAction {
    /// Paste this command and run it.
    Run(String),
    /// Have the line put aside put back.
    Restore,
}

#[derive(Debug, Default)]
pub struct LineRun {
    /// The command waiting for `stashed`, and since when.
    waiting: Option<(String, Instant)>,
    /// `stashed` came for it.
    ready: Option<String>,
    /// The shell asked for its line back.
    restore: bool,
}

impl LineRun {
    /// Keeps `command` until the shell answers. Returns `false`, keeping nothing, while
    /// another one still waits.
    pub fn request(&mut self, command: String, now: Instant) -> bool {
        if self.is_waiting(now) || self.ready.is_some() {
            return false;
        }
        self.waiting = Some((command, now));
        true
    }

    fn is_waiting(&self, now: Instant) -> bool {
        self.waiting
            .as_ref()
            .is_some_and(|(_, since)| now.saturating_duration_since(*since) < ANSWER_DELAY)
    }

    /// The `stashed` signal.
    pub fn stashed(&mut self, now: Instant) {
        if self.is_waiting(now) {
            self.ready = self.waiting.take().map(|(command, _)| command);
        }
        self.waiting = None;
    }

    /// A new command line, or a command: what waited is for a line which is gone.
    /// `restore`: the shell asks for its line back.
    pub fn new_line(&mut self, restore: bool) {
        self.waiting = None;
        self.ready = None;
        self.restore = restore;
    }

    /// What can be written now. `reading`: the line editor turned bracketed paste on.
    pub fn take(&mut self, reading: bool) -> Option<LineAction> {
        if let Some(command) = self.ready.take() {
            return Some(LineAction::Run(command));
        }
        (reading && std::mem::take(&mut self.restore)).then_some(LineAction::Restore)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_runs_only_once_the_shell_has_put_the_line_aside() {
        let now = Instant::now();
        let mut run = LineRun::default();
        assert!(run.request("ls".to_owned(), now));
        assert!(!run.request("rm".to_owned(), now), "one at a time");
        assert_eq!(run.take(true), None);
        run.stashed(now);
        assert_eq!(run.take(false), Some(LineAction::Run("ls".to_owned())));
        assert_eq!(run.take(true), None);
    }

    #[test]
    fn a_late_or_unasked_answer_runs_nothing() {
        let now = Instant::now();
        let mut run = LineRun::default();
        run.stashed(now);
        assert_eq!(run.take(true), None);
        run.request("ls".to_owned(), now);
        run.stashed(now + ANSWER_DELAY);
        assert_eq!(run.take(true), None);
        // An unanswered request does not block the next one.
        run.request("ls".to_owned(), now);
        assert!(run.request("pwd".to_owned(), now + ANSWER_DELAY));
        run.new_line(false);
        run.stashed(now + ANSWER_DELAY);
        assert_eq!(run.take(true), None, "the line it was for is gone");
    }

    #[test]
    fn the_line_is_asked_back_once_the_line_editor_reads() {
        let mut run = LineRun::default();
        run.new_line(true);
        assert_eq!(run.take(false), None);
        assert_eq!(run.take(true), Some(LineAction::Restore));
        assert_eq!(run.take(true), None);
    }
}
