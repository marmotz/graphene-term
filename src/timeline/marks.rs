//! Command blocks from the standard OSC 133 marks, for a shell without the integration
//! (nushell, a shell of a container, one started by hand).
//!
//! Only the start and the end of a command are read, never the prompt, which themes
//! rewrite. The marks are not authenticated: such a block has no command line, no editor
//! and no history entry, only its cut, its status and the duration Graphene measured.
//!
//! Once a pane received a signal of the integration, a mark cuts only in a nesting: a
//! shell started by a running command of the integrated shell (`sudo -i`, `docker
//! exec`). The first start mark which follows output opens it, ending the block of that
//! command, and the `end` signal of the integrated shell closes it. The marks fish and
//! some prompt themes send for the integrated shell itself come before any output, so
//! they open nothing.
//!
//! The directory of OSC 7 is read where the marks cut: `/proc` only tells the one of
//! the shell Graphene started.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use alacritty_terminal::event::{EventListener, VoidListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::Term;
use alacritty_terminal::term::cell::Flags;

use crate::platform::opener;
use crate::terminal::links::is_local_host;
use crate::timeline::signals::{Mark, Signal};
use crate::timeline::{
    BlockId, Ending, PaneNotice, Phase, Status, Timeline, content_rows, copy_rows, detach,
    detach_header, empty_term,
};

/// The directory the shell of a pane told with OSC 7, shared so it is read without
/// locking the [`Timeline`].
#[derive(Debug, Clone, Default)]
pub struct MarkedDir(Arc<Mutex<Option<PathBuf>>>);

impl MarkedDir {
    pub fn get(&self) -> Option<PathBuf> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn set(&self, directory: Option<PathBuf>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = directory;
    }
}

/// What the marks of a pane do.
#[derive(Debug)]
pub(super) struct Marks {
    /// The `scrollback.standard_marks` setting.
    enabled: bool,
    /// A signal of the integration was received in the pane.
    integrated: bool,
    /// The nesting in the running command of the integrated shell.
    nested: Option<Nested>,
    /// The last directory accepted from OSC 7.
    directory: MarkedDir,
}

/// What is kept of the command of the integrated shell during a nesting.
#[derive(Debug)]
struct Nested {
    /// The marks still cut: cleared when they are turned off.
    open: bool,
    /// Its block, ended where the nesting started.
    block: BlockId,
    command: String,
    /// `None` when it started during a replay.
    started: Option<Instant>,
    /// Duration sent by the shell.
    duration: Option<Duration>,
    /// A trigger queued a notice for it.
    triggered: bool,
    /// Where it started: the blocks of the nesting get it, for the paths they show.
    directory: Option<PathBuf>,
    remote_output: bool,
}

impl Default for Marks {
    fn default() -> Self {
        Self {
            enabled: true,
            integrated: false,
            nested: None,
            directory: MarkedDir::default(),
        }
    }
}

impl Marks {
    /// The integration is active: from now on, it cuts the blocks of its shell.
    fn integrate(&mut self) {
        // Its marks told a directory nothing will update any more.
        if !self.integrated {
            self.directory.set(None);
        }
        self.integrated = true;
    }

    /// Drops the nesting, its command being over or out of reach, and the marked
    /// directory.
    pub(super) fn forget_nesting(&mut self) {
        self.nested = None;
        self.directory.set(None);
    }

    /// The directory of a local sub-shell, told by its integration.
    pub(super) fn tell_directory(&self, directory: PathBuf) {
        self.directory.set(Some(directory));
    }

    /// Whether a mark may start or end a command.
    fn cuts(&self) -> bool {
        !self.integrated || self.nested.as_ref().is_some_and(|nested| nested.open)
    }
}

impl Timeline {
    /// The directory told by OSC 7, following later changes.
    pub fn marked_dir(&self) -> MarkedDir {
        self.marks.directory.clone()
    }

    /// Whether the marks of the next bytes cut blocks (`scrollback.standard_marks`).
    /// A block already opened by a mark is still closed by the next end mark. An open
    /// nesting is closed: what follows is one block, up to the end of the command of
    /// the integrated shell.
    pub fn set_standard_marks(&mut self, enabled: bool) {
        self.marks.enabled = enabled;
        if !enabled {
            self.marks.directory.set(None);
        }
        if !enabled && let Some(nested) = self.marks.nested.as_mut().filter(|nested| nested.open) {
            nested.open = false;
            self.current.phase = Phase::Running;
        }
    }

    /// Applies `mark`, whose sequence ends at the absolute offset `offset`.
    pub(super) fn mark<L: EventListener>(
        &mut self,
        term: &mut Term<L>,
        mark: Mark,
        offset: u64,
        replayed: bool,
        now: Instant,
    ) {
        match (mark, self.current.phase) {
            (Mark::CommandStart, Phase::Prompt) if self.marks.enabled && self.marks.cuts() => {
                let header = detach_header(term, self.scrollback);
                self.start_block(header, String::new(), offset, replayed, now);
            }
            // A command of the integrated shell runs: another shell may run in it.
            (Mark::CommandStart, Phase::Running)
                if self.marks.enabled && self.marks.integrated && self.marks.nested.is_none() =>
            {
                self.nest(term, offset, replayed, now);
            }
            (Mark::CommandEnd { status }, Phase::Running) if self.marks.cuts() => {
                self.end_block(term, status, offset, replayed, now);
                self.inherit();
            }
            (Mark::Directory { host, path }, phase) => {
                self.marked_directory(&host, path, phase);
            }
            // A start while running, an end at the prompt (an empty command line).
            _ => {}
        }
    }

    /// Takes the directory of OSC 7, when it is one of this machine told where the
    /// marks cut.
    fn marked_directory(&mut self, host: &str, path: PathBuf, phase: Phase) {
        // On a connected host, an empty host name or `localhost` is not this machine.
        if !self.marks.enabled
            || !self.marks.cuts()
            || self.remote().is_some()
            || !is_local_host(host, opener::hostname().as_deref())
        {
            return;
        }
        match phase {
            Phase::Prompt => self.current.directory = Some(path.clone()),
            Phase::Running => self.current.end_directory = Some(path.clone()),
        }
        self.marks.directory.set(Some(path));
    }

    /// The first start mark of a shell run by the running command: its block ends with
    /// what was printed above the last line, which heads the first block of the nesting.
    /// Nothing without output, as for the marks of the integrated shell itself.
    fn nest<L: EventListener>(
        &mut self,
        term: &mut Term<L>,
        offset: u64,
        replayed: bool,
        now: Instant,
    ) {
        if content_rows(term.grid()) == 0 {
            return;
        }
        if !replayed {
            self.scan_output_triggers(term);
        }
        let Some((output, header)) = split_last_line(term, self.scrollback) else {
            return;
        };
        let current = &self.current;
        let nested = Nested {
            open: true,
            block: current.id,
            command: current.command.clone(),
            started: current.started.filter(|_| !current.replayed),
            duration: current.duration,
            triggered: current.triggered,
            directory: current.directory.clone(),
            remote_output: current.remote_output,
        };
        let (ran_from, shell_time) = (current.ran_from, current.shell_time);
        // The blocks of the nesting are no run of a watched command.
        if let Some(watch) = self.watch.as_mut() {
            watch.ended(Status::Unknown);
        }
        self.progress = None;
        self.finish(term, output, Status::Success, offset);
        self.record(ran_from, shell_time, None, Ending::signalled(replayed));
        self.evict();
        self.marks.nested = Some(nested);
        self.inherit();
        self.start_block(header, String::new(), offset, replayed, now);
    }

    /// Gives a new block what it takes from the outer command of a nesting, and the
    /// directory of OSC 7, which wins: not every shell repeats it at each prompt.
    fn inherit(&mut self) {
        if let Some(nested) = &self.marks.nested {
            self.current.directory = nested.directory.clone();
            self.current.remote_output = nested.remote_output;
        }
        if let Some(directory) = self.marks.directory.get() {
            self.current.directory = Some(directory);
        }
    }

    /// Notes that the integration sent `signal`, and applies what it does to the nesting
    /// it arrives in. Returns whether nothing else is to be done with it.
    pub(super) fn integration_signal<L: EventListener>(
        &mut self,
        term: &mut Term<L>,
        signal: &Signal,
        offset: u64,
        replayed: bool,
        now: Instant,
    ) -> bool {
        self.marks.integrate();
        let Some(nested) = self.marks.nested.as_mut() else {
            return false;
        };
        match signal {
            // Sent before the `end` of the outer command, about it.
            Signal::Duration { duration } => nested.duration = Some(*duration),
            Signal::Cwd { path } => {
                let id = nested.block;
                if let Some(block) = self.block_mut(id) {
                    block.end_directory = Some(PathBuf::from(path));
                }
                self.level_directory(path);
            }
            Signal::End { status } => self.end_nesting(term, *status, offset, replayed, now),
            // The `end` was missed: the integrated shell is back at its prompt.
            Signal::Prompt { .. } | Signal::Cancel => {
                self.close_nested_block(term, Status::Unknown, offset, replayed, now);
                self.marks.forget_nesting();
                return false;
            }
            // The same, but the grid may already hold the next command line.
            Signal::Time { .. } | Signal::Start { .. } => {
                if self.current.phase == Phase::Running {
                    self.close_nested_block(term, Status::Unknown, offset, replayed, now);
                }
                self.marks.forget_nesting();
                return false;
            }
            // The running block is cut as the one of any command which connects.
            Signal::Enter { .. } => {
                self.marks.forget_nesting();
                return false;
            }
            _ => return false,
        }
        true
    }

    /// The outer command ended with `status`, and the nesting with it.
    fn end_nesting<L: EventListener>(
        &mut self,
        term: &mut Term<L>,
        status: Option<i32>,
        offset: u64,
        replayed: bool,
        now: Instant,
    ) {
        let status = Status::from_signal(status);
        self.close_nested_block(term, status, offset, replayed, now);
        let Some(nested) = self.marks.nested.take() else {
            return;
        };
        self.marks.forget_nesting();
        let measured = nested
            .started
            .map(|started| now.saturating_duration_since(started));
        self.notices.push(PaneNotice::CommandFinished {
            command: nested.command,
            status,
            duration: nested.duration.or(measured).unwrap_or_default(),
            triggered: nested.triggered,
            unchanged: false,
        });
    }

    /// Closes the block of the nesting left open: a running command with `status`, a
    /// prompt as an empty command line, unless nothing is drawn.
    fn close_nested_block<L: EventListener>(
        &mut self,
        term: &mut Term<L>,
        status: Status,
        offset: u64,
        replayed: bool,
        now: Instant,
    ) {
        self.progress = None;
        match self.current.phase {
            Phase::Running => {
                self.current.duration = self.current.measured(now);
                if !replayed {
                    self.scan_output_triggers(term);
                }
                let output = detach(term, self.scrollback);
                self.finish(term, output, status, offset);
                self.evict();
            }
            Phase::Prompt if content_rows(term.grid()) > 0 => {
                self.finish_prompt(term, Status::Empty, offset);
            }
            Phase::Prompt => {}
        }
    }
}

/// Detaches the live grid of `term` in two: what is above its last logical line (the one
/// of the cursor, or the one before an empty line), and that line. `None` without such a
/// line.
fn split_last_line<L: EventListener>(
    term: &mut Term<L>,
    scrollback: usize,
) -> Option<(Term<VoidListener>, Term<VoidListener>)> {
    let grid = term.grid();
    let history = grid.history_size();
    let cursor = &grid.cursor;
    let on_text = cursor.point.column > Column(0) || cursor.input_needs_wrap;
    let last =
        (history + cursor.point.line.0.max(0) as usize).checked_sub(usize::from(!on_text))?;
    let last_column = grid.columns() - 1;
    let wraps = |row: usize| {
        grid[Line(row as i32 - history as i32)][Column(last_column)]
            .flags
            .contains(Flags::WRAPLINE)
    };
    let mut first = last;
    while first > 0 && wraps(first - 1) {
        first -= 1;
    }

    let frozen = detach(term, scrollback);
    let grid = frozen.grid();
    let mut end = first;
    while end > 0 && grid[Line(end as i32 - 1)].is_clear() {
        end -= 1;
    }
    let output = if end == 0 {
        empty_term(grid.columns())
    } else {
        copy_rows(grid, 0..end)
    };
    let header = copy_rows(grid, first..(last + 1).min(grid.screen_lines()));
    Some((output, header))
}

#[cfg(test)]
mod tests;
