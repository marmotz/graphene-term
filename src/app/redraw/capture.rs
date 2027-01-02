//! Second step of a frame: the frame of each pane shown, captured again when what it
//! is made of changed.

use std::ops::RangeInclusive;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::Point;
use alacritty_terminal::term::Term;

use crate::config::{BlocksConfig, MinimumContrast};
use crate::i18n::{self, Lang, Msg, TerminalMsg};
use crate::input::ime::Preedit;
use crate::platform::clock::{self, LocalDate};
use crate::renderer::frame::redact::FrameText;
use crate::renderer::frame::{self, Frame, INACTIVE_PANE_DIM};
use crate::renderer::{UiFont, graphics};
use crate::search::pane_search::SearchState;
use crate::terminal::EventProxy;
use crate::terminal::PaneId;
use crate::terminal::copy_mode::CopyMode;
use crate::terminal::layout::BarButton;
use crate::terminal::pane::prompt_state;
use crate::terminal::pane::{self, Hold, Pane};
use crate::terminal::progress::{self, ProgressView};
use crate::theme::palette::Palette;
use crate::timeline::explanation::ButtonKind;
use crate::timeline::filter::worker::{Answer, FilterWorker};
use crate::timeline::rerun;
use crate::timeline::stopwatch::Stopwatch;
use crate::timeline::structured::worker::StructuredWorker;
use crate::timeline::triggers::highlights;
use crate::timeline::view::{RowSource, ViewRow};
use crate::timeline::{BlockId, Timeline};
use crate::workspace::tree::Layout;

use super::super::presentation::Presentation;
use super::super::{Session, keyboard};

/// What the frame of a pane is captured from, besides its terminal: the frame drawn
/// last is drawn again while the key is the same.
#[derive(Clone, PartialEq)]
pub(in crate::app) struct FrameKey {
    /// Revision of the pane in the workspace: its terminal, timeline and selection.
    revision: u64,
    rows: Vec<ViewRow>,
    palette: Arc<Palette>,
    focused: bool,
    cursor_visible: bool,
    dimmed: bool,
    /// The contrast the text is corrected to.
    contrast: MinimumContrast,
    lang: Lang,
    link: Option<(RowSource, RangeInclusive<Point>)>,
    /// Block under the pointer, whose card offers to mark it.
    hovered: Option<BlockId>,
    /// Button of its header bar under the pointer.
    bar_button: Option<BarButton>,
    /// The block under the pointer cannot be run again now.
    rerun_disabled: bool,
    /// Block whose checkbox is under the pointer.
    checkbox: Option<BlockId>,
    /// Block whose status bar is under the pointer.
    status_bar: Option<BlockId>,
    /// The button of the failure explanation under the pointer.
    suggestion_hovered: Option<ButtonKind>,
    /// `None` while the assistant is off, else the block whose button is hovered.
    assistant: Option<Option<BlockId>>,
    /// Block whose reconnect button is hovered.
    reconnect_hovered: Option<BlockId>,
    /// Progress of the pane drawn on the card of its running block, with the bar's
    /// thickness: an indeterminate one changes at each frame of its animation.
    progress: Option<(ProgressView, f32)>,
    /// Revision of the open search bar of the pane, whose matches are highlighted.
    search: Option<u64>,
    /// Composition of the input method drawn at the cursor, and whether it moves the
    /// cells right of it (the prompt editor).
    preedit: Option<(Preedit, bool)>,
    /// Revision of the hint mode of the pane, drawn over its frozen screen.
    hints: Option<u64>,
    /// The copy mode of the pane: its cursor and its selection.
    copy: Option<CopyMode>,
    /// Generation of the triggers, whose matches are highlighted.
    triggers: u64,
    /// What the header bars show.
    bar: BlocksConfig,
    /// How long the running command has been running, in whole seconds, while its
    /// header bar shows it.
    elapsed: Option<Duration>,
    /// Secrets recognised so far while they are masked: a frame captured with fewer
    /// may show one recognised since.
    masked: Option<usize>,
    /// The day the start times of the header bars are seen: one of yesterday gains its
    /// date. `None` while they are not shown.
    today: Option<LocalDate>,
}

/// The matches of `search` whose source shows in `view`, in the lines of its rows, with
/// the index of the current one among them.
pub(in crate::app) fn search_highlights<L>(
    search: &SearchState,
    view: &[ViewRow],
    timeline: &Timeline,
    live: &Term<L>,
) -> (Vec<(RowSource, RangeInclusive<Point>)>, Option<usize>) {
    let current = search.current_match();
    let mut index = None;
    let mut matches = Vec::new();
    for m in &search.matches().list {
        if !view.iter().any(|row| row.source == m.source) {
            continue;
        }
        if current.is_some_and(|current| std::ptr::eq(current, m)) {
            index = Some(matches.len());
        }
        matches.push((m.source, m.shown_range(timeline, live)));
    }
    (matches, index)
}

/// What the capture of every pane of a frame shares.
struct CaptureContext {
    active: Option<PaneId>,
    several: bool,
    link: Option<(PaneId, RowSource, RangeInclusive<Point>)>,
    now: Instant,
    progress_thickness: f32,
    composing: Option<(PaneId, Preedit)>,
}

/// Sends the threads of the window what the blocks of pane `id`, shown by `rows`, have to
/// be analyzed or filtered, and plans the redraw which sends what arrived too soon.
fn queue_analyses<L>(
    (structured, filter): (&StructuredWorker, &FilterWorker),
    redraw_at: &mut Option<Instant>,
    (id, timeline, term): (PaneId, &mut Timeline, &Term<L>),
    rows: &[ViewRow],
    now: Instant,
) {
    for (block, text) in timeline.queue_detection(rows.iter().filter_map(|row| row.block)) {
        structured.analyze(id, block, text);
    }
    for request in timeline.queue_filters(id, term, now) {
        filter.filter(request);
    }
    let mut due = timeline.filter_due();
    let current = timeline.current().id;
    if rows.iter().any(|row| row.block == Some(current)) {
        if let Some((block, text, known)) = timeline.queue_live(term, now) {
            structured.analyze_live(id, block, text, known);
        }
        // Output that arrived too soon after the last analysis is read later, even when
        // nothing else asks for a redraw.
        due = due.into_iter().chain(timeline.live_due()).min();
    }
    if let Some(due) = due {
        *redraw_at = Some(redraw_at.map_or(due, |at| at.min(due)));
    }
}

impl Session {
    /// Hands pane `id` what the `filter` thread found for block `block`.
    pub(in crate::app) fn set_filtered(&mut self, id: PaneId, block: BlockId, answer: Answer) {
        if let Some(pane) = self.workspace.pane_mut(id) {
            pane.set_filtered(block, answer);
        }
    }

    /// Captures the frames of the panes of `layout`. Returns the composition of the input method, with the pane it is typed in.
    pub(super) fn capture_panes(
        &mut self,
        layout: &Layout,
        now: Instant,
    ) -> Option<(PaneId, Preedit)> {
        let active = self.workspace.active_pane_id();
        let several = layout.panes.len() > 1;
        let link = self
            .active_link()
            .map(|hovered| (hovered.pane, hovered.source, hovered.link.range.clone()));
        let progress_thickness = progress::bar_thickness(self.ui_metrics(UiFont::Chrome).scale);
        let shown: Vec<PaneId> = layout.panes.iter().map(|&(id, _)| id).collect();
        self.refresh_panes(&shown);
        let composing = match self.ime_target() {
            keyboard::ImeTarget::Pane(id) => self.preedit().map(|preedit| (id, preedit.clone())),
            _ => None,
        };
        let context = CaptureContext {
            active,
            several,
            link,
            now,
            progress_thickness,
            composing,
        };
        for &id in &shown {
            let Some(pane) = self.workspace.pane(id) else {
                continue;
            };
            let frozen = pane.hints.is_some();
            if frozen {
                self.capture_frozen_pane(id);
            } else {
                self.capture_live_pane(id, &context);
            }
        }
        context.composing
    }

    /// Forgets the frames of the panes no longer `shown`, and brings the others up to
    /// date before they are captured.
    fn refresh_panes(&mut self, shown: &[PaneId]) {
        self.frames.retain(|id| shown.contains(&id));
        // A pane that changed through a shared reference, not seen by its revision yet.
        for &id in shown {
            if self.workspace.pane(id).is_some_and(Pane::redraw_pending) {
                self.workspace.touch(id);
            }
        }
        for &id in shown {
            if let Some(pane) = self.workspace.pane_mut(id) {
                pane.settle_copy_cursor();
            }
        }
        // The search bars follow their pane: new output, a reflow, a full-screen
        // application.
        for &id in shown {
            let revision = self.workspace.revision(id);
            if let Some(pane) = self.workspace.pane_mut(id) {
                pane.refresh_search(revision);
            }
        }
    }

    /// The frame of a pane in hint mode. The screen is frozen: the terminal is left
    /// alone.
    fn capture_frozen_pane(&mut self, id: PaneId) {
        let Some(pane) = self.workspace.pane(id) else {
            return;
        };
        let Some(mode) = &pane.hints else {
            return;
        };
        let palette = self
            .appearances
            .of_layers(&pane.rule_profiles, pane.profile.as_deref())
            .palette;
        let lang = self.lang;
        let key = FrameKey {
            revision: 0,
            rows: mode.rows.clone(),
            palette: Arc::clone(&palette),
            focused: true,
            cursor_visible: false,
            dimmed: false,
            contrast: self.theme.minimum_contrast,
            lang,
            link: None,
            hovered: None,
            bar_button: None,
            rerun_disabled: false,
            checkbox: None,
            status_bar: None,
            suggestion_hovered: None,
            assistant: None,
            reconnect_hovered: None,
            progress: None,
            search: None,
            preedit: None,
            hints: Some(mode.revision()),
            copy: None,
            triggers: 0,
            bar: BlocksConfig::default(),
            elapsed: None,
            masked: self.screen_mask().known(),
            today: None,
        };
        // The frozen screen keeps the duration it had.
        pane.stopwatch.set(None);
        let presentation = self.presentation.as_ref();
        self.frames.update(id, Some(key), || {
            let mut frame = mode.base.clone();
            // Before the labels, drawn over the masked text.
            Self::mask_frame(presentation, &mut frame, &mode.text);
            frame.with_hints(&mode.rows, &mode.view(), &palette.ui);
            frame.lang = lang;
            frame
        });
    }

    /// The frame of a pane showing its terminal, and the analysis of its blocks queued.
    fn capture_live_pane(&mut self, id: PaneId, context: &CaptureContext) {
        let &CaptureContext { now, .. } = context;
        let Some(pane) = self.workspace.pane(id) else {
            return;
        };
        let is_active = Some(id) == context.active;
        // Before the terminal is locked: the prompt editor reads it.
        let preedit = context
            .composing
            .as_ref()
            .filter(|(owner, _)| is_active && *owner == id)
            .map(|(_, preedit)| (preedit.clone(), pane.rich_mode(self.modifiers)));
        let term = pane.terminal.term.lock();
        let mut timeline = pane::lock(&pane.terminal.timeline);
        timeline.set_filter_label(&i18n::text(
            self.lang,
            &Msg::Terminal(TerminalMsg::StructuredFilter),
        ));
        timeline.set_filter_lang(self.lang);
        let rows = pane::shown_rows(&pane.anchor, &term, &mut timeline);
        queue_analyses(
            (&self.structured, &self.filter),
            &mut self.redraw_at,
            (id, &mut timeline, &term),
            &rows,
            now,
        );
        let pane_palette = self
            .appearances
            .of_layers(&pane.rule_profiles, pane.profile.as_deref())
            .palette;
        // The command of an ended program no longer runs.
        let stopwatch = timeline
            .stopwatch(&rows, now, SystemTime::now())
            .filter(|_| !matches!(pane.hold, Hold::Waiting));
        pane.stopwatch.set(stopwatch);
        let masked = self.screen_mask().known();
        let key = FrameKey {
            masked,
            revision: self.workspace.revision(id),
            rows,
            palette: Arc::clone(&pane_palette),
            focused: self.focused && is_active,
            cursor_visible: !is_active
                || self.cursor_blink.visible()
                || self.effects.fades(self.focused),
            dimmed: context.several && !is_active,
            contrast: self.theme.minimum_contrast,
            lang: self.lang,
            link: context
                .link
                .as_ref()
                .filter(|(pane, ..)| *pane == id)
                .map(|(_, source, range)| (*source, range.clone())),
            hovered: of_pane(self.hover.card, id),
            bar_button: of_pane(self.hover.bar_button, id),
            rerun_disabled: of_pane(self.hover.card, id).is_some_and(|block| {
                rerun::command(&timeline, block, prompt_state(&timeline, *term.mode())).is_err()
            }),
            checkbox: of_pane(self.hover.checkbox, id),
            status_bar: of_pane(self.hover.status_bar, id),
            suggestion_hovered: self
                .hover
                .suggestion_button
                .filter(|(pane, _)| *pane == id)
                .map(|(_, kind)| kind),
            assistant: self.assistant.enabled().then(|| {
                self.assistant
                    .hovered
                    .filter(|(pane, _)| *pane == id)
                    .map(|(_, block)| block)
            }),
            reconnect_hovered: self
                .hover
                .reconnect_button
                .filter(|(pane, _)| *pane == id)
                .map(|(_, block)| block),
            progress: self.workspace.pane_progress(id).map(|progress| {
                (
                    self.progress_view(progress, now),
                    context.progress_thickness,
                )
            }),
            search: pane.search.as_ref().map(SearchState::revision),
            preedit,
            hints: None,
            copy: pane.copy,
            triggers: timeline.triggers_generation(),
            bar: timeline.bar(),
            elapsed: stopwatch.map(Stopwatch::reading),
            today: timeline
                .bar()
                .show_start_time
                .then(clock::local_date)
                .flatten(),
        };
        // A running fold animation changes the frame at each redraw.
        let animated = pane.fold_animations.borrow().deadline(now).is_some();
        let kept = (!animated).then(|| key.clone());
        let presentation = self.presentation.as_ref();
        self.frames.update(id, kept, || {
            live_frame(&key, &term, &mut timeline, pane, presentation, now)
        });
    }
}

/// What is hovered in the pane `id`, out of what is in any pane.
fn of_pane<T>(hovered: Option<(PaneId, T)>, id: PaneId) -> Option<T> {
    hovered
        .filter(|(pane, _)| *pane == id)
        .map(|(_, hovered)| hovered)
}

/// Puts on the cards of `frame` the controls of the block under the pointer, and the
/// checkboxes, on all the cards while blocks are selected (`selecting`).
fn offer_controls(
    frame: &mut Frame,
    key: &FrameKey,
    timeline: &Timeline,
    rows: &[ViewRow],
    columns: usize,
    selecting: bool,
) {
    // Before the hovered card, which gets all its buttons.
    frame::offer_stop_watch(&mut frame.cards, timeline, rows, columns);
    if let Some(block) = key.hovered {
        frame::offer_bookmark(&mut frame.cards, timeline, rows, block);
        frame::offer_buttons(
            &mut frame.cards,
            timeline,
            rows,
            block,
            columns,
            key.bar_button,
            key.rerun_disabled,
        );
    }
    frame::offer_checkboxes(
        &mut frame.cards,
        timeline,
        rows,
        columns,
        selecting,
        key.hovered,
        key.checkbox,
    );
    if let Some(block) = key.status_bar {
        frame::hover_status_bar(&mut frame.cards, rows, block);
    }
}

/// Captures the frame `key` describes from the terminal of `pane`, then draws over it.
fn live_frame(
    key: &FrameKey,
    term: &Term<EventProxy>,
    timeline: &mut Timeline,
    pane: &Pane,
    presentation: Option<&Presentation>,
    now: Instant,
) -> Frame {
    let palette = &*key.palette;
    let rows = &key.rows;
    let mut frame = Frame::capture(
        term,
        timeline,
        rows,
        palette,
        key.focused,
        key.cursor_visible,
        &pane.block_selection,
    );
    // Before the composition of the input method, which moves cells.
    if key.masked.is_some() {
        let read = FrameText::read(rows, timeline, term);
        Session::mask_frame(presentation, &mut frame, &read);
    }
    frame.attach_images(&graphics::lock(&pane.terminal.images));
    let found = highlights::highlights(timeline, rows, term);
    frame.highlight_triggers(rows, &found, palette);
    if let Some((view, thickness)) = key.progress {
        frame.show_progress(view, thickness);
    }
    if let Some(elapsed) = key.elapsed {
        frame::show_elapsed(&mut frame.cards, rows, timeline.current().id, elapsed);
    }
    let selecting = !pane.block_selection.present(timeline).is_empty();
    offer_controls(&mut frame, key, timeline, rows, term.columns(), selecting);
    if let Some(kind) = key.suggestion_hovered {
        frame.hover_suggestion(kind);
    }
    if let Some(hovered) = key.assistant {
        frame::offer_assistant(&mut frame.cards, timeline, rows, hovered);
    }
    frame::offer_reconnect(&mut frame.cards, timeline, rows, key.reconnect_hovered);
    pane.fold_animations
        .borrow_mut()
        .apply(&mut frame.cards, rows, now);
    if let Some(search) = &pane.search {
        let (matches, current) = search_highlights(search, rows, timeline, term);
        frame.highlight_matches(rows, &matches, current, &palette.ui);
    }
    if let Some((source, range)) = &key.link {
        frame.underline_link(rows, *source, range);
    }
    if let Some((preedit, shift)) = &key.preedit {
        frame.with_preedit(preedit, *shift);
    }
    if let Some(cursor) = key.copy.map(|mode| mode.cursor()) {
        frame.with_copy_cursor(rows, cursor.source, cursor.point, palette, term.colors());
    }
    frame.lang = key.lang;
    // Before the dimming: an inactive pane is faded on purpose.
    if let Some(ratio) = key.contrast.ratio() {
        frame.ensure_contrast(ratio);
    }
    if key.dimmed {
        frame = frame.dimmed(INACTIVE_PANE_DIM);
    }
    frame
}
