//! A pane: one shell and everything the window keeps about it (grid placement,
//! selection, scrolling, mouse reporting, title).
//!
//! A pane never touches the window: it records that it needs a redraw and the text it
//! wants in the primary selection, and the window drains both (see
//! [`Pane::take_redraw`] and [`Pane::take_primary`]), so a hidden pane never redraws.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Point};
use alacritty_terminal::term::{self, Term, TermMode};
use alacritty_terminal::vte::ansi::Processor;
use winit::dpi::PhysicalPosition;
use winit::event::MouseScrollDelta;
use winit::keyboard::{ModifiersState, PhysicalKey};

use super::path_lookup::{self, PathKey};
use crate::assistant::Action as Asked;
use crate::assistant::answer::{self, Prompt, Refusal};
use crate::assistant::context::{self as block_context, Context};
use crate::config::{BlocksConfig, MAX_FONT_SIZE, MIN_FONT_SIZE};
use crate::i18n::{self, Lang, Msg, TerminalMsg};
use crate::input;
use crate::input::input_editor::{self, EditorCommand};
use crate::input::keyboard_protocol::{KeyInput, SentKeys};
use crate::input::line_edit::LineEdit;
use crate::input::mouse;
use crate::input::platform::Platform;
use crate::platform::clipboard::{self, Content};
use crate::platform::notifications::limit::Outbox;
use crate::renderer::chrome::command_palette::PaneContext;
use crate::renderer::chrome::context_menu::{BlockState, BlockTarget, FilterMenu};
use crate::renderer::frame;
use crate::renderer::graphics;
use crate::search::pane_search::SearchState;
use crate::search::selection::{self, ClickTracker, SelectionSnapshot};
use crate::search::timeline_selection::{self, End, TimelineSelection};
use crate::state::history::{Fingerprint, Record};
use crate::terminal::context::RuleContext;
use crate::terminal::copy_mode::{CopyArrow, CopyMode, CopyMotion, CopySelect};
use crate::terminal::hints::HintMode;
use crate::terminal::layout::{BarButton, GridLayout, Hit};
use crate::terminal::links::{self, Link};
use crate::terminal::progress::{self, Progress};
use crate::terminal::tmux::session::ControlSession;
use crate::terminal::watch::{self, files};
use crate::terminal::{EventProxy, PaneId, Terminal};
use crate::timeline::ShellEnv;
use crate::timeline::block_actions::{self, Direction, Part};
use crate::timeline::block_selection::BlockSelection;
use crate::timeline::bookmarks::BookmarkedBlock;
use crate::timeline::compare::{comparable, markable, previous_run};
use crate::timeline::explanation::ButtonKind;
use crate::timeline::export;
use crate::timeline::filter::command::Shell;
use crate::timeline::filter::render::Action as FilterAction;
use crate::timeline::filter::worker::Answer;
use crate::timeline::filter::{Filter, FilterCopy};
use crate::timeline::fold_animation::FoldAnimations;
use crate::timeline::rerun::{self, Directories, RunIn, Unavailable};
use crate::timeline::stopwatch::Stopwatch;
use crate::timeline::structured::Detection;
use crate::timeline::structured::StructuredView;
use crate::timeline::structured::copy::{Extract, Job, Scope, ViewMenu};
use crate::timeline::structured::render::Action as ViewAction;
use crate::timeline::view::{self, Anchor, RowSource, ScrollTarget, ViewRow};
use crate::timeline::{BlockId, Phase, Timeline};
use crate::workspace::{FontOffsetSource, ProfileSource, ProgressSource, TitleSource};

/// How often a pane without OSC title has its fallback title (its directory) read
/// again from `/proc`.
pub const TITLE_REFRESH: Duration = Duration::from_secs(1);

/// How long after some output the context is read, so that the program it announces has
/// started.
const CONTEXT_DELAY: Duration = Duration::from_millis(200);

/// When to read a context last read at `read`, after output at `now`.
fn context_due(read: Option<Instant>, now: Instant) -> Instant {
    let soonest = now + CONTEXT_DELAY;
    read.map_or(soonest, |read| soonest.max(read + TITLE_REFRESH))
}

/// What a pane does once its program ends (see `-E`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Hold {
    /// The pane closes with its program (shell, `-e`).
    #[default]
    Off,
    /// `-E`: the pane stays open once its program ends.
    Armed,
    /// The program ended: the message is shown, the next key closes the pane.
    Waiting,
}

/// What the end of a pane's program calls for, by [`Hold::program_ended`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldStep {
    /// Close the pane, as without `-E`.
    Close,
    /// Show the end message, then wait for a key.
    ShowExit,
    /// Nothing: the message is already shown (the `Exit` after a `ChildExit`).
    Nothing,
}

impl Hold {
    /// Moves to the state after the program ended and tells what to do.
    pub fn program_ended(&mut self) -> HoldStep {
        match self {
            Hold::Off => HoldStep::Close,
            Hold::Armed => {
                *self = Hold::Waiting;
                HoldStep::ShowExit
            }
            Hold::Waiting => HoldStep::Nothing,
        }
    }
}

pub struct Pane {
    pub id: PaneId,
    pub terminal: Terminal,
    pub layout: GridLayout,
    /// The assistant of the pane: its conversation and its running request.
    pub assistant: crate::assistant::chat::Chat,
    /// Last title set by the shell or a program (OSC 0/2), `None` after a reset.
    pub title: Option<String>,
    /// Gap, in logical points, between the pane's font size and the configured one:
    /// `0.0` while the pane follows the configuration (see [`pane_font_size`]).
    pub font_offset: f32,
    /// Name of the profile the pane was opened with.
    pub profile: Option<String>,
    /// Command line to type once the shell reads one (see [`Self::type_startup_line`]).
    pub startup_line: Option<String>,
    /// Profiles of the rules matching [`Self::context`], in the order of the rules; their
    /// appearance goes over that of [`Self::profile`].
    pub rule_profiles: Vec<String>,
    /// What ran in the pane when the rules were last checked.
    pub context: Option<RuleContext>,
    /// When [`Self::context`] was last read.
    context_read: Option<Instant>,
    /// When it is to be read again.
    context_due: Option<Instant>,
    /// Fractional lines accumulated from touchpad scrolling.
    scroll_accumulator: f64,
    click_tracker: ClickTracker,
    /// Gesture owned by the application (mouse reporting).
    pub app_mouse: mouse::Reporter,
    /// Finished selection of the live grid kept while its text is unchanged.
    selection_snapshot: Option<SelectionSnapshot>,
    /// Block whose view filter was given the keyboard last, see [`Self::structured_focused`].
    structured_focus: Option<BlockId>,
    /// Block whose output filter was given the keyboard last, see
    /// [`Self::text_filter_focused`].
    filter_focus: Option<BlockId>,
    /// The view the last context menu opened on, as it was then.
    view_menu_source: RefCell<Option<(BlockId, Job)>>,
    /// Keyboard selection at the prompt waiting for the shell to move its cursor.
    extend_pending: Option<input_editor::PendingExtend>,
    /// `SelectAll` waiting for the cursor to reach the start of the command.
    select_all_wait: Option<input_editor::SelectAllWait>,
    /// Text selection over the timeline, set on the grids it covers.
    pub selection: Option<TimelineSelection>,
    /// Block selected whole by a margin click or a block navigation, shown as a
    /// highlighted card instead of highlighted cells.
    pub block_selection: BlockSelection,
    /// What the view looked like at the last frame, to keep it still while output
    /// arrives.
    pub anchor: Cell<Anchor>,
    /// Fold chevrons of the last frame, animated when their fold changes.
    pub fold_animations: RefCell<FoldAnimations>,
    /// When the fallback title was last read, `None` before the first time.
    title_checked: Option<Instant>,
    /// The pane changed what it shows since the window last asked.
    redraw: Cell<bool>,
    /// Text to put in the primary selection, waiting for the window.
    primary: Option<String>,
    /// Notices raised while the pane was not watched, reset once it is. Change it with
    /// [`Self::add_unseen`] and [`Self::clear_unseen`], which redraw the pane.
    unseen: u32,
    /// The notifications of the pane on their way to the desktop.
    pub outbox: Outbox,
    /// The timeline's progress as last read by the window (see [`Self::sync_progress`]).
    progress_seen: Option<Progress>,
    /// What the pane does once its program ends (see `-E`).
    pub hold: Hold,
    /// The tmux session the pane controls, `None` outside of `tmux -CC`.
    pub tmux: Option<ControlSession>,
    /// The directory read last, for a shell that ended and can no longer be asked.
    last_dir: RefCell<Option<PathBuf>>,
    /// The font offset of the session to come, the one it had before the window was closed.
    pub tmux_font_offset: f32,
    /// The open search bar, `None` while it is closed.
    pub search: Option<SearchState>,
    /// The hint mode, `None` while it is off.
    pub hints: Option<HintMode>,
    /// The copy mode, `None` while it is off: see [`Pane::enter_copy_mode`].
    pub copy: Option<CopyMode>,
    /// The keys whose press was written to the program, which owe it their release.
    sent_keys: SentKeys,
    /// Generation of the triggers the timeline was last given.
    pub trigger_generation: Cell<u64>,
    /// Whether the timeline knows where to record its blocks.
    pub records_history: Cell<bool>,
    /// Whether the pane is private, see [`Pane::set_private`].
    private: bool,
    /// Whether the timeline was last told to cut blocks at standard marks.
    pub standard_marks: Cell<bool>,
    /// What the timeline was last told to show in the header bars.
    pub bar: Cell<BlocksConfig>,
    /// Language of the failure explanations given to the timeline, `None` for none.
    pub explanations: Cell<Option<Lang>>,
    /// The live duration shown by the last frame, `None` without one.
    pub stopwatch: Cell<Option<Stopwatch>>,
    /// The thread watching the files of [`Timeline::watch`].
    watcher: Option<files::FileWatcher>,
}

/// Why a watch stopped by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchStopped {
    Ended(watch::End),
    /// The command could no longer be run.
    Refused(Unavailable),
}

/// `read`, kept in `last`; the last one kept when nothing could be read.
fn remember_dir(last: &RefCell<Option<PathBuf>>, read: Option<PathBuf>) -> Option<PathBuf> {
    match read {
        Some(dir) => {
            *last.borrow_mut() = Some(dir.clone());
            Some(dir)
        }
        None => last.borrow().clone(),
    }
}

impl ProgressSource for Pane {
    fn progress(&self) -> Option<Progress> {
        self.progress_seen
    }
}

impl TitleSource for Pane {
    fn osc_title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    fn remote_title(&self) -> Option<String> {
        let timeline = lock(&self.terminal.timeline);
        let level = timeline.remote()?;
        Some(crate::workspace::remote_title(
            &level.host,
            &level.cwd,
            &level.home,
        ))
    }

    fn current_dir(&self) -> Option<PathBuf> {
        remember_dir(&self.last_dir, self.terminal.title_dir())
    }

    fn shell_name(&self) -> Option<String> {
        self.terminal.shell_name()
    }
}

impl ProfileSource for Pane {
    fn fingerprints(&self) -> Vec<Fingerprint> {
        lock(&self.terminal.timeline).fingerprints().collect()
    }

    fn private(&self) -> bool {
        self.private
    }

    fn profile(&self) -> Option<&str> {
        self.profile.as_deref()
    }
}

impl FontOffsetSource for Pane {
    fn font_offset(&self) -> f32 {
        self.font_offset
    }
}

impl Pane {
    pub fn new(id: PaneId, terminal: Terminal, layout: GridLayout, font_offset: f32) -> Self {
        Self {
            id,
            assistant: Default::default(),
            terminal,
            layout,
            title: None,
            last_dir: RefCell::default(),
            font_offset,
            profile: None,
            startup_line: None,
            rule_profiles: Vec::new(),
            context: None,
            context_read: None,
            context_due: None,
            scroll_accumulator: 0.0,
            click_tracker: ClickTracker::default(),
            app_mouse: mouse::Reporter::default(),
            selection_snapshot: None,
            structured_focus: None,
            filter_focus: None,
            view_menu_source: RefCell::new(None),
            extend_pending: None,
            select_all_wait: None,
            selection: None,
            block_selection: BlockSelection::default(),
            anchor: Cell::default(),
            fold_animations: RefCell::default(),
            title_checked: None,
            redraw: Cell::new(false),
            primary: None,
            unseen: 0,
            outbox: Outbox::default(),
            progress_seen: None,
            hold: Hold::Off,
            tmux: None,
            tmux_font_offset: 0.0,
            search: None,
            hints: None,
            copy: None,
            sent_keys: SentKeys::default(),
            trigger_generation: Cell::new(0),
            records_history: Cell::new(false),
            private: false,
            standard_marks: Cell::new(true),
            bar: Cell::default(),
            explanations: Cell::default(),
            stopwatch: Cell::default(),
            watcher: None,
        }
    }

    /// Whether nothing of the pane goes to the block history.
    pub fn private(&self) -> bool {
        self.private
    }

    /// Turns the private mode of the pane on or off.
    pub fn set_private(&mut self, private: bool) {
        self.private = private;
        lock(&self.terminal.timeline).set_private(private);
    }

    /// Records the command still running as interrupted, the pane being about to close
    /// (see [`Timeline::interrupt`]).
    pub fn interrupt_command(&self, now: Instant) {
        let mut term = self.terminal.term.lock();
        lock(&self.terminal.timeline).interrupt(&mut *term, now);
    }

    /// Prepares the pane, just reopened, for the output of the closed one, found by
    /// `fingerprints`. With the history off, `hint` says what turning it on would keep.
    /// Returns whether the blocks are to be asked to the history.
    pub fn reopen_output(&self, fingerprints: &[Fingerprint], history: bool, hint: &str) -> bool {
        let columns = self.terminal.term.lock().columns();
        let mut timeline = lock(&self.terminal.timeline);
        timeline.reopen(fingerprints);
        if !history {
            timeline.restore_hint(hint, columns);
        }
        history && !fingerprints.is_empty()
    }

    /// The fingerprints of the output the pane got back when reopened, none for
    /// another pane.
    pub fn restored_fingerprints(&self) -> Vec<Fingerprint> {
        lock(&self.terminal.timeline).saved_restored().to_vec()
    }

    /// Shows the blocks of `records` above those of the reopened pane, then `separator`.
    pub fn show_restored(&self, records: &[Record], separator: &str) {
        let columns = self.terminal.term.lock().columns();
        lock(&self.terminal.timeline).restore(records, separator, columns);
    }

    /// The pane's program ended (see [`Timeline::program_ended`]).
    pub fn mark_ended(&self) {
        lock(&self.terminal.timeline).program_ended();
    }

    /// The program that closing the pane ends, `None` when it only runs its shell or goes on
    /// in tmux.
    pub fn program_to_end(&self) -> Option<String> {
        if self.terminal.tmux_pane().is_some() {
            return None;
        }
        self.terminal.foreground_program()
    }

    /// Types [`Self::startup_line`] once, when the shell reads a line.
    pub fn type_startup_line(&mut self) {
        if self.startup_line.is_some()
            && self.terminal.takes_a_line()
            && let Some(mut line) = self.startup_line.take()
        {
            line.push('\r');
            self.terminal.write(line.into_bytes());
        }
    }

    /// Writes the message `text` on lines of its own in the live grid, and redraws.
    pub fn show_message(&self, text: &str) {
        write_exit(&mut self.terminal.term.lock(), text);
        self.request_redraw();
    }

    /// Reads the timeline's progress; whether it changed since the last read.
    pub fn sync_progress(&mut self) -> bool {
        let progress = lock(&self.terminal.timeline).progress;
        let changed = progress != self.progress_seen;
        self.progress_seen = progress;
        changed
    }

    /// Drops the progress, from the pane and its timeline, once it expired at `now`;
    /// whether it did.
    pub fn expire_progress(&mut self, now: Instant) -> bool {
        let mut timeline = lock(&self.terminal.timeline);
        progress::expire(&mut self.progress_seen, &mut timeline.progress, now)
    }

    /// Notices raised while the pane was not watched.
    pub fn unseen(&self) -> u32 {
        self.unseen
    }

    /// Counts one more unseen notice.
    pub fn add_unseen(&mut self) {
        self.unseen = self.unseen.saturating_add(1);
        self.request_redraw();
    }

    /// Resets the unseen notices (see [`crate::platform::notifications::clear`]): the command
    /// closing the pane's notification, `None` when nothing was unseen. The notification
    /// still waiting is dropped, so none shows after it.
    pub fn clear_unseen(&mut self) -> Option<crate::platform::notifications::backend::Command> {
        self.outbox.clear();
        let command = crate::platform::notifications::clear(&mut self.unseen, self.id);
        if command.is_some() {
            self.request_redraw();
        }
        command
    }

    pub(crate) fn request_redraw(&self) {
        self.redraw.set(true);
    }

    /// Whether the pane changed what it shows since [`Self::take_redraw`] was last called.
    pub fn redraw_pending(&self) -> bool {
        self.redraw.get()
    }

    /// Whether the pane needs a redraw since the last call.
    pub fn take_redraw(&self) -> bool {
        self.redraw.replace(false)
    }

    /// Whether the pane has text for the primary selection, for [`Self::take_primary`].
    pub fn has_primary(&self) -> bool {
        self.primary.is_some()
    }

    /// Text the pane wants in the primary selection, since the last call.
    pub fn take_primary(&mut self) -> Option<String> {
        self.primary.take()
    }

    fn set_primary(&mut self, text: String) {
        self.primary = Some(text);
    }

    /// Whether the fallback title is due for a new read at `now` (see
    /// [`TITLE_REFRESH`]); marks it read when it is. Never due with an OSC title.
    pub fn title_refresh_due(&mut self, now: Instant) -> bool {
        if self.title.is_some() {
            return false;
        }
        let due = refresh_due(self.title_checked, now);
        if due {
            self.title_checked = Some(now);
        }
        due
    }

    /// Notes that what runs in the pane may have changed at `now`: its context is read
    /// again once [`CONTEXT_DELAY`] passed, and no more often than [`TITLE_REFRESH`].
    pub fn expect_context_change(&mut self, now: Instant) {
        self.context_due
            .get_or_insert_with(|| context_due(self.context_read, now));
    }

    /// Whether the context is to be read at `now`; marks it read when it is.
    pub fn take_context_due(&mut self, now: Instant) -> bool {
        if self.context_due.is_none_or(|due| due > now) {
            return false;
        }
        self.context_due = None;
        self.context_read = Some(now);
        true
    }

    /// When the context is to be read, if it is.
    pub fn context_deadline(&self) -> Option<Instant> {
        self.context_due
    }

    /// Places the pane in `layout`; the shell is resized only when its cell count
    /// changed.
    pub fn resize(&mut self, layout: GridLayout) {
        let changed = cells_changed(&self.layout, &layout);
        // The frozen screen of the hint mode no longer fits.
        if layout != self.layout {
            self.hints = None;
            self.leave_copy_mode();
        }
        self.layout = layout;
        if changed {
            self.terminal.resize(layout.window_size());
        }
        self.request_redraw();
    }

    pub fn mode(&self) -> TermMode {
        *self.terminal.term.lock().mode()
    }

    /// The modifyOtherKeys level (0, 1 or 2) set by the program in this pane.
    pub fn modify_other_keys(&self) -> u8 {
        self.terminal.modify_other_keys()
    }

    /// The keys whose press was written to the program (see [`SentKeys`]).
    pub fn sent_keys(&self) -> &SentKeys {
        &self.sent_keys
    }

    /// Notes that the press of `physical` was written to the program, so its release
    /// goes there too.
    pub fn press_sent(&mut self, physical: PhysicalKey) {
        let mode = self.mode();
        self.sent_keys.press(physical, mode);
    }

    /// Writes the release `input` when its press was sent to the program in a mode that
    /// reports releases. Unlike a press, it leaves the selection and the view alone.
    pub fn release_key(&mut self, input: &KeyInput) {
        let mode = self.mode();
        let modify_other_keys = self.modify_other_keys();
        if let Some(bytes) = self.sent_keys.release(input, mode, modify_other_keys) {
            self.terminal.write(bytes);
        }
    }

    /// Forgets the keys sent to the program, as when the window loses the focus.
    pub fn forget_sent_keys(&mut self) {
        self.sent_keys.clear();
    }

    /// Whether the rich input editor is active (see [`input_editor::rich_mode`]).
    pub fn rich_mode(&self, modifiers: ModifiersState) -> bool {
        let term = self.terminal.term.lock();
        let timeline = lock(&self.terminal.timeline);
        let current = timeline.current();
        input_editor::rich_mode(current.phase, current.editing, *term.mode(), modifiers)
    }

    /// Sends bytes typed on the keyboard: like any keystroke, they clear the selection
    /// and bring the view back to the bottom.
    pub fn type_bytes(&mut self, bytes: Vec<u8>) {
        self.stop_watch();
        self.clear_selection();
        self.scroll_to_bottom();
        self.terminal.write(bytes);
    }

    /// Runs an editor command at the prompt: a move clears the selection, an extension
    /// or `SelectAll` starts the keyboard selection; every command writes its private
    /// sequence, which the shell binds.
    pub fn run_editor_command(&mut self, command: EditorCommand) {
        self.stop_watch();
        // Any command abandons a `SelectAll` still waiting for the buffer start.
        self.select_all_wait = None;
        match command {
            EditorCommand::Move(_) => self.clear_selection(),
            EditorCommand::Extend(_) => self.start_extend(),
            EditorCommand::SelectAll => {
                // Two steps: the shell moves to the buffer start, where the selection
                // is anchored, then to the buffer end (see [`Pane::advance_select_all`]).
                self.clear_selection();
                let term = self.terminal.term.lock();
                self.select_all_wait =
                    Some(input_editor::SelectAllWait::start(&*term, Instant::now()));
            }
            EditorCommand::InsertNewline | EditorCommand::DeleteWord(_) => {}
        }
        self.scroll_to_bottom();
        self.terminal.write(input_editor::command_bytes(command));
    }

    /// Replaces the selection by `typed` when it lies in the input (see
    /// [`input_editor::input_selection`]): moves the shell cursor to its end, erases
    /// it and types `typed`, in one PTY write so no shell redraw interleaves, then
    /// clears it. Returns whether it did; otherwise the key keeps its normal path.
    pub fn replace_selection(&mut self, typed: &[u8]) -> bool {
        let bytes =
            {
                let term = self.terminal.term.lock();
                let timeline = lock(&self.terminal.timeline);
                let Some(bounds) = self.selection.as_ref().and_then(|selection| {
                    input_editor::input_selection(selection, &timeline, &*term)
                }) else {
                    return false;
                };
                input_editor::replacement_bytes(&*term, term.grid().cursor.point, bounds, typed)
            };
        self.stop_watch();
        self.clear_selection();
        self.scroll_to_bottom();
        self.terminal.write(bytes);
        true
    }

    /// Before an extension sequence is written: the selection to grow (a new one at the
    /// cursor without one), extended once the shell moved its cursor (see
    /// [`Pane::finish_extend`]).
    fn start_extend(&mut self) {
        self.block_selection = BlockSelection::default();
        let text = {
            let mut term = self.terminal.term.lock();
            let mut timeline = lock(&self.terminal.timeline);
            let selection =
                input_editor::extend_selection(self.selection.take(), &timeline, &*term);
            timeline_selection::apply(Some(&selection), &mut *term, &mut timeline);
            self.selection = Some(selection);
            self.selection_snapshot = SelectionSnapshot::capture(&*term);
            self.extend_pending = Some(input_editor::PendingExtend::at(&*term));
            timeline_selection::text(&*term, &timeline)
        };
        self.request_redraw();
        if let Some(text) = text.filter(|t| !t.is_empty()) {
            self.set_primary(text);
        }
    }

    /// When the `SelectAll` waiting for the start of the command gives up, if any.
    pub fn select_all_deadline(&self) -> Option<Instant> {
        self.select_all_wait
            .map(input_editor::SelectAllWait::deadline)
    }

    /// Second step of `SelectAll`: once the cursor reached the start of the command (it
    /// moved, or `now` is past the wait), anchors the selection there and asks the shell
    /// for the buffer end, which [`Pane::finish_extend`] then follows. Returns when the
    /// wait gives up, `None` when nothing waits.
    pub fn advance_select_all(&mut self, now: Instant) -> Option<Instant> {
        let wait = self.select_all_wait?;
        let ready = wait.ready(&*self.terminal.term.lock(), now);
        if !ready {
            return Some(wait.deadline());
        }
        self.select_all_wait = None;
        self.start_extend();
        self.terminal
            .write(input_editor::Sequence::BufferEnd.bytes());
        None
    }

    /// After new PTY output: once the shell moved its cursor for a pending extension,
    /// moves the selection end there, then keeps its text and writes it to the primary
    /// selection, as a mouse release does.
    pub fn finish_extend(&mut self) {
        self.advance_select_all(Instant::now());
        let Some(pending) = self.extend_pending else {
            return;
        };
        let text = {
            let mut term = self.terminal.term.lock();
            let mut timeline = lock(&self.terminal.timeline);
            let Some(cursor) = pending.moved(&*term) else {
                return;
            };
            let Some(selection) = self.selection.as_mut() else {
                self.extend_pending = None;
                return;
            };
            selection.update(input_editor::cursor_end(cursor), &*term);
            timeline_selection::apply(Some(selection), &mut *term, &mut timeline);
            self.selection_snapshot = SelectionSnapshot::capture(&*term);
            timeline_selection::text(&*term, &timeline)
        };
        self.extend_pending = None;
        self.request_redraw();
        if let Some(text) = text.filter(|t| !t.is_empty()) {
            self.set_primary(text);
        }
    }

    /// What lies under the pixel `position`, and whether it is a control of a card: the
    /// fold chevron or the bookmark icon.
    pub fn pointer_hit(&self, position: PhysicalPosition<f64>) -> (Hit, bool) {
        let term = self.terminal.term.lock();
        let mut timeline = lock(&self.terminal.timeline);
        let rows = shown_rows(&self.anchor, &term, &mut timeline);
        let hit = self.button_hit(&timeline, position, &rows, term.columns());
        let selecting = !self.block_selection.present(&timeline).is_empty();
        let hit = self.layout.with_checkbox(hit, position.x as f32, |row| {
            frame::checkbox_on_row(&*term, &timeline, &rows, row, selecting)
        });
        let over_control = match hit {
            Hit::Button { .. } | Hit::Checkbox { .. } => true,
            Hit::Chevron { row } => frame::has_chevron(&*term, &timeline, &rows, row),
            Hit::Bookmark { row } => frame::has_bookmark_control(&*term, &timeline, &rows, row),
            _ => false,
        };
        (hit, over_control)
    }

    /// What lies under the pixel `position` over the view `rows` of `columns` cells,
    /// the buttons of the header bars included.
    fn button_hit(
        &self,
        timeline: &Timeline,
        position: PhysicalPosition<f64>,
        rows: &[ViewRow],
        columns: usize,
    ) -> Hit {
        let x = position.x as f32;
        let hit = self.layout.hit(x, position.y as f32, rows);
        self.layout
            .with_button(hit, x, |id| frame::bar_buttons(timeline, id, columns))
    }

    /// The button of a header bar under the pixel `position`.
    pub fn bar_button_at(&self, position: PhysicalPosition<f64>) -> Option<BarButton> {
        match self.pointer_hit(position).0 {
            Hit::Button { button, .. } => Some(button),
            _ => None,
        }
    }

    /// Block whose checkbox is under the pixel `position`.
    pub fn checkbox_at(&self, position: PhysicalPosition<f64>) -> Option<BlockId> {
        match self.pointer_hit(position).0 {
            Hit::Checkbox { block, .. } => Some(block),
            _ => None,
        }
    }

    /// Where the menu of the button `button` of view row `row` opens: under it.
    pub fn bar_button_anchor(&self, row: usize, button: BarButton) -> Option<(f32, f32)> {
        let term = self.terminal.term.lock();
        let mut timeline = lock(&self.terminal.timeline);
        let rows = shown_rows(&self.anchor, &term, &mut timeline);
        let shown = rows.get(row)?;
        let buttons = frame::bar_buttons(&timeline, shown.block?, term.columns());
        let index = buttons
            .right_to_left()
            .position(|offered| offered == button)?;
        Some((
            self.layout
                .bar_button_left(index + usize::from(buttons.before_checkbox)),
            self.layout.row_top(shown.top) + self.layout.cell.height,
        ))
    }

    /// What `action` of the assistant is about on this pane, asked on the `clicked`
    /// block or on none (see [`block_context::target`]).
    pub fn assistant_target(
        &self,
        action: Asked,
        clicked: Option<BlockId>,
    ) -> Option<block_context::Target> {
        let timeline = lock(&self.terminal.timeline);
        block_context::target(
            &timeline,
            &self.block_selection,
            self.selection.is_some(),
            action,
            clicked,
        )
    }

    /// What a request of `action` sends about this pane, `None` when there is nothing
    /// to ask about.
    pub fn assistant_context(&self, action: Asked, clicked: Option<BlockId>) -> Option<Context> {
        let shell = self.terminal.shell_name();
        let directory = || {
            let directory = self.terminal.current_dir()?;
            Some(directory.to_string_lossy().into_owned())
        };
        if action == Asked::Suggest {
            return Some(Context::description(directory(), shell));
        }
        match self.assistant_target(action, clicked)? {
            block_context::Target::Block(id) => {
                Context::block(&lock(&self.terminal.timeline), id, shell)
            }
            block_context::Target::Selection => Some(Context::selection(
                self.selected_text()?,
                directory(),
                shell,
            )),
        }
    }

    /// Block whose assistant button is under the pixel `position`.
    pub fn assistant_button_at(&self, position: PhysicalPosition<f64>) -> Option<BlockId> {
        let term = self.terminal.term.lock();
        let mut timeline = lock(&self.terminal.timeline);
        let rows = shown_rows(&self.anchor, &term, &mut timeline);
        let (x, y) = (position.x as f32, position.y as f32);
        frame::assistant_buttons(&*term, &timeline, &rows)
            .into_iter()
            .find(|&(row, _)| self.layout.over_card_button(x, y, rows[row].top))
            .map(|(_, id)| id)
    }

    /// Block whose reconnect button is under the pixel `position`; `assistant` says
    /// whether the assistant buttons, above it, are shown.
    pub fn reconnect_button_at(
        &self,
        position: PhysicalPosition<f64>,
        assistant: bool,
    ) -> Option<BlockId> {
        let term = self.terminal.term.lock();
        let mut timeline = lock(&self.terminal.timeline);
        let rows = shown_rows(&self.anchor, &term, &mut timeline);
        let (x, y) = (position.x as f32, position.y as f32);
        frame::reconnect_button(&*term, &timeline, &rows, assistant)
            .filter(|&(row, _)| self.layout.over_card_button(x, y, rows[row].top))
            .map(|(_, id)| id)
    }

    /// The button of an explanation under the pixel `position`, with the command it
    /// sends; `None` while it cannot be pressed.
    pub fn suggestion_button_at(
        &self,
        position: PhysicalPosition<f64>,
    ) -> Option<(ButtonKind, String)> {
        let term = self.terminal.term.lock();
        let mut timeline = lock(&self.terminal.timeline);
        let rows = shown_rows(&self.anchor, &term, &mut timeline);
        let x = position.x as f32;
        let Hit::Cell {
            source: RowSource::Explanation(block),
            line,
            column,
            ..
        } = self.layout.hit(x, position.y as f32, &rows)
        else {
            return None;
        };
        // Right of the grid, the hit is clamped to the last column.
        if x >= self.layout.grid_right() {
            return None;
        }
        let line = usize::try_from(line.0).ok()?;
        timeline.suggestion_at(block, line, column, term.columns())
    }

    /// Block of the card under the pixel `position`, `None` off the cards.
    pub fn card_under(&self, position: PhysicalPosition<f64>) -> Option<BlockId> {
        let term = self.terminal.term.lock();
        let mut timeline = lock(&self.terminal.timeline);
        let rows = shown_rows(&self.anchor, &term, &mut timeline);
        let hit = self.layout.hit(position.x as f32, position.y as f32, &rows);
        card_for_hit(&hit, &rows)
    }

    /// Block a press at the pixel `position` selects through its status bar: the pointer
    /// is in the margin, beside its card.
    pub fn status_bar_at(&self, position: PhysicalPosition<f64>) -> Option<BlockId> {
        let term = self.terminal.term.lock();
        let mut timeline = lock(&self.terminal.timeline);
        let rows = shown_rows(&self.anchor, &term, &mut timeline);
        let hit = self.layout.hit(position.x as f32, position.y as f32, &rows);
        status_bar_block(&hit, &rows, &timeline)
    }

    /// Block of the menu under a hit: a finished one, or the command running. Blank
    /// space, gaps, the prompt and the alternate screen have no block target.
    pub fn block_at(&self, hit: &Hit) -> Option<BlockId> {
        let term = self.terminal.term.lock();
        let mut timeline = lock(&self.terminal.timeline);
        let rows = shown_rows(&self.anchor, &term, &mut timeline);
        block_for_hit(hit, &rows, &timeline)
    }

    /// Grid cell under the pixel `position`: the grid shown there and the point in it.
    /// `None` off the cells (margin, chevron, gap, blank space).
    pub fn cell_under(&self, position: PhysicalPosition<f64>) -> Option<(RowSource, Point)> {
        // The copy mode shows a frozen screen: nothing on it is read from the program.
        if self.copy.is_some() {
            return None;
        }
        match self.pointer_hit(position).0 {
            Hit::Cell {
                source,
                line,
                column,
                ..
            } => Some((source, Point::new(line, Column(column)))),
            _ => None,
        }
    }

    /// The link at `point` of the grid shown by `source` (see [`links::link_at`]).
    pub fn link_at(&self, source: RowSource, point: Point) -> Option<Link> {
        let term = self.terminal.term.lock();
        let timeline = lock(&self.terminal.timeline);
        let link = match source {
            RowSource::Live => links::link_at(&*term, point),
            source => view::frozen_term(&timeline, source).and_then(|t| links::link_at(t, point)),
        }?;
        let blocked = path_lookup::blocks_link(&timeline, source, &link, || {
            self.terminal.foreground_program()
        });
        (!blocked).then_some(link)
    }

    /// Whether `link` of the grid shown by `source` must not be opened (see
    /// [`path_lookup::blocks_link`]).
    pub fn blocks_link(&self, source: RowSource, link: &Link) -> bool {
        let timeline = lock(&self.terminal.timeline);
        path_lookup::blocks_link(&timeline, source, link, || {
            self.terminal.foreground_program()
        })
    }

    /// The path lookup of the cell at `point` of the grid shown by `source` (see
    /// [`path_lookup::request`]).
    pub fn path_request(&self, source: RowSource, point: Point) -> Option<PathKey> {
        let term = self.terminal.term.lock();
        let timeline = lock(&self.terminal.timeline);
        let (candidates, directories) = path_lookup::request(
            &term,
            &timeline,
            source,
            point,
            || self.terminal.foreground_program(),
            || self.terminal.local_dir(),
        )?;
        Some(PathKey {
            pane: self.id,
            source,
            candidates,
            directories,
        })
    }

    /// The directories of the block shown by `source`, else the shell's current one.
    pub fn directories_of(&self, source: RowSource) -> Vec<PathBuf> {
        let timeline = lock(&self.terminal.timeline);
        let block = match source {
            RowSource::Header(id)
            | RowSource::Output(id)
            | RowSource::Structured(id)
            | RowSource::Filtered(id)
            | RowSource::Bar(id)
            | RowSource::Summary(id)
            | RowSource::Explanation(id) => timeline.block(id),
            RowSource::Live => None,
        };
        let known = block.map_or_else(
            || timeline.current().directory.clone(),
            |block| block.directory.clone(),
        );
        drop(timeline);
        known
            .or_else(|| self.terminal.local_dir())
            .into_iter()
            .collect()
    }

    /// The variables of the pane's shell that choose an editor, those of Graphene for
    /// the ones the shell never sent.
    pub fn editor_variables(&self) -> ShellEnv {
        let mut variables = lock(&self.terminal.timeline).shell_env().clone();
        let of_graphene = |name| std::env::var(name).ok();
        variables.visual = variables.visual.or_else(|| of_graphene("VISUAL"));
        variables.editor = variables.editor.or_else(|| of_graphene("EDITOR"));
        variables
    }

    /// Whether the application captures the mouse over the rows of `source`: it
    /// enabled mouse reporting, and they are its rows (see [`mouse::reports_at`]).
    pub fn captures(&self, source: RowSource) -> bool {
        let mode = self.mode();
        mode.intersects(TermMode::MOUSE_MODE)
            && (mode.contains(TermMode::ALT_SCREEN) || source == RowSource::Live)
    }

    /// Rank of the last left press in its click series: 1, 2 or 3.
    pub fn last_clicks(&self) -> u8 {
        self.click_tracker.count()
    }

    /// Whether a mouse event over `hit` goes to the application when it captures the
    /// mouse (see [`mouse::reports_at`]).
    pub fn reports_at(&self, hit: &Hit) -> bool {
        mouse::reports_at(hit, self.mode().contains(TermMode::ALT_SCREEN))
    }

    /// Scrolls the timeline by `rows` rows (positive shows older blocks), stopping at
    /// its ends.
    pub fn scroll_timeline(&self, rows: isize) {
        self.scroll(ScrollTarget::Timeline, rows);
    }

    /// Scrolls `target` by `rows` rows (positive shows older rows), stopping at its ends:
    /// a block's output stops there, the timeline does not take over.
    fn scroll(&self, target: ScrollTarget, rows: isize) {
        let term = self.terminal.term.lock();
        let mut timeline = lock(&self.terminal.timeline);
        let lines = term.screen_lines();
        match target {
            ScrollTarget::Block(id) => {
                view::scroll_block(&mut timeline, &term, id, lines, rows);
            }
            ScrollTarget::Timeline => {
                view::scroll_timeline(&mut timeline, &term, lines, rows * 2);
            }
        }
        self.request_redraw();
    }

    /// Scrolls `lines` rows, positive toward older rows: the selected block when it can
    /// scroll, otherwise the timeline.
    pub fn scroll_line(&self, lines: isize) {
        self.scroll(self.keyboard_scroll_target(), lines);
    }

    /// `Shift+PageUp/PageDown`: scrolls the selected block by a page when it can scroll,
    /// otherwise the timeline. `pages` is positive toward older rows.
    pub fn scroll_page(&self, pages: isize) {
        self.scroll(self.keyboard_scroll_target(), pages * self.page_rows());
    }

    /// What a scrolling shortcut moves.
    fn keyboard_scroll_target(&self) -> ScrollTarget {
        let term = self.terminal.term.lock();
        let timeline = lock(&self.terminal.timeline);
        let lines = term.screen_lines();
        view::page_target(self.block_selection.focus(&timeline), |id| {
            view::can_scroll(&timeline, &*term, id, lines)
        })
    }

    /// Scrolls the timeline to its top.
    pub fn scroll_to_top(&self) {
        let term = self.terminal.term.lock();
        let mut timeline = lock(&self.terminal.timeline);
        let lines = term.screen_lines();
        timeline.scroll = view::max_timeline_scroll(&timeline, &term, lines);
        self.request_redraw();
    }

    /// Brings the view back to the bottom: the timeline and the current block at rest.
    pub fn scroll_to_bottom(&self) {
        let mut timeline = lock(&self.terminal.timeline);
        timeline.scroll = 0;
        timeline.current_mut().scroll = 0;
        self.request_redraw();
    }

    /// Rows scrolled by a page: the view lines.
    fn page_rows(&self) -> isize {
        self.layout.lines as isize
    }

    /// Changes the folds with `change`, given the block selection, then redraws.
    pub fn change_folds(&mut self, change: impl FnOnce(&mut Timeline, &BlockSelection)) {
        change(&mut lock(&self.terminal.timeline), &self.block_selection);
        self.request_redraw();
    }

    /// Folds the target blocks when one of them is unfolded, otherwise unfolds them. In
    /// copy mode, the target is the block of its cursor.
    pub fn toggle_fold(&mut self) {
        if self.copy.is_some() {
            self.change_copy(|mode, timeline, term| mode.toggle_fold(timeline, term));
            return;
        }
        self.change_folds(|timeline, selection| {
            timeline.toggle_fold_blocks(&block_actions::targets(timeline, selection));
        });
    }

    /// Whether the view shows a full-screen application: what it showed on entry while
    /// in copy mode.
    fn shows_full_screen(&self) -> bool {
        let term = self.terminal.term.lock();
        view::alternate(&lock(&self.terminal.timeline), &term)
    }

    /// Opens the search bar, or gives an open one the keyboard back with its text
    /// selected. Nothing while a full-screen application shows: the search only covers
    /// the history. Returns whether the bar is open.
    pub fn open_search(&mut self) -> bool {
        if self.shows_full_screen() {
            return false;
        }
        self.blur_filter();
        match &mut self.search {
            Some(search) => {
                search.focused = true;
                search.field.select_all();
            }
            None => self.search = Some(SearchState::new()),
        }
        self.request_redraw();
        true
    }

    /// Closes the search bar. The view stays where the last match left it.
    pub fn close_search(&mut self) {
        if self.search.take().is_some() {
            self.request_redraw();
        }
    }

    /// Searches again after the query changed, the pane being at `revision`, and shows
    /// the new current match.
    pub fn search_edited(&mut self, revision: u64) {
        {
            let term = self.terminal.term.lock();
            let mut timeline = lock(&self.terminal.timeline);
            let Some(search) = self.search.as_mut() else {
                return;
            };
            let rows = shown_rows(&self.anchor, &term, &mut timeline);
            search.requery(&timeline, &*term, &rows, revision);
            show_match(search, &mut self.copy, &mut timeline, &term);
        }
        self.request_redraw();
    }

    /// Goes to the next match toward the oldest (`older`) or the most recent, and shows
    /// it.
    pub fn search_step(&mut self, older: bool) {
        {
            let term = self.terminal.term.lock();
            let mut timeline = lock(&self.terminal.timeline);
            let Some(search) = self.search.as_mut() else {
                return;
            };
            if search.step(older).is_some() {
                show_match(search, &mut self.copy, &mut timeline, &term);
            }
        }
        self.request_redraw();
    }

    /// Keeps the search bar in step with the pane at `revision`: closes it once a
    /// full-screen application shows, searches again when the pane changed. The view
    /// does not move. Returns whether the bar changed.
    pub fn refresh_search(&mut self, revision: u64) -> bool {
        if self.search.is_none() {
            return false;
        }
        if self.shows_full_screen() {
            self.search = None;
            return true;
        }
        let term = self.terminal.term.lock();
        let timeline = lock(&self.terminal.timeline);
        self.search
            .as_mut()
            .is_some_and(|search| search.refresh(&timeline, &*term, revision))
    }

    /// Takes the keyboard from the search bar, which stays open: keys go to the shell.
    /// Returns whether the bar had it.
    pub fn blur_search(&mut self) -> bool {
        match &mut self.search {
            Some(search) if search.focused => {
                search.focused = false;
                self.request_redraw();
                true
            }
            _ => false,
        }
    }

    /// Whether the search bar is open and has the keyboard.
    pub fn search_focused(&self) -> bool {
        self.search.as_ref().is_some_and(|search| search.focused)
    }

    /// Sends a paste to the shell. Like a keystroke, it clears the selection.
    /// Returns whether control characters were removed from `text`.
    pub fn send_paste(&mut self, text: &str) -> bool {
        self.stop_watch();
        self.clear_selection();
        let paste = input::paste_bytes(text, self.mode());
        self.scroll_to_bottom();
        self.terminal.write(paste.bytes);
        paste.removed
    }

    /// What the shell can receive now.
    pub fn prompt_state(&self) -> Prompt {
        let mode = self.mode();
        prompt_state(&lock(&self.terminal.timeline), mode)
    }

    /// Pastes `command`, proposed by the assistant, at the cursor of the prompt of this
    /// pane only, without running it. What is typed stays.
    pub fn insert_command(&mut self, command: &str) -> Result<(), Refusal> {
        let text = answer::insertion(command, self.prompt_state())?;
        self.send_paste(&text);
        Ok(())
    }

    /// Runs `command`, proposed by the assistant, on the click of the user, at the prompt
    /// of this pane only. What is typed is put aside by the shell, which puts it back at
    /// the next prompt; the command is sent once it has (see [`crate::timeline::run`]).
    pub fn execute_command(&mut self, command: &str) -> Result<(), Refusal> {
        self.stop_watch();
        self.run_line(command, None)
    }

    /// [`Self::execute_command`] in `directory` when given: the shell goes there for
    /// this command only.
    fn run_line(&mut self, command: &str, directory: Option<String>) -> Result<(), Refusal> {
        let text = answer::execution(command, self.prompt_state())?;
        if !lock(&self.terminal.timeline)
            .line_run
            .request(text, directory, Instant::now())
        {
            return Ok(());
        }
        self.clear_selection();
        self.scroll_to_bottom();
        self.terminal.write(input_editor::STASH_LINE);
        Ok(())
    }

    /// Why the dropped connection cannot be reconnected now, `None` when it can.
    pub fn reconnect_unavailable(&self) -> Option<Unavailable> {
        let mode = self.mode();
        let timeline = lock(&self.terminal.timeline);
        rerun::reconnect(&timeline, prompt_state(&timeline, mode)).err()
    }

    /// Runs the `ssh` of the last dropped connection again, as
    /// [`Self::execute_command`] does.
    pub fn reconnect(&mut self) -> Result<(), Unavailable> {
        let mode = self.mode();
        let command = {
            let timeline = lock(&self.terminal.timeline);
            rerun::reconnect(&timeline, prompt_state(&timeline, mode))?.to_owned()
        };
        self.execute_command(&command).map_err(Unavailable::Refused)
    }

    /// The block [`Self::rerun_block`] acts on without a clicked one: the last target.
    pub fn rerun_target(&self) -> Option<BlockId> {
        let timeline = lock(&self.terminal.timeline);
        block_actions::targets(&timeline, &self.block_selection).pop()
    }

    /// Why block `id` cannot be run again now, `None` when it can.
    pub fn rerun_unavailable(&self, id: BlockId) -> Option<Unavailable> {
        let mode = self.mode();
        let timeline = lock(&self.terminal.timeline);
        rerun::command(&timeline, id, prompt_state(&timeline, mode)).err()
    }

    /// The directories to choose from before running block `id` again, `None` when
    /// the prompt is where the block ran, or when either is unknown.
    pub fn rerun_directories(&self, id: BlockId) -> Option<Directories> {
        let mode = self.mode();
        let timeline = lock(&self.terminal.timeline);
        rerun::directories(&timeline, id, prompt_state(&timeline, mode))
    }

    /// Runs the command of block `id` again in `place`, as [`Self::execute_command`]
    /// does.
    pub fn rerun_block(&mut self, id: BlockId, place: RunIn) -> Result<(), Unavailable> {
        let mode = self.mode();
        let run = {
            let timeline = lock(&self.terminal.timeline);
            rerun::run(&timeline, id, prompt_state(&timeline, mode), place)?
        };
        self.stop_watch();
        self.run_line(&run.command, run.directory)
            .map_err(Unavailable::Refused)
    }

    /// Why block `id` cannot be run on each file change now, `None` when it can.
    pub fn watch_unavailable(&self, id: BlockId) -> Option<Unavailable> {
        let mode = self.mode();
        let timeline = lock(&self.terminal.timeline);
        rerun::watchable(&timeline, id, prompt_state(&timeline, mode)).err()
    }

    /// The directory offered to watch for block `id`, and the home of relative paths:
    /// where the block ran, else where the prompt is.
    pub fn watch_directory(&self, id: BlockId) -> Option<PathBuf> {
        let timeline = lock(&self.terminal.timeline);
        timeline
            .block(id)
            .and_then(|block| block.directory.clone())
            .or_else(|| timeline.current().directory.clone())
    }

    /// The directory watched.
    pub fn watched_root(&self) -> Option<PathBuf> {
        let timeline = lock(&self.terminal.timeline);
        timeline.watch.as_ref().map(|watch| watch.root().clone())
    }

    /// Runs the command of block `id` now, then on each change of the files of `root`
    /// but those of `patterns`. `signal` receives what the watching thread tells, with
    /// the id of the watch. The watch before is stopped.
    pub fn start_watch(
        &mut self,
        id: BlockId,
        root: PathBuf,
        patterns: Vec<String>,
        signal: impl Fn(u64, files::Signal) + Send + 'static,
    ) -> Result<(), Unavailable> {
        self.stop_watch();
        let mode = self.mode();
        let state = {
            let timeline = lock(&self.terminal.timeline);
            let command = rerun::watchable(&timeline, id, prompt_state(&timeline, mode))?;
            // `watchable` found the block.
            let block = timeline.block(id).ok_or(Unavailable::NoCommand)?;
            watch::State::new(
                id,
                command.to_owned(),
                block
                    .directory
                    .clone()
                    .or_else(|| timeline.current().directory.clone()),
                root.clone(),
                block.status,
            )
        };
        let watch_id = state.id();
        let watcher = files::spawn(root, patterns, move |told| signal(watch_id, told));
        let watcher = match watcher {
            Ok(watcher) => watcher,
            Err(error) => {
                log::warn!("cannot start the file watch: {error}");
                return Err(Unavailable::NoThread);
            }
        };
        self.watcher = Some(watcher);
        let mut timeline = lock(&self.terminal.timeline);
        // The end of a watch stopped before it was told.
        timeline.take_watch_end();
        timeline.watch = Some(state);
        drop(timeline);
        self.request_redraw();
        Ok(())
    }

    /// Stops the watch, if one is on.
    pub fn stop_watch(&mut self) {
        if self.watcher.take().is_some() {
            lock(&self.terminal.timeline).watch = None;
            self.request_redraw();
        }
    }

    /// The watched files of the watch `watch_id` changed.
    pub fn files_changed(&mut self, watch_id: u64) {
        let mut timeline = lock(&self.terminal.timeline);
        if let Some(watch) = timeline.watch.as_mut().filter(|w| w.id() == watch_id) {
            watch.changed();
        }
    }

    /// Whether `watch_id` is the watch which is on.
    pub fn is_watch(&self, watch_id: u64) -> bool {
        let timeline = lock(&self.terminal.timeline);
        timeline.watch.as_ref().is_some_and(|w| w.id() == watch_id)
    }

    /// Runs the watched command when a change waits for it and the shell can take it.
    /// `Err` when the watch ended instead.
    pub fn drive_watch(&mut self) -> Result<(), WatchStopped> {
        let now = Instant::now();
        let mode = self.mode();
        let run = {
            let mut timeline = lock(&self.terminal.timeline);
            if let Some(end) = timeline.take_watch_end() {
                drop(timeline);
                self.watcher = None;
                self.request_redraw();
                return Err(WatchStopped::Ended(end));
            }
            let prompt = prompt_state(&timeline, mode);
            let Some(watch) = timeline.watch.as_ref().filter(|watch| watch.due(now)) else {
                return Ok(());
            };
            // Wait for the prompt, its line editor reading and the line put back.
            if !(prompt.editing && prompt.bracketed && prompt.runnable)
                || !timeline.line_run.is_idle(now)
            {
                return Ok(());
            }
            let run = rerun::watched_run(
                &timeline,
                watch.command(),
                watch.directory().map(PathBuf::as_path),
                prompt,
            );
            if run.is_ok()
                && let Some(watch) = timeline.watch.as_mut()
            {
                watch.requested(now);
            }
            run
        };
        let result = run.and_then(|run| {
            self.run_line(&run.command, run.directory)
                .map_err(Unavailable::Refused)
        });
        result.map_err(|unavailable| {
            self.stop_watch();
            WatchStopped::Refused(unavailable)
        })
    }

    /// Cleaned text of the selected blocks, or of the text selection.
    pub fn selected_text(&self) -> Option<String> {
        let term = self.terminal.term.lock();
        let timeline = lock(&self.terminal.timeline);
        // The selection of the copy mode is on the grids its frozen view shows.
        if self.copy.is_some() {
            return timeline_selection::shown_text(&timeline);
        }
        let blocks = self.block_selection.present(&timeline);
        if !blocks.is_empty() {
            return block_actions::blocks_text(&timeline, &blocks);
        }
        self.selection.as_ref()?;
        timeline_selection::text(&*term, &timeline)
    }

    /// The pattern a trigger created from the text selection starts with: its first
    /// line, trimmed. `None` without such a line, or while blocks are selected.
    pub fn trigger_pattern(&self) -> Option<String> {
        self.selection.as_ref()?;
        let term = self.terminal.term.lock();
        let timeline = lock(&self.terminal.timeline);
        if !self.block_selection.present(&timeline).is_empty() {
            return None;
        }
        first_line(&timeline_selection::text(&*term, &timeline)?)
    }

    /// What a copy offers: the selected text, with the selected image when there is
    /// exactly one (see [`clipboard::content`]). Selected blocks copy their text only.
    pub fn copy_content(&self) -> Option<Content> {
        let text = self.selected_text();
        let images = if self.copy.is_some() {
            timeline_selection::shown_images(&lock(&self.terminal.timeline))
        } else if self.block_selection.is_empty() && self.selection.is_some() {
            let term = self.terminal.term.lock();
            let timeline = lock(&self.terminal.timeline);
            timeline_selection::images(&*term, &timeline)
        } else {
            Vec::new()
        };
        clipboard::content(text, &images, |image, placement| {
            let store = graphics::lock(&self.terminal.images);
            let source = store.placement(image, placement)?.source;
            clipboard::encode_png(store.get(image)?.frame(), source)
        })
    }

    /// What the command palette may offer for this pane.
    pub fn palette_context(&self) -> PaneContext {
        let create_trigger = self.trigger_pattern().is_some();
        let term = self.terminal.term.lock();
        let timeline = lock(&self.terminal.timeline);
        PaneContext {
            create_trigger,
            ..PaneContext::read(
                &timeline,
                &*term,
                &self.block_selection,
                self.selection.is_some(),
            )
        }
    }

    /// Text of one part of the target blocks.
    pub fn block_part_text(&self, part: Part) -> Option<String> {
        let timeline = lock(&self.terminal.timeline);
        let targets = block_actions::targets(&timeline, &self.block_selection);
        block_actions::joined_text(&timeline, &targets, part)
    }

    /// Command and output of the target blocks.
    pub fn whole_blocks_text(&self) -> Option<String> {
        let timeline = lock(&self.terminal.timeline);
        let targets = block_actions::targets(&timeline, &self.block_selection);
        block_actions::blocks_text(&timeline, &targets)
    }

    /// The block entries of the context menu opened on finished block `id`.
    pub fn block_menu_state(&self, id: BlockId) -> Option<BlockState> {
        let mode = self.mode();
        let timeline = lock(&self.terminal.timeline);
        let prompt = prompt_state(&timeline, mode);
        block_menu_state(&timeline, &self.block_selection, id, prompt)
    }

    /// The structured view under the pixel `position` of `hit`: its block and the
    /// entries its menu offers there.
    pub fn view_menu(&self, hit: &Hit) -> Option<(BlockId, ViewMenu)> {
        let Hit::Cell {
            source: RowSource::Structured(id),
            line,
            column,
            ..
        } = *hit
        else {
            return None;
        };
        let line = usize::try_from(line.0).ok()?;
        let timeline = lock(&self.terminal.timeline);
        let menu = timeline.view_menu(id, line, column)?;
        // What the entries of the menu point at, even if a running command prints more
        // before one is picked.
        let shown = timeline.view_copy(id, Extract::Whole(Scope::All));
        *self.view_menu_source.borrow_mut() = shown.map(|job| (id, job));
        Some((id, menu))
    }

    /// What copying `what` from the view of block `id` takes, as it was when its menu
    /// opened.
    pub fn view_copy(&self, id: BlockId, what: Extract) -> Option<Job> {
        let (shown, mut job) = self.view_menu_source.borrow_mut().take()?;
        job.what = what;
        (shown == id).then_some(job)
    }

    /// The text `what` of the open filter of block `id` copies.
    pub fn filter_copy(&self, id: BlockId, what: FilterCopy) -> Option<String> {
        let shell = Shell::of(self.terminal.shell_name().as_deref());
        lock(&self.terminal.timeline).filter_copy(id, what, shell)
    }

    /// Stores what the `structured` thread found in the finished block `id`.
    pub fn set_detection(&mut self, id: BlockId, detection: Detection) {
        let replaced = {
            let mut timeline = lock(&self.terminal.timeline);
            let open = timeline.structured(id).is_some_and(|s| s.view.is_some());
            timeline.set_detection(id, detection);
            open
        };
        if replaced {
            self.view_replaced();
        } else {
            self.request_redraw();
        }
    }

    /// Stores what the `structured` thread found in the running command `id`.
    pub fn set_live_detection(&mut self, id: BlockId, detection: Detection) {
        let replaced = {
            let columns = self.terminal.term.lock().columns();
            lock(&self.terminal.timeline).set_live_detection(id, detection, columns)
        };
        if replaced {
            self.view_replaced();
        } else {
            self.request_redraw();
        }
    }

    /// Stores what the `filter` thread found for the output of block `id`.
    pub fn set_filtered(&mut self, id: BlockId, answer: Answer) {
        let changed = {
            let columns = self.terminal.term.lock().columns();
            lock(&self.terminal.timeline).set_filtered(id, answer, columns)
        };
        if changed {
            self.view_replaced();
        } else {
            self.request_redraw();
        }
    }

    /// Text of `part` from finished block `id`, without changing either selection.
    pub fn block_text_of(&self, id: BlockId, part: Part) -> Option<String> {
        let timeline = lock(&self.terminal.timeline);
        block_text_of(&timeline, id, part)
    }

    /// Command and output of block `id`, without changing either selection.
    pub fn whole_block_text_of(&self, id: BlockId) -> Option<String> {
        block_actions::block_text(&lock(&self.terminal.timeline), id)
    }

    /// Folds or unfolds finished block `id`, leaving the text and block selections
    /// untouched. Returns whether the block still existed.
    pub fn toggle_fold_of(&mut self, id: BlockId) -> bool {
        let changed = toggle_fold_of(&mut lock(&self.terminal.timeline), id);
        if changed {
            self.request_redraw();
        }
        changed
    }

    /// Selects the neighbour, in `direction`, of the last block targeted, alone, and
    /// scrolls it into view. In copy mode, moves its cursor to the neighbour of its block
    /// instead.
    pub fn navigate_block(&mut self, direction: Direction) {
        if self.copy.is_some() {
            self.change_copy(|mode, timeline, term| mode.jump(timeline, term, direction));
            return;
        }
        let selected = {
            let term = self.terminal.term.lock();
            let mut timeline = lock(&self.terminal.timeline);
            let from = self.block_selection.focus(&timeline);
            block_actions::neighbour(&timeline, from, direction).map(|id| {
                view::reveal(&mut timeline, &term, term.screen_lines(), id);
                (id, block_actions::block_text(&timeline, id))
            })
        };
        if let Some((id, text)) = selected {
            self.select_blocks(BlockSelection::single(id), text);
        }
    }

    /// Selects the closest bookmarked block in `direction`, alone, and scrolls it into
    /// view.
    pub fn navigate_bookmark(&mut self, direction: Direction) {
        let selected = {
            let term = self.terminal.term.lock();
            let mut timeline = lock(&self.terminal.timeline);
            let from = self.block_selection.focus(&timeline);
            block_actions::bookmarked_neighbour(&timeline, from, direction).map(|id| {
                view::reveal(&mut timeline, &term, term.screen_lines(), id);
                (id, block_actions::block_text(&timeline, id))
            })
        };
        if let Some((id, text)) = selected {
            self.select_blocks(BlockSelection::single(id), text);
        }
    }

    /// Selects block `id` of the list of bookmarks and scrolls it into view; nothing
    /// once it is gone.
    pub fn show_bookmark(&mut self, id: BlockId) {
        let text = {
            let term = self.terminal.term.lock();
            let mut timeline = lock(&self.terminal.timeline);
            if timeline.bookmark(id).is_none() {
                return;
            }
            view::reveal(&mut timeline, &term, term.screen_lines(), id);
            block_actions::block_text(&timeline, id)
        };
        self.select_blocks(BlockSelection::single(id), text);
    }

    /// The marked blocks, the newest first.
    pub fn bookmarked_blocks(&self) -> Vec<BookmarkedBlock> {
        lock(&self.terminal.timeline).bookmarked_blocks()
    }

    /// Marks the target blocks, or removes their bookmarks.
    pub fn toggle_bookmark(&mut self) {
        {
            let mut timeline = lock(&self.terminal.timeline);
            let targets = block_actions::targets(&timeline, &self.block_selection);
            timeline.toggle_bookmarks(&targets);
        }
        self.terminal.sync_keep();
        self.request_redraw();
    }

    /// The block `name_bookmark` acts on, when it can be marked.
    pub fn bookmark_name_target(&self) -> Option<BlockId> {
        let timeline = lock(&self.terminal.timeline);
        block_actions::focused_target(&timeline, &self.block_selection)
            .filter(|id| timeline.is_bookmarkable(*id))
    }

    /// The name of the bookmark of block `id`, empty without one; `None` when the block
    /// cannot be marked.
    pub fn bookmark_name(&self, id: BlockId) -> Option<String> {
        let timeline = lock(&self.terminal.timeline);
        timeline.is_bookmarkable(id).then(|| {
            timeline
                .bookmark(id)
                .and_then(|bookmark| bookmark.name.clone())
                .unwrap_or_default()
        })
    }

    /// Names the bookmark of block `id`, marking it first; ignored once it is gone.
    pub fn name_bookmark(&mut self, id: BlockId, name: &str) {
        lock(&self.terminal.timeline).name_bookmark(id, name);
        self.terminal.sync_keep();
        self.request_redraw();
    }

    /// The block whose bookmark name is drawn under the pixel `position`.
    pub fn bookmark_name_at(&self, position: PhysicalPosition<f64>) -> Option<BlockId> {
        let term = self.terminal.term.lock();
        let mut timeline = lock(&self.terminal.timeline);
        let rows = shown_rows(&self.anchor, &term, &mut timeline);
        let Hit::Cell { column, row, .. } =
            self.layout.hit(position.x as f32, position.y as f32, &rows)
        else {
            return None;
        };
        let selecting = !self.block_selection.present(&timeline).is_empty();
        frame::bookmark_name_under(&*term, &timeline, &rows, row, column, selecting)
    }

    /// Marks block `id` or removes its bookmark, leaving the selections untouched.
    pub fn toggle_bookmark_of(&mut self, id: BlockId) {
        lock(&self.terminal.timeline).toggle_bookmarks(&[id]);
        self.terminal.sync_keep();
        self.request_redraw();
    }

    /// Left press on the bookmark icon of the card starting on view row `row`: marks its
    /// block or removes the bookmark. Returns whether the card had the icon.
    pub fn bookmark_press(&mut self, row: usize) -> bool {
        let toggled = {
            let term = self.terminal.term.lock();
            let mut timeline = lock(&self.terminal.timeline);
            let rows = shown_rows(&self.anchor, &term, &mut timeline);
            let Some(id) = rows.get(row).and_then(|row| row.block) else {
                return false;
            };
            let control = frame::has_bookmark_control(&*term, &timeline, &rows, row);
            if control {
                timeline.toggle_bookmarks(&[id]);
            }
            control
        };
        if toggled {
            self.terminal.sync_keep();
            self.request_redraw();
        }
        toggled
    }

    /// Left press in the margin on view row `row`: on a block row, finished or current,
    /// presses its block (see [`Self::block_press`]). Ignored elsewhere.
    pub fn margin_press(&mut self, row: usize, modifiers: ModifiersState) {
        let block = {
            let term = self.terminal.term.lock();
            let mut timeline = lock(&self.terminal.timeline);
            let rows = shown_rows(&self.anchor, &term, &mut timeline);
            rows.get(row.min(rows.len().saturating_sub(1)))
                .and_then(|row| row.block)
        };
        if let Some(id) = block {
            self.block_press(id, modifiers);
        }
    }

    /// A click on the status bar or the header line of block `id`: selects it, extends
    /// the selection (`Shift`) or adds and removes it (`Ctrl`, `Cmd` on macOS). Ignored
    /// when the block left the timeline.
    pub fn block_press(&mut self, id: BlockId, modifiers: ModifiersState) {
        let pressed = {
            let timeline = lock(&self.terminal.timeline);
            press_blocks(&timeline, &self.block_selection, id, modifiers)
        };
        if let Some((blocks, text)) = pressed {
            self.select_blocks(blocks, text);
        }
    }

    /// A click on the checkbox of block `id`: adds or removes it, `Shift` extends the
    /// selection to it instead.
    pub fn checkbox_press(&mut self, id: BlockId, modifiers: ModifiersState) {
        self.change_block_selection(id, modifiers.shift_key(), true);
    }

    /// Adds block `id` to the selection, or removes it when selected.
    pub fn toggle_block(&mut self, id: BlockId) {
        self.change_block_selection(id, false, true);
    }

    /// Selects every block from the anchor of the selection to block `id`.
    pub fn select_blocks_until(&mut self, id: BlockId) {
        self.change_block_selection(id, true, false);
    }

    fn change_block_selection(&mut self, id: BlockId, extend: bool, toggle: bool) {
        let changed = {
            let timeline = lock(&self.terminal.timeline);
            changed_blocks(&timeline, &self.block_selection, id, extend, toggle)
        };
        if let Some((blocks, text)) = changed {
            self.select_blocks(blocks, text);
        }
    }

    /// Selects every finished block and the command running.
    pub fn select_all_blocks(&mut self) {
        let (blocks, text) = {
            let timeline = lock(&self.terminal.timeline);
            let blocks = BlockSelection::all(&timeline);
            let text = block_actions::blocks_text(&timeline, &blocks.present(&timeline));
            (blocks, text)
        };
        if !blocks.is_empty() {
            self.select_blocks(blocks, text);
        }
    }

    /// Whether blocks still in the timeline are selected.
    pub fn has_selected_blocks(&self) -> bool {
        !self
            .block_selection
            .present(&lock(&self.terminal.timeline))
            .is_empty()
    }

    /// What the selection bar shows: the number of selected blocks and whether one of
    /// them can be exported. `None` without a selection, and over a full-screen program,
    /// which shows no block.
    pub fn selection_bar_state(&self) -> Option<(usize, bool)> {
        if self.mode().contains(TermMode::ALT_SCREEN) {
            return None;
        }
        selection_bar_state(&lock(&self.terminal.timeline), &self.block_selection)
    }

    /// Empties the block selection, leaving a text selection alone.
    pub fn clear_block_selection(&mut self) {
        if !self.block_selection.is_empty() {
            self.clear_selection();
        }
    }

    /// Selects `blocks` whole, shown as highlighted cards instead of highlighted cells,
    /// then writes `text` to the primary selection, as a mouse release does.
    fn select_blocks(&mut self, blocks: BlockSelection, text: Option<String>) {
        self.clear_selection();
        self.block_selection = blocks;
        self.request_redraw();
        if let Some(text) = text.filter(|t| !t.is_empty()) {
            self.set_primary(text);
        }
    }

    /// Left press on the chevron disc of the card starting on view row `row`: toggles
    /// the fold of its block when it has a chevron. Returns whether it had one.
    pub fn chevron_press(&mut self, row: usize) -> bool {
        let toggled = {
            let term = self.terminal.term.lock();
            let mut timeline = lock(&self.terminal.timeline);
            let rows = shown_rows(&self.anchor, &term, &mut timeline);
            let Some(id) = rows.get(row).and_then(|row| row.block) else {
                return false;
            };
            let chevron = frame::has_chevron(&*term, &timeline, &rows, row);
            if chevron {
                timeline.toggle_fold(id);
            }
            chevron
        };
        if toggled {
            self.request_redraw();
        }
        toggled
    }

    /// View rows shown for `term` and `timeline`, the locked terminal and timeline.
    pub fn view_rows(
        &self,
        term: &term::Term<EventProxy>,
        timeline: &mut Timeline,
    ) -> Vec<ViewRow> {
        shown_rows(&self.anchor, term, timeline)
    }

    /// Clears the text selection and the selected blocks.
    pub fn clear_selection(&mut self) {
        self.selection_snapshot = None;
        self.extend_pending = None;
        self.select_all_wait = None;
        let had_block = !std::mem::take(&mut self.block_selection).is_empty();
        let had_text = self.selection.take().is_some() && {
            let mut term = self.terminal.term.lock();
            let mut timeline = lock(&self.terminal.timeline);
            timeline_selection::clear(&mut *term, &mut timeline)
        };
        if had_block || had_text {
            self.request_redraw();
        }
    }

    /// After new PTY output, for a selection reaching the live grid (frozen blocks never
    /// change): restores the live part erased while its text was redrawn unchanged, and
    /// clears the whole selection when the selected live text really changed, or when the
    /// live grid was detached into a block.
    pub fn validate_selection(&mut self) {
        let valid = {
            let mut term = self.terminal.term.lock();
            let timeline = lock(&self.terminal.timeline);
            match self.selection.as_ref() {
                Some(selection) if selection.covers_live(&timeline) => {
                    !selection.is_stale(&timeline)
                        && self
                            .selection_snapshot
                            .as_mut()
                            .is_none_or(|snapshot| snapshot.validate(&mut *term))
                }
                _ => true,
            }
        };
        if !valid {
            self.clear_selection();
        }
    }

    /// Source, grid point and cell side under the pixel `position`. `term` and
    /// `timeline` are the locked terminal and timeline.
    fn mouse_target(
        &self,
        position: PhysicalPosition<f64>,
        term: &term::Term<EventProxy>,
        timeline: &mut Timeline,
    ) -> Option<End> {
        let rows = self.view_rows(term, timeline);
        let (column, row, side) = self
            .layout
            .point_at(position.x as f32, position.y as f32, &rows);
        view::point(&rows, row, column).map(|(source, point)| End {
            source,
            point,
            side,
        })
    }

    /// Viewport cell (column, line) under the pixel `position`, clamped to the grid, as
    /// reported to the application: the live grid's line under the cursor (its viewport
    /// is never scrolled), line 0 over a frozen row.
    pub fn mouse_cell(&self, position: PhysicalPosition<f64>) -> (usize, usize) {
        let term = self.terminal.term.lock();
        let mut timeline = lock(&self.terminal.timeline);
        let Some(End { source, point, .. }) = self.mouse_target(position, &term, &mut timeline)
        else {
            return (0, 0);
        };
        let last = term.screen_lines() as i32 - 1;
        let line = match source {
            RowSource::Live => point.line.0.clamp(0, last),
            _ => 0,
        };
        (point.column.0, line as usize)
    }

    /// Left press on the summary label of a folded block: unfolds it. Returns whether
    /// the press was on a summary.
    fn summary_press(&mut self, position: PhysicalPosition<f64>, lang: Lang) -> bool {
        let unfolded = {
            let term = self.terminal.term.lock();
            let mut timeline = lock(&self.terminal.timeline);
            let rows = self.view_rows(&term, &mut timeline);
            let (column, row, _) =
                self.layout
                    .point_at(position.x as f32, position.y as f32, &rows);
            // The summary row is blank: its label starts on the first column.
            let hit = rows
                .get(row)
                .filter(|row| matches!(row.source, RowSource::Summary(_)))
                .filter(|row| {
                    let label = i18n::text(
                        lang,
                        &Msg::Terminal(TerminalMsg::LinesHidden { rows: row.hidden }),
                    );
                    column < label.chars().count()
                })
                .and_then(|row| row.block);
            if let Some(id) = hit {
                timeline.toggle_fold(id);
            }
            hit.is_some()
        };
        if unfolded {
            self.request_redraw();
        }
        unfolded
    }

    /// Opens the structured view of block `id`, or closes it, and brings the block into
    /// view. Nothing without a format found.
    pub fn toggle_structured_view_of(&mut self, id: BlockId) {
        let changed = {
            let term = self.terminal.term.lock();
            let mut timeline = lock(&self.terminal.timeline);
            let changed = timeline.toggle_structured(id, term.columns());
            if changed {
                view::reveal(&mut timeline, &term, term.screen_lines(), id);
            }
            changed
        };
        if changed {
            self.view_replaced();
        }
    }

    /// Forgets what points into the grid of a view that was replaced.
    fn view_replaced(&mut self) {
        // The text selection points into the grid that is replaced.
        self.selection_snapshot = None;
        self.extend_pending = None;
        self.select_all_wait = None;
        if self.selection.take().is_some() {
            let mut term = self.terminal.term.lock();
            timeline_selection::clear(&mut *term, &mut lock(&self.terminal.timeline));
        }
        if let Some(search) = self.search.as_mut() {
            search.invalidate();
        }
        self.request_redraw();
    }

    /// The block whose view filter has the keyboard, if its view still shows.
    pub fn structured_focused(&self) -> Option<BlockId> {
        let id = self.structured_focus?;
        lock(&self.terminal.timeline)
            .shown_view(id)
            .is_some_and(StructuredView::focused)
            .then_some(id)
    }

    /// The block whose output filter has the keyboard, if it still shows.
    pub fn text_filter_focused(&self) -> Option<BlockId> {
        let id = self.filter_focus?;
        lock(&self.terminal.timeline)
            .shown_filter(id)
            .is_some_and(|filter| filter.focus.is_some())
            .then_some(id)
    }

    /// Whether a filter, of a view or of an output, has the keyboard.
    pub fn filter_focused(&self) -> bool {
        self.structured_focused().is_some() || self.text_filter_focused().is_some()
    }

    /// Changes the output filter of block `id` and shows it.
    fn change_filter<R>(
        &mut self,
        id: BlockId,
        change: impl FnOnce(&mut Filter) -> R,
    ) -> Option<R> {
        let changed = {
            let term = self.terminal.term.lock();
            let mut timeline = lock(&self.terminal.timeline);
            let changed = timeline.change_filter(id, term.columns(), change);
            if changed.is_some() {
                view::reveal(&mut timeline, &term, term.screen_lines(), id);
            }
            changed
        };
        if changed.is_some() {
            self.view_replaced();
        }
        changed
    }

    /// Adds a text step to the focused output filter.
    pub fn add_filter_step(&mut self) {
        if let Some(id) = self.text_filter_focused() {
            self.change_filter(id, Filter::add_text);
        }
    }

    /// Gives the keyboard to the next field of the focused output filter, the previous
    /// one with `back`.
    pub fn next_filter_field(&mut self, back: bool) {
        if let Some(id) = self.text_filter_focused() {
            self.change_filter(id, |filter| filter.next_field(back));
        }
    }

    /// Opens the filter of the output of block `id`, or closes it, and brings the block
    /// into view. An opened filter has the keyboard. Nothing for a block without
    /// output.
    pub fn toggle_filter_of(&mut self, id: BlockId) {
        let open = {
            let term = self.terminal.term.lock();
            let mut timeline = lock(&self.terminal.timeline);
            if !timeline.toggle_filter(id, &*term, term.columns()) {
                return;
            }
            view::reveal(&mut timeline, &term, term.screen_lines(), id);
            timeline.filter_view(id).is_some()
        };
        if open {
            self.blur_search();
            self.blur_filter();
            self.filter_focus = Some(id);
        } else if self.filter_focus == Some(id) {
            self.filter_focus = None;
        }
        self.view_replaced();
    }

    /// Opens or closes the output filter of the selected block, else of the last
    /// finished one, else of the running command.
    pub fn toggle_filter(&mut self) {
        let target = {
            let timeline = lock(&self.terminal.timeline);
            block_actions::focused_target(&timeline, &self.block_selection)
                .unwrap_or(timeline.current().id)
        };
        self.toggle_filter_of(target);
    }

    /// The control of an output filter under the pixel `position`: its block, row,
    /// column and action.
    fn filter_zone_at(
        &self,
        position: PhysicalPosition<f64>,
    ) -> Option<(BlockId, usize, usize, FilterAction)> {
        let Hit::Cell {
            source: RowSource::Filtered(id),
            line,
            column,
            ..
        } = self.pointer_hit(position).0
        else {
            return None;
        };
        let line = usize::try_from(line.0).ok()?;
        let timeline = lock(&self.terminal.timeline);
        let action = timeline.shown_filter(id)?.action_at(line, column)?;
        Some((id, line, column, action))
    }

    /// Left press on a control of an output filter. Returns whether the press was on
    /// one.
    fn filter_press(&mut self, position: PhysicalPosition<f64>) -> bool {
        let Some((id, line, column, _)) = self.filter_zone_at(position) else {
            return false;
        };
        self.blur_search();
        self.blur_filter();
        self.filter_focus = Some(id);
        self.change_filter(id, |filter| {
            // A click on a switch leaves the keyboard to the pattern of its step.
            if let Some(action) = filter.click(line, column) {
                filter.focus_after(action);
            }
        });
        true
    }

    /// Changes the view of block `id` and shows it.
    fn change_view<R>(
        &mut self,
        id: BlockId,
        change: impl FnOnce(&mut StructuredView) -> R,
    ) -> Option<R> {
        let changed = {
            let columns = self.terminal.term.lock().columns();
            lock(&self.terminal.timeline).change_view(id, columns, change)
        };
        if changed.is_some() {
            self.view_replaced();
        }
        changed
    }

    /// Takes the keyboard from the filter of a view: keys go to the shell. Returns
    /// whether a filter had it.
    pub fn blur_filter(&mut self) -> bool {
        // Without bringing the block into view: a press elsewhere blurs before it is
        // read, and what is under the pointer must not move.
        let output = self.filter_focus.take().is_some_and(|id| {
            let columns = self.terminal.term.lock().columns();
            let blurred = lock(&self.terminal.timeline)
                .change_filter(id, columns, |filter| filter.focus = None)
                .is_some();
            if blurred {
                self.view_replaced();
            }
            blurred
        });
        let view = self.structured_focus.take().is_some_and(|id| {
            self.change_view(id, |view| view.set_focused(false))
                .is_some()
        });
        output || view
    }

    /// Whether some text of the focused filter is selected.
    pub fn filter_has_selection(&self) -> bool {
        if let Some(id) = self.text_filter_focused() {
            return lock(&self.terminal.timeline)
                .shown_filter(id)
                .and_then(Filter::focused)
                .is_some_and(|field| field.selection().is_some());
        }
        self.structured_focused().is_some_and(|id| {
            lock(&self.terminal.timeline)
                .shown_view(id)
                .is_some_and(|view| view.state.filter.selection().is_some())
        })
    }

    /// Edits the focused filter with `edit`, which tells whether the text changed.
    pub fn edit_filter(&mut self, edit: impl FnOnce(&mut LineEdit) -> bool) {
        if let Some(id) = self.text_filter_focused() {
            self.change_filter(id, |filter| filter.edit(edit));
        } else if let Some(id) = self.structured_focused() {
            self.change_view(id, |view| edit(&mut view.state.filter));
        }
    }

    /// The cell of an open view under the pixel `position` that a click acts on: its
    /// block, line, column and action.
    fn zone_at(
        &self,
        position: PhysicalPosition<f64>,
    ) -> Option<(BlockId, usize, usize, ViewAction)> {
        let Hit::Cell {
            source: RowSource::Structured(id),
            line,
            column,
            ..
        } = self.pointer_hit(position).0
        else {
            return None;
        };
        let line = usize::try_from(line.0).ok()?;
        let timeline = lock(&self.terminal.timeline);
        let action = timeline.shown_view(id)?.action_at(line, column)?.clone();
        Some((id, line, column, action))
    }

    /// Whether the pointer at `position` is on a fold marker or a column header of a view.
    pub fn view_control_hover(&self, position: PhysicalPosition<f64>) -> bool {
        self.zone_at(position)
            .is_some_and(|(.., action)| action != ViewAction::Filter)
            || self
                .filter_zone_at(position)
                .is_some_and(|(.., action)| !matches!(action, FilterAction::Field(_)))
    }

    /// Left press on a zone of an open view: folds, sorts or gives the filter the
    /// keyboard. Returns whether the press was on one.
    fn view_press(&mut self, position: PhysicalPosition<f64>) -> bool {
        let Some((id, line, column, action)) = self.zone_at(position) else {
            return false;
        };
        let filter = action == ViewAction::Filter;
        if filter {
            self.blur_search();
            self.blur_filter();
            self.structured_focus = Some(id);
        }
        self.change_view(id, |view| {
            if filter {
                view.set_focused(true);
            }
            view.click(line, column);
        });
        true
    }

    /// Opens or closes the structured view of the selected block, else of the last
    /// finished one, else of the running command.
    pub fn toggle_structured_view(&mut self) {
        let target = {
            let timeline = lock(&self.terminal.timeline);
            block_actions::focused_target(&timeline, &self.block_selection)
                .unwrap_or(timeline.current().id)
        };
        self.toggle_structured_view_of(target);
    }

    /// The label of a command line under the pixel `position`.
    fn badge_at(
        &self,
        position: PhysicalPosition<f64>,
        lang: Lang,
    ) -> Option<(BlockId, frame::Label)> {
        let term = self.terminal.term.lock();
        let mut timeline = lock(&self.terminal.timeline);
        let rows = self.view_rows(&term, &mut timeline);
        let (column, row, _) = self
            .layout
            .point_at(position.x as f32, position.y as f32, &rows);
        let selecting = !self.block_selection.present(&timeline).is_empty();
        // A press between two rows or off the grid is clamped to it by `point_at`.
        matches!(
            self.layout.hit(position.x as f32, position.y as f32, &rows),
            Hit::Cell { .. }
        )
        .then(|| frame::badge_under(&*term, &timeline, &rows, row, column, lang, selecting))
        .flatten()
    }

    /// Whether the pointer at `position` is on a label of a command line, and whether
    /// that label warns of a slow view.
    pub fn badge_hover(&self, position: PhysicalPosition<f64>, lang: Lang) -> Option<bool> {
        self.badge_at(position, lang)
            .map(|(_, label)| matches!(label, frame::Label::Format(badge) if badge.warn))
    }

    /// Left press on a label of a command line: switches the structured view or the
    /// filter. Returns whether the press was on one.
    fn structured_press(&mut self, position: PhysicalPosition<f64>, lang: Lang) -> bool {
        let Some((id, label)) = self.badge_at(position, lang) else {
            return false;
        };
        match label {
            frame::Label::Format(_) => self.toggle_structured_view_of(id),
            frame::Label::Filter { .. } => self.toggle_filter_of(id),
        }
        true
    }

    /// Left press at `position` in the grid: starts or extends a selection. Returns
    /// whether a selection drag started.
    pub fn left_press(
        &mut self,
        position: PhysicalPosition<f64>,
        modifiers: ModifiersState,
        lang: Lang,
    ) -> bool {
        if self.summary_press(position, lang) || self.structured_press(position, lang) {
            return false;
        }
        // The explanation of a failure is no text to select.
        if matches!(
            self.pointer_hit(position).0,
            Hit::Cell {
                source: RowSource::Explanation(_),
                ..
            }
        ) {
            return false;
        }
        // With a modifier, a press in a view selects text, as elsewhere.
        if modifiers.is_empty() && (self.view_press(position) || self.filter_press(position)) {
            return false;
        }
        // The selection changes until the release: no text to keep meanwhile.
        self.selection_snapshot = None;
        self.extend_pending = None;
        self.select_all_wait = None;
        if !std::mem::take(&mut self.block_selection).is_empty() {
            self.request_redraw();
        }
        let mut term = self.terminal.term.lock();
        let mut timeline = lock(&self.terminal.timeline);
        let Some(at) = self.mouse_target(position, &term, &mut timeline) else {
            return false;
        };
        let clicks = self.click_tracker.click(at.point, Instant::now());
        // `Shift` extends the existing selection, across blocks too.
        match self.selection.as_mut() {
            Some(selection) if modifiers.shift_key() => selection.update(at, &*term),
            _ => {
                let kind = selection::selection_type(clicks, modifiers, Platform::current());
                self.selection = Some(TimelineSelection::new(kind, at, &timeline, &*term));
            }
        }
        timeline_selection::apply(self.selection.as_ref(), &mut *term, &mut timeline);
        self.request_redraw();
        true
    }

    /// End of a selection drag at `position`.
    pub fn left_release(&mut self, position: PhysicalPosition<f64>, modifiers: ModifiersState) {
        let mut moves = Vec::new();
        let text = {
            let mut term = self.terminal.term.lock();
            let mut timeline = lock(&self.terminal.timeline);
            match self.selection.as_ref() {
                // A click without drag selects nothing; in the input, it moves the shell
                // cursor there.
                Some(selection) if selection.is_empty(&timeline, &*term) => {
                    let places_cursor =
                        selection::click_places_cursor(selection.kind(), Platform::current());
                    self.selection = None;
                    timeline_selection::clear(&mut *term, &mut timeline);
                    let current = timeline.current();
                    let rich = input_editor::rich_mode(
                        current.phase,
                        current.editing,
                        *term.mode(),
                        modifiers,
                    );
                    if rich
                        && places_cursor
                        && let Some(End {
                            source: RowSource::Live,
                            point,
                            ..
                        }) = self.mouse_target(position, &term, &mut timeline)
                    {
                        let floor = timeline.current().prompt_start(&*term);
                        let cursor = term.grid().cursor.point;
                        moves = input_editor::click_moves(&*term, cursor, point, floor);
                    }
                    None
                }
                Some(selection) => {
                    if selection.covers_live(&timeline) {
                        self.selection_snapshot = SelectionSnapshot::capture(&*term);
                    }
                    timeline_selection::text(&*term, &timeline)
                }
                None => None,
            }
        };
        self.request_redraw();
        if !moves.is_empty() {
            self.stop_watch();
            self.terminal.write(moves);
        }
        if let Some(text) = text.filter(|t| !t.is_empty()) {
            self.set_primary(text);
        }
    }

    /// Moves the selection end to the cell under `position`, in whichever block it
    /// lies.
    pub fn update_selection(&mut self, position: PhysicalPosition<f64>) {
        let mut term = self.terminal.term.lock();
        let mut timeline = lock(&self.terminal.timeline);
        let Some(at) = self.mouse_target(position, &term, &mut timeline) else {
            return;
        };
        let Some(selection) = self.selection.as_mut() else {
            return;
        };
        selection.update(at, &*term);
        timeline_selection::apply(Some(selection), &mut *term, &mut timeline);
        self.request_redraw();
    }

    /// Rows to auto-scroll by while a selection is dragged at height `y` (see
    /// [`selection::auto_scroll_delta`]); 0 inside the grid or without selection.
    pub fn auto_scroll_delta(&self, y: f64) -> i32 {
        if self.selection.is_none() {
            return 0;
        }
        let term = self.terminal.term.lock();
        let mut timeline = lock(&self.terminal.timeline);
        let rows = self.view_rows(&term, &mut timeline);
        let overflow = self.layout.vertical_overflow(y as f32, &rows);
        selection::auto_scroll_delta(overflow, *term.mode())
    }

    /// Mouse wheel over the pane at `position`: reported to the application when it
    /// captures the mouse there, otherwise scrolls the block or the timeline under it.
    /// Returns the rows scrolled, positive toward older rows: 0 when the application
    /// got the wheel or it moved less than a row.
    pub fn mouse_wheel(
        &mut self,
        delta: MouseScrollDelta,
        position: PhysicalPosition<f64>,
        modifiers: ModifiersState,
    ) -> isize {
        let lines = match delta {
            MouseScrollDelta::LineDelta(_, y) => y as f64 * 3.0,
            MouseScrollDelta::PixelDelta(pos) => pos.y / self.layout.cell.height as f64,
        };
        self.scroll_accumulator += lines;
        let whole = self.scroll_accumulator.trunc() as i32;
        if whole == 0 {
            return 0;
        }
        self.scroll_accumulator -= whole as f64;

        let (hit, _) = self.pointer_hit(position);
        // The copy mode keeps the wheel: it scrolls its view.
        if self.copy.is_none() && self.reports_at(&hit) {
            let mode = self.mode();
            let (column, line) = self.mouse_cell(position);
            if let Some(bytes) = mouse::wheel_bytes(whole, column, line, modifiers, mode) {
                self.terminal.write(bytes);
                return 0;
            }
        }
        let target = {
            let term = self.terminal.term.lock();
            let timeline = lock(&self.terminal.timeline);
            let lines = term.screen_lines();
            mouse::wheel_target(&hit, |id| view::can_scroll(&timeline, &*term, id, lines))
        };
        self.scroll(target, whole as isize);
        whole as isize
    }

    /// Enters the copy mode: clears the selections, freezes the view and puts the
    /// cursor on the current search result, else on the selected block, or else on the
    /// last visible row. Returns whether the mode is on.
    pub fn enter_copy_mode(&mut self) -> bool {
        let selected = self.block_selection.focus(&lock(&self.terminal.timeline));
        self.clear_selection();
        self.blur_search();
        self.blur_filter();
        {
            let term = self.terminal.term.lock();
            let mut timeline = lock(&self.terminal.timeline);
            let rows = shown_rows(&self.anchor, &term, &mut timeline);
            timeline.freeze_view(&term);
            self.copy = CopyMode::start(&mut timeline, &term, &rows, selected);
            match &self.copy {
                Some(mode) => reveal_cursor(&mut timeline, &term, mode),
                None => timeline.unfreeze_view(),
            }
            // An open search now covers the frozen content only.
            if self.copy.is_some()
                && let Some(search) = &mut self.search
            {
                search.research(&timeline, &*term);
                show_match(search, &mut self.copy, &mut timeline, &term);
            }
        }
        self.request_redraw();
        self.copy.is_some()
    }

    /// Leaves the copy mode, clears its selection and goes back to the bottom.
    pub fn leave_copy_mode(&mut self) {
        if self.copy.take().is_none() {
            return;
        }
        self.clear_selection();
        {
            let mut term = self.terminal.term.lock();
            let mut timeline = lock(&self.terminal.timeline);
            timeline_selection::clear(&mut *term, &mut timeline);
            timeline.unfreeze_view();
            // The search covers what arrived meanwhile again.
            if let Some(search) = &mut self.search {
                search.research(&timeline, &*term);
            }
        }
        self.scroll_to_bottom();
    }

    /// Moves the cursor of the copy mode, extending its selection, and scrolls to it.
    pub fn move_copy_cursor(&mut self, motion: CopyMotion) {
        self.change_copy(|mode, timeline, term| mode.motion(timeline, term, motion));
    }

    /// Starts, changes or drops the selection of the copy mode.
    pub fn select_copy(&mut self, kind: CopySelect) {
        self.change_copy(|mode, timeline, term| mode.select(timeline, term, kind));
    }

    /// Moves the cursor of the copy mode, selecting from where it was.
    pub fn extend_copy_selection(&mut self, arrow: CopyArrow) {
        self.change_copy(|mode, timeline, term| mode.extend(timeline, term, arrow));
    }

    fn change_copy(
        &mut self,
        change: impl FnOnce(&mut CopyMode, &mut Timeline, &term::Term<EventProxy>),
    ) {
        let Some(mode) = &mut self.copy else {
            return;
        };
        let term = self.terminal.term.lock();
        let mut timeline = lock(&self.terminal.timeline);
        change(mode, &mut timeline, &term);
        mode.apply_selection(&mut timeline, &*term);
        reveal_cursor(&mut timeline, &term, mode);
        drop(timeline);
        drop(term);
        self.request_redraw();
    }

    /// Keeps the cursor of the copy mode on a row shown once output evicted its block.
    pub fn settle_copy_cursor(&mut self) {
        let Some(mode) = &mut self.copy else {
            return;
        };
        let term = self.terminal.term.lock();
        let mut timeline = lock(&self.terminal.timeline);
        mode.settle(&mut timeline, &*term);
        mode.apply_selection(&mut timeline, &*term);
    }

    /// Rows of a page of the view, for the tips counting how far it is scrolled.
    pub fn page_lines(&self) -> usize {
        self.layout.lines
    }
}

/// Block whose card holds a hit.
fn card_for_hit(hit: &Hit, rows: &[ViewRow]) -> Option<BlockId> {
    match *hit {
        Hit::Cell { block, .. } => block,
        Hit::Button { block, .. } | Hit::Checkbox { block, .. } => Some(block),
        Hit::Margin { row } | Hit::Chevron { row } | Hit::Bookmark { row } => {
            rows.get(row).and_then(|row| row.block)
        }
        Hit::Gap | Hit::Blank => None,
    }
}

/// Block of the status bar under a hit, when a press there selects it.
fn status_bar_block(hit: &Hit, rows: &[ViewRow], timeline: &Timeline) -> Option<BlockId> {
    let Hit::Margin { .. } = hit else {
        return None;
    };
    card_for_hit(hit, rows).filter(|&id| timeline.contains(id))
}

fn block_for_hit(hit: &Hit, rows: &[ViewRow], timeline: &Timeline) -> Option<BlockId> {
    let id = card_for_hit(hit, rows)?;
    let running = id == timeline.current().id && timeline.current().phase == Phase::Running;
    (running || timeline.block(id).is_some()).then_some(id)
}

/// The selection once block `id` is clicked with `modifiers`, and its text. `None` when
/// the block is not in the timeline.
fn press_blocks(
    timeline: &Timeline,
    selection: &BlockSelection,
    id: BlockId,
    modifiers: ModifiersState,
) -> Option<(BlockSelection, Option<String>)> {
    changed_blocks(
        timeline,
        selection,
        id,
        modifiers.shift_key(),
        Platform::current().mouse_command(modifiers),
    )
}

/// The selection once block `id` is pressed as [`BlockSelection::press`] says, and its
/// text. `None` when the block is not in the timeline.
fn changed_blocks(
    timeline: &Timeline,
    selection: &BlockSelection,
    id: BlockId,
    extend: bool,
    toggle: bool,
) -> Option<(BlockSelection, Option<String>)> {
    if !timeline.contains(id) {
        return None;
    }
    let mut blocks = selection.clone();
    blocks.press(timeline, id, extend, toggle);
    let text = block_actions::blocks_text(timeline, &blocks.present(timeline));
    Some((blocks, text))
}

fn block_text_of(timeline: &Timeline, id: BlockId, part: Part) -> Option<String> {
    block_actions::text(timeline, id, part)
}

/// The number of selected blocks still in the timeline and whether one of them can be
/// exported; `None` without any.
fn selection_bar_state(timeline: &Timeline, selection: &BlockSelection) -> Option<(usize, bool)> {
    let blocks = selection.present(timeline);
    (!blocks.is_empty()).then(|| (blocks.len(), export::exportable(timeline, &blocks)))
}

/// A click on a block of the selection targets the whole selection, elsewhere the
/// clicked block alone. `None` unless `id` is a finished block or the command running.
fn block_menu_state(
    timeline: &Timeline,
    selection: &BlockSelection,
    id: BlockId,
    prompt: Prompt,
) -> Option<BlockState> {
    let finished = timeline.block(id).is_some();
    if !finished && !timeline.is_bookmarkable(id) {
        return None;
    }
    let (target, ids) = if selection.contains(id) {
        (BlockTarget::Selection, selection.present(timeline))
    } else {
        (BlockTarget::One(id), vec![id])
    };
    let copyable = |part| block_actions::joined_text(timeline, &ids, part).is_some();
    let structured = timeline
        .structured(id)
        .and_then(|structured| match &structured.detection {
            Detection::Found(format, ..) => Some((*format, structured.view.is_some())),
            _ => None,
        });
    let filter = timeline.filterable(id).then(|| filter_menu(timeline, id));
    // The last of the targets, which are in terminal order.
    let rerun_target = ids.last().copied().unwrap_or(id);
    Some(BlockState {
        structured,
        filter,
        target,
        rerun_target,
        rerun_unavailable: rerun::command(timeline, rerun_target, prompt).err(),
        watch_unavailable: rerun::watchable(timeline, rerun_target, prompt).err(),
        command_copyable: copyable(Part::Command),
        output_copyable: copyable(Part::Output),
        folded: ids.iter().all(|id| timeline.is_folded(*id)),
        exportable: export::exportable_count(timeline, &ids),
        comparable: target == BlockTarget::Selection && comparable(timeline, &ids),
        markable: markable(timeline, id),
        previous_run: previous_run(timeline, id).is_some(),
        compare_marked: false,
        finished,
        clicked: id,
        extendable: selection.has_anchor(timeline),
        nameable: timeline.is_bookmarkable(id),
        bookmarkable: ids
            .iter()
            .any(|id| timeline.is_bookmarkable(*id) || timeline.bookmark(*id).is_some()),
        bookmarked: ids.iter().any(|id| timeline.bookmark(*id).is_some())
            && ids
                .iter()
                .all(|id| !timeline.is_bookmarkable(*id) || timeline.bookmark(*id).is_some()),
    })
}

/// The entries of the menu about the filter of block `id`.
fn filter_menu(timeline: &Timeline, id: BlockId) -> FilterMenu {
    if timeline.shown_filter(id).is_none() {
        // A folded block shows no filter: the menu opens it again.
        return FilterMenu::Closed;
    }
    let copyable = |what| timeline.filter_copy(id, what, Shell::Posix).is_some();
    FilterMenu::Open {
        result: copyable(FilterCopy::Result),
        command: copyable(FilterCopy::Command),
    }
}

fn toggle_fold_of(timeline: &mut Timeline, id: BlockId) -> bool {
    if timeline.block(id).is_none() {
        return false;
    }
    timeline.toggle_fold(id);
    true
}

/// Whether a fallback title last read at `checked` is due for a new read at `now`.
fn refresh_due(checked: Option<Instant>, now: Instant) -> bool {
    checked.is_none_or(|checked| now.saturating_duration_since(checked) >= TITLE_REFRESH)
}

/// Whether going from `old` to `new` changes the grid's cell count or cell size, so the
/// shell (and its images) must be resized.
fn cells_changed(old: &GridLayout, new: &GridLayout) -> bool {
    let size = |layout: &GridLayout| {
        let size = layout.window_size();
        (
            size.num_cols,
            size.num_lines,
            size.cell_width,
            size.cell_height,
        )
    };
    size(old) != size(new)
}

/// Font size, in logical points, of a pane `offset` points away from the configured
/// size `base`, kept within the allowed sizes.
pub fn pane_font_size(base: f32, offset: f32) -> f32 {
    (base + offset).clamp(MIN_FONT_SIZE, MAX_FONT_SIZE)
}

/// Offset of a pane at `offset` from `base` once its size moved by `steps` points: the
/// size stays within the allowed ones, so a step past a bound changes nothing.
pub fn stepped_font_offset(base: f32, offset: f32, steps: f32) -> f32 {
    pane_font_size(base, offset + steps) - base
}

/// Locks the timeline. Only while the terminal is locked, or without it: lock order
/// `Term`, then `Timeline`.
/// Writes `text` in `term` after the program's output: attributes reset, on a line of
/// its own, in reverse video, then the cursor hidden since nothing is typed anymore.
pub fn write_exit<L: EventListener>(term: &mut Term<L>, text: &str) {
    let mut bytes = b"\x1b[0m".to_vec();
    if term.grid().cursor.point.column.0 != 0 {
        bytes.extend_from_slice(b"\r\n");
    }
    bytes.extend_from_slice(b"\x1b[7m");
    bytes.extend_from_slice(text.as_bytes());
    bytes.extend_from_slice(b"\x1b[0m\x1b[?25l");
    crate::terminal::pty::feed(&mut Processor::new(), term, &bytes);
}

pub fn lock(timeline: &Mutex<Timeline>) -> MutexGuard<'_, Timeline> {
    timeline.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Scrolls so that the cursor of the copy mode is in the view.
fn reveal_cursor(timeline: &mut Timeline, term: &term::Term<EventProxy>, mode: &CopyMode) {
    let cursor = mode.cursor();
    view::reveal_line(
        timeline,
        term,
        term.screen_lines(),
        cursor.source,
        cursor.point.line,
    );
}

/// Makes the current match of `search` visible (see [`view::reveal_line`]). In copy mode,
/// its cursor goes to the match.
fn show_match(
    search: &mut SearchState,
    copy: &mut Option<CopyMode>,
    timeline: &mut Timeline,
    term: &term::Term<EventProxy>,
) {
    let Some(block) = search.current_match().map(|m| m.block) else {
        return;
    };
    // The cursor needs the columns shown: a block out of view may not be reflowed yet.
    if copy.is_some() && timeline.reflow(block, term.columns()) {
        search.research(timeline, term);
    }
    let Some(m) = search.current_match() else {
        return;
    };
    let start = *m.shown_range(timeline, term).start();
    let Some(mode) = copy else {
        view::reveal_line(timeline, term, term.screen_lines(), m.source, start.line);
        return;
    };
    mode.go_to(timeline, term, m.block, m.source, start);
    mode.apply_selection(timeline, term);
    reveal_cursor(timeline, term, mode);
}

/// Rows of the view over `timeline`, whose current block lives in `term`, kept still
/// with `anchor` while output arrives (see [`view::prepare`]).
pub fn shown_rows(
    anchor: &Cell<Anchor>,
    term: &term::Term<EventProxy>,
    timeline: &mut Timeline,
) -> Vec<ViewRow> {
    let mut shown = anchor.get();
    let rows = view::prepare(timeline, term, term.screen_lines(), &mut shown);
    anchor.set(shown);
    rows
}

/// The first line of `text`, trimmed, unless it is blank.
fn first_line(text: &str) -> Option<String> {
    let line = text.lines().next()?.trim();
    (!line.is_empty()).then(|| line.to_owned())
}

/// [`Pane::prompt_state`] of a pane with `timeline`, in `mode`.
pub(crate) fn prompt_state(timeline: &Timeline, mode: TermMode) -> Prompt {
    let current = timeline.current();
    Prompt {
        editing: current.phase == Phase::Prompt && current.editing,
        bracketed: mode.contains(TermMode::BRACKETED_PASTE),
        runnable: current.runnable,
    }
}

#[cfg(test)]
mod tests;
