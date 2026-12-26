//! Command blocks as a timeline: finished blocks, each frozen in a terminal of its own,
//! and the current block, whose content lives in the session's grid.
//!
//! The shell hooks send `start` when a command starts and `end` when it ends, preceded
//! by its `duration` ([`crate::timeline::signals`]). On `start`, the live grid (prompt and typed command) is
//! detached into the current block's header; on `end`, the live grid (the command's
//! output) is detached into its output and the block joins the finished ones. Each
//! detach hands the session a fresh grid, so a command can only ever redraw its own
//! block. Without signals nothing is detached: the current block keeps growing.

pub mod block_actions;
pub mod block_selection;
pub mod bookmarks;
pub mod export;
pub mod fold_animation;
pub mod pane_text;
pub mod run;
pub mod shell_integration;
pub mod signals;
pub mod ssh;
pub mod structured;
pub mod triggers;
pub mod view;

use std::collections::{HashMap, HashSet, VecDeque};
use std::mem;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use alacritty_terminal::event::{EventListener, VoidListener};
use alacritty_terminal::grid::{Dimensions, Grid};
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::cell::Cell;
use alacritty_terminal::term::{Config, Term, TermMode};
use alacritty_terminal::vte::ansi::Color;

use crate::search::selection::clean_copied_text;
use crate::terminal::progress::Progress;
use crate::timeline::bookmarks::Bookmark;
use crate::timeline::signals::{Chunk, EnvName, Notice, Signal};
use crate::timeline::ssh::{Level, SshEvent};
use crate::timeline::structured::copy::{self, Extract, Job, ViewMenu};
use crate::timeline::structured::live::LiveScan;
use crate::timeline::structured::{Detection, Format, Structured, StructuredView};
use crate::timeline::triggers::{TriggerId, Triggers};
use crate::timeline::view::RowSource;

/// Identifier of a command block, increasing with time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlockId(pub u64);

/// How a finished command ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Exited with 0.
    Success,
    /// Exited with this non-zero code.
    Failure(i32),
    /// The `end` signal carried no status.
    Unknown,
    /// The command line was abandoned (Ctrl+C) before running: the block holds the
    /// prompt and what was typed, with no output.
    Cancelled,
    /// The command line was empty: the block holds the prompt alone, with no output.
    Empty,
    /// The command of the current block still runs. Never the status of a finished
    /// block: only shown by its card.
    Running,
}

impl Status {
    fn from_signal(status: Option<i32>) -> Self {
        match status {
            Some(0) => Status::Success,
            Some(code) => Status::Failure(code),
            None => Status::Unknown,
        }
    }
}

/// What the current block holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// The shell draws its prompt and the user types: the live grid is the header.
    Prompt,
    /// The command runs: the header is frozen, the live grid is the output.
    Running,
}

/// A finished block.
pub struct Block {
    pub id: BlockId,
    /// Prompt and typed command, frozen at `start`.
    pub header: Term<VoidListener>,
    /// The command's output, frozen at `end`.
    pub output: Term<VoidListener>,
    /// The command line from the `start` signal, empty when the hook sent none.
    pub command: String,
    /// Directory the command ran in (`cwd` signal), on `host` for a remote block.
    /// `None` without the signal: no shell integration, or a shell started before it.
    pub directory: Option<PathBuf>,
    /// Directory the command left the shell in, when it differs from `directory`
    /// (`cwd` signal sent before `end`).
    pub end_directory: Option<PathBuf>,
    pub status: Status,
    /// How long the command ran: as measured by the shell, else by Graphene. `None`
    /// when no command ran, or when it started during a replay and the shell gave no
    /// duration.
    pub duration: Option<Duration>,
    pub folded: bool,
    /// Output rows hidden below, 0 = bottom.
    pub scroll: usize,
    /// Set by a screen clear: the view shows this block at its top.
    pub pin_top: bool,
    /// Absolute offset in the pane's output of the end of the signal that opened the
    /// block: replaying the output from there gives this block back, and the ones
    /// after it.
    pub opened: u64,
    /// Absolute offset in the pane's output of the end of the signal that closed the
    /// block: the output of the block ends there.
    pub closed: u64,
    /// `None` without a bookmark.
    pub bookmark: Option<Bookmark>,
    /// `user@host` of the remote shell the block was run in, `None` for a local one.
    pub host: Option<Arc<str>>,
    /// Structured data found in the output.
    pub structured: Structured,
}

impl Block {
    /// Number of frozen rows the block holds.
    pub fn rows(&self) -> usize {
        self.header.screen_lines() + self.output.screen_lines()
    }

    /// Whether the command printed nothing.
    pub fn output_is_empty(&self) -> bool {
        content_rows(self.output.grid()) == 0
    }

    /// Reflows the header and the output for `columns` when they were frozen with other
    /// columns. Called when the block is used, never on every block at once.
    pub fn reflow(&mut self, columns: usize) {
        reflow(&mut self.header, columns);
        reflow(&mut self.output, columns);
    }
}

/// The block whose content is in the live grid.
pub struct Current {
    pub id: BlockId,
    pub phase: Phase,
    /// Prompt and typed command, frozen once the command runs.
    pub header: Option<Term<VoidListener>>,
    pub command: String,
    /// The last directory received at the prompt, see [`Block::directory`].
    pub directory: Option<PathBuf>,
    /// See [`Block::end_directory`].
    pub end_directory: Option<PathBuf>,
    pub folded: bool,
    /// Output rows hidden below, 0 = bottom.
    pub scroll: usize,
    /// Set by a screen clear: the view shows this block at its top.
    pub pin_top: bool,
    /// The shell sent `prompt` for this block: its line editor reads the command line,
    /// with Graphene's editor key bindings. Never set without the shell integration.
    pub editing: bool,
    /// Where the cursor stood when `prompt` came, just before the prompt is drawn: the
    /// line counted from the top of the live history (so it stays on its text while the
    /// screen scrolls) and the column.
    prompt_start: Option<(usize, Column)>,
    /// The shell indents the lines after the first one of the command by the width of
    /// the prompt (`prompt;indented`, fish): those blanks are drawn, not typed.
    prompt_indented: bool,
    /// The script of the shell puts the typed line aside on demand (`prompt;run`): a
    /// command can be run without it (see [`run`]).
    pub runnable: bool,
    /// When the command started (`start` signal). `None` at the prompt.
    started: Option<Instant>,
    /// The command started during a replay: `started` says nothing about it.
    replayed: bool,
    /// Duration sent by the shell (`duration` signal).
    duration: Option<Duration>,
    /// Absolute offset in the pane's output where the block opened (see
    /// [`Block::opened`]).
    pub opened: u64,
    /// See [`Block::bookmark`].
    pub bookmark: Option<Bookmark>,
    /// See [`Block::host`].
    pub host: Option<Arc<str>>,
    /// See [`Block::structured`].
    pub structured: Structured,
    /// Analysis of the output while the command runs.
    live_scan: LiveScan,
    /// The triggers whose actions already happened in this block: each acts once per
    /// command.
    fired: HashSet<TriggerId>,
    /// A trigger queued a notice for this command.
    triggered: bool,
}

impl Current {
    fn new(id: BlockId, opened: u64) -> Self {
        Current {
            id,
            phase: Phase::Prompt,
            header: None,
            command: String::new(),
            directory: None,
            end_directory: None,
            folded: false,
            scroll: 0,
            pin_top: false,
            editing: false,
            prompt_start: None,
            prompt_indented: false,
            runnable: false,
            started: None,
            replayed: false,
            duration: None,
            opened,
            bookmark: None,
            host: None,
            structured: Structured::default(),
            live_scan: LiveScan::default(),
            fired: HashSet::new(),
            triggered: false,
        }
    }

    /// Time since the command started, as seen live: `None` at the prompt or when it
    /// started during a replay.
    fn measured(&self, now: Instant) -> Option<Duration> {
        self.started
            .filter(|_| !self.replayed)
            .map(|started| now.saturating_duration_since(started))
    }

    /// Whether the shell indents the next lines of the command by the width of the
    /// prompt (see [`Current::prompt_indented`]).
    pub fn prompt_indented(&self) -> bool {
        self.prompt_indented
    }

    /// Point of the live grid `term` where the current prompt starts, the start of the
    /// live history when it is gone (history cleared, reflow). `None` before `prompt`.
    pub fn prompt_start<L>(&self, term: &Term<L>) -> Option<Point> {
        let (line, column) = self.prompt_start?;
        let grid = term.grid();
        let history = grid.history_size() as i32;
        let last = grid.screen_lines() as i32 - 1;
        let line = (line as i32 - history).clamp(-history, last);
        let column = column.min(Column(grid.columns() - 1));
        Some(Point::new(Line(line), column))
    }
}

/// Something in a pane that may deserve a desktop notification, queued by the PTY
/// thread for the UI thread to decide on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaneNotice {
    /// A program asked for a notification (OSC 9 or OSC 777).
    Program(Notice),
    /// A command run through the shell integration ended. Always queued: the UI thread
    /// applies the configured duration threshold.
    CommandFinished {
        /// The command line from the `start` signal, empty when the hook sent none.
        command: String,
        /// [`Status::Success`], [`Status::Failure`] or [`Status::Unknown`].
        status: Status,
        /// Duration sent by the shell, else time between the `start` and `end`
        /// signals.
        duration: Duration,
        /// A trigger of this command asked for a notification: its own says more.
        triggered: bool,
    },
    /// The output of the running command matched a trigger asking for a notification.
    Trigger {
        /// Name of the trigger.
        name: String,
        /// The logical line of the match, trimmed and shortened.
        line: String,
    },
}

/// The last variables received from the local shell. `None` until the shell sends one,
/// empty when it is unset there.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShellEnv {
    pub path: Option<String>,
    pub visual: Option<String>,
    pub editor: Option<String>,
}

/// The parts of a block its structured view acts on.
struct ViewSlot<'a> {
    structured: &'a mut Structured,
    folded: &'a mut bool,
    scroll: &'a mut usize,
}

/// The blocks of a session.
pub struct Timeline {
    /// Finished blocks, oldest first.
    blocks: VecDeque<Block>,
    current: Current,
    next_id: u64,
    /// View offset from the bottom of the timeline, in half lines.
    pub scroll: usize,
    /// Cap on the frozen rows, and history size of the live grid.
    scrollback: usize,
    /// Signals received on the alternate screen, applied once it is left, each with
    /// the offset of its end and whether it was replayed.
    pending: Vec<(Signal, u64, bool)>,
    /// The bytes being applied are a replay of the pane's output.
    replaying: bool,
    /// Absolute offset in the pane's output of the end of the bytes being applied: the
    /// end of a signal they hold (see [`crate::terminal::pty::OutputReader`]).
    offset: u64,
    /// [`Timeline::tail`], once blocks were evicted and until it is taken (see
    /// [`Timeline::take_trim`]).
    trim: Option<u64>,
    /// The greatest [`Block::closed`] of the evicted blocks: everything after it is
    /// continuous.
    tail: u64,
    /// Number of evictions, so that the view knows blocks may be gone from anywhere.
    evictions: u64,
    /// Bookmarks to give back to the blocks of a replay, by the offset they opened at.
    restoring: HashMap<u64, Bookmark>,
    /// The ranges of [`Timeline::take_keep`] may have changed since it was last taken.
    keep_changed: bool,
    /// Notices not yet collected by the UI thread, oldest first.
    notices: Vec<PaneNotice>,
    /// The remote shells the pane is in, outermost first.
    levels: Vec<Level>,
    /// See [`Timeline::shell_env`].
    env: ShellEnv,
    /// Events of the remote sessions not yet collected by the UI thread, oldest first.
    ssh_events: Vec<SshEvent>,
    /// The OSC 9;4 progress last reported by a program; cleared when the command
    /// ends. Read by the UI thread, which also drops it once expired.
    pub progress: Option<Progress>,
    /// See [`Timeline::set_filter_label`].
    filter_label: String,
    /// See [`Timeline::set_triggers`].
    triggers: Triggers,
    /// The command Graphene runs for the user, and the typed line to put back.
    pub line_run: run::LineRun,
}

impl Timeline {
    /// An empty timeline whose frozen rows are capped at `scrollback`, the history size
    /// of the session's terminal.
    pub fn new(scrollback: usize) -> Self {
        Timeline {
            line_run: run::LineRun::default(),
            blocks: VecDeque::new(),
            current: Current::new(BlockId(0), 0),
            next_id: 1,
            scroll: 0,
            scrollback,
            pending: Vec::new(),
            replaying: false,
            offset: 0,
            trim: None,
            tail: 0,
            evictions: 0,
            restoring: HashMap::new(),
            keep_changed: false,
            notices: Vec::new(),
            levels: Vec::new(),
            env: ShellEnv::default(),
            ssh_events: Vec::new(),
            progress: None,
            filter_label: String::new(),
            triggers: Triggers::default(),
        }
    }

    /// The `PATH`, `VISUAL` and `EDITOR` of the local shell.
    pub fn shell_env(&self) -> &ShellEnv {
        &self.env
    }

    /// Takes the next bytes for the ones at the absolute offset `offset` of the pane's
    /// output: a replay of the output from there. When output is missing before it, the
    /// current block and the remote shells start afresh.
    pub fn start_at(&mut self, offset: u64) {
        self.offset = offset;
        if offset != self.current.opened {
            self.current = Current::new(self.current.id, offset);
            self.levels.clear();
            self.pending.clear();
        }
        self.tail = self.tail.max(offset);
        if let Some(bookmark) = self.restoring.get(&offset) {
            self.current.bookmark = Some(bookmark.clone());
        }
    }

    /// Closes as cancelled the block still open at the end of a replayed range, at the
    /// absolute offset `end`: a command line abandoned whose `cancel` could not be
    /// replayed, or a command whose end is missing. Does nothing when a block closed
    /// there.
    pub fn close_unfinished<L: EventListener>(&mut self, term: &mut Term<L>, end: u64) {
        if self.current.opened >= end {
            return;
        }
        self.progress = None;
        match self.current.phase {
            Phase::Prompt => self.finish_prompt(term, Status::Cancelled, end),
            Phase::Running => {
                let output = detach(term, self.scrollback);
                self.finish(term, output, Status::Cancelled, end);
                self.evict();
            }
        }
    }

    /// Sets the absolute offset of the end of the bytes about to be applied, which is
    /// the end of any signal they hold.
    pub fn set_offset(&mut self, offset: u64) {
        self.offset = offset;
    }

    /// Says whether the bytes about to be applied are a replay of past output, whose
    /// commands cannot be timed.
    pub fn set_replaying(&mut self, replaying: bool) {
        self.replaying = replaying;
        if !replaying {
            self.restoring.clear();
            self.keep_changed = true;
        }
    }

    /// Whether a replay is in progress (see [`Timeline::set_replaying`]).
    pub fn is_replaying(&self) -> bool {
        self.replaying
    }

    /// The offset from which the output must be kept to give back the unbroken end of
    /// the timeline, once blocks were evicted since the last call. Bookmarked blocks
    /// older than it are not covered.
    pub fn take_trim(&mut self) -> Option<u64> {
        self.trim.take()
    }

    /// Folds the blocks, finished or current, that opened at one of `offsets`: the
    /// folds of a window detached then reattached, whose blocks were replayed.
    pub fn fold_opened(&mut self, offsets: &[u64]) {
        for block in &mut self.blocks {
            if offsets.contains(&block.opened) {
                block.folded = true;
            }
        }
        if offsets.contains(&self.current.opened) {
            self.current.folded = true;
        }
    }

    /// The offsets of the blocks folded, finished or current (see
    /// [`Timeline::fold_opened`]).
    pub fn folded_offsets(&self) -> Vec<u64> {
        self.blocks
            .iter()
            .filter(|block| block.folded)
            .map(|block| block.opened)
            .chain(self.current.folded.then_some(self.current.opened))
            .collect()
    }

    /// Number of evictions so far, see [`view::follow`].
    pub fn evictions(&self) -> u64 {
        self.evictions
    }

    /// Takes the notices queued since the last call, oldest first.
    pub fn take_notices(&mut self) -> Vec<PaneNotice> {
        mem::take(&mut self.notices)
    }

    /// Finished blocks, oldest first.
    pub fn blocks(&self) -> &VecDeque<Block> {
        &self.blocks
    }

    pub fn block(&self, id: BlockId) -> Option<&Block> {
        self.blocks.iter().find(|block| block.id == id)
    }

    /// Whether `id` is a block of this timeline: a finished block or the current one.
    pub fn contains(&self, id: BlockId) -> bool {
        id == self.current.id || self.block(id).is_some()
    }

    pub fn block_mut(&mut self, id: BlockId) -> Option<&mut Block> {
        self.blocks.iter_mut().find(|block| block.id == id)
    }

    pub fn current(&self) -> &Current {
        &self.current
    }

    pub fn current_mut(&mut self) -> &mut Current {
        &mut self.current
    }

    /// Every frozen terminal, top to bottom: each finished block's header, output and
    /// open structured view, then the current block's header. Each comes with the view
    /// source it belongs to.
    pub fn frozen(&self) -> impl Iterator<Item = (RowSource, &Term<VoidListener>)> {
        let current = &self.current;
        self.blocks
            .iter()
            .flat_map(|block| {
                let view = block
                    .structured
                    .view
                    .as_ref()
                    .map(|view| (RowSource::Structured(block.id), &view.grid));
                [
                    (RowSource::Header(block.id), &block.header),
                    (RowSource::Output(block.id), &block.output),
                ]
                .into_iter()
                .chain(view)
            })
            .chain(
                current
                    .header
                    .iter()
                    .map(|header| (RowSource::Header(current.id), header)),
            )
            .chain(
                current
                    .structured
                    .view
                    .as_ref()
                    .map(|view| (RowSource::Structured(current.id), &view.grid)),
            )
    }

    /// Mutable [`Timeline::frozen`].
    pub fn frozen_mut(&mut self) -> impl Iterator<Item = (RowSource, &mut Term<VoidListener>)> {
        let current = &mut self.current;
        self.blocks
            .iter_mut()
            .flat_map(|block| {
                let view = block
                    .structured
                    .view
                    .as_mut()
                    .map(|view| (RowSource::Structured(block.id), &mut view.grid));
                [
                    (RowSource::Header(block.id), &mut block.header),
                    (RowSource::Output(block.id), &mut block.output),
                ]
                .into_iter()
                .chain(view)
            })
            .chain(
                current
                    .header
                    .iter_mut()
                    .map(|header| (RowSource::Header(current.id), header)),
            )
            .chain(
                current
                    .structured
                    .view
                    .as_mut()
                    .map(|view| (RowSource::Structured(current.id), &mut view.grid)),
            )
    }

    /// The structured data state of block `id`, finished or current.
    pub fn structured(&self, id: BlockId) -> Option<&Structured> {
        if id == self.current.id {
            return Some(&self.current.structured);
        }
        self.block(id).map(|block| &block.structured)
    }

    /// The parts of block `id` its structured view acts on.
    fn view_slot(&mut self, id: BlockId) -> Option<ViewSlot<'_>> {
        if id == self.current.id {
            let current = &mut self.current;
            return Some(ViewSlot {
                structured: &mut current.structured,
                folded: &mut current.folded,
                scroll: &mut current.scroll,
            });
        }
        let block = self.blocks.iter_mut().find(|block| block.id == id)?;
        Some(ViewSlot {
            structured: &mut block.structured,
            folded: &mut block.folded,
            scroll: &mut block.scroll,
        })
    }

    /// Opens the structured view of block `id`, `columns` wide, or closes it. Returns
    /// whether it did: not without a format found. An opened view unfolds its block and
    /// shows its top.
    pub fn toggle_structured(&mut self, id: BlockId, columns: usize) -> bool {
        let label = self.filter_label.clone();
        let Some(slot) = self.view_slot(id) else {
            return false;
        };
        if slot.structured.view.take().is_some() {
            *slot.scroll = 0;
            return true;
        }
        let Detection::Found(format, data, _) = &slot.structured.detection else {
            return false;
        };
        slot.structured.view = Some(StructuredView::open(
            *format,
            Arc::clone(data),
            columns,
            &label,
        ));
        *slot.folded = false;
        // Clamped to the top by the view.
        *slot.scroll = usize::MAX;
        true
    }

    /// Changes the open view of block `id` with `change`, then draws it again, `columns`
    /// wide. The row under the pointer of a scrolled block stays put. Returns what
    /// `change` returned, `None` without an open view.
    pub fn change_view<R>(
        &mut self,
        id: BlockId,
        columns: usize,
        change: impl FnOnce(&mut StructuredView) -> R,
    ) -> Option<R> {
        let slot = self.view_slot(id)?;
        let view = slot.structured.view.as_mut()?;
        let before = view.grid.screen_lines();
        let changed = change(view);
        view.refresh(columns);
        let grown = view.grid.screen_lines() as isize - before as isize;
        *slot.scroll = slot.scroll.saturating_add_signed(grown);
        Some(changed)
    }

    /// The open view of block `id`, when it shows: not folded.
    pub fn shown_view(&self, id: BlockId) -> Option<&StructuredView> {
        if self.is_folded(id) {
            return None;
        }
        self.structured(id)?.view.as_ref()
    }

    /// The output of the running command to analyze, when it is time to, with the format
    /// already found in it. Only its complete lines, those above the cursor, are read.
    pub fn queue_live<L>(
        &mut self,
        live: &Term<L>,
        now: Instant,
    ) -> Option<(BlockId, String, Option<Format>)> {
        if self.current.phase != Phase::Running
            || live.mode().contains(TermMode::ALT_SCREEN)
            || !self.current.live_scan.ready(now)
        {
            return None;
        }
        let first = view::live_part(self, live).0;
        let last = live.grid().cursor.point.line - 1;
        let text = if last < first {
            String::new()
        } else {
            clean_copied_text(&live.bounds_to_string(
                Point::new(first, Column(0)),
                Point::new(last, live.last_column()),
            ))
        };
        let text = self.current.live_scan.send(text, now)?;
        let known = match &self.current.structured.detection {
            Detection::Found(format, ..) => Some(*format),
            _ => None,
        };
        Some((self.current.id, text, known))
    }

    /// When [`Self::queue_live`] is to be asked again, for output that arrived too soon.
    pub fn live_due(&self) -> Option<Instant> {
        self.current.live_scan.due()
    }

    /// Stores what was found in the running command `id`, ignored once it ended. A
    /// format found stays, with its last data, when the output no longer reads as it.
    /// An open view is drawn again, `columns` wide. Returns whether it was.
    pub fn set_live_detection(
        &mut self,
        id: BlockId,
        detection: Detection,
        columns: usize,
    ) -> bool {
        let current = &mut self.current;
        if current.id != id {
            return false;
        }
        current.live_scan.answered();
        let Detection::Found(_, data, _) = &detection else {
            return false;
        };
        let data = Arc::clone(data);
        if let Detection::Found(_, old, _) = &current.structured.detection
            && *old == data
        {
            return false;
        }
        current.structured.detection = detection;
        current.live_scan.keep();
        let Some(view) = current.structured.view.as_mut() else {
            return false;
        };
        let before = view.grid.screen_lines();
        view.redraw(&data, columns, &self.filter_label);
        // A scrolled block keeps its rows in place; one at its bottom follows.
        if current.scroll > 0 {
            let grown = view.grid.screen_lines() as isize - before as isize;
            current.scroll = current.scroll.saturating_add_signed(grown);
        }
        true
    }

    /// The entries the menu of the shown view of block `id` offers on the cell `column`
    /// of its line `line`.
    pub fn view_menu(&self, id: BlockId, line: usize, column: usize) -> Option<ViewMenu> {
        let view = self.shown_view(id)?;
        let spot = copy::spot(view.data(), &view.rows, line, column);
        Some(copy::menu(view.data(), &view.state, spot))
    }

    /// What copying `what` from the shown view of block `id` takes.
    pub fn view_copy(&self, id: BlockId, what: Extract) -> Option<Job> {
        let view = self.shown_view(id)?;
        let text = if id == self.current.id {
            self.current.live_scan.analyzed().to_owned()
        } else {
            block_actions::text(self, id, block_actions::Part::Output)?
        };
        Some(Job {
            data: Arc::clone(view.data()),
            state: view.state.clone(),
            format: view.format,
            text,
            what,
        })
    }

    /// The label of the filter line of the views, in the language of the window.
    pub fn set_filter_label(&mut self, label: &str) {
        if self.filter_label != label {
            label.clone_into(&mut self.filter_label);
        }
    }

    /// The block shown at the top of the view after a screen clear, if any.
    pub fn pinned(&self) -> Option<BlockId> {
        if self.current.pin_top {
            return Some(self.current.id);
        }
        self.blocks
            .iter()
            .rev()
            .find(|block| block.pin_top)
            .map(|block| block.id)
    }

    /// Frozen rows held by the finished blocks and the current header.
    pub fn frozen_rows(&self) -> usize {
        self.blocks.iter().map(Block::rows).sum::<usize>()
            + self
                .current
                .header
                .as_ref()
                .map_or(0, |header| header.screen_lines())
    }

    /// Whether block `id` is folded.
    pub fn is_folded(&self, id: BlockId) -> bool {
        if id == self.current.id {
            return self.current.folded;
        }
        self.block(id).is_some_and(|block| block.folded)
    }

    /// Folds block `id` when it is unfolded, unfolds it otherwise.
    pub fn toggle_fold(&mut self, id: BlockId) {
        if id == self.current.id {
            self.current.folded = !self.current.folded;
        } else if let Some(block) = self.block_mut(id) {
            block.folded = !block.folded;
        }
    }

    /// Folds the blocks `ids` when any of them is unfolded, otherwise unfolds them.
    pub fn toggle_fold_blocks(&mut self, ids: &[BlockId]) {
        let fold = ids.iter().any(|id| !self.is_folded(*id));
        for &id in ids {
            if self.is_folded(id) != fold {
                self.toggle_fold(id);
            }
        }
    }

    /// The outputs to analyze among the blocks `ids`: those of the finished blocks
    /// never sent yet, marked as queued. An empty output has no format.
    pub fn queue_detection(
        &mut self,
        ids: impl IntoIterator<Item = BlockId>,
    ) -> Vec<(BlockId, String)> {
        let mut queued = Vec::new();
        for id in ids {
            let pending = self
                .block(id)
                .is_some_and(|block| block.structured.detection == Detection::Pending);
            if !pending {
                continue;
            }
            let text = block_actions::text(self, id, block_actions::Part::Output);
            let detection = match text {
                Some(text) => {
                    queued.push((id, text));
                    Detection::Queued
                }
                None => Detection::None,
            };
            self.set_detection(id, detection);
        }
        queued
    }

    /// Stores the detection of the finished block `id`, ignored when it was evicted. A
    /// view left open by the running command closes when the whole output is not of its
    /// format.
    pub fn set_detection(&mut self, id: BlockId, detection: Detection) {
        let Some(block) = self.block_mut(id) else {
            return;
        };
        let other = block
            .structured
            .view
            .as_ref()
            .is_some_and(|view| match &detection {
                Detection::Found(format, ..) => *format != view.format,
                Detection::None => true,
                Detection::Pending | Detection::Queued => false,
            });
        if other {
            block.structured.view = None;
            block.scroll = 0;
        }
        block.structured.detection = detection;
    }

    /// Reflows block `id` (or the current header) when it was frozen with other columns
    /// than `columns`. Returns whether it changed.
    pub fn reflow(&mut self, id: BlockId, columns: usize) -> bool {
        if let Some(block) = self.blocks.iter_mut().find(|block| block.id == id) {
            let mut stale = block.header.columns() != columns || block.output.columns() != columns;
            block.reflow(columns);
            if let Detection::Found(_, data, _) = &block.structured.detection
                && let Some(view) = block.structured.view.as_mut()
            {
                stale |= view.redraw(data, columns, &self.filter_label);
            }
            return stale;
        }
        if self.current.id != id {
            return false;
        }
        let mut stale = false;
        if let Some(header) = self.current.header.as_mut()
            && header.columns() != columns
        {
            reflow(header, columns);
            stale = true;
        }
        let structured = &mut self.current.structured;
        if let Detection::Found(_, data, _) = &structured.detection
            && let Some(view) = structured.view.as_mut()
        {
            stale |= view.redraw(data, columns, &self.filter_label);
        }
        stale
    }

    /// Folds every finished block when any of them is unfolded, otherwise unfolds them
    /// all.
    pub fn toggle_fold_all(&mut self) {
        let fold = self.blocks.iter().any(|block| !block.folded);
        for block in &mut self.blocks {
            block.folded = fold;
        }
    }

    /// Applies a chunk of the PTY stream to `term`, the session's terminal. `Bytes`
    /// must be passed after the parser handled them: they only release the signals
    /// held while the alternate screen was active. Notifications are queued at once,
    /// even on the alternate screen. `now` is the time the chunk is applied, used to
    /// measure how long commands run.
    pub fn apply<L: EventListener>(&mut self, term: &mut Term<L>, chunk: Chunk<'_>, now: Instant) {
        let alt = term.mode().contains(TermMode::ALT_SCREEN);
        if !alt && !self.pending.is_empty() {
            for (signal, offset, replayed) in mem::take(&mut self.pending) {
                self.signal(term, signal, offset, replayed, now);
            }
        }
        match chunk {
            Chunk::Bytes(_) => self.current.live_scan.bytes_arrived(),
            Chunk::Signal(signal) if alt => {
                self.pending.push((signal, self.offset, self.replaying));
            }
            Chunk::Signal(signal) => {
                self.signal(term, signal, self.offset, self.replaying, now);
            }
            Chunk::Clear if alt => {}
            Chunk::Clear => self.clear(term),
            Chunk::Notify(notice) => self.notices.push(PaneNotice::Program(notice)),
            // Shown at once, even on the alternate screen: full-screen programs report
            // progress too.
            Chunk::Progress(report) => {
                self.progress = Progress::apply(self.progress, report, now);
            }
            // Keyboard requests, handled by the PTY thread.
            Chunk::ModifyOtherKeys(_) | Chunk::ModifyOtherKeysQuery => {}
        }
    }

    /// Applies `signal`, whose sequence ends at the absolute offset `offset`.
    fn signal<L: EventListener>(
        &mut self,
        term: &mut Term<L>,
        signal: Signal,
        offset: u64,
        replayed: bool,
        now: Instant,
    ) {
        match (signal, self.current.phase) {
            (Signal::Start { command }, Phase::Prompt) => {
                self.line_run.new_line(false);
                self.current.header = Some(detach_header(term, self.scrollback));
                self.current.command = command;
                self.current.phase = Phase::Running;
                self.current.editing = false;
                self.current.started = Some(now);
                self.current.replayed = replayed;
            }
            (Signal::Duration { duration }, Phase::Running) => {
                self.current.duration = Some(duration);
            }
            (Signal::End { status }, Phase::Running) => {
                let status = Status::from_signal(status);
                // The notice of a replayed command is dropped: zero is never shown.
                let duration = self.current.duration.or_else(|| self.current.measured(now));
                self.current.duration = duration;
                self.progress = None;
                // The lines that reached the history between two reads.
                if !replayed {
                    self.scan_output_triggers(term);
                }
                self.notices.push(PaneNotice::CommandFinished {
                    command: self.current.command.clone(),
                    status,
                    duration: duration.unwrap_or_default(),
                    triggered: self.current.triggered,
                });
                let output = detach(term, self.scrollback);
                let block = self.finish(term, output, status, offset);
                // A `clear` command: its block is empty, the next prompt goes on top.
                if block.pin_top && block.output_is_empty() {
                    block.pin_top = false;
                    self.current.pin_top = true;
                }
                self.evict();
            }
            (Signal::Cancel, Phase::Prompt) if self.current.editing => {
                self.finish_prompt(term, Status::Cancelled, offset);
            }
            (Signal::Stashed, Phase::Prompt) if !replayed => self.line_run.stashed(now),
            (
                Signal::Prompt {
                    indented,
                    run,
                    restore,
                },
                Phase::Prompt,
            ) => {
                // A replayed request was answered by the window which saw it live.
                self.line_run.new_line(restore && !replayed);
                // A new prompt with no command run since the last one: the command line
                // was empty.
                if self.current.editing {
                    self.finish_prompt(term, Status::Empty, offset);
                }
                let grid = term.grid();
                let cursor = grid.cursor.point;
                let line = (grid.history_size() as i32 + cursor.line.0).max(0) as usize;
                self.current.editing = true;
                self.current.runnable = run;
                self.current.prompt_start = Some((line, cursor.column));
                self.current.prompt_indented = indented;
            }
            (Signal::Enter { id, host, home }, _) => {
                let level = Level {
                    id,
                    host: host.into(),
                    home,
                    cwd: String::new(),
                };
                self.enter(term, level, offset);
            }
            (Signal::Leave { id, status }, _) => self.leave(term, id, status, offset, now),
            (Signal::Cwd { path }, phase) => {
                // While a command runs, the directory stays the one it started in: a
                // `cwd` then says where the command left the shell.
                let directory = Some(PathBuf::from(&path));
                match phase {
                    Phase::Prompt => self.current.directory = directory,
                    Phase::Running => self.current.end_directory = directory,
                }
                if let Some(level) = self.levels.last_mut() {
                    level.cwd = path;
                }
            }
            // The variables of a remote shell say nothing about local files.
            (Signal::Env { name, value }, _) if self.levels.is_empty() => {
                let slot = match name {
                    EnvName::Path => &mut self.env.path,
                    EnvName::Visual => &mut self.env.visual,
                    EnvName::Editor => &mut self.env.editor,
                };
                *slot = Some(value);
            }
            (Signal::SshMode { id, host }, _) => {
                self.ssh_events.push(SshEvent::ModeRequest { id, host });
            }
            (Signal::Unsupported { host, reason }, _) => {
                self.ssh_events.push(SshEvent::Unsupported { host, reason });
            }
            // A start while running (missed end), an end or a cancel at the prompt, a
            // prompt while running: ignored.
            _ => {}
        }
    }

    /// Turns the prompt drawn for the current block, and the line typed so far, into a
    /// finished block with no output.
    /// The next block opens at `offset`, the end of the signal.
    fn finish_prompt<L: EventListener>(&mut self, term: &mut Term<L>, status: Status, offset: u64) {
        self.current.header = Some(detach_header(term, self.scrollback));
        let output = empty_term(term.columns());
        self.finish(term, output, status, offset);
        self.evict();
    }

    /// Turns the current block into a finished one with `output` and `status`, and
    /// starts the next current block, opened at `offset`. Returns the finished block.
    fn finish<L: EventListener>(
        &mut self,
        term: &Term<L>,
        output: Term<VoidListener>,
        status: Status,
        offset: u64,
    ) -> &mut Block {
        let id = BlockId(self.next_id);
        self.next_id += 1;
        let mut next = Current::new(id, offset);
        next.host = self.levels.last().map(|level| level.host.clone());
        next.bookmark = self.restoring.get(&offset).cloned();
        let current = mem::replace(&mut self.current, next);
        let header = current.header.unwrap_or_else(|| empty_term(term.columns()));
        // The frozen output is analyzed anew.
        let mut structured = current.structured;
        structured.detection = Detection::Pending;
        self.keep_changed |= current.bookmark.is_some();
        let index = self.blocks.len();
        self.blocks.push_back(Block {
            id: current.id,
            header,
            output,
            command: current.command,
            directory: current.directory,
            end_directory: current.end_directory,
            status,
            duration: current.duration,
            folded: current.folded,
            scroll: current.scroll,
            pin_top: current.pin_top,
            opened: current.opened,
            closed: offset,
            bookmark: current.bookmark,
            host: current.host,
            structured,
        });
        &mut self.blocks[index]
    }

    /// A screen clear on the main screen: what was on screen before is dropped from the
    /// live grid and the current block is shown at the top of the view.
    fn clear<L: EventListener>(&mut self, term: &mut Term<L>) {
        term.grid_mut().clear_history();
        // The prompt is redrawn at the top of the cleared screen.
        if self.current.prompt_start.is_some() {
            self.current.prompt_start = Some((0, Column(0)));
        }
        for block in &mut self.blocks {
            block.pin_top = false;
        }
        self.current.pin_top = true;
    }

    /// Changes the cap of the frozen rows, from a reloaded configuration: the oldest
    /// blocks are dropped at once when it is lowered.
    pub fn set_scrollback(&mut self, scrollback: usize) {
        self.scrollback = scrollback;
        self.evict();
    }

    /// The triggers looked for in the output, as of the last load of `triggers.toml`. Each
    /// timeline has its copy: searching needs it mutable.
    pub fn set_triggers(&mut self, triggers: Triggers) {
        self.triggers = triggers;
    }

    /// Changes each time the triggers do, to draw the panes again.
    pub fn triggers_generation(&self) -> u64 {
        self.triggers.generation()
    }

    /// Drops the oldest blocks, whole, under two independent caps equal to the
    /// scrollback: one on the rows of the blocks without a bookmark (the current header
    /// included), one on the rows of the bookmarked blocks, of which the newest is
    /// always kept. The output before [`Timeline::tail`] is no longer needed as a whole:
    /// that offset waits in [`Timeline::take_trim`].
    fn evict(&mut self) {
        let marked = |block: &&Block| block.bookmark.is_some();
        let mut marked_rows: usize = self.blocks.iter().filter(marked).map(Block::rows).sum();
        let mut marked_count = self.blocks.iter().filter(marked).count();
        let mut plain_rows = self.frozen_rows() - marked_rows;
        let mut evicted = false;
        let mut index = 0;
        while index < self.blocks.len() {
            let block = &self.blocks[index];
            let rows = block.rows();
            let over = if block.bookmark.is_some() {
                marked_rows > self.scrollback && marked_count > 1
            } else {
                plain_rows > self.scrollback
            };
            if !over {
                index += 1;
                continue;
            }
            if block.bookmark.is_some() {
                marked_rows -= rows;
                marked_count -= 1;
            } else {
                plain_rows -= rows;
            }
            self.tail = self.tail.max(block.closed);
            self.blocks.remove(index);
            evicted = true;
        }
        if evicted {
            self.evictions += 1;
            self.keep_changed = true;
            self.trim = Some(self.tail);
        }
    }
}

/// Number of rows holding content in `grid`: the history, then the screen down to the
/// last non-blank row or the row where the cursor stands past the first column.
pub fn content_rows(grid: &Grid<Cell>) -> usize {
    let history = grid.history_size();
    let cursor = grid.cursor.point;
    let cursor_holds_text = cursor.column > Column(0) || grid.cursor.input_needs_wrap;
    let last = (0..grid.screen_lines()).rev().find(|&line| {
        let line = Line(line as i32);
        (cursor_holds_text && cursor.line == line) || !grid[line].is_clear()
    });
    history + last.map_or(0, |line| line + 1)
}

/// Moves the live grid of `term` into a terminal sized to its content rows, and gives
/// `term` a fresh grid of the same size whose cursor keeps the colors and charsets of
/// the old one, at the origin.
pub fn detach<L: EventListener>(term: &mut Term<L>, scrollback: usize) -> Term<VoidListener> {
    let lines = term.screen_lines();
    let columns = term.columns();
    let old = mem::replace(term.grid_mut(), Grid::new(lines, columns, scrollback));
    let cursor = &mut term.grid_mut().cursor;
    *cursor = old.cursor.clone();
    cursor.point = Point::new(Line(0), Column(0));
    cursor.input_needs_wrap = false;
    term.selection = None;
    freeze(old)
}

/// A terminal holding exactly the content rows of `grid`, with no history.
fn freeze(mut grid: Grid<Cell>) -> Term<VoidListener> {
    let columns = grid.columns();
    let history = grid.history_size();
    let rows = content_rows(&grid);
    let screen = rows.saturating_sub(history).max(1);

    // Drop the blank rows below the content, then pull the history into the screen.
    let cursor = &mut grid.cursor;
    cursor.point.line = cursor.point.line.min(Line(screen as i32 - 1));
    cursor.input_needs_wrap = false;
    grid.resize::<Color>(false, screen, columns);
    grid.resize::<Color>(false, history + screen, columns);
    grid.update_history(0);

    let mut term = empty_term_sized(columns, grid.screen_lines());
    *term.grid_mut() = grid;
    term
}

/// Reflows a frozen terminal for `columns`, keeping all its rows.
fn reflow(term: &mut Term<VoidListener>, columns: usize) {
    if term.columns() == columns {
        return;
    }
    let lines = term.screen_lines();
    let mut grid = mem::replace(term.grid_mut(), Grid::new(1, 1, 0));
    // Rows pushed out by the reflow go to the history instead of being lost.
    grid.update_history(lines * grid.columns());
    grid.cursor.point = Point::new(Line(lines as i32 - 1), Column(0));
    grid.resize::<Color>(true, lines, columns);
    *term = freeze(grid);
}

/// Rows of `grid` from the top of its history that are blank, among its first `limit`
/// rows.
pub fn leading_blank_rows(grid: &Grid<Cell>, limit: usize) -> usize {
    let top = -(grid.history_size() as i32);
    (0..limit)
        .take_while(|&row| grid[Line(top + row as i32)].is_clear())
        .count()
}

/// [`detach`] for a header: the blank rows above the prompt are left out, such as the
/// empty line some prompts print to stand apart from the output above (powerlevel10k
/// `PROMPT_ADD_NEWLINE`, starship `add_newline`). Cards already stand apart. One row
/// stays at least.
fn detach_header<L: EventListener>(term: &mut Term<L>, scrollback: usize) -> Term<VoidListener> {
    let header = detach(term, scrollback);
    let grid = header.grid();
    let lines = grid.screen_lines();
    let lead = leading_blank_rows(grid, lines - 1);
    if lead == 0 {
        return header;
    }
    let mut trimmed = empty_term_sized(grid.columns(), lines - lead);
    let target = trimmed.grid_mut();
    for line in 0..lines - lead {
        target[Line(line as i32)] = grid[Line((line + lead) as i32)].clone();
    }
    target.cursor = grid.cursor.clone();
    target.cursor.point.line = Line((grid.cursor.point.line.0 - lead as i32).max(0));
    trimmed
}

fn empty_term(columns: usize) -> Term<VoidListener> {
    empty_term_sized(columns, 1)
}

fn empty_term_sized(columns: usize, lines: usize) -> Term<VoidListener> {
    let config = Config {
        scrolling_history: 0,
        ..Config::default()
    };
    Term::new(config, &Size { columns, lines }, VoidListener)
}

/// Dimensions of a frozen terminal.
struct Size {
    columns: usize,
    lines: usize,
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.lines
    }

    fn screen_lines(&self) -> usize {
        self.lines
    }

    fn columns(&self) -> usize {
        self.columns
    }
}

/// Test helpers shared with the view tests: a session fed through the scanner, the
/// parser and the timeline, and the signals the hooks send.
#[cfg(test)]
pub(crate) mod testing {
    use super::*;
    use alacritty_terminal::term::test::TermSize;
    use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

    use crate::timeline::signals::Scanner;

    pub const TOKEN: &str = "0123456789abcdef0123456789abcdef";
    pub const COLUMNS: usize = 20;
    pub const LINES: usize = 5;

    pub struct Session {
        pub term: Term<VoidListener>,
        pub timeline: Timeline,
        scanner: Scanner,
        parser: Processor<StdSyncHandler>,
        /// Time passed to the timeline with each chunk; tests move it forward.
        pub now: Instant,
    }

    impl Session {
        pub fn new(scrollback: usize) -> Self {
            Self::sized(COLUMNS, LINES, scrollback)
        }

        pub fn sized(columns: usize, lines: usize, scrollback: usize) -> Self {
            let config = Config {
                scrolling_history: scrollback,
                ..Config::default()
            };
            Session {
                term: Term::new(config, &TermSize::new(columns, lines), VoidListener),
                timeline: Timeline::new(scrollback),
                scanner: Scanner::new(TOKEN),
                parser: Processor::new(),
                now: Instant::now(),
            }
        }

        pub fn feed(&mut self, bytes: &str) {
            let chunks: Vec<Chunk<'_>> = self.scanner.split(bytes.as_bytes()).collect();
            for chunk in chunks {
                if let Chunk::Bytes(bytes) = chunk {
                    self.parser.advance(&mut self.term, bytes);
                }
                self.timeline.apply(&mut self.term, chunk, self.now);
            }
        }

        /// Prompt, typed command, its output lines, then its end.
        pub fn command(&mut self, name: &str, output: &[&str], status: i32) {
            self.feed(&format!("$ {name}\r\n{}", start(name)));
            for line in output {
                self.feed(&format!("{line}\r\n"));
            }
            self.feed(&end(status));
        }

        pub fn live(&self) -> Vec<String> {
            texts(&self.term)
        }
    }

    pub fn start(command: &str) -> String {
        format!("\x1b]6973;{TOKEN};start;{}\x07", base64(command.as_bytes()))
    }

    pub fn base64(bytes: &[u8]) -> String {
        const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for group in bytes.chunks(3) {
            let n = group
                .iter()
                .enumerate()
                .fold(0u32, |n, (i, &b)| n | (b as u32) << (16 - 8 * i));
            for i in 0..4 {
                if i <= group.len() {
                    out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
                } else {
                    out.push('=');
                }
            }
        }
        out
    }

    pub fn end(status: i32) -> String {
        format!("\x1b]6973;{TOKEN};end;{status}\x07")
    }

    pub fn prompt() -> String {
        format!("\x1b]6973;{TOKEN};prompt\x07")
    }

    /// The `prompt` signal of fish: the next lines of a command are indented by the
    /// width of the prompt.
    pub fn prompt_indented() -> String {
        format!("\x1b]6973;{TOKEN};prompt;indented\x07")
    }

    pub fn signal(fields: &str) -> String {
        format!("\x1b]6973;{TOKEN};{fields}\x07")
    }

    pub fn enter(id: u64, host: &str) -> String {
        signal(&format!(
            "enter;{id};{};{}",
            base64(host.as_bytes()),
            base64(b"/home/me")
        ))
    }

    pub fn leave(id: u64, status: i32) -> String {
        signal(&format!("leave;{id};{status}"))
    }

    pub fn cancel() -> String {
        format!("\x1b]6973;{TOKEN};cancel\x07")
    }

    /// Every row of `term`, history first, trailing spaces trimmed.
    pub fn texts<L>(term: &Term<L>) -> Vec<String> {
        let grid = term.grid();
        let top = -(grid.history_size() as i32);
        (top..grid.screen_lines() as i32)
            .map(|line| {
                let row = &grid[Line(line)];
                (0..grid.columns())
                    .map(|column| row[Column(column)].c)
                    .collect::<String>()
                    .trim_end()
                    .to_owned()
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;
    use crate::terminal::progress::ProgressState;
    use alacritty_terminal::vte::ansi::NamedColor;

    #[test]
    fn content_rows_ends_at_the_last_text_or_the_cursor_past_column_zero() {
        let mut session = Session::new(100);
        assert_eq!(content_rows(session.term.grid()), 0);
        session.feed("a\r\n\r\n");
        assert_eq!(content_rows(session.term.grid()), 1);
        session.feed("b");
        assert_eq!(content_rows(session.term.grid()), 3);
    }

    #[test]
    fn detach_keeps_content_rows_with_history_and_resets_the_live_grid() {
        let mut session = Session::new(100);
        session.feed("1\r\n2\r\n3\r\n4\r\n5\r\n6\r\n7\r\n");
        assert_eq!(session.term.grid().history_size(), 3);

        let frozen = detach(&mut session.term, 100);

        assert_eq!(texts(&frozen), ["1", "2", "3", "4", "5", "6", "7"]);
        assert_eq!(frozen.grid().history_size(), 0);
        assert_eq!(frozen.columns(), COLUMNS);
        assert_eq!(session.live(), ["", "", "", "", ""]);
        assert_eq!(
            session.term.grid().cursor.point,
            Point::new(Line(0), Column(0))
        );
        assert_eq!(session.term.screen_lines(), LINES);
    }

    #[test]
    fn detach_carries_the_sgr_template_to_the_live_grid() {
        let mut session = Session::new(100);
        session.feed("x\x1b[31m");

        detach(&mut session.term, 100);
        session.feed("red");

        let cell = &session.term.grid()[Point::new(Line(0), Column(0))];
        assert_eq!(cell.c, 'r');
        assert_eq!(cell.fg, Color::Named(NamedColor::Red));
    }

    #[test]
    fn detach_of_an_empty_grid_gives_one_blank_row() {
        let mut session = Session::new(100);
        let frozen = detach(&mut session.term, 100);
        assert_eq!(frozen.screen_lines(), 1);
        assert_eq!(content_rows(frozen.grid()), 0);
    }

    #[test]
    fn contains_finished_blocks_and_the_current_one() {
        let mut session = Session::new(100);
        session.command("ls", &["a"], 0);
        session.feed("$ ");
        let timeline = &session.timeline;
        assert!(timeline.contains(BlockId(0)));
        assert!(timeline.contains(timeline.current().id));
        assert!(!timeline.contains(BlockId(42)));
    }

    #[test]
    fn start_and_end_split_header_and_output() {
        let mut session = Session::new(100);
        session.command("ls", &["a", "b"], 0);
        session.command("false", &[], 1);

        let blocks = session.timeline.blocks();
        assert_eq!(blocks.len(), 2);

        assert_eq!(blocks[0].id, BlockId(0));
        assert_eq!(texts(&blocks[0].header), ["$ ls"]);
        assert_eq!(texts(&blocks[0].output), ["a", "b"]);
        assert_eq!(blocks[0].command, "ls");
        assert_eq!(blocks[0].status, Status::Success);

        assert_eq!(texts(&blocks[1].header), ["$ false"]);
        assert!(blocks[1].output_is_empty());
        assert_eq!(blocks[1].status, Status::Failure(1));

        let current = session.timeline.current();
        assert_eq!(current.id, BlockId(2));
        assert_eq!(current.phase, Phase::Prompt);
        assert!(current.header.is_none());
    }

    #[test]
    fn prompt_signal_starts_editing_until_the_command_runs() {
        let mut session = Session::new(100);
        session.feed("motd\r\n");
        assert!(!session.timeline.current().editing);
        assert_eq!(session.timeline.current().prompt_start(&session.term), None);

        session.feed(&format!("{}$ ls", prompt()));
        let current = session.timeline.current();
        assert!(current.editing);
        assert_eq!(
            current.prompt_start(&session.term),
            Some(Point::new(Line(1), Column(0)))
        );

        session.feed(&format!("\r\n{}", start("ls")));
        assert!(!session.timeline.current().editing);

        // A prompt while the command runs is ignored.
        session.feed(&prompt());
        assert!(!session.timeline.current().editing);

        // The next block edits again only once its prompt is signalled.
        session.feed(&end(0));
        assert!(!session.timeline.current().editing);
        session.feed(&format!("{}$ ", prompt()));
        assert!(session.timeline.current().editing);
    }

    #[test]
    fn prompt_start_follows_the_screen_scroll_and_the_clear() {
        let mut session = Session::new(100);
        session.feed(&format!("{}$ a\r\n> b", prompt()));
        // Five more lines scroll the prompt into the history.
        session.feed("\r\n\r\n\r\n\r\n\r\n");
        let top = -(session.term.grid().history_size() as i32);
        assert_eq!(top, -2);
        assert_eq!(
            session.timeline.current().prompt_start(&session.term),
            Some(Point::new(Line(-2), Column(0)))
        );

        session.feed("\x1b[H\x1b[2J\x1b[3J$ ");
        assert_eq!(
            session.timeline.current().prompt_start(&session.term),
            Some(Point::new(Line(0), Column(0)))
        );
    }

    #[test]
    fn end_without_status_is_unknown() {
        let mut session = Session::new(100);
        session.feed(&format!("$ x\r\n{}", start("x")));
        session.feed(&format!("\x1b]6973;{TOKEN};end\x07"));
        assert_eq!(session.timeline.blocks()[0].status, Status::Unknown);
    }

    #[test]
    fn cancel_turns_the_abandoned_prompt_into_a_cancelled_block() {
        let mut session = Session::new(100);
        session.command("ls", &["a"], 0);
        session.feed(&format!("{}$ qsd\r\n", prompt()));
        session.feed(&format!("{}{}$ ", cancel(), prompt()));

        let blocks = session.timeline.blocks();
        assert_eq!(blocks.len(), 2);
        let cancelled = &blocks[1];
        assert_eq!(cancelled.id, BlockId(1));
        assert_eq!(texts(&cancelled.header), ["$ qsd"]);
        assert!(cancelled.output_is_empty());
        assert_eq!(cancelled.command, "");
        assert_eq!(cancelled.status, Status::Cancelled);

        // The new prompt is the next block, editing from the top of the live grid.
        let current = session.timeline.current();
        assert_eq!(current.id, BlockId(2));
        assert_eq!(current.phase, Phase::Prompt);
        assert!(current.editing);
        assert_eq!(
            current.prompt_start(&session.term),
            Some(Point::new(Line(0), Column(0)))
        );
        assert_eq!(session.live()[0], "$");
    }

    #[test]
    fn each_cancel_gives_its_own_block() {
        let mut session = Session::new(100);
        session.feed(&format!("{}$ a\r\n", prompt()));
        session.feed(&format!("{}{}$ \r\n", cancel(), prompt()));
        session.feed(&format!("{}{}$ ls\r\n{}", cancel(), prompt(), start("ls")));
        session.feed(&format!("x\r\n{}", end(0)));

        let headers: Vec<_> = session
            .timeline
            .blocks()
            .iter()
            .map(|block| (texts(&block.header), block.status))
            .collect();
        assert_eq!(
            headers,
            [
                (vec!["$ a".to_owned()], Status::Cancelled),
                (vec!["$".to_owned()], Status::Cancelled),
                (vec!["$ ls".to_owned()], Status::Success),
            ]
        );
    }

    #[test]
    fn empty_command_line_gives_an_empty_block() {
        let mut session = Session::new(100);
        session.feed(&format!("{}$ ", prompt()));
        assert!(session.timeline.blocks().is_empty());

        session.feed(&format!(
            "\r\n{}$ \r\n{}$ ls\r\n{}",
            prompt(),
            prompt(),
            start("ls")
        ));
        session.feed(&format!("x\r\n{}", end(0)));

        let headers: Vec<_> = session
            .timeline
            .blocks()
            .iter()
            .map(|block| (texts(&block.header), block.output_is_empty(), block.status))
            .collect();
        assert_eq!(
            headers,
            [
                (vec!["$".to_owned()], true, Status::Empty),
                (vec!["$".to_owned()], true, Status::Empty),
                (vec!["$ ls".to_owned()], false, Status::Success),
            ]
        );
    }

    #[test]
    fn prompt_after_a_cancel_gives_no_empty_block() {
        let mut session = Session::new(100);
        session.feed(&format!("{}$ a\r\n{}{}$ ", prompt(), cancel(), prompt()));

        let blocks = session.timeline.blocks();
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].status, Status::Cancelled);
        assert!(session.timeline.current().editing);
    }

    #[test]
    fn cancel_before_any_prompt_or_while_running_is_ignored() {
        let mut session = Session::new(100);
        session.feed(&format!("motd\r\n{}", cancel()));
        assert!(session.timeline.blocks().is_empty());

        session.feed(&format!("{}$ a\r\n{}", prompt(), start("a")));
        session.feed(&cancel());
        assert!(session.timeline.blocks().is_empty());
        assert_eq!(session.timeline.current().phase, Phase::Running);
    }

    #[test]
    fn cancel_after_a_clear_keeps_the_cancelled_block_on_top() {
        let mut session = Session::new(100);
        session.command("ls", &["a"], 0);
        session.feed(&format!("{}\x1b[H\x1b[2J\x1b[3J$ x\r\n", prompt()));
        session.feed(&format!("{}{}$ ", cancel(), prompt()));

        let cancelled = session.timeline.blocks().back().unwrap();
        assert_eq!(cancelled.status, Status::Cancelled);
        assert_eq!(session.timeline.pinned(), Some(cancelled.id));
    }

    #[test]
    fn header_leaves_out_the_blank_rows_above_the_prompt() {
        let mut session = Session::new(100);
        session.command("a", &["a1"], 0);
        session.feed(&format!("{}\r\n\r\n$ b\r\n{}", prompt(), start("b")));
        let header = session.timeline.current().header.as_ref().unwrap();
        assert_eq!(texts(header), ["$ b"]);

        session.feed(&end(0));
        session.feed(&format!("{}\r\n$ c\r\n{}{}", prompt(), cancel(), prompt()));
        session.feed(&format!("\r\n$ \r\n{}", prompt()));
        let headers: Vec<_> = session
            .timeline
            .blocks()
            .iter()
            .map(|block| texts(&block.header))
            .collect();
        assert_eq!(headers, [vec!["$ a"], vec!["$ b"], vec!["$ c"], vec!["$"]]);
    }

    #[test]
    fn a_blank_header_keeps_one_row() {
        let mut session = Session::new(100);
        session.feed(&format!("{}\r\n\r\n{}", prompt(), start("")));
        let header = session.timeline.current().header.as_ref().unwrap();
        assert_eq!(header.screen_lines(), 1);
        assert_eq!(texts(header), [""]);
    }

    #[test]
    fn end_at_the_prompt_is_ignored() {
        let mut session = Session::new(100);
        session.feed("$ ");
        session.feed(&end(0));

        assert!(session.timeline.blocks().is_empty());
        assert_eq!(session.timeline.current().phase, Phase::Prompt);
        assert_eq!(session.live()[0], "$");
    }

    #[test]
    fn start_while_running_is_ignored() {
        let mut session = Session::new(100);
        session.feed(&format!("$ a\r\n{}", start("a")));
        session.feed(&format!("out\r\n{}", start("b")));

        let current = session.timeline.current();
        assert_eq!(current.phase, Phase::Running);
        assert_eq!(current.command, "a");
        assert_eq!(session.live()[0], "out");
    }

    #[test]
    fn running_block_has_its_header_frozen_and_output_live() {
        let mut session = Session::new(100);
        session.feed(&format!("$ top\r\n{}progress", start("top")));

        let current = session.timeline.current();
        assert_eq!(current.phase, Phase::Running);
        assert_eq!(texts(current.header.as_ref().unwrap()), ["$ top"]);
        assert_eq!(session.live()[0], "progress");
    }

    fn cwd(path: &str) -> String {
        signal(&format!("cwd;{}", base64(path.as_bytes())))
    }

    #[test]
    fn each_block_keeps_the_directory_it_ran_in() {
        let mut session = Session::new(100);
        session.feed(&format!("{}$ a{}", cwd("/tmp/é d"), start("a")));
        // The command moves: the block keeps where it started.
        session.feed(&format!("{}{}", cwd("/elsewhere"), end(0)));
        session.feed(&format!("$ b{}{}", start("b"), end(0)));

        let blocks = session.timeline.blocks();
        assert_eq!(
            blocks[0].directory.as_deref(),
            Some(std::path::Path::new("/tmp/é d"))
        );
        // Without the signal (older shell), no directory is carried over.
        assert_eq!(blocks[1].directory, None);
    }

    #[test]
    fn invalid_or_foreign_cwd_signals_give_no_directory() {
        let mut session = Session::new(100);
        let foreign = format!("\x1b]6973;{};cwd;{}\x07", "f".repeat(32), base64(b"/x"));
        let long = "/a".repeat(ssh::MAX_DIRECTORY_LEN);
        session.feed(&format!("{foreign}{}{}", cwd(&long), signal("cwd;!!")));
        assert_eq!(session.timeline.current().directory, None);
    }

    #[test]
    fn cwd_on_the_alternate_screen_waits_like_the_other_signals() {
        let mut session = Session::new(100);
        session.feed("\x1b[?1049h");
        session.feed(&format!("{}{}", cwd("/tmp"), start("vim")));
        assert_eq!(session.timeline.current().directory, None);

        session.feed("\x1b[?1049l");

        assert_eq!(session.timeline.current().phase, Phase::Running);
        assert_eq!(
            session.timeline.current().directory.as_deref(),
            Some(std::path::Path::new("/tmp"))
        );
    }

    #[test]
    fn a_command_that_changes_directory_keeps_both() {
        let mut session = Session::new(100);
        session.feed(&format!("{}$ a{}", cwd("/a"), start("cd x && a")));
        session.feed(&format!("{}{}", cwd("/a/x"), end(0)));
        session.feed(&format!("$ b{}{}", start("b"), end(0)));

        let blocks = session.timeline.blocks();
        assert_eq!(
            blocks[0].directory.as_deref(),
            Some(std::path::Path::new("/a"))
        );
        assert_eq!(
            blocks[0].end_directory.as_deref(),
            Some(std::path::Path::new("/a/x"))
        );
        assert_eq!(blocks[1].end_directory, None);
    }

    fn env(assignment: &str) -> String {
        signal(&format!("env;{assignment}"))
    }

    #[test]
    fn keeps_the_last_variables_of_the_shell() {
        let mut session = Session::new(100);
        assert_eq!(*session.timeline.shell_env(), ShellEnv::default());

        session.feed(&format!(
            "{}{}{}",
            env("PATH=/usr/bin:/a;b=c"),
            env("VISUAL="),
            env("EDITOR=vim")
        ));
        session.feed(&format!("{}{}", env("EDITOR=code -w"), env("HOME=/x")));

        assert_eq!(
            *session.timeline.shell_env(),
            ShellEnv {
                path: Some("/usr/bin:/a;b=c".to_owned()),
                visual: Some(String::new()),
                editor: Some("code -w".to_owned()),
            }
        );
    }

    #[test]
    fn invalid_or_foreign_env_signals_are_ignored() {
        let mut session = Session::new(100);
        let foreign = format!("\x1b]6973;{};env;EDITOR=vim\x07", "f".repeat(32));
        let long = "x".repeat(2 * crate::timeline::signals::MAX_COMMAND_LEN);
        session.feed(&format!(
            "{foreign}{}{}{}",
            env("EDITOR"),
            env("EDITOR=a\tb"),
            env(&format!("PATH={long}"))
        ));

        assert_eq!(*session.timeline.shell_env(), ShellEnv::default());
    }

    #[test]
    fn env_on_the_alternate_screen_waits_like_the_other_signals() {
        let mut session = Session::new(100);
        session.feed("\x1b[?1049h");
        session.feed(&env("EDITOR=vim"));
        assert_eq!(session.timeline.shell_env().editor, None);

        session.feed("\x1b[?1049l");

        assert_eq!(session.timeline.shell_env().editor.as_deref(), Some("vim"));
    }

    #[test]
    fn a_replay_of_the_output_restores_the_variables_and_directories() {
        let output = format!(
            "{}{}$ a{}{}{}",
            env("EDITOR=vim"),
            cwd("/a"),
            start("a"),
            cwd("/b"),
            end(0)
        );
        let mut session = Session::new(100);
        session.timeline.start_at(10);
        session.feed(&output);

        let block = &session.timeline.blocks()[0];
        assert_eq!(
            block.end_directory.as_deref(),
            Some(std::path::Path::new("/b"))
        );
        assert_eq!(session.timeline.shell_env().editor.as_deref(), Some("vim"));
    }

    #[test]
    fn without_signals_one_block_keeps_growing() {
        let mut session = Session::new(100);
        for line in 0..20 {
            session.feed(&format!("$ cmd {line}\r\nout\r\n"));
        }
        assert!(session.timeline.blocks().is_empty());
        assert_eq!(session.timeline.current().phase, Phase::Prompt);
        assert_eq!(content_rows(session.term.grid()), 40);
    }

    #[test]
    fn signals_on_the_alternate_screen_wait_until_it_is_left() {
        let mut session = Session::new(100);
        session.feed(&format!("$ vim\r\n{}", start("vim")));
        session.feed("\x1b[?1049h");
        session.feed(&format!("screen{}", end(0)));

        assert!(session.timeline.blocks().is_empty());
        assert_eq!(session.timeline.current().phase, Phase::Running);

        session.feed("\x1b[?1049l");

        assert_eq!(session.timeline.blocks().len(), 1);
        assert_eq!(session.timeline.blocks()[0].status, Status::Success);
        assert_eq!(session.timeline.current().phase, Phase::Prompt);
    }

    fn program(title: Option<&str>, body: &str) -> PaneNotice {
        PaneNotice::Program(Notice::Program {
            title: title.map(str::to_owned),
            body: body.to_owned(),
        })
    }

    #[test]
    fn notifications_are_queued_until_taken() {
        let mut session = Session::new(100);
        session.feed("\x1b]9;one\x07out\r\n\x1b]777;notify;T;two\x1b\\");
        assert_eq!(
            session.timeline.take_notices(),
            [program(None, "one"), program(Some("T"), "two")]
        );
        assert!(session.timeline.take_notices().is_empty());
        assert_eq!(session.live()[0], "out");
    }

    fn progress_of(session: &Session) -> Option<(ProgressState, u8)> {
        session
            .timeline
            .progress
            .map(|progress| (progress.state, progress.value))
    }

    #[test]
    fn progress_is_applied_and_cleared() {
        let mut session = Session::new(100);
        session.feed("\x1b]9;4;1;30\x07");
        assert_eq!(progress_of(&session), Some((ProgressState::Normal, 30)));
        assert_eq!(session.timeline.progress.unwrap().updated, session.now);
        session.feed("\x1b]9;4;2\x07");
        assert_eq!(progress_of(&session), Some((ProgressState::Error, 30)));
        session.feed("\x1b]9;4;0\x07");
        assert_eq!(progress_of(&session), None);
    }

    #[test]
    fn progress_on_the_alternate_screen_is_not_held() {
        let mut session = Session::new(100);
        session.feed(&format!("$ vim\r\n{}", start("vim")));
        session.feed("\x1b[?1049h\x1b]9;4;3\x07");
        assert_eq!(
            progress_of(&session),
            Some((ProgressState::Indeterminate, 0))
        );
        assert_eq!(session.timeline.current().phase, Phase::Running);
    }

    #[test]
    fn command_end_clears_the_progress() {
        let mut session = Session::new(100);
        session.feed(&format!("$ make\r\n{}", start("make")));
        session.feed("\x1b]9;4;1;80\x07");
        assert!(session.timeline.progress.is_some());
        session.feed(&end(0));
        assert_eq!(progress_of(&session), None);
    }

    #[test]
    fn progress_is_kept_at_the_prompt() {
        // Without shell integration, or at the prompt, only the expiry clears it.
        let mut session = Session::new(100);
        session.feed("\x1b]9;4;1;50\x07");
        session.feed(&end(0));
        assert_eq!(progress_of(&session), Some((ProgressState::Normal, 50)));
    }

    #[test]
    fn notifications_on_the_alternate_screen_are_not_held() {
        let mut session = Session::new(100);
        session.feed(&format!("$ vim\r\n{}", start("vim")));
        session.feed("\x1b[?1049h\x1b]9;saved\x07");
        assert_eq!(session.timeline.take_notices(), [program(None, "saved")]);
        assert_eq!(session.timeline.current().phase, Phase::Running);
    }

    fn finished(command: &str, status: Status, seconds: u64) -> PaneNotice {
        PaneNotice::CommandFinished {
            command: command.to_owned(),
            status,
            duration: Duration::from_secs(seconds),
            triggered: false,
        }
    }

    fn last_duration(session: &Session) -> Option<Duration> {
        session.timeline.blocks().back().unwrap().duration
    }

    /// `name` starts, then ends `seconds` later with the shell's `duration`.
    fn timed(session: &mut Session, name: &str, seconds: u64, duration: Option<u64>) {
        session.feed(&format!("$ {name}\r\n{}", start(name)));
        session.now += Duration::from_secs(seconds);
        if let Some(millis) = duration {
            session.feed(&signal(&format!("duration;{millis}")));
        }
        session.feed(&end(0));
    }

    #[test]
    fn a_block_keeps_the_shell_duration_else_the_measured_one() {
        let mut session = Session::new(100);
        timed(&mut session, "make", 5, Some(1234));
        assert_eq!(last_duration(&session), Some(Duration::from_millis(1234)));
        assert!(matches!(
            session.timeline.take_notices()[..],
            [PaneNotice::CommandFinished { duration, .. }] if duration.as_millis() == 1234
        ));
        // The duration of a command is not carried to the next one.
        timed(&mut session, "ls", 5, None);
        assert_eq!(last_duration(&session), Some(Duration::from_secs(5)));
        // An invalid value is ignored.
        session.feed(&format!("$ x\r\n{}", start("x")));
        session.now += Duration::from_secs(2);
        session.feed(&format!("{}{}", signal("duration;abc"), end(0)));
        assert_eq!(last_duration(&session), Some(Duration::from_secs(2)));
    }

    #[test]
    fn a_replayed_command_has_the_shell_duration_or_none() {
        let mut session = Session::new(100);
        session.timeline.set_replaying(true);
        timed(&mut session, "old", 0, None);
        assert_eq!(last_duration(&session), None);
        timed(&mut session, "timed", 0, Some(700));
        assert_eq!(last_duration(&session), Some(Duration::from_millis(700)));
        // Started during the replay, ended live: the chronometer says nothing.
        session.feed(&format!("$ long\r\n{}", start("long")));
        session.timeline.set_replaying(false);
        session.now += Duration::from_secs(9);
        session.feed(&end(0));
        assert_eq!(last_duration(&session), None);
        timed(&mut session, "live", 3, None);
        assert_eq!(last_duration(&session), Some(Duration::from_secs(3)));
    }

    #[test]
    fn a_duration_on_the_alternate_screen_waits_with_the_end() {
        let mut session = Session::new(100);
        session.feed(&format!("$ vim\r\n{}\x1b[?1049h", start("vim")));
        session.now += Duration::from_secs(1);
        session.feed(&format!("{}{}", signal("duration;40"), end(0)));
        assert!(session.timeline.blocks().is_empty());
        session.now += Duration::from_secs(1);
        session.feed("\x1b[?1049l");
        assert_eq!(last_duration(&session), Some(Duration::from_millis(40)));
    }

    #[test]
    fn a_prompt_without_a_command_has_no_duration() {
        let mut session = Session::new(100);
        session.feed(&format!("{}$ {}", prompt(), signal("duration;5")));
        session.feed(&format!("{}{}$ ", cancel(), prompt()));
        assert_eq!(last_duration(&session), None);
    }

    #[test]
    fn command_end_queues_its_duration_and_status() {
        let mut session = Session::new(100);
        session.feed(&format!("$ make\r\n{}", start("make")));
        session.now += Duration::from_secs(42);
        session.feed(&format!("done\r\n{}", end(0)));
        assert_eq!(
            session.timeline.take_notices(),
            [finished("make", Status::Success, 42)]
        );
    }

    #[test]
    fn command_end_carries_a_failure_or_an_unknown_status() {
        let mut session = Session::new(100);
        session.command("false", &[], 3);
        session.feed(&format!("$ x\r\n{}\x1b]6973;{TOKEN};end\x07", start("x")));
        assert_eq!(
            session.timeline.take_notices(),
            [
                finished("false", Status::Failure(3), 0),
                finished("x", Status::Unknown, 0),
            ]
        );
    }

    #[test]
    fn command_end_held_on_the_alternate_screen_is_measured_when_left() {
        let mut session = Session::new(100);
        session.feed(&format!("$ vim\r\n{}", start("vim")));
        session.feed("\x1b[?1049h");
        session.now += Duration::from_secs(5);
        session.feed(&end(0));
        assert!(session.timeline.take_notices().is_empty());

        session.now += Duration::from_secs(2);
        session.feed("\x1b[?1049l");
        assert_eq!(
            session.timeline.take_notices(),
            [finished("vim", Status::Success, 7)]
        );
    }

    #[test]
    fn cancelled_or_empty_command_lines_queue_nothing() {
        let mut session = Session::new(100);
        session.feed(&format!("{}$ ", prompt()));
        session.feed(&format!("{}{}$ ", cancel(), prompt()));
        session.feed(&format!("{}$ ", prompt()));
        assert_eq!(session.timeline.blocks().len(), 2);
        assert!(session.timeline.take_notices().is_empty());
    }

    #[test]
    fn clear_on_the_alternate_screen_does_not_pin() {
        let mut session = Session::new(100);
        session.feed("\x1b[?1049h\x1b[2J\x1b[?1049l");
        assert_eq!(session.timeline.pinned(), None);
    }

    #[test]
    fn clear_command_pins_the_next_prompt() {
        let mut session = Session::new(100);
        session.command("ls", &["a"], 0);
        session.feed(&format!("$ clear\r\n{}", start("clear")));
        session.feed("\x1b[H\x1b[2J\x1b[3J");
        assert_eq!(session.timeline.pinned(), Some(BlockId(1)));

        session.feed(&end(0));

        let blocks = session.timeline.blocks();
        assert!(blocks[1].output_is_empty());
        assert!(!blocks[1].pin_top);
        assert_eq!(session.timeline.pinned(), Some(BlockId(2)));
    }

    #[test]
    fn command_that_clears_then_prints_stays_pinned() {
        let mut session = Session::new(100);
        session.feed(&format!("$ watch\r\n{}", start("watch")));
        session.feed("old\r\n\x1b[H\x1b[2Jnew\r\n");
        session.feed(&end(0));

        let block = &session.timeline.blocks()[0];
        assert!(block.pin_top);
        assert_eq!(texts(&block.output), ["new"]);
        assert_eq!(session.timeline.pinned(), Some(BlockId(0)));
        assert!(!session.timeline.current().pin_top);
    }

    #[test]
    fn ctrl_l_at_the_prompt_pins_the_current_block_and_drops_the_old_prompt() {
        let mut session = Session::new(100);
        session.command("ls", &["a"], 0);
        session.feed("$ ");
        session.feed("\x1b[H\x1b[2J$ ");

        assert_eq!(session.timeline.pinned(), Some(BlockId(1)));
        assert_eq!(session.term.grid().history_size(), 0);

        session.command("pwd", &["/"], 0);
        let block = &session.timeline.blocks()[1];
        assert_eq!(texts(&block.header), ["$ $ pwd"]);
        assert!(block.pin_top);
    }

    #[test]
    fn a_new_clear_moves_the_pin() {
        let mut session = Session::new(100);
        session.feed("\x1b[2J");
        session.command("a", &["x"], 0);
        assert_eq!(session.timeline.pinned(), Some(BlockId(0)));

        session.feed("\x1b[2J");
        assert_eq!(session.timeline.pinned(), Some(BlockId(1)));
        assert!(!session.timeline.blocks()[0].pin_top);
    }

    #[test]
    fn eviction_drops_the_oldest_blocks_whole() {
        let mut session = Session::new(10);
        for name in ["a", "b", "c", "d"] {
            session.command(name, &["1", "2"], 0);
        }

        // Each block holds 3 rows: 10 rows keep the last 3 blocks.
        let ids: Vec<BlockId> = session.timeline.blocks().iter().map(|b| b.id).collect();
        assert_eq!(ids, [BlockId(1), BlockId(2), BlockId(3)]);
        assert!(session.timeline.frozen_rows() <= 10);
    }

    #[test]
    fn eviction_leaves_the_offset_of_the_oldest_block_kept_to_trim() {
        let mut session = Session::new(10);
        for (index, name) in ["a", "b", "c", "d"].iter().enumerate() {
            // The signals of this command end at this offset.
            session.timeline.set_offset((index as u64 + 1) * 100);
            session.command(name, &["1", "2"], 0);
        }
        let opened: Vec<u64> = session.timeline.blocks().iter().map(|b| b.opened).collect();
        assert_eq!(opened, [100, 200, 300]);
        assert_eq!(session.timeline.current().opened, 400);
        assert_eq!(session.timeline.take_trim(), Some(100));
        assert_eq!(session.timeline.take_trim(), None);
    }

    #[test]
    fn nothing_is_left_to_trim_without_eviction() {
        let mut session = Session::new(100);
        session.command("a", &["1"], 0);
        assert_eq!(session.timeline.take_trim(), None);
    }

    #[test]
    fn folds_are_found_again_by_the_offset_of_their_block() {
        let mut session = Session::new(100);
        for (index, name) in ["a", "b"].iter().enumerate() {
            session.timeline.set_offset((index as u64 + 1) * 10);
            session.command(name, &["1"], 0);
        }
        session.timeline.toggle_fold(BlockId(1));
        session.timeline.toggle_fold(BlockId(2));
        assert_eq!(session.timeline.folded_offsets(), [10, 20]);

        let mut other = Session::new(100);
        for (index, name) in ["a", "b"].iter().enumerate() {
            other.timeline.set_offset((index as u64 + 1) * 10);
            other.command(name, &["1"], 0);
        }
        other.timeline.fold_opened(&[10, 20]);
        assert!(!other.timeline.is_folded(BlockId(0)));
        assert!(other.timeline.is_folded(BlockId(1)));
        assert!(other.timeline.is_folded(BlockId(2)));
    }

    #[test]
    fn lowering_the_scrollback_evicts_at_once() {
        let mut session = Session::new(100);
        for name in ["a", "b", "c", "d"] {
            session.command(name, &["1", "2"], 0);
        }
        assert_eq!(session.timeline.blocks().len(), 4);

        session.timeline.set_scrollback(6);

        let ids: Vec<BlockId> = session.timeline.blocks().iter().map(|b| b.id).collect();
        assert_eq!(ids, [BlockId(2), BlockId(3)]);
    }

    #[test]
    fn fold_toggles_per_block_and_for_all_finished_blocks() {
        let mut session = Session::new(100);
        session.command("a", &["x"], 0);
        session.command("b", &["y"], 0);

        session.timeline.toggle_fold(BlockId(0));
        assert!(session.timeline.is_folded(BlockId(0)));
        assert!(!session.timeline.is_folded(BlockId(1)));

        session.timeline.toggle_fold_all();
        assert!(session.timeline.is_folded(BlockId(0)));
        assert!(session.timeline.is_folded(BlockId(1)));
        assert!(!session.timeline.is_folded(BlockId(2)));

        session.timeline.toggle_fold_all();
        assert!(!session.timeline.is_folded(BlockId(0)));
        assert!(!session.timeline.is_folded(BlockId(1)));

        session.timeline.toggle_fold(BlockId(2));
        assert!(session.timeline.is_folded(BlockId(2)));
    }

    #[test]
    fn current_fold_carries_to_the_finished_block() {
        let mut session = Session::new(100);
        session.feed(&format!("$ a\r\n{}", start("a")));
        session.timeline.toggle_fold(BlockId(0));
        session.feed(&format!("x\r\n{}", end(0)));
        assert!(session.timeline.blocks()[0].folded);
    }

    #[test]
    fn reflow_narrows_and_widens_a_frozen_block_without_losing_rows() {
        let mut session = Session::new(100);
        session.command("echo", &["0123456789abcdefghij0123456789"], 0);
        let block = session.timeline.block_mut(BlockId(0)).unwrap();
        assert_eq!(texts(&block.output), ["0123456789abcdefghij", "0123456789"]);

        block.reflow(10);
        assert_eq!(block.output.columns(), 10);
        assert_eq!(
            texts(&block.output),
            ["0123456789", "abcdefghij", "0123456789"]
        );
        assert_eq!(texts(&block.header), ["$ echo"]);

        block.reflow(40);
        assert_eq!(texts(&block.output), ["0123456789abcdefghij0123456789"]);
    }
}
