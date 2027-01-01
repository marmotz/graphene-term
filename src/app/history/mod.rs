//! The history window (`open_history`): the recorded blocks with their search and
//! filters, the preview of the selected one, and the way out when nothing can be read
//! or recorded. [`HistoryWindow`] holds what is shown, filled by the
//! [reader thread](crate::state::history::reader); [`view`] draws it in the egui layer,
//! over the whole window. The window of the session keeps the keyboard: its search field
//! is a [`LineEdit`].

pub mod view;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, SystemTime};

use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color, NamedColor};
use egui::Color32;
use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::assistant::answer::Refusal;
use crate::i18n::{AssistantMsg, Msg, TerminalMsg};
use crate::input::line_edit::LineEdit;
use crate::input::platform::Platform;
use crate::platform::keychain::SystemKeychain;
use crate::search::selection::clean_copied_text;
use crate::state::history::reader::{self, Listing, Preview, Reply, Request};
use crate::state::history::store::{Filter, HostFilter, Summary};
use crate::state::history::writer::{Erasure, Event, Problem, State, Status};
use crate::state::history::{Record, history_dir};
use crate::terminal::{UserEvent, pane};
use crate::theme::palette::Palette;
use crate::timeline::export::ExportBlock;

use super::compare::{Side, Source};
use super::export::view::Piece;
use super::{Overlay, Session};

use self::view::{Ask, CopyPart, EraseTarget};

/// Blocks listed at first, and added each time the end of the list is reached.
const PAGE: usize = 100;
/// Blocks a `PageUp` or `PageDown` moves by.
const PAGE_MOVE: isize = 10;
const DAY: u64 = 24 * 60 * 60;

/// How far back the listed blocks go.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Period {
    #[default]
    Any,
    Day,
    Week,
    Month,
    Quarter,
}

impl Period {
    pub const ALL: [Period; 5] = [
        Period::Any,
        Period::Day,
        Period::Week,
        Period::Month,
        Period::Quarter,
    ];

    fn since(self, now: SystemTime) -> Option<SystemTime> {
        let days = match self {
            Period::Any => return None,
            Period::Day => 1,
            Period::Week => 7,
            Period::Month => 30,
            Period::Quarter => 90,
        };
        now.checked_sub(Duration::from_secs(days * DAY))
    }
}

/// The colors the preview is drawn in: those of the pane the window opened on.
struct Theme {
    palette: Arc<Palette>,
    /// Colors the program changed.
    overrides: Colors,
}

impl Theme {
    fn color(&self, name: NamedColor) -> Color32 {
        super::export::color32(self.palette.resolve(Color::Named(name), &self.overrides))
    }
}

/// The selected block, as shown.
struct Shown {
    preview: Box<Preview>,
    /// Header then output, in the colors of the theme.
    lines: Vec<Vec<Piece>>,
    /// `lines` wrapped to the width of the preview, and that width in terminal cells:
    /// computed again only when the width changes.
    wrapped: (usize, Vec<Vec<Piece>>),
}

/// The open history window.
pub struct HistoryWindow {
    /// `None` when there is no folder for the history: it is then always empty.
    reader: Option<(Sender<Request>, Receiver<Reply>)>,
    field: LineEdit,
    failed: bool,
    /// Only the blocks of [`Self::directory`].
    here: bool,
    /// Directory of the active pane when the window opened.
    directory: Option<PathBuf>,
    host: Option<HostFilter>,
    period: Period,
    listing: Listing,
    /// A listing came since the window opened.
    loaded: bool,
    /// Blocks asked for.
    limit: usize,
    selected: Option<i64>,
    shown: Option<Shown>,
    /// The block whose preview was asked for.
    previewed: Option<i64>,
    list_seq: u64,
    preview_seq: u64,
    /// Why the last listing or preview failed.
    problem: Option<Problem>,
    status: Status,
    /// `history.enabled` of the configuration.
    enabled: bool,
    /// "Erase and start over" waits for its confirmation.
    confirm_start_over: bool,
    /// What waits for its confirmation to be erased.
    confirm: Option<Erasure>,
    /// Why the last action failed.
    message: Option<Msg>,
    /// The block marked to be compared with another one, of a pane or of the history.
    marked: Option<Source>,
    /// Height of what is under the list and the preview, at the last frame.
    bottom: f32,
    theme: Theme,
    /// The list scrolls to the selection at the next frame.
    reveal: bool,
    /// Scroll offset of the list at the last frame.
    list_offset: f32,
    /// A choice list is open: `Escape` closes it, not the window.
    popup_open: bool,
    close_popup: bool,
}

impl HistoryWindow {
    fn new(
        reader: Option<(Sender<Request>, Receiver<Reply>)>,
        status: Status,
        enabled: bool,
        directory: Option<PathBuf>,
        palette: Arc<Palette>,
        overrides: Colors,
    ) -> Self {
        let mut window = Self {
            reader,
            field: LineEdit::default(),
            failed: false,
            here: false,
            directory,
            host: None,
            period: Period::default(),
            listing: Listing::default(),
            loaded: false,
            limit: PAGE,
            selected: None,
            shown: None,
            previewed: None,
            list_seq: 0,
            preview_seq: 0,
            problem: None,
            status,
            enabled,
            confirm_start_over: false,
            confirm: None,
            message: None,
            marked: None,
            bottom: view::BOTTOM,
            theme: Theme { palette, overrides },
            reveal: false,
            list_offset: 0.0,
            popup_open: false,
            close_popup: false,
        };
        if window.reader.is_none() {
            window.loaded = true;
        }
        window.query();
        window
    }

    /// The blocks the filters keep, as of `now`.
    fn filter(&self, now: SystemTime) -> Filter {
        Filter {
            search: self.field.text().to_owned(),
            failed: self.failed,
            directory: self.directory.clone().filter(|_| self.here),
            host: self.host.clone(),
            since: self.period.since(now),
            until: None,
        }
    }

    /// Whether the search or a filter leaves blocks out.
    fn filtering(&self) -> bool {
        !self.field.text().is_empty()
            || self.failed
            || self.here
            || self.host.is_some()
            || self.period != Period::Any
    }

    /// Asks the reader for the listing. Not while the history is paused: the keychain
    /// would ask to be unlocked, which the user does with the button.
    fn query(&mut self) {
        if self.status.state == State::Paused {
            return;
        }
        let filter = self.filter(SystemTime::now());
        let Some((requests, _)) = &self.reader else {
            return;
        };
        self.list_seq += 1;
        let request = Request::List {
            seq: self.list_seq,
            filter,
            limit: self.limit,
        };
        if requests.send(request).is_err() {
            log::debug!("the history reader does not run");
        }
    }

    /// Lists again after a change of the search or of a filter.
    fn search(&mut self) {
        self.confirm = None;
        self.message = None;
        self.limit = PAGE;
        self.list_offset = 0.0;
        self.reveal = true;
        self.query();
    }

    fn query_preview(&mut self) {
        let (Some((requests, _)), Some(id)) = (&self.reader, self.selected) else {
            return;
        };
        self.preview_seq += 1;
        self.previewed = Some(id);
        let request = Request::Preview {
            seq: self.preview_seq,
            id,
        };
        if requests.send(request).is_err() {
            log::debug!("the history reader does not run");
        }
    }

    /// Takes in what the thread of the history tells: it recorded, erased, or changed
    /// state.
    pub(super) fn set_status(&mut self, status: Status, enabled: bool) {
        self.status = status;
        self.enabled = enabled;
        if self.status.state == State::Paused {
            // What was listed stays readable, the unlock button is added to it.
            return;
        }
        self.query();
    }

    /// Applies the replies of the reader.
    fn drain(&mut self) {
        let Some((_, replies)) = &self.reader else {
            return;
        };
        let replies: Vec<Reply> = replies.try_iter().collect();
        for reply in replies {
            self.apply(reply);
        }
    }

    fn apply(&mut self, reply: Reply) {
        match reply {
            Reply::List { seq, listing } if seq == self.list_seq => {
                self.loaded = true;
                match listing {
                    Ok(listing) => {
                        self.problem = None;
                        self.listing = listing;
                        self.keep_selection();
                    }
                    Err(problem) => {
                        self.problem = Some(problem);
                        self.listing = Listing::default();
                        self.selected = None;
                        self.previewed = None;
                        self.shown = None;
                    }
                }
            }
            Reply::Preview { seq, preview } if seq == self.preview_seq => match preview {
                Ok(preview) => {
                    self.shown = preview
                        .filter(|preview| self.matches_selection(preview))
                        .map(|preview| self.show_preview(preview));
                }
                Err(problem) => self.problem = Some(problem),
            },
            // The answer to an outdated question, or to a search the window never asks.
            Reply::List { .. } | Reply::Preview { .. } | Reply::Previous(_) => {}
        }
    }

    fn matches_selection(&self, preview: &Preview) -> bool {
        self.selected_summary().is_some_and(|row| {
            row.command == preview.record.command && row.date == preview.record.date
        })
    }

    fn show_preview(&self, preview: Box<Preview>) -> Shown {
        let background = self.theme.color(NamedColor::Background);
        let lines = preview
            .header
            .iter()
            .chain(&preview.output)
            .cloned()
            .collect::<Vec<_>>();
        let lines = super::export::pieces(
            &self.theme.palette,
            &self.theme.overrides,
            background,
            &lines,
        );
        Shown {
            preview,
            lines,
            wrapped: Default::default(),
        }
    }

    /// Keeps the selected block selected, else selects the first one, and asks for its
    /// preview.
    fn keep_selection(&mut self) {
        let still = self
            .selected
            .is_some_and(|id| self.listing.rows.iter().any(|row| row.id == id));
        if !still {
            self.selected = self.listing.rows.first().map(|row| row.id);
            self.previewed = None;
            self.shown = None;
            self.reveal = true;
            if matches!(self.confirm, Some(Erasure::Block(_))) {
                self.confirm = None;
            }
        }
        // A block of the listing never changes: its preview is asked once.
        if self.previewed != self.selected {
            self.query_preview();
        }
    }

    pub fn selected_summary(&self) -> Option<&Summary> {
        let id = self.selected?;
        self.listing.rows.iter().find(|row| row.id == id)
    }

    fn select(&mut self, id: i64) {
        if self.selected == Some(id) {
            return;
        }
        self.selected = Some(id);
        self.shown = None;
        self.confirm = None;
        self.message = None;
        self.query_preview();
    }

    /// What copying `part` of the selected block puts in the clipboard, `None` when it
    /// has none or is not read yet.
    fn copy_text(&self, part: CopyPart) -> Option<String> {
        let command = || {
            let command = &self.selected_summary()?.command;
            Some(clean_copied_text(command)).filter(|command| !command.is_empty())
        };
        let output = || {
            let output = &self.shown.as_ref()?.preview.record.text;
            Some(clean_copied_text(output)).filter(|output| !output.is_empty())
        };
        match part {
            CopyPart::Command => command(),
            CopyPart::Output => output(),
            CopyPart::Both => Some(format!("{}\n{}", command()?, output()?)),
        }
    }

    /// The selected block as the export window takes it, with its stored output.
    fn export_block(&self) -> Option<(ExportBlock, &Record)> {
        let shown = self.shown.as_ref()?;
        let record = &shown.preview.record;
        let block = ExportBlock::recorded(
            &record.command,
            record.exit_code,
            shown.preview.output.clone(),
        );
        Some((block, record))
    }

    /// The selected block as a comparison takes it, once read. `None` for an
    /// interrupted command, which never finished.
    fn compared_side(&self) -> Option<Side> {
        let preview = &self.shown.as_ref()?.preview;
        (!preview.record.interrupted).then(|| Side::recorded(preview))
    }

    /// Whether the selected block is the marked one.
    fn selection_marked(&self) -> bool {
        self.shown.as_ref().is_some_and(|shown| {
            self.marked == Some(Source::History(shown.preview.record.fingerprint))
        })
    }

    /// What erasing `target` takes, `None` when there is nothing to take.
    fn erasure(&self, target: EraseTarget, now: SystemTime) -> Option<Erasure> {
        match target {
            EraseTarget::Block => self.selected_summary().map(|row| Erasure::Block(row.id)),
            // The filters narrow the period: only what is listed can be erased.
            EraseTarget::Period => {
                (self.period != Period::Any).then(|| Erasure::Matching(self.filter(now)))
            }
            EraseTarget::All => Some(Erasure::All),
        }
    }

    /// Takes the confirmed erasure. The selection leaves a block which goes away for
    /// its neighbor.
    fn confirmed(&mut self) -> Option<Erasure> {
        let erasure = self.confirm.take()?;
        if let Erasure::Block(id) = erasure {
            let rows = &self.listing.rows;
            let neighbor = rows.iter().position(|row| row.id == id).and_then(|at| {
                rows.get(at + 1)
                    .or_else(|| rows.get(at.checked_sub(1)?))
                    .map(|row| row.id)
            });
            if let Some(neighbor) = neighbor {
                self.reveal = true;
                self.select(neighbor);
            }
        }
        Some(erasure)
    }

    /// The writer erased blocks, or could not.
    pub(super) fn erased(&mut self, status: Status, erased: bool) {
        self.status = status;
        self.message = (!erased).then_some(Msg::Terminal(TerminalMsg::HistoryWindowEraseFailed));
        self.query();
    }

    fn refused(&mut self, refusal: Refusal) {
        self.message = Some(Msg::Assistant(AssistantMsg::Refusal(refusal)));
    }

    /// Moves the selection by `delta` rows, stopping at both ends.
    fn step(&mut self, delta: isize) {
        let rows = &self.listing.rows;
        if rows.is_empty() {
            return;
        }
        let at = rows
            .iter()
            .position(|row| Some(row.id) == self.selected)
            .unwrap_or(0);
        let to = at.saturating_add_signed(delta).min(rows.len() - 1);
        let id = rows[to].id;
        self.reveal = true;
        self.select(id);
        if delta > 0 && to + 1 >= self.listing.rows.len() {
            self.more();
        }
    }

    /// Lists the next page, unless it is already asked for or there is none.
    fn more(&mut self) {
        if self.listing.more && self.listing.rows.len() >= self.limit {
            self.limit += PAGE;
            self.query();
        }
    }

    /// Handles a key: `Escape` closes, `Enter` reinserts the command, the arrows and `PageUp` and `PageDown` move the
    /// selection, the others edit the search field. Returns what it asks of the session.
    pub(super) fn key(
        &mut self,
        key: &Key,
        text: Option<&str>,
        mods: ModifiersState,
        platform: Platform,
    ) -> Option<Ask> {
        match key {
            Key::Named(NamedKey::Escape) => {
                if self.popup_open {
                    self.close_popup = true;
                    self.popup_open = false;
                } else if self.confirm.is_some() {
                    self.confirm = None;
                } else if self.confirm_start_over {
                    self.confirm_start_over = false;
                } else {
                    return Some(Ask::Close);
                }
            }
            // Never confirms an erasure.
            Key::Named(NamedKey::Enter) => {
                if self.confirm.is_none() && self.selected.is_some() {
                    return Some(Ask::Reinsert);
                }
            }
            Key::Named(NamedKey::ArrowUp) => self.step(-1),
            Key::Named(NamedKey::ArrowDown) => self.step(1),
            Key::Named(NamedKey::PageUp) => self.step(-PAGE_MOVE),
            Key::Named(NamedKey::PageDown) => self.step(PAGE_MOVE),
            _ => {
                self.edit(|field| field.key(key, text, mods, platform));
            }
        }
        None
    }

    /// Edits the search field with `edit`, which tells whether the text changed.
    pub(super) fn edit(&mut self, edit: impl FnOnce(&mut LineEdit) -> bool) -> bool {
        let changed = edit(&mut self.field);
        if changed {
            self.search();
        }
        changed
    }

    /// Carries out what only concerns the window.
    fn ask(&mut self, ask: &Ask) {
        if !matches!(ask, Ask::Caret(_) | Ask::More) {
            self.message = None;
        }
        match ask {
            Ask::Caret(at) => self.field.click(*at),
            Ask::Failed(failed) => {
                self.failed = *failed;
                self.search();
            }
            Ask::Here(here) => {
                self.here = *here;
                self.search();
            }
            Ask::Host(host) => {
                self.host.clone_from(host);
                self.search();
            }
            Ask::Period(period) => {
                self.period = *period;
                self.search();
            }
            Ask::Select(id) => self.select(*id),
            Ask::More => self.more(),
            Ask::StartOver => self.confirm_start_over = true,
            Ask::CancelStartOver => self.confirm_start_over = false,
            Ask::ConfirmStartOver => self.confirm_start_over = false,
            Ask::Erase(target) => self.confirm = self.erasure(*target, SystemTime::now()),
            Ask::CancelErase => self.confirm = None,
            // The session takes the erasure itself, see `confirmed`.
            Ask::ConfirmErase => {}
            Ask::Close
            | Ask::Enable
            | Ask::Unlock
            | Ask::Retry
            | Ask::Copy(_)
            | Ask::Reinsert
            | Ask::Export
            | Ask::Mark
            | Ask::CompareWithMarked => {}
        }
    }
}

impl Session {
    /// Opens the history window over the window, on the colors and the directory of the
    /// active pane.
    pub(super) fn open_history(&mut self) {
        let pane = self.workspace.active_pane();
        let palette = self
            .appearances
            .of_layers(
                pane.map_or(&[][..], |pane| pane.rule_profiles.as_slice()),
                pane.and_then(|pane| pane.profile.as_deref()),
            )
            .palette;
        let overrides =
            pane.map_or_else(Colors::default, |pane| *pane.terminal.term.lock().colors());
        let directory = pane.and_then(|pane| {
            // A remote shell tells its directory itself: the one of `ssh` is another.
            let remote = pane::lock(&pane.terminal.timeline)
                .remote()
                .map(|level| PathBuf::from(&level.cwd));
            remote.or_else(|| pane.terminal.current_dir())
        });
        let proxy = self.proxy.clone();
        let reader = history_dir().and_then(|dir| {
            reader::start(SystemKeychain, dir, move || {
                #[expect(
                    clippy::let_underscore_must_use,
                    reason = "it only fails once the application is closing"
                )]
                let _ = proxy.send_event(UserEvent::History(Event::Read));
            })
            .inspect_err(|error| log::warn!("cannot read the history: {error}"))
            .ok()
        });
        let mut window = HistoryWindow::new(
            reader,
            self.history.status(),
            self.history.sink().enabled(),
            directory,
            palette,
            overrides,
        );
        window.marked = self.marked_block();
        // Another window may have written since the thread last looked.
        self.history.refresh();
        self.open_text_box(Overlay::History(Box::new(window)));
    }

    /// Takes in what the threads of the history tell the history window: the reader
    /// answered, or the writer recorded, erased or changed state.
    pub(super) fn history_event(&mut self, event: Event) {
        if event == Event::Restored {
            self.show_restored();
        }
        if event == Event::Found {
            self.show_previous_run();
        }
        let status = self.history.status();
        let enabled = self.history.sink().enabled();
        if let Some(Overlay::History(window)) = &mut self.overlay {
            match event {
                Event::Read => window.drain(),
                Event::Erased => window.erased(status, true),
                Event::EraseFailed => window.erased(status, false),
                Event::Changed | Event::Activated => window.set_status(status, enabled),
                Event::Restored | Event::Found => {}
            }
        }
        self.window.request_redraw();
    }

    /// Carries out what the history window asked, in the last egui frame or from a key.
    pub(super) fn history_ask(&mut self, ask: Ask) {
        match ask {
            Ask::Close => return self.close_history(),
            // `history.enabled` is written once the history can record.
            Ask::Enable => self.history.activate(),
            Ask::Unlock | Ask::Retry => self.history.retry(),
            Ask::ConfirmStartOver => {
                self.compares.forget_recorded(None);
                self.history.erase_all();
            }
            Ask::Mark => return self.mark_recorded(),
            Ask::CompareWithMarked => return self.compare_recorded(),
            Ask::Copy(part) => return self.copy_history(part),
            Ask::Reinsert => return self.reinsert_history(),
            Ask::Export => return self.export_history(),
            Ask::ConfirmErase => {
                if let Some(Overlay::History(window)) = &mut self.overlay {
                    // Read first: the selection leaves the erased block.
                    let selected = window
                        .shown
                        .as_ref()
                        .map(|shown| shown.preview.record.fingerprint);
                    if let Some(erasure) = window.confirmed() {
                        let erased = selected.filter(|_| matches!(erasure, Erasure::Block(_)));
                        self.compares.forget_recorded(erased);
                        window.marked = self.compares.marked();
                        self.history.erase(erasure);
                    }
                }
            }
            _ => {}
        }
        let status = self.history.status();
        if let Some(Overlay::History(window)) = &mut self.overlay {
            window.ask(&ask);
            if matches!(ask, Ask::Enable | Ask::Unlock | Ask::Retry) {
                window.status = status;
                // Asking the keychain, the reader waits for the user too.
                window.query();
            }
            self.window.request_redraw();
        }
    }

    /// Copies a part of the selected block and closes the window; a failure shows in a
    /// toast, the window kept.
    fn copy_history(&mut self, part: CopyPart) {
        let Some(Overlay::History(window)) = &self.overlay else {
            return;
        };
        let text = window.copy_text(part);
        if self.set_clipboard(text) {
            self.close_history();
        }
    }

    /// Marks the selected block to be compared with another one: the window stays, to
    /// select it.
    fn mark_recorded(&mut self) {
        let Some(Overlay::History(window)) = &mut self.overlay else {
            return;
        };
        let Some(side) = window.compared_side() else {
            return;
        };
        window.marked = Some(side.source);
        window.message = None;
        self.compares.mark_recorded(side);
        self.window.request_redraw();
    }

    /// Compares the selected block with the marked one, and closes the window.
    fn compare_recorded(&mut self) {
        let Some(Overlay::History(window)) = &self.overlay else {
            return;
        };
        let Some(side) = window.compared_side() else {
            return;
        };
        if self.compare_side_with_marked(side) {
            self.close_history();
        }
    }

    /// Pastes the command of the selected block at the prompt of the active pane,
    /// without running it, and closes the window; the window tells why it cannot.
    fn reinsert_history(&mut self) {
        let Some(Overlay::History(window)) = &mut self.overlay else {
            return;
        };
        let Some(command) = window.selected_summary().map(|row| row.command.clone()) else {
            return;
        };
        let Some(pane) = self.workspace.active_pane_mut() else {
            return;
        };
        match pane.insert_command(&command) {
            Ok(()) => self.close_history(),
            Err(refusal) => {
                window.refused(refusal);
                self.window.request_redraw();
            }
        }
    }

    /// Replaces the window by the export one, on the selected block.
    fn export_history(&mut self) {
        let Some(Overlay::History(window)) = &self.overlay else {
            return;
        };
        let Some((block, record)) = window.export_block() else {
            return;
        };
        let (output, host) = (record.output.clone(), record.host.clone());
        let (palette, overrides) = (window.theme.palette.clone(), window.theme.overrides);
        self.open_history_export(block, &output, host.as_deref(), palette, overrides);
    }

    pub(super) fn close_history(&mut self) {
        if !matches!(self.overlay, Some(Overlay::History(_))) {
            return;
        }
        self.overlay = None;
        self.text_box_closed();
    }
}

#[cfg(test)]
mod tests;
