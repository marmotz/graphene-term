//! A command line Graphene runs for the user (the **Execute** button of the assistant,
//! running a block again), leaving what is typed at the prompt (pure).
//!
//! The command is not sent at once: the shell is first asked to put the typed line
//! aside, and the command goes only when it answers `stashed`. A shell which does not
//! answer (a binding removed, a continuation line) gets nothing to run. zsh and fish put
//! the line back by themselves at the next prompt; bash asks for it with
//! `prompt;restore`, answered once readline reads.
//!
//! To run the command in another directory, the empty line first receives the path of
//! that directory, then the sequence asking the shell to go there for one command. The
//! command goes once it answers `entered;ok`; on `entered;fail` nothing runs and the
//! line is asked back. The shell comes back by itself at the next prompt.

use std::time::{Duration, Instant};

/// How long the shell has to answer: past it, a late answer runs nothing.
const ANSWER_DELAY: Duration = Duration::from_secs(2);

/// What to write to the PTY next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineAction {
    /// Paste this directory and have the shell go there.
    Enter(String),
    /// Paste this command and run it.
    Run(String),
    /// Have the line put aside put back.
    Restore,
}

#[derive(Debug, Clone)]
struct Command {
    text: String,
    /// Where it runs, `None` for the directory of the prompt.
    directory: Option<String>,
}

/// The answer the command waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Stashed,
    Entered,
}

#[derive(Debug, Default)]
pub struct LineRun {
    /// The command waiting for an answer of the shell, and since when.
    waiting: Option<(Command, Step, Instant)>,
    /// What an answer released.
    ready: Option<LineAction>,
    /// [`Self::ready`] holds a paste which must not be typed as keys: it waits for the
    /// line editor to read again. fish turns bracketed paste off while a binding runs.
    ready_needs_reading: bool,
    /// The shell asked for its line back, or a directory could not be entered.
    restore: bool,
    /// The directory the shell could not go to, until the user is told.
    failed: Option<String>,
}

impl LineRun {
    /// Keeps `command`, to run in `directory` (`None`: where the prompt is), until the
    /// shell answers. Returns `false`, keeping nothing, while another one still waits.
    pub fn request(&mut self, command: String, directory: Option<String>, now: Instant) -> bool {
        if self.is_waiting(now) || self.ready.is_some() {
            return false;
        }
        let command = Command {
            text: command,
            directory,
        };
        self.waiting = Some((command, Step::Stashed, now));
        true
    }

    /// Whether nothing waits nor is left to write: a new command can be requested
    /// without crossing the one before.
    pub fn is_idle(&self, now: Instant) -> bool {
        !self.is_waiting(now) && self.ready.is_none() && !self.restore
    }

    fn is_waiting(&self, now: Instant) -> bool {
        self.waiting
            .as_ref()
            .is_some_and(|(.., since)| now.saturating_duration_since(*since) < ANSWER_DELAY)
    }

    /// The command waiting for the answer of `step`, in time. A late or unexpected
    /// answer drops what waited.
    fn answered(&mut self, step: Step, now: Instant) -> Option<Command> {
        let in_time = self.is_waiting(now);
        self.waiting
            .take()
            .filter(|(_, expected, _)| in_time && *expected == step)
            .map(|(command, ..)| command)
    }

    /// The `stashed` signal.
    pub fn stashed(&mut self, now: Instant) {
        let Some(command) = self.answered(Step::Stashed, now) else {
            return;
        };
        self.ready_needs_reading = command.directory.is_some();
        if let Some(directory) = command.directory.clone() {
            self.ready = Some(LineAction::Enter(directory));
            self.waiting = Some((command, Step::Entered, now));
        } else {
            self.ready = Some(LineAction::Run(command.text));
        }
    }

    /// The `entered` signal.
    pub fn entered(&mut self, ok: bool, now: Instant) {
        let Some(command) = self.answered(Step::Entered, now) else {
            return;
        };
        if ok {
            self.ready = Some(LineAction::Run(command.text));
        } else {
            self.failed = command.directory;
            self.restore = true;
        }
    }

    /// The directory the shell could not go to since the last call.
    pub fn take_failure(&mut self) -> Option<String> {
        self.failed.take()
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
        if self.ready.is_some() {
            return self.ready.take_if(|_| reading || !self.ready_needs_reading);
        }
        (reading && std::mem::take(&mut self.restore)).then_some(LineAction::Restore)
    }
}

#[cfg(test)]
mod tests;
