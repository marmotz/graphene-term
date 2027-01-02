//! Command blocks as a timeline: finished blocks, each frozen in a terminal of its own,
//! and the current block, whose content lives in the session's grid.
//!
//! The shell hooks send `start` when a command starts and `end` when it ends, preceded
//! by its `duration` ([`crate::timeline::signals`]); `time` says when it starts. On `start`, the live grid (prompt and typed command) is
//! detached into the current block's header; on `end`, the live grid (the command's
//! output) is detached into its output and the block joins the finished ones. Each
//! detach hands the session a fresh grid, so a command can only ever redraw its own
//! block. Without signals nothing is detached: the current block keeps growing, unless
//! the shell sends the standard marks ([`marks`]).

pub mod block_actions;
pub mod block_selection;
pub mod bookmarks;
pub mod compare;
pub mod diagnosis;
pub mod explanation;
pub mod export;
pub mod filter;
pub mod fold_animation;
mod frozen_view;
pub mod live_scan;
pub mod marks;
pub mod pane_text;
pub mod private;
pub mod rerun;
pub mod restore;
pub mod run;
pub mod secrets;
pub mod shell_integration;
pub mod signals;
pub mod ssh;
pub mod stopwatch;
pub mod structured;
pub mod triggers;
pub mod view;

use std::collections::{HashMap, HashSet, VecDeque};
use std::mem;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use alacritty_terminal::event::{EventListener, VoidListener};
use alacritty_terminal::grid::{Dimensions, Grid};
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::cell::Cell;
use alacritty_terminal::term::{Config, Term, TermMode};
use alacritty_terminal::vte::ansi::{Color, Processor, StdSyncHandler};

use crate::config::BlocksConfig;
use crate::i18n::Lang;
use crate::search::selection::clean_copied_text;
use crate::state::history::Fingerprint;
use crate::state::history::policy::{self, Candidate};
use crate::state::history::writer::Sink;
use crate::terminal::progress::Progress;
use crate::terminal::watch;
use crate::timeline::bookmarks::Bookmark;
use crate::timeline::diagnosis::Diagnosis;
use crate::timeline::filter::Filter;
use crate::timeline::frozen_view::FrozenView;
use crate::timeline::live_scan::LiveScan;
use crate::timeline::private::{Privacy, PrivateSpan};
use crate::timeline::signals::{Chunk, EnvName, Notice, Origin, Signal};
use crate::timeline::ssh::{Level, Link, Reconnect, SshEvent};
use crate::timeline::stopwatch::Stopwatch;
use crate::timeline::structured::copy::{self, Extract, Job, ViewMenu};
use crate::timeline::structured::{Detection, Format, Structured, StructuredView};
use crate::timeline::triggers::{TriggerId, Triggers};
use crate::timeline::view::{RowSource, ViewRow};

/// Most fingerprints a pane keeps of the blocks it sent to the history, the oldest
/// dropped first.
const FINGERPRINTS_MAX: usize = 1000;

/// Leaves the alternate screen and restores the cursor of the main one.
const LEAVE_ALTERNATE_SCREEN: &[u8] = b"\x1b[?1049l";

/// How the block handed to the history came to its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ending {
    /// A signal of the shell, seen as it came.
    Live,
    /// A signal of the shell, read again from the journal of the pane.
    Replayed,
    /// The pane closed while the command ran.
    Interrupted,
}

impl Ending {
    fn signalled(replayed: bool) -> Self {
        if replayed { Self::Replayed } else { Self::Live }
    }
}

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

/// Where a finished block comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    /// A command line of the shell of the pane.
    Shell,
    /// Read back from the block history into a reopened pane: it has no position in the
    /// output of the pane.
    Restored,
    /// A line Graphene writes itself, with no command (see [`restore`]).
    Note,
}

/// A finished block.
pub struct Block {
    pub id: BlockId,
    pub kind: BlockKind,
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
    /// Restored from the history, where its pane closed while the command ran.
    pub interrupted: bool,
    /// When the command started: by the clock of the shell (`time` signal), else by
    /// Graphene's. `None` when no command ran, or when it started during a replay and
    /// the shell gave no time.
    pub started_at: Option<SystemTime>,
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
    /// An `ssh` of the integration ran in the block: its output may come from another
    /// machine, so it names no local file.
    pub remote_output: bool,
    /// Set when the `ssh` of the block, or of the host it was run on, failed or dropped.
    pub reconnect: Option<Reconnect>,
    /// Structured data found in the output.
    pub structured: Structured,
    /// The filter of the output, see [`filter`].
    pub filter: Filter,
    /// Why the command failed, when its exit code and its output tell (see
    /// [`diagnosis`]).
    pub diagnosis: Option<Diagnosis>,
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
    /// The script of the shell goes to another directory for one command and comes
    /// back after it (`prompt;run;rundir`).
    pub rundir: bool,
    /// When the command started (`start` signal). `None` at the prompt.
    started: Option<Instant>,
    /// See [`Block::started_at`].
    pub started_at: Option<SystemTime>,
    /// The command started during a replay: `started` says nothing about it.
    replayed: bool,
    /// Absolute offset in the pane's output of the `start` signal.
    ran_from: u64,
    /// Duration sent by the shell (`duration` signal).
    duration: Option<Duration>,
    /// Time sent by the shell (`time` signal).
    shell_time: Option<SystemTime>,
    /// Absolute offset in the pane's output where the block opened (see
    /// [`Block::opened`]).
    pub opened: u64,
    /// See [`Block::bookmark`].
    pub bookmark: Option<Bookmark>,
    /// See [`Block::host`].
    pub host: Option<Arc<str>>,
    /// See [`Block::remote_output`].
    pub remote_output: bool,
    /// The connection whose `ssh` runs in the block, from its `ssh-mode`.
    connection: Option<u64>,
    /// See [`Block::structured`].
    pub structured: Structured,
    /// See [`Block::filter`].
    pub filter: Filter,
    /// Complete rows of output printed by the running command, as of the last bytes.
    printed: usize,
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
            rundir: false,
            started: None,
            started_at: None,
            replayed: false,
            ran_from: 0,
            duration: None,
            shell_time: None,
            opened,
            bookmark: None,
            host: None,
            remote_output: false,
            connection: None,
            structured: Structured::default(),
            filter: Filter::default(),
            printed: 0,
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
        /// A run of a watch with the same result as the one before: nothing to tell.
        unchanged: bool,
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

impl ShellEnv {
    fn set(&mut self, name: EnvName, value: String) {
        let slot = match name {
            EnvName::Path => &mut self.path,
            EnvName::Visual => &mut self.visual,
            EnvName::Editor => &mut self.editor,
        };
        *slot = Some(value);
    }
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
    /// Ids left free before every block of a reopened pane, see [`Timeline::reopen`].
    reserved: u64,
    /// View offset from the bottom of the timeline, in half lines.
    pub scroll: usize,
    /// What the header bar of the blocks shows: nothing (no bar) until
    /// [`Timeline::set_bar`].
    bar: BlocksConfig,
    /// Language of the explanations of the failures, `None` to show none.
    explanations: Option<Lang>,
    /// Cap on the frozen rows, and history size of the live grid.
    scrollback: usize,
    /// Signals received on the alternate screen, applied once it is left, each with
    /// the offset of its end and whether it was replayed.
    pending: Vec<(Origin, Signal, u64, bool)>,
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
    /// See [`Timeline::freeze_view`].
    frozen_view: Option<Box<FrozenView>>,
    /// Number of evictions and of runs replaced, so that the view knows blocks may be
    /// gone from anywhere.
    evictions: u64,
    /// The range of the pane's output of the run a watch just replaced, until it is
    /// taken (see [`Timeline::take_cut`]).
    cut: Option<Range<u64>>,
    /// The block last sent to the history, and its fingerprint.
    last_record: Option<(BlockId, Fingerprint)>,
    /// Bookmarks to give back to the blocks of a replay, by the offset they opened at.
    restoring: HashMap<u64, Bookmark>,
    /// The ranges of [`Timeline::take_keep`] may have changed since it was last taken.
    keep_changed: bool,
    /// Notices not yet collected by the UI thread, oldest first.
    notices: Vec<PaneNotice>,
    /// The remote shells the pane is in, outermost first.
    levels: Vec<Level>,
    /// The `ssh` connections announced in the pane, in the order of their `ssh-mode`.
    links: Vec<Link>,
    /// While connections given back by [`Timeline::restore_links`] are replayed: those
    /// which had ended.
    restored_closed: Option<Vec<u64>>,
    /// See [`Timeline::shell_env`].
    env: ShellEnv,
    /// Events of the remote sessions not yet collected by the UI thread, oldest first.
    ssh_events: Vec<SshEvent>,
    /// The OSC 9;4 progress last reported by a program; cleared when the command
    /// ends. Read by the UI thread, which also drops it once expired.
    pub progress: Option<Progress>,
    /// See [`Timeline::set_filter_label`].
    filter_label: String,
    /// See [`Timeline::set_filter_lang`].
    filter_lang: Lang,
    /// The alternate screen is active.
    alternate: bool,
    /// See [`Timeline::set_triggers`].
    triggers: Triggers,
    /// The command Graphene runs for the user, and the typed line to put back.
    pub line_run: run::LineRun,
    /// The command run again on each file change, see [`watch`]. The block carrying
    /// its indicator always has a header bar.
    pub watch: Option<watch::State>,
    /// Why the timeline ended the watch, until the window is told.
    watch_end: Option<watch::End>,
    /// Session token of the pane, see [`Timeline::set_token`].
    token: String,
    /// Where the finished blocks are recorded.
    history: Option<Sink>,
    /// See [`Timeline::fingerprints`].
    fingerprints: VecDeque<Fingerprint>,
    /// See [`Timeline::saved_restored`].
    restored: Vec<Fingerprint>,
    /// See [`Timeline::program_ended`].
    ended: bool,
    /// The private mode of the pane, see [`Timeline::set_private`].
    privacy: Privacy,
    /// What the standard marks do here, see [`marks`].
    marks: marks::Marks,
}

impl Timeline {
    /// An empty timeline whose frozen rows are capped at `scrollback`, the history size
    /// of the session's terminal.
    pub fn new(scrollback: usize) -> Self {
        Timeline {
            line_run: run::LineRun::default(),
            watch: None,
            watch_end: None,
            blocks: VecDeque::new(),
            current: Current::new(BlockId(0), 0),
            next_id: 1,
            reserved: 0,
            scroll: 0,
            bar: BlocksConfig::default(),
            explanations: None,
            scrollback,
            pending: Vec::new(),
            replaying: false,
            offset: 0,
            trim: None,
            tail: 0,
            frozen_view: None,
            evictions: 0,
            cut: None,
            last_record: None,
            restoring: HashMap::new(),
            keep_changed: false,
            notices: Vec::new(),
            levels: Vec::new(),
            links: Vec::new(),
            restored_closed: None,
            env: ShellEnv::default(),
            ssh_events: Vec::new(),
            progress: None,
            filter_label: String::new(),
            filter_lang: Lang::default(),
            alternate: false,
            triggers: Triggers::default(),
            token: String::new(),
            history: None,
            fingerprints: VecDeque::new(),
            restored: Vec::new(),
            ended: false,
            privacy: Privacy::default(),
            marks: marks::Marks::default(),
        }
    }

    /// The session token of the pane, part of what identifies its commands in the
    /// history.
    pub fn set_token(&mut self, token: &str) {
        token.clone_into(&mut self.token);
    }

    /// Where the finished blocks are recorded from now on.
    pub fn set_history(&mut self, history: Sink) {
        self.history = Some(history);
    }

    /// Turns the private mode on or off: the commands run while it is on are not
    /// recorded in the history.
    pub fn set_private(&mut self, private: bool) {
        self.privacy.set(private, self.offset, self.replaying);
    }

    /// The private stretches saved by an earlier window, to set before the replay.
    pub fn restore_private(&mut self, spans: Vec<PrivateSpan>) {
        self.privacy.restore(spans);
    }

    /// The private stretches, as [`Timeline::restore_private`] takes them.
    pub fn saved_private(&self) -> Vec<PrivateSpan> {
        self.privacy.saved(self.offset)
    }

    /// The fingerprints of the blocks sent to the history, oldest first: what finds the
    /// output of the pane again once it is closed. The history may still not hold one:
    /// excluded, erased or purged.
    pub fn fingerprints(&self) -> impl Iterator<Item = Fingerprint> {
        self.fingerprints.iter().copied()
    }

    /// The fingerprints [`Timeline::reopen`] was given: the output of a closed pane,
    /// which a window taking this one back must read from the history again. Those of
    /// the commands of this pane are left out, a replay giving their blocks back.
    pub fn saved_restored(&self) -> &[Fingerprint] {
        &self.restored
    }

    /// The program of the pane ended: no command runs in it any more, even one whose
    /// end was never signalled (`exit`).
    pub fn program_ended(&mut self) {
        self.ended = true;
    }

    /// For a pane about to close: makes a block of the command still running, with no
    /// status, and hands it to the history as interrupted, under the same rules as a
    /// finished one. The session and its program are destroyed right after, so `term`
    /// is first brought back from the alternate screen to the output of the command.
    pub fn interrupt<L: EventListener>(&mut self, term: &mut Term<L>, now: Instant) {
        // During a replay, the end of the command may only not be read yet.
        if self.current.phase != Phase::Running || self.ended || self.replaying {
            return;
        }
        if term.mode().contains(TermMode::ALT_SCREEN) {
            Processor::<StdSyncHandler>::new().advance(term, LEAVE_ALTERNATE_SCREEN);
        }
        // The signals held on the alternate screen: the command may have ended there.
        self.apply(term, Chunk::Bytes(&[]), now);
        if self.current.phase != Phase::Running {
            return;
        }
        let shell_duration = self.current.duration;
        let shell_time = self.current.shell_time;
        let ran_from = self.current.ran_from;
        // A command which started before this window is only timed by its date.
        self.current.duration = shell_duration
            .or_else(|| self.current.measured(now))
            .or_else(|| self.current.started_at?.elapsed().ok());
        self.progress = None;
        let output = detach(term, self.scrollback);
        self.finish(term, output, Status::Unknown, self.offset);
        self.record(ran_from, shell_time, shell_duration, Ending::Interrupted);
    }

    /// Hands the newest finished block to the history, when it is recorded: not a
    /// private one, which ran from `ran_from`, the offset of its start.
    fn record(
        &mut self,
        ran_from: u64,
        shell_time: Option<SystemTime>,
        shell_duration: Option<Duration>,
        ending: Ending,
    ) {
        let (Some(history), Some(block)) = (&self.history, self.blocks.back()) else {
            return;
        };
        let replayed = ending == Ending::Replayed;
        let interrupted = ending == Ending::Interrupted;
        // No signal ends an interrupted command: a mode turned on since the last output
        // starts where its block ends, and covers it all the same.
        let ran_to = block.closed + u64::from(interrupted);
        let candidate = Candidate {
            status: block.status,
            command: &block.command,
            replayed,
            timed: shell_time.is_some(),
            known_pane: !self.token.is_empty(),
        };
        if history.enabled()
            && !self.privacy.covers(ran_from, ran_to)
            && policy::recordable(&candidate)
        {
            let mut finished = export::finished_block(
                block,
                self.token.clone(),
                shell_time,
                shell_duration,
                replayed,
            );
            finished.interrupted = interrupted;
            if self.fingerprints.len() == FINGERPRINTS_MAX {
                self.fingerprints.pop_front();
            }
            let fingerprint = finished.fingerprint();
            self.fingerprints.push_back(fingerprint);
            self.last_record = Some((block.id, fingerprint));
            history.send(finished);
        }
    }

    /// What the header bar of the blocks shows.
    pub fn bar(&self) -> BlocksConfig {
        self.bar
    }

    pub fn set_bar(&mut self, bar: BlocksConfig) {
        self.bar = bar;
    }

    /// Whether block `id` has a header bar: the command running, or a finished block
    /// which ran one, when the bar shows something. A block capped too short shows
    /// none, see [`view::bar_shown`].
    pub fn has_bar(&self, id: BlockId) -> bool {
        self.watches(id)
            || self.bar.has_bar()
                && match self.block(id) {
                    Some(block) => !matches!(block.status, Status::Empty | Status::Cancelled),
                    None => id == self.current.id && self.current.phase == Phase::Running,
                }
    }

    /// Whether block `id` carries the indicator of the watch.
    pub fn watches(&self, id: BlockId) -> bool {
        self.watch.as_ref().is_some_and(|watch| watch.shown() == id)
    }

    /// Ends the watch for `end`, which the window tells the user.
    fn end_watch(&mut self, end: watch::End) {
        if self.watch.take().is_some() {
            self.watch_end = Some(end);
        }
    }

    /// Why the watch ended by itself since the last call.
    pub fn take_watch_end(&mut self) -> Option<watch::End> {
        self.watch_end.take()
    }

    /// The live duration of the running command, when `rows` show its header bar with
    /// the duration on. Its `time` signal or Graphene's clock, read at `wall`, counts
    /// for a command which started during a replay.
    pub fn stopwatch(&self, rows: &[ViewRow], now: Instant, wall: SystemTime) -> Option<Stopwatch> {
        let current = &self.current;
        let bar = RowSource::Bar(current.id);
        if !self.bar.show_duration
            || current.phase != Phase::Running
            || !rows.iter().any(|row| row.source == bar)
        {
            return None;
        }
        let elapsed = current
            .measured(now)
            .or_else(|| wall.duration_since(current.started_at?).ok())?;
        Some(Stopwatch::new(elapsed, now))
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
            self.marks.forget_nesting();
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
        self.marks.forget_nesting();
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
            self.privacy.replay_ended(self.offset);
            self.restoring.clear();
            self.end_restore();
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

    /// The range of the pane's output to remove, once a watch replaced a run: the
    /// offsets of the timeline already count without it.
    pub fn take_cut(&mut self) -> Option<Range<u64>> {
        self.cut.take()
    }

    /// Removes block `id`, the run of a watch which the command just started replaces,
    /// unless it has a bookmark. Its output leaves the pane too, for a replay not to
    /// bring it back, and the new run takes its fold.
    fn replace_run(&mut self, id: BlockId) {
        let Some(index) = self
            .blocks
            .iter()
            .position(|block| block.id == id && block.bookmark.is_none())
        else {
            return;
        };
        let Some(block) = self.blocks.remove(index) else {
            return;
        };
        self.current.folded = block.folded;
        self.evictions += 1;
        // A pane reopened from the history must not bring the run back either.
        if let Some((_, fingerprint)) = self.last_record.filter(|(recorded, _)| *recorded == id)
            && let Some(index) = self.fingerprints.iter().rposition(|f| *f == fingerprint)
        {
            self.fingerprints.remove(index);
        }
        self.remove_output(block.opened..block.closed);
    }

    /// Moves every offset for the `removed` range of the pane's output being gone.
    fn remove_output(&mut self, removed: Range<u64>) {
        let length = removed.end - removed.start;
        let moved = |offset: u64| {
            if offset >= removed.end {
                offset - length
            } else {
                offset.min(removed.start)
            }
        };
        for block in &mut self.blocks {
            block.opened = moved(block.opened);
            block.closed = moved(block.closed);
        }
        self.current.opened = moved(self.current.opened);
        self.current.ran_from = moved(self.current.ran_from);
        self.offset = moved(self.offset);
        self.tail = moved(self.tail);
        self.trim = self.trim.map(moved);
        self.privacy.shift(moved);
        // The server does not move the ranges it keeps.
        self.keep_changed = true;
        self.cut = Some(removed);
    }

    /// Folds the blocks, finished or current, that opened at one of `offsets`: the
    /// folds of a window detached then reattached, whose blocks were replayed.
    pub fn fold_opened(&mut self, offsets: &[u64]) {
        for block in &mut self.blocks {
            if block.kind == BlockKind::Shell && offsets.contains(&block.opened) {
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
            .filter(|block| block.folded && block.kind == BlockKind::Shell)
            .map(|block| block.opened)
            .chain(self.current.folded.then_some(self.current.opened))
            .collect()
    }

    /// Number of evictions and of runs replaced so far, see [`view::follow`].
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

    /// Every frozen terminal, top to bottom: each finished block's header, output, open
    /// structured view and open filter, then the current block's header. Each comes with the view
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
                let filtered = block
                    .filter
                    .view
                    .as_ref()
                    .map(|view| (RowSource::Filtered(block.id), &view.grid));
                [
                    (RowSource::Header(block.id), &block.header),
                    (RowSource::Output(block.id), &block.output),
                ]
                .into_iter()
                .chain(view)
                .chain(filtered)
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
            .chain(
                current
                    .filter
                    .view
                    .as_ref()
                    .map(|view| (RowSource::Filtered(current.id), &view.grid)),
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
                let filtered = block
                    .filter
                    .view
                    .as_mut()
                    .map(|view| (RowSource::Filtered(block.id), &mut view.grid));
                [
                    (RowSource::Header(block.id), &mut block.header),
                    (RowSource::Output(block.id), &mut block.output),
                ]
                .into_iter()
                .chain(view)
                .chain(filtered)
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
            .chain(
                current
                    .filter
                    .view
                    .as_mut()
                    .map(|view| (RowSource::Filtered(current.id), &mut view.grid)),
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
        if let Some(view) = slot.structured.view.take() {
            *slot.scroll = 0;
            if view.result_text().is_some() {
                // The top of a finished output, the end of a running one.
                if id != self.current.id
                    && let Some(block) = self.block_mut(id)
                {
                    block.scroll = usize::MAX;
                }
                self.restore_filter(id, columns);
            }
            return true;
        }
        // An open filter with a JSON result shows that result.
        let view = if let Some((format, data, text)) = self.set_filter_aside(id) {
            StructuredView::open(format, data, columns, &label).of_result(text)
        } else {
            let Some(Detection::Found(format, data, _)) =
                self.structured(id).map(|structured| &structured.detection)
            else {
                return false;
            };
            let view = StructuredView::open(*format, Arc::clone(data), columns, &label);
            self.close_filter(id);
            view
        };
        let Some(slot) = self.view_slot(id) else {
            return false;
        };
        slot.structured.view = Some(view);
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
        // A frozen view shows its own copy: its scroll stays.
        let frozen = self.is_frozen_on(id);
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
        self.offer_jq(id);
        let current = &mut self.current;
        // The view of a filtered result does not follow the output.
        let Some(view) = current
            .structured
            .view
            .as_mut()
            .filter(|view| view.result_text().is_none())
        else {
            return false;
        };
        let before = view.grid.screen_lines();
        view.redraw(&data, columns, &self.filter_label);
        // A scrolled block keeps its rows in place; one at its bottom follows.
        if current.scroll > 0 && !frozen {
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
        let text = if let Some(text) = view.result_text() {
            text.to_owned()
        } else if id == self.current.id {
            self.current.live_scan.analyzed().clone()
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
        if let Some(block) = self.block(id) {
            return block.folded;
        }
        self.frozen_view
            .as_ref()
            .is_some_and(|frozen| frozen.id == id && frozen.folded)
    }

    /// Folds block `id` when it is unfolded, unfolds it otherwise.
    pub fn toggle_fold(&mut self, id: BlockId) {
        if id == self.current.id {
            self.current.folded = !self.current.folded;
        } else if let Some(block) = self.block_mut(id) {
            block.folded = !block.folded;
        } else if let Some(frozen) = self.frozen_view.as_mut().filter(|frozen| frozen.id == id) {
            frozen.folded = !frozen.folded;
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
            .filter(|view| view.result_text().is_none())
            .is_some_and(|view| match &detection {
                Detection::Found(format, ..) => *format != view.format,
                Detection::None => true,
                Detection::Pending | Detection::Queued => false,
            });
        if other {
            block.structured.view = None;
        }
        let detected = matches!(detection, Detection::Found(..) | Detection::None);
        block.structured.detection = detection;
        if detected {
            self.offer_jq(id);
        }
        // A frozen view shows its own copy: its scroll stays.
        if other
            && !self.is_frozen_on(id)
            && let Some(block) = self.block_mut(id)
        {
            block.scroll = 0;
        }
    }

    /// Reflows block `id` (or the current header) when it was frozen with other columns
    /// than `columns`. Returns whether it changed.
    pub fn reflow(&mut self, id: BlockId, columns: usize) -> bool {
        if let Some(block) = self.blocks.iter_mut().find(|block| block.id == id) {
            let mut stale = block.header.columns() != columns || block.output.columns() != columns;
            block.reflow(columns);
            stale |= redraw_view(&mut block.structured, columns, &self.filter_label);
            stale |= block.filter.redraw(columns, self.filter_lang);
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
        stale |= redraw_view(&mut self.current.structured, columns, &self.filter_label);
        stale |= self.current.filter.redraw(columns, self.filter_lang);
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
            for (origin, signal, offset, replayed) in mem::take(&mut self.pending) {
                self.signal(term, origin, signal, offset, replayed, now);
            }
        }
        match chunk {
            Chunk::Bytes(_) => {
                self.current.live_scan.bytes_arrived();
                self.current.filter.output_arrived();
            }
            Chunk::Signal(origin, signal) if alt => {
                self.pending
                    .push((origin, signal, self.offset, self.replaying));
            }
            Chunk::Signal(origin, signal) => {
                self.signal(term, origin, signal, self.offset, self.replaying, now);
            }
            // A full-screen program cuts no block, now or once it is gone.
            Chunk::Mark(_) if alt => {}
            Chunk::Mark(mark) => {
                self.mark(term, mark, self.offset, self.replaying, now);
            }
            Chunk::Clear if alt => {}
            Chunk::Clear => {
                self.end_watch(watch::End::Cleared);
                self.clear(term);
            }
            Chunk::Notify(notice) => self.notices.push(PaneNotice::Program(notice)),
            // Shown at once, even on the alternate screen: full-screen programs report
            // progress too.
            Chunk::Progress(report) => {
                self.progress = Progress::apply(self.progress, report, now);
            }
            // Keyboard requests, handled by the PTY thread.
            Chunk::ModifyOtherKeys(_) | Chunk::ModifyOtherKeysQuery | Chunk::VersionQuery => {}
        }
        self.alternate = term.mode().contains(TermMode::ALT_SCREEN);
        if self.current.phase == Phase::Running && !self.alternate {
            let grid = term.grid();
            self.current.printed = grid.history_size() + grid.cursor.point.line.0.max(0) as usize;
        }
    }

    /// Applies `signal`, sent with the token of `origin`, whose sequence ends at the
    /// absolute offset `offset`. Ignored when that token may not send it.
    fn signal<L: EventListener>(
        &mut self,
        term: &mut Term<L>,
        origin: Origin,
        signal: Signal,
        offset: u64,
        replayed: bool,
        now: Instant,
    ) {
        self.rebuild_for(&origin, &signal);
        if !self.permits(&origin, &signal) {
            return;
        }
        if self.integration_signal(term, &signal, offset, replayed, now) {
            return;
        }
        match (signal, self.current.phase) {
            (Signal::Time { time }, Phase::Prompt) => {
                self.current.started_at = Some(time);
                self.current.shell_time = Some(time);
            }
            (Signal::Start { command }, Phase::Prompt) => {
                let header = detach_header(term, self.scrollback);
                self.start_block(header, command, offset, replayed, now);
            }
            (Signal::Duration { duration }, Phase::Running) => {
                self.current.duration = Some(duration);
            }
            (Signal::End { status }, Phase::Running) => {
                self.end_block(term, status, offset, replayed, now);
            }
            (Signal::Cancel, Phase::Prompt) if self.current.editing => {
                self.finish_prompt(term, Status::Cancelled, offset);
            }
            (Signal::Stashed, Phase::Prompt) if !replayed => self.line_run.stashed(now),
            (Signal::Entered { ok }, Phase::Prompt) if !replayed => self.line_run.entered(ok, now),
            (
                Signal::Prompt {
                    indented,
                    run,
                    restore,
                    rundir,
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
                self.current.rundir = rundir;
                self.current.prompt_start = Some((line, cursor.column));
                self.current.prompt_indented = indented;
            }
            (Signal::Enter { id, host, home }, _) => {
                self.enter_level(term, id, host, home, offset, replayed);
            }
            (Signal::Leave { id, status }, _) => {
                self.end_watch(watch::End::HostChanged);
                self.leave(term, id, status, offset, now);
            }
            (Signal::Cwd { path }, phase) => self.change_directory(path, phase),
            // The variables of a remote shell say nothing about local files.
            (Signal::Env { name, value }, _) if self.levels.is_empty() => {
                self.env.set(name, value);
            }
            (
                Signal::SshMode {
                    id,
                    host,
                    token,
                    alias,
                },
                _,
            ) => {
                self.request_mode(&origin, id, host, token, alias);
            }
            (
                Signal::ShellMode {
                    id,
                    kind,
                    name,
                    token,
                },
                _,
            ) => self.announce_shell(&origin, id, kind, name, token),
            (Signal::Unsupported { host, reason }, _) => {
                let host = match &origin {
                    Origin::Local => host,
                    Origin::Connection(token) => self
                        .token_host(token)
                        .map_or(host, |announced| announced.to_string()),
                };
                self.ssh_events.push(SshEvent::Unsupported { host, reason });
            }
            // A start while running (missed end), an end or a cancel at the prompt, a
            // prompt while running: ignored.
            _ => {}
        }
    }

    /// An `enter` signal: opens the level of the connection `id`.
    fn enter_level<L: EventListener>(
        &mut self,
        term: &mut Term<L>,
        id: u64,
        host: String,
        home: String,
        offset: u64,
        replayed: bool,
    ) {
        self.end_watch(watch::End::HostChanged);
        // The announced host, not what the host says of itself.
        let level = Level {
            host: self.link_host(id).unwrap_or_else(|| host.into()),
            alias: self.link_alias(id),
            kind: self.link_kind(id),
            id,
            home,
            cwd: String::new(),
        };
        let shell_time = self.current.shell_time;
        let ran_from = self.current.ran_from;
        if self.enter(term, level, offset) {
            // The `ssh` command typed here, before the blocks of its host.
            self.record(ran_from, shell_time, None, Ending::signalled(replayed));
            self.evict();
        }
    }

    /// A `cwd` signal received in `phase`.
    fn change_directory(&mut self, path: String, phase: Phase) {
        // While a command runs, the directory stays the one it started in: a `cwd`
        // then says where the command left the shell.
        let directory = Some(PathBuf::from(&path));
        match phase {
            Phase::Prompt => self.current.directory = directory,
            Phase::Running => self.current.end_directory = directory,
        }
        self.level_directory(&path);
        // `/proc` only tells the directory of the shell Graphene started: that of a
        // local sub-shell is the one it tells.
        if !self.levels.is_empty() && self.remote().is_none() {
            self.marks.tell_directory(PathBuf::from(path));
        }
    }

    /// `command` starts: `header`, the prompt drawn for the current block with the typed
    /// line, heads it. Its signal or mark ends at the offset `offset`.
    fn start_block(
        &mut self,
        header: Term<VoidListener>,
        command: String,
        offset: u64,
        replayed: bool,
        now: Instant,
    ) {
        self.line_run.new_line(false);
        self.current.header = Some(header);
        self.current.command = command;
        self.current.phase = Phase::Running;
        self.current.editing = false;
        self.current.started = Some(now);
        self.current.ran_from = offset;
        self.current.replayed = replayed;
        let replaced = self
            .watch
            .as_mut()
            .and_then(|watch| watch.started(self.current.id));
        // Without a `time` signal, Graphene's clock, which says nothing about a
        // replayed command.
        self.current.started_at = self
            .current
            .started_at
            .or_else(|| (!replayed).then(SystemTime::now));
        if let Some(id) = replaced
            && !replayed
        {
            self.replace_run(id);
        }
    }

    /// The running command ended with `status`: the live grid becomes its output and
    /// the block joins the finished ones.
    fn end_block<L: EventListener>(
        &mut self,
        term: &mut Term<L>,
        status: Option<i32>,
        offset: u64,
        replayed: bool,
        now: Instant,
    ) {
        let status = Status::from_signal(status);
        let shell_duration = self.current.duration;
        let shell_time = self.current.shell_time;
        // The notice of a replayed command is dropped: zero is never shown.
        let duration = self.current.duration.or_else(|| self.current.measured(now));
        self.current.duration = duration;
        self.progress = None;
        // The lines that reached the history between two reads.
        if !replayed {
            self.scan_output_triggers(term);
        }
        let changed = self.watch.as_mut().and_then(|watch| watch.ended(status));
        self.notices.push(PaneNotice::CommandFinished {
            command: self.current.command.clone(),
            status,
            duration: duration.unwrap_or_default(),
            triggered: self.current.triggered,
            unchanged: changed == Some(false),
        });
        let ran_from = self.current.ran_from;
        // The `ssh` of the block never opened a level: `enter` would have ended it.
        let reconnect = self.current.connection.and_then(|id| {
            let Status::Failure(code) = status else {
                return None;
            };
            self.reconnect_offer(id, Some(code))
        });
        let output = detach(term, self.scrollback);
        let block = self.finish(term, output, status, offset);
        block.reconnect = reconnect;
        // A `clear` command: its block is empty, the next prompt goes on top.
        if block.pin_top && block.output_is_empty() {
            block.pin_top = false;
            self.current.pin_top = true;
        }
        // Before the block may be evicted.
        self.record(
            ran_from,
            shell_time,
            shell_duration,
            Ending::signalled(replayed),
        );
        self.evict();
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
        next.host = self.block_host();
        next.bookmark = self.restoring.get(&offset).cloned();
        let current = mem::replace(&mut self.current, next);
        let header = current.header.unwrap_or_else(|| empty_term(term.columns()));
        // The frozen output is analyzed anew.
        let mut structured = current.structured;
        structured.detection = Detection::Pending;
        self.keep_changed |= current.bookmark.is_some();
        let diagnosis = match status {
            Status::Failure(code) => Diagnosis::of(
                code,
                &current.command,
                &last_lines(&output),
                current.host.is_some() || current.remote_output,
            ),
            _ => None,
        };
        let index = self.blocks.len();
        self.blocks.push_back(Block {
            id: current.id,
            kind: BlockKind::Shell,
            header,
            output,
            command: current.command,
            directory: current.directory,
            end_directory: current.end_directory,
            status,
            interrupted: false,
            started_at: current.started_at,
            duration: current.duration,
            folded: current.folded,
            scroll: current.scroll,
            pin_top: current.pin_top,
            opened: current.opened,
            closed: offset,
            bookmark: current.bookmark,
            host: current.host,
            remote_output: current.remote_output,
            reconnect: None,
            structured,
            filter: current.filter,
            diagnosis,
        });
        self.finish_filter(current.id);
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
        // A block of the output of the pane was dropped, not only a restored one.
        let mut trimmed = false;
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
            trimmed |= block.kind == BlockKind::Shell;
            self.tail = self.tail.max(block.closed);
            self.blocks.remove(index);
            evicted = true;
        }
        if evicted {
            self.evictions += 1;
        }
        if trimmed {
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

/// The last rows of a frozen output, where a failure says why, the wrapped lines
/// joined.
fn last_lines(output: &Term<VoidListener>) -> String {
    const ROWS: i32 = 60;
    let last = output.bottommost_line();
    let first = output.topmost_line().max(last - ROWS);
    output.bounds_to_string(
        Point::new(first, Column(0)),
        Point::new(last, output.last_column()),
    )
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

/// Draws the structured view of a block again for `columns`, from the data found in its
/// output, or from its own for the view of a filtered result. Returns whether it did.
fn redraw_view(structured: &mut Structured, columns: usize, filter_label: &str) -> bool {
    let Some(view) = structured.view.as_mut() else {
        return false;
    };
    let data = if view.result_text().is_some() {
        Arc::clone(view.data())
    } else if let Detection::Found(_, data, _) = &structured.detection {
        Arc::clone(data)
    } else {
        return false;
    };
    view.redraw(&data, columns, filter_label)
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
    copy_rows(grid, lead..lines)
}

/// A frozen terminal holding `rows` of the frozen `grid`, which are not empty.
fn copy_rows(grid: &Grid<Cell>, rows: Range<usize>) -> Term<VoidListener> {
    let lines = rows.len();
    let mut term = empty_term_sized(grid.columns(), lines);
    let target = term.grid_mut();
    for line in 0..lines {
        target[Line(line as i32)] = grid[Line((rows.start + line) as i32)].clone();
    }
    target.cursor = grid.cursor.clone();
    let cursor = grid.cursor.point.line.0 - rows.start as i32;
    target.cursor.point.line = Line(cursor.clamp(0, lines as i32 - 1));
    term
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
pub(crate) mod testing;

#[cfg(test)]
mod tests;
