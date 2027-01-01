//! Drawing of the history window: a box over the whole window holding the search field,
//! the filters, the list of the blocks beside the preview of the selected one, and the
//! notice telling why nothing is read or recorded.

use std::path::PathBuf;

use crate::app::export::view::Piece;
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{
    Align, ComboBox, CornerRadius, CursorIcon, Id, Label, Layout, Popup, Pos2, Rect, Response,
    ScrollArea, Sense, Stroke, TextStyle, Ui, UiBuilder, Vec2, WidgetText, pos2, vec2,
};
use unicode_width::UnicodeWidthChar;

use crate::i18n::format_start_time;
use crate::i18n::{self, ActionMsg, Lang, Msg, SettingsMsg, TerminalMsg, UiText};
use crate::platform::clock::{self, LocalDate};
use crate::platform::notifications::format_duration;
use crate::renderer::chrome::command_palette::abbreviate;
use crate::renderer::egui_layer::modal::{ModalBox, Placement};
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::renderer::egui_layer::text_field::text_field;
use crate::state::history::store::{HostFilter, Summary};
use crate::state::history::writer::{Erasure, Problem, State};

use super::{HistoryWindow, Period};
use crate::app::export::view::job;

/// Size of the box in points until the user drags its corner.
const SIZE: Vec2 = vec2(980.0, 660.0);
/// Smallest size of the box, in points.
const MIN_SIZE: Vec2 = vec2(320.0, 240.0);
/// Side of the corner dragged to resize the box, in points; it sits in the padding.
const GRIP: f32 = 16.0;
/// Room left around the box, in points.
const MARGIN: f32 = 24.0;
/// Room between the edges of the box and what it holds, in points.
const PADDING: i8 = 20;
/// Room first given to the actions and the footer under the list and the preview, in
/// points; the next frame measures it.
pub(super) const BOTTOM: f32 = 64.0;
/// Share of the width the list takes, within these bounds in points.
const LIST_SHARE: f32 = 0.4;
const LIST_WIDTH: (f32, f32) = (180.0, 380.0);
/// Room between the list and the preview, in points.
const GAP: f32 = 12.0;
/// Room inside a row of the list and inside the preview, in points.
const ROW_PADDING: f32 = 6.0;

/// What a frame of the window, or a key, asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    Close,
    /// A click in the search field, at this byte offset of its text.
    Caret(usize),
    Failed(bool),
    /// Only the directory of the pane.
    Here(bool),
    Host(Option<HostFilter>),
    Period(Period),
    Select(i64),
    /// The end of the list is reached.
    More,
    /// Turn the history on.
    Enable,
    Unlock,
    Retry,
    /// Erase a history which cannot be opened: asks to confirm it.
    StartOver,
    CancelStartOver,
    ConfirmStartOver,
    /// Copy a part of the selected block.
    Copy(CopyPart),
    /// Put the command of the selected block at the prompt.
    Reinsert,
    /// Open the export window on the selected block.
    Export,
    /// Mark the selected block to compare another one with it.
    Mark,
    /// Compare the selected block with the marked one.
    CompareWithMarked,
    /// Erase blocks: asks to confirm it.
    Erase(EraseTarget),
    CancelErase,
    ConfirmErase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyPart {
    Command,
    Output,
    Both,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EraseTarget {
    /// The selected block.
    Block,
    /// The listed blocks of the chosen period.
    Period,
    All,
}

/// What a frame of the window gave.
#[derive(Debug, Default)]
pub struct Frame {
    pub asked: Option<Ask>,
    /// Where the input method places its candidate window.
    pub ime_area: Option<Rect>,
}

/// Why blocks are missing, and the button which helps.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Notice {
    pub text: Msg,
    pub action: Option<Ask>,
    /// Something is wrong, rather than only off.
    pub error: bool,
}

/// What to tell of the state of the history, `None` while all is well.
pub(super) fn notice(window: &HistoryWindow) -> Option<Notice> {
    let settings = |msg| Msg::Settings(msg);
    let notice = |text, action, error| {
        Some(Notice {
            text,
            action,
            error,
        })
    };
    let state = &window.status.state;
    let key_missing = window.problem == Some(Problem::KeyMissing)
        || *state == State::Unavailable(Problem::KeyMissing);
    if key_missing {
        return notice(
            settings(SettingsMsg::HistoryKeyMissing),
            Some(Ask::StartOver),
            true,
        );
    }
    // Turning on asks the keychain again, as retrying does for a history which is on.
    let again = || {
        if window.enabled {
            Ask::Retry
        } else {
            Ask::Enable
        }
    };
    let problem_text = |problem: &Problem| {
        settings(match problem {
            Problem::NoKeychain => SettingsMsg::HistoryNoKeychain,
            Problem::Locked => SettingsMsg::HistoryLocked,
            Problem::KeyMissing => SettingsMsg::HistoryKeyMissing,
            Problem::Failed(detail) => SettingsMsg::HistoryFailed {
                detail: detail.clone(),
            },
        })
    };
    match state {
        State::Paused => notice(
            settings(SettingsMsg::HistoryStatePaused {
                count: window.status.waiting,
            }),
            Some(Ask::Unlock),
            false,
        ),
        State::Starting => notice(settings(SettingsMsg::HistoryStateStarting), None, false),
        State::Unavailable(problem) => notice(problem_text(problem), Some(again()), true),
        State::Off | State::Active => match &window.problem {
            Some(Problem::Locked) => notice(
                Msg::Terminal(TerminalMsg::HistoryWindowLocked),
                Some(Ask::Unlock),
                false,
            ),
            Some(problem) => notice(problem_text(problem), Some(Ask::Retry), true),
            None if *state == State::Off => notice(
                settings(SettingsMsg::HistoryStateOff),
                Some(Ask::Enable),
                false,
            ),
            None => None,
        },
    }
}

fn button_label(ask: &Ask) -> Msg {
    match ask {
        Ask::Unlock => Msg::Settings(SettingsMsg::HistoryUnlock),
        Ask::Retry => Msg::Settings(SettingsMsg::HistoryRetry),
        Ask::StartOver => Msg::Terminal(TerminalMsg::HistoryWindowStartOver),
        _ => Msg::Terminal(TerminalMsg::HistoryWindowTurnOn),
    }
}

fn text(lang: Lang, msg: TerminalMsg) -> UiText {
    i18n::text(lang, &Msg::Terminal(msg))
}

/// Draws the window, `preedit` being the text composed by the input method.
pub fn show(ui: &mut Ui, window: &mut HistoryWindow, lang: Lang, preedit: Option<&str>) -> Frame {
    if std::mem::take(&mut window.close_popup) {
        Popup::close_all(ui.ctx());
    }
    let mut frame = Frame::default();
    let room = ui.ctx().content_rect().size() - vec2(2.0 * MARGIN, 2.0 * MARGIN);
    // Kept by egui for the next time the window opens.
    let chosen = Id::unique("history size");
    let size = ui.ctx().data(|data| data.get_temp::<Vec2>(chosen));
    let size = size.unwrap_or(SIZE).min(room).max(MIN_SIZE);
    let modal = ModalBox {
        id: "history",
        width: size.x,
        padding: PADDING,
        placement: Placement::Center,
    };
    let height = size.y - 2.0 * f32::from(PADDING);
    // With nothing to search, the notice says it all, in a box no higher than it.
    let searchable = !window.listing.rows.is_empty()
        || window.filtering()
        || window.status.state == State::Active;
    let shown = modal.show(ui.ctx(), |ui| {
        if searchable {
            ui.set_height(height);
        }
        let top = ui.cursor().top();
        ui.show_heading(text(lang, TerminalMsg::HistoryWindowTitle));
        ui.add_space(4.0);
        if let Some(notice) = notice(window) {
            show_notice(ui, window, &notice, lang, &mut frame.asked);
            ui.add_space(8.0);
        }
        if searchable {
            let field = text_field(
                ui,
                &window.field,
                preedit,
                &text(lang, TerminalMsg::HistoryWindowSearch),
            );
            frame.ime_area = Some(field.ime_area);
            if let Some(at) = field.clicked {
                frame.asked = Some(Ask::Caret(at));
            }
            ui.add_space(8.0);
            show_filters(ui, window, lang, &mut frame.asked);
            ui.add_space(8.0);
        }
        if !searchable {
            show_footer(ui, window, lang, &mut frame.asked);
            return;
        }
        let body = (height - (ui.cursor().top() - top) - window.bottom).max(60.0);
        show_body(ui, window, lang, body, &mut frame.asked);
        let below = ui.cursor().top();
        ui.add_space(8.0);
        show_actions(ui, window, lang, &mut frame.asked);
        ui.add_space(8.0);
        show_footer(ui, window, lang, &mut frame.asked);
        let corner = pos2(ui.max_rect().right(), top + height);
        if let Some(to) = show_grip(ui, corner, size) {
            let to = to.min(room).max(MIN_SIZE);
            ui.ctx().data_mut(|data| data.insert_temp(chosen, to));
            ui.ctx().request_repaint();
        }
        let bottom = ui.min_rect().bottom() - below;
        if (bottom - window.bottom).abs() > 0.5 {
            window.bottom = bottom;
            ui.ctx().request_repaint();
        }
    });
    window.popup_open = Popup::is_any_open(ui.ctx());
    if frame.asked.is_none() && shown.closed {
        frame.asked = Some(Ask::Close);
    }
    frame
}

/// The bottom right corner of the box, past `corner`, the one of its content: the size
/// a drag asks for, the box being `size`, or the first one after a double click.
fn show_grip(ui: &mut Ui, corner: Pos2, size: Vec2) -> Option<Vec2> {
    let rect = Rect::from_min_size(corner + vec2(2.0, 2.0), Vec2::splat(GRIP));
    let response = ui.interact(rect, Id::unique("history grip"), Sense::click_and_drag());
    if response.hovered() || response.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeNwSe);
    }
    let visuals = ui.visuals();
    let color = if response.hovered() || response.dragged() {
        visuals.text_color()
    } else {
        visuals.weak_text_color()
    };
    // Three strokes across the corner.
    for step in [4.0, 8.0, 12.0] {
        ui.painter().line_segment(
            [
                pos2(rect.right() - step, rect.bottom()),
                pos2(rect.right(), rect.bottom() - step),
            ],
            Stroke::new(1.0, color),
        );
    }
    if response.double_clicked() {
        return Some(SIZE);
    }
    let delta = response.drag_delta();
    // The box stays centered: it grows on both sides for its corner to follow the pointer.
    (response.dragged() && delta != Vec2::ZERO).then(|| size + 2.0 * delta)
}

fn show_notice(
    ui: &mut Ui,
    window: &HistoryWindow,
    notice: &Notice,
    lang: Lang,
    asked: &mut Option<Ask>,
) {
    let visuals = ui.visuals();
    egui::Frame::new()
        .fill(visuals.faint_bg_color)
        .stroke(visuals.widgets.noninteractive.bg_stroke)
        .corner_radius(4)
        .inner_margin(10)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let color = if notice.error {
                ui.visuals().error_fg_color
            } else {
                ui.visuals().text_color()
            };
            let message = i18n::text(lang, &notice.text);
            let message = message.color(color).into_widget_text(ui, TextStyle::Body);
            ui.add(Label::new(message).wrap());
            let Some(action) = &notice.action else {
                return;
            };
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if window.confirm_start_over {
                    let confirm =
                        i18n::text(lang, &Msg::Settings(SettingsMsg::HistoryEraseConfirm));
                    ui.show_label(confirm);
                    let erase = text(lang, TerminalMsg::HistoryWindowStartOverConfirm);
                    if ui.show_button(erase).clicked() {
                        *asked = Some(Ask::ConfirmStartOver);
                    }
                    let cancel = i18n::text(lang, &Msg::Settings(SettingsMsg::HistoryEraseCancel));
                    if ui.show_button(cancel).clicked() {
                        *asked = Some(Ask::CancelStartOver);
                    }
                } else if ui
                    .show_button(i18n::text(lang, &button_label(action)))
                    .clicked()
                {
                    *asked = Some(action.clone());
                }
            });
        });
}

fn show_filters(ui: &mut Ui, window: &HistoryWindow, lang: Lang, asked: &mut Option<Ask>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        let mut failed = window.failed;
        let label = text(lang, TerminalMsg::HistoryWindowFailedOnly);
        if ui.checkbox(&mut failed, WidgetText::from(label)).changed() {
            *asked = Some(Ask::Failed(failed));
        }
        if let Some(directory) = &window.directory {
            let mut here = window.here;
            let label = text(lang, TerminalMsg::HistoryWindowThisFolder);
            let folder = home_relative(directory.clone());
            if ui
                .checkbox(&mut here, WidgetText::from(label))
                .on_hover_text(WidgetText::from(UiText::user(folder)))
                .changed()
            {
                *asked = Some(Ask::Here(here));
            }
        }
        let host_name = |host: &Option<HostFilter>| match host {
            None => text(lang, TerminalMsg::HistoryWindowAllHosts),
            Some(HostFilter::Local) => text(lang, TerminalMsg::HistoryWindowLocalHost),
            Some(HostFilter::Remote(host)) => UiText::user(host.clone()),
        };
        // Without remote blocks, there is no host to choose.
        if !window.listing.hosts.is_empty() || window.host.is_some() {
            let remote = window
                .listing
                .hosts
                .iter()
                .map(|host| Some(HostFilter::Remote(host.clone())));
            let choices = [None, Some(HostFilter::Local)].into_iter().chain(remote);
            ComboBox::from_id_salt("history_host")
                .selected_text(WidgetText::from(host_name(&window.host)))
                .show_ui(ui, |ui| {
                    for choice in choices {
                        let selected = choice == window.host;
                        if ui.show_selectable(selected, host_name(&choice)).clicked() && !selected {
                            *asked = Some(Ask::Host(choice));
                        }
                    }
                });
        }
        let period_name = |period| text(lang, TerminalMsg::HistoryWindowPeriod(period));
        ComboBox::from_id_salt("history_period")
            .selected_text(WidgetText::from(period_name(window.period)))
            .show_ui(ui, |ui| {
                for period in Period::ALL {
                    let selected = period == window.period;
                    if ui.show_selectable(selected, period_name(period)).clicked() && !selected {
                        *asked = Some(Ask::Period(period));
                    }
                }
            });
    });
}

/// The list beside the preview, `height` points high.
fn show_body(
    ui: &mut Ui,
    window: &mut HistoryWindow,
    lang: Lang,
    height: f32,
    asked: &mut Option<Ask>,
) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    if window.listing.rows.is_empty() {
        let why = if !window.loaded {
            TerminalMsg::HistoryWindowLoading
        } else if window.filtering() {
            TerminalMsg::HistoryWindowNoMatch
        } else {
            TerminalMsg::HistoryWindowEmpty
        };
        let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
        child.centered_and_justified(|ui| {
            ui.show_label(text(lang, why).weak());
        });
        return;
    }
    let list_width = (width * LIST_SHARE).clamp(LIST_WIDTH.0, LIST_WIDTH.1);
    let list = Rect::from_min_size(rect.min, vec2(list_width, height));
    let preview = Rect::from_min_max(rect.min + vec2(list_width + GAP, 0.0), rect.max);
    let mut child = ui.new_child(UiBuilder::new().max_rect(list).id_salt("history_list"));
    child.set_clip_rect(list.intersect(ui.clip_rect()));
    show_list(&mut child, window, lang, asked);
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(preview)
            .id_salt("history_preview"),
    );
    child.set_clip_rect(preview.intersect(ui.clip_rect()));
    show_preview(&mut child, window, lang);
}

/// One line, cut with an ellipsis at `width`.
fn one_line(text: String, format: TextFormat, width: f32) -> LayoutJob {
    let mut job = LayoutJob::single_section(text, format);
    job.wrap = TextWrapping::truncate_at_width(width);
    job
}

/// The first line of the command, an ellipsis telling of the others.
fn first_line(command: &str) -> String {
    match command.split_once('\n') {
        Some((first, _)) => format!("{first} …"),
        None => command.to_owned(),
    }
}

/// `directory` with the home of the user written `~`.
fn home_relative(directory: PathBuf) -> String {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    abbreviate(&directory, home.as_deref())
}

/// When, where and on which host a block ran, how long, and how it ended when not well:
/// its exit code when not 0, or that it was interrupted.
fn details(row: &Summary, today: Option<LocalDate>, lang: Lang) -> String {
    let date = clock::local_datetime(row.date)
        .and_then(|at| format_start_time(lang, at, Some(at.date) == today));
    let exit = row
        .exit_code
        .filter(|&code| code != 0)
        .map(|code| text(lang, TerminalMsg::HistoryWindowExit { code }).into_string());
    let interrupted = row
        .interrupted
        .then(|| text(lang, TerminalMsg::HistoryWindowInterrupted).into_string());
    let parts = [
        exit,
        interrupted,
        date,
        row.host.clone(),
        row.directory.clone().map(home_relative),
        row.duration
            .map(|duration| format_duration(duration, lang).into_string()),
    ];
    parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

fn failed(row: &Summary) -> bool {
    row.exit_code.is_some_and(|code| code != 0)
}

fn show_list(ui: &mut Ui, window: &mut HistoryWindow, lang: Lang, asked: &mut Option<Ask>) {
    let mono = TextStyle::Monospace.resolve(ui.style());
    let small = TextStyle::Small.resolve(ui.style());
    let (mono_row, small_row) =
        ui.fonts_mut(|fonts| (fonts.row_height(&mono), fonts.row_height(&small)));
    let row = mono_row + small_row + 2.0 * ROW_PADDING;
    let height = ui.available_height();
    ui.spacing_mut().item_spacing.y = 0.0;
    let mut area = ScrollArea::vertical()
        .id_salt("history_rows")
        .auto_shrink([false, false]);
    if std::mem::take(&mut window.reveal) {
        let at = window
            .listing
            .rows
            .iter()
            .position(|block| Some(block.id) == window.selected)
            .unwrap_or(0) as f32;
        let offset = window
            .list_offset
            .clamp(((at + 1.0) * row - height).max(0.0), at * row);
        area = area.vertical_scroll_offset(offset);
    }
    let today = clock::local_date();
    let rows = &window.listing.rows;
    let selected = window.selected;
    let output = area.show_rows(ui, row, rows.len(), |ui, range| {
        let end = range.end;
        for block in &rows[range] {
            let (rect, response) = ui.allocate_exact_size(
                vec2(ui.available_width(), row),
                Sense::click() - Sense::FOCUSABLE,
            );
            let visuals = ui.visuals();
            let fill = if Some(block.id) == selected {
                Some(visuals.selection.bg_fill)
            } else if response.hovered() {
                Some(visuals.widgets.hovered.weak_bg_fill)
            } else {
                None
            };
            let color = if Some(block.id) == selected {
                visuals.selection.stroke.color
            } else {
                visuals.text_color()
            };
            let secondary = if failed(block) {
                visuals.error_fg_color
            } else if Some(block.id) == selected {
                color
            } else {
                visuals.weak_text_color()
            };
            if let Some(fill) = fill {
                ui.painter().rect_filled(rect, CornerRadius::same(4), fill);
            }
            let inner = rect.shrink2(vec2(2.0 * ROW_PADDING, ROW_PADDING));
            let lines = [
                (first_line(&block.command), mono.clone(), color),
                (details(block, today, lang), small.clone(), secondary),
            ];
            let mut y = inner.top();
            for (line, font, color) in lines {
                let job = one_line(line, TextFormat::simple(font, color), inner.width());
                let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
                let height = galley.size().y;
                ui.painter()
                    .galley(egui::pos2(inner.left(), y), galley, color);
                y += height;
            }
            if response.clicked() {
                *asked = Some(Ask::Select(block.id));
            }
        }
        if end >= rows.len() && window.listing.more && rows.len() >= window.limit {
            *asked = asked.take().or(Some(Ask::More));
        }
    });
    window.list_offset = output.state.clamped_offset().y;
}

/// `lines` cut into rows of at most `columns` terminal cells, so that the preview never
/// scrolls sideways. An empty line keeps its row.
fn wrap(lines: &[Vec<Piece>], columns: usize) -> Vec<Vec<Piece>> {
    let columns = columns.max(1);
    let mut rows = Vec::with_capacity(lines.len());
    for line in lines {
        let mut row = Vec::new();
        let mut used = 0;
        for piece in line {
            let mut start = 0;
            for (at, c) in piece.text.char_indices() {
                let width = c.width().unwrap_or(0);
                // A character wider than the row still takes one.
                if used + width > columns && used > 0 {
                    if at > start {
                        row.push(piece.cut(start..at));
                    }
                    rows.push(std::mem::take(&mut row));
                    start = at;
                    used = 0;
                }
                used += width;
            }
            if start < piece.text.len() {
                row.push(piece.cut(start..piece.text.len()));
            }
        }
        rows.push(row);
    }
    rows
}

fn show_preview(ui: &mut Ui, window: &mut HistoryWindow, lang: Lang) {
    let background = window
        .theme
        .color(alacritty_terminal::vte::ansi::NamedColor::Background);
    let visuals = ui.visuals();
    let rect = ui.max_rect();
    ui.painter().rect(
        rect,
        CornerRadius::same(4),
        background,
        visuals.widgets.noninteractive.bg_stroke,
        egui::StrokeKind::Inside,
    );
    let Some(shown) = &window.shown else {
        return;
    };
    let inner = rect.shrink(ROW_PADDING + 2.0);
    let mut ui = ui.new_child(UiBuilder::new().max_rect(inner));
    ui.set_clip_rect(inner.intersect(ui.clip_rect()));
    let record = &shown.preview.record;
    let summary = Summary {
        id: 0,
        date: record.date,
        duration: record.duration,
        exit_code: record.exit_code,
        interrupted: record.interrupted,
        command: String::new(),
        directory: record.directory.clone(),
        host: record.host.clone(),
    };
    let foreground = window
        .theme
        .color(alacritty_terminal::vte::ansi::NamedColor::Foreground);
    let head = details(&summary, clock::local_date(), lang);
    let head = UiText::user(head)
        .small()
        .color(foreground.gamma_multiply(0.7));
    let head = head.into_widget_text(&ui, TextStyle::Small);
    ui.add(Label::new(head).wrap().selectable(false));
    ui.separator();
    let font = TextStyle::Monospace.resolve(ui.style());
    let row = ui.fonts_mut(|fonts| fonts.row_height(&font));
    ui.spacing_mut().item_spacing.y = 0.0;
    let glyph = ui.fonts_mut(|fonts| fonts.glyph_width(&font, 'M'));
    let width = ui.available_width() - ui.spacing().scroll.bar_width;
    // Rounded down: a row that fits must not be cut by the edge.
    let columns = (width / glyph).floor().max(1.0) as usize;
    let selected = window.selected;
    let Some(shown) = &mut window.shown else {
        return;
    };
    if shown.wrapped.0 != columns {
        shown.wrapped = (columns, wrap(&shown.lines, columns));
    }
    let rows = &shown.wrapped.1;
    ScrollArea::vertical()
        .id_salt(("history_output", selected))
        .auto_shrink([false, false])
        .show_rows(&mut ui, row, rows.len(), |ui, range| {
            for line in &rows[range] {
                let mut line = job(line, &font);
                line.wrap.max_width = f32::INFINITY;
                // An empty line takes its row too.
                if line.text.is_empty() {
                    ui.add_space(row);
                    continue;
                }
                ui.add(Label::new(line).extend().selectable(false));
            }
        });
}

/// The actions on the selected block and the erasures, or the confirmation of one.
fn show_actions(ui: &mut Ui, window: &HistoryWindow, lang: Lang, asked: &mut Option<Ask>) {
    let settings = |msg| i18n::text(lang, &Msg::Settings(msg));
    if let Some(erasure) = &window.confirm {
        ui.horizontal_wrapped(|ui| {
            let question = match erasure {
                Erasure::Block(_) => text(lang, TerminalMsg::HistoryWindowEraseBlockAsk),
                Erasure::Matching(_) => text(lang, TerminalMsg::HistoryWindowErasePeriodAsk),
                Erasure::All => settings(SettingsMsg::HistoryEraseConfirm),
            };
            let color = ui.visuals().error_fg_color;
            let question = question.color(color).into_widget_text(ui, TextStyle::Body);
            ui.add(Label::new(question).wrap());
            let erase = text(lang, TerminalMsg::HistoryWindowEraseConfirm);
            if ui.show_button(erase).clicked() {
                *asked = Some(Ask::ConfirmErase);
            }
            if ui
                .show_button(settings(SettingsMsg::HistoryEraseCancel))
                .clicked()
            {
                *asked = Some(Ask::CancelErase);
            }
        });
        return;
    }
    let selected = window.selected_summary().is_some();
    ui.horizontal_wrapped(|ui| {
        let reinsert = text(lang, TerminalMsg::HistoryWindowReinsert);
        let hint = text(lang, TerminalMsg::HistoryWindowReinsertHint);
        if button(ui, selected, reinsert)
            .on_hover_text(WidgetText::from(hint))
            .clicked()
        {
            *asked = Some(Ask::Reinsert);
        }
        let copy = WidgetText::from(text(lang, TerminalMsg::HistoryWindowCopy));
        ui.add_enabled_ui(selected, |ui| {
            ui.menu_button(copy, |ui| {
                for (msg, part) in [
                    (TerminalMsg::HistoryWindowCopyCommand, CopyPart::Command),
                    (TerminalMsg::HistoryWindowCopyOutput, CopyPart::Output),
                    (TerminalMsg::HistoryWindowCopyBoth, CopyPart::Both),
                ] {
                    let enabled = window.copy_text(part).is_some();
                    if button(ui, enabled, text(lang, msg)).clicked() {
                        *asked = Some(Ask::Copy(part));
                    }
                }
            });
        });
        let compare = WidgetText::from(text(lang, TerminalMsg::HistoryWindowCompare));
        let side = window.compared_side();
        ui.add_enabled_ui(side.is_some(), |ui| {
            ui.menu_button(compare, |ui| {
                let action = |msg| i18n::text(lang, &Msg::Action(msg));
                if ui.show_button(action(ActionMsg::MarkForCompare)).clicked() {
                    *asked = Some(Ask::Mark);
                }
                let other = window
                    .marked
                    .is_some_and(|marked| side.as_ref().is_some_and(|side| side.source != marked));
                if button(ui, other, action(ActionMsg::CompareWithMarked)).clicked() {
                    *asked = Some(Ask::CompareWithMarked);
                }
            });
        });
        let export = text(lang, TerminalMsg::HistoryWindowExport);
        if button(ui, window.shown.is_some(), export).clicked() {
            *asked = Some(Ask::Export);
        }
        // Apart from what keeps the history as it is.
        ui.add_space(16.0);
        let erase = WidgetText::from(text(lang, TerminalMsg::HistoryWindowErase));
        ui.menu_button(erase, |ui| {
            let mut entry = |ui: &mut Ui, enabled, label, target| {
                if button(ui, enabled, label).clicked() {
                    *asked = Some(Ask::Erase(target));
                }
            };
            let block = text(lang, TerminalMsg::HistoryWindowEraseBlock);
            entry(ui, selected, block, EraseTarget::Block);
            if window.period != Period::Any {
                let period = text(lang, TerminalMsg::HistoryWindowErasePeriod);
                entry(ui, true, period, EraseTarget::Period);
            }
            let all = settings(SettingsMsg::HistoryEraseAsk);
            entry(ui, true, all, EraseTarget::All);
        });
    });
}

fn button(ui: &mut Ui, enabled: bool, label: UiText) -> Response {
    ui.add_enabled_ui(enabled, |ui| ui.show_button(label)).inner
}

fn show_footer(ui: &mut Ui, window: &HistoryWindow, lang: Lang, asked: &mut Option<Ask>) {
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), ui.spacing().interact_size.y),
        Layout::right_to_left(Align::Center),
        |ui| {
            let close = text(lang, TerminalMsg::Close);
            if ui.show_button(close).clicked() {
                *asked = Some(Ask::Close);
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                if let Some(message) = &window.message {
                    let color = ui.visuals().error_fg_color;
                    let message = i18n::text(lang, message).color(color).small();
                    let message = message.into_widget_text(ui, TextStyle::Small);
                    ui.add(Label::new(message).wrap());
                    return;
                }
                let count = window.listing.rows.len();
                if count == 0 {
                    return;
                }
                let msg = if window.listing.more {
                    TerminalMsg::HistoryWindowCountMore { count }
                } else {
                    TerminalMsg::HistoryWindowCount { count }
                };
                ui.show_label(text(lang, msg).weak().small());
                if window.selection_marked() {
                    let marked = text(lang, TerminalMsg::CompareMarked);
                    ui.show_label(marked.weak().small());
                }
            });
        },
    );
}

#[cfg(test)]
mod tests;
