//! Drawing of a comparison tab: what ran on each side, the counter of the lines changed
//! and the unified difference, its identical stretches folded.

use std::ops::Range;
use std::path::Path;

use egui::text::{ByteIndex, LayoutJob, LayoutSection, TextFormat};
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Label, Rect, ScrollArea, Sense,
    TextStyle, Ui, UiBuilder, pos2, vec2,
};
use unicode_width::UnicodeWidthStr;

use crate::i18n::{self, Lang, Msg, TerminalMsg, UiText, format_start_time};
use crate::platform::clock::{self, LocalDate};
use crate::platform::notifications::format_duration;
use crate::renderer::chrome::command_palette::abbreviate;
use crate::renderer::egui_layer::text::{Shown, Style, Texts};
use crate::renderer::egui_layer::visuals;
use crate::theme::palette::Palette;
use crate::timeline::Status;
use crate::timeline::compare::{Comparison, Line, Row};

use super::{CompareTab, Scroll, Side};

/// Room around the content of the tab, in points.
const MARGIN: i8 = 12;
/// Room between the two sides of the header, in points.
const GAP: f32 = 24.0;
/// Opacity of the background of a changed line, and of its changed characters.
const LINE_TINT: f32 = 0.16;
const CHANGE_TINT: f32 = 0.42;

/// The colors of the two sides, from the red and the green of the theme.
#[derive(Clone, Copy)]
struct Colors {
    removed: Color32,
    added: Color32,
    text: Color32,
    background: Color32,
}

impl Colors {
    fn of(palette: &Palette) -> Self {
        Self {
            removed: visuals::color(palette.indexed[1]),
            added: visuals::color(palette.indexed[2]),
            text: visuals::color(palette.foreground),
            background: visuals::color(palette.background),
        }
    }
}

fn text(lang: Lang, msg: TerminalMsg) -> UiText {
    i18n::text(lang, &Msg::Terminal(msg))
}

/// Draws `tab` over `rect`, which it fills.
pub(in crate::app) fn show(
    ui: &mut Ui,
    rect: Rect,
    tab: &mut CompareTab,
    lang: Lang,
    palette: &Palette,
) {
    let colors = Colors::of(palette);
    ui.painter()
        .rect_filled(rect, CornerRadius::ZERO, colors.background);
    let builder = UiBuilder::new()
        .max_rect(rect)
        .id_salt(("comparison", tab.id));
    ui.scope_builder(builder, |ui| {
        ui.set_clip_rect(rect);
        Frame::new().inner_margin(MARGIN).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            header(ui, tab, lang, colors);
            ui.separator();
            body(ui, tab, lang, colors);
        });
    });
}

/// The two sides, side by side: the older one on the left.
fn header(ui: &mut Ui, tab: &CompareTab, lang: Lang, colors: Colors) {
    let today = clock::local_date();
    let width = ((ui.available_width() - GAP) / 2.0).max(0.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        let sides = [
            (&tab.old, '−', TerminalMsg::CompareOlder, colors.removed),
            (&tab.new, '+', TerminalMsg::CompareNewer, colors.added),
        ];
        for (side, sign, name, color) in sides {
            ui.vertical(|ui| {
                ui.set_width(width);
                side_header(ui, side, (sign, text(lang, name), color), today, lang);
            });
        }
    });
}

fn side_header(
    ui: &mut Ui,
    side: &Side,
    (sign, name, color): (char, UiText, Color32),
    today: Option<LocalDate>,
    lang: Lang,
) {
    let title = UiText::user(format!("{sign} {name}"));
    ui.show_label(title.small().color(color));
    let command = side.command.as_ref().map_or_else(
        || text(lang, TerminalMsg::CompareNoCommand).weak(),
        |command| UiText::user(command.replace('\n', " ")).strong(),
    );
    truncated(ui, command, TextStyle::Monospace);
    truncated(
        ui,
        UiText::user(details(side, today, lang)).weak(),
        TextStyle::Small,
    );
}

/// A label on one line, cut with an ellipsis, its full text in its tooltip.
fn truncated(ui: &mut Ui, shown: Shown, style: TextStyle) {
    let widget = shown.into_widget_text(ui, style);
    let full = widget.text().to_owned();
    ui.add(Label::new(widget).truncate())
        .on_hover_cursor(CursorIcon::Default)
        .on_hover_text(full);
}

/// Where, on which host and when a side ran, how it ended and how long it took.
fn details(side: &Side, today: Option<LocalDate>, lang: Lang) -> String {
    let status = match side.status {
        Status::Success => Some(text(lang, TerminalMsg::CompareSucceeded)),
        Status::Failure(code) => Some(text(lang, TerminalMsg::HistoryWindowExit { code })),
        _ => None,
    };
    let date = side
        .started_at
        .and_then(clock::local_datetime)
        .and_then(|at| format_start_time(lang, at, Some(at.date) == today));
    let directory = side.directory.as_deref().map(|directory| {
        let home = std::env::var_os("HOME");
        abbreviate(directory, home.as_deref().map(Path::new))
    });
    let parts = [
        directory,
        side.host.as_deref().map(str::to_owned),
        date,
        status.map(UiText::into_string),
        side.duration
            .map(|duration| format_duration(duration, lang).into_string()),
    ];
    parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

/// The counter, then the difference; a message while there is none to show.
fn body(ui: &mut Ui, tab: &mut CompareTab, lang: Lang, colors: Colors) {
    let Some(comparison) = &tab.comparison else {
        ui.centered_and_justified(|ui| {
            ui.show_label(text(lang, TerminalMsg::CompareComputing).weak());
        });
        return;
    };
    let (added, removed) = comparison.counts();
    ui.horizontal(|ui| {
        ui.show_label(
            UiText::user(format!("+{added}"))
                .strong()
                .color(colors.added),
        );
        ui.show_label(
            UiText::user(format!("−{removed}"))
                .strong()
                .color(colors.removed),
        );
        if comparison.differences.is_empty() {
            ui.show_label(text(lang, TerminalMsg::CompareIdentical).weak());
        }
    });
    ui.add_space(4.0);
    let lines = comparison.unified(&tab.unfolded);
    let unfold = rows(ui, tab, comparison, &lines, lang, colors);
    tab.scroll = None;
    if let Some(fold) = unfold {
        tab.unfolded.insert(fold);
        ui.ctx().request_repaint();
    }
}

/// Where the parts of a line start, from its left edge.
struct Columns {
    font: FontId,
    character: f32,
    height: f32,
    /// Characters of a line number.
    digits: usize,
}

impl Columns {
    fn sign(&self) -> f32 {
        (2 * self.digits + 2) as f32 * self.character
    }

    fn text(&self) -> f32 {
        self.sign() + 2.0 * self.character
    }
}

/// The lines, only those in view being laid out. Returns the fold clicked.
fn rows(
    ui: &mut Ui,
    tab: &CompareTab,
    comparison: &Comparison,
    lines: &[Line],
    lang: Lang,
    colors: Colors,
) -> Option<usize> {
    let font = TextStyle::Monospace.resolve(ui.style());
    let (character, height) =
        ui.fonts_mut(|fonts| (fonts.glyph_width(&font, '0'), fonts.row_height(&font)));
    let longest = tab
        .old
        .lines
        .iter()
        .chain(&tab.new.lines)
        .map(|line| line.width())
        .max()
        .unwrap_or_default();
    let columns = Columns {
        font,
        character,
        height,
        digits: digits(tab.old.lines.len().max(tab.new.lines.len())),
    };
    let width = columns.text() + (longest + 1) as f32 * character;
    ui.spacing_mut().item_spacing.y = 0.0;
    let mut unfold = None;
    ScrollArea::both()
        .id_salt(("comparison rows", tab.id))
        .auto_shrink(false)
        .show_rows(ui, height, lines.len(), |ui, range| {
            scroll(ui, tab.scroll, &columns);
            let width = width.max(ui.available_width());
            for &line in lines.get(range).unwrap_or_default() {
                let (area, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
                match line {
                    Line::Fold(index) => {
                        let count = comparison.folds.get(index).map_or(0, Range::len);
                        fold_row(
                            ui,
                            area,
                            text(lang, TerminalMsg::CompareFolded { count }),
                            &columns,
                        );
                        if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            unfold = Some(index);
                        }
                    }
                    _ => line_row(ui, area, (tab, comparison, line), &columns, colors),
                }
            }
        });
    unfold
}

/// Moves the view as the key `asked`.
fn scroll(ui: &mut Ui, asked: Option<Scroll>, columns: &Columns) {
    let page = (ui.clip_rect().height() - columns.height).max(columns.height);
    // A positive delta moves the content down, towards its start.
    let delta = match asked {
        None => return,
        Some(Scroll::Lines(lines)) => vec2(0.0, -(lines as f32) * columns.height),
        Some(Scroll::Pages(pages)) => vec2(0.0, -(pages as f32) * page),
        Some(Scroll::Top) => vec2(0.0, f32::MAX),
        Some(Scroll::Bottom) => vec2(0.0, f32::MIN),
        Some(Scroll::Sideways(cells)) => vec2(-(cells as f32) * columns.character, 0.0),
    };
    ui.scroll_with_delta(delta);
}

fn digits(count: usize) -> usize {
    count.max(1).ilog10() as usize + 1
}

fn fold_row(ui: &Ui, area: Rect, label: UiText, columns: &Columns) {
    let visible = ui.clip_rect();
    let fill = ui.visuals().faint_bg_color;
    ui.painter().rect_filled(area, CornerRadius::ZERO, fill);
    // Stays in view whatever the horizontal scroll.
    ui.painter().text(
        pos2(visible.left() + columns.text(), area.center().y),
        Align2::LEFT_CENTER,
        format!("⋯ {label}"),
        columns.font.clone(),
        ui.visuals().weak_text_color(),
    );
}

/// A line of one side or of both: its numbers, its sign, its text, the changed
/// characters highlighted.
fn line_row(
    ui: &Ui,
    area: Rect,
    (tab, comparison, line): (&CompareTab, &Comparison, Line),
    columns: &Columns,
    colors: Colors,
) {
    let changes = |row: usize, removed: bool| match comparison.rows.get(row) {
        Some(Row::Modified {
            old_changes,
            new_changes,
            ..
        }) => {
            if removed {
                old_changes.as_slice()
            } else {
                new_changes.as_slice()
            }
        }
        _ => &[],
    };
    let (old, new, sign, source, changes, color) = match line {
        Line::Equal { old, new } => (
            Some(old),
            Some(new),
            ' ',
            tab.new.lines.get(new),
            &[][..],
            None,
        ),
        Line::Removed { old, row } => (
            Some(old),
            None,
            '-',
            tab.old.lines.get(old),
            changes(row, true),
            Some(colors.removed),
        ),
        Line::Added { new, row } => (
            None,
            Some(new),
            '+',
            tab.new.lines.get(new),
            changes(row, false),
            Some(colors.added),
        ),
        Line::Fold(_) => return,
    };
    let painter = ui.painter();
    if let Some(color) = color {
        painter.rect_filled(area, CornerRadius::ZERO, color.gamma_multiply(LINE_TINT));
    }
    let weak = ui.visuals().weak_text_color();
    let numbers = [(old, columns.digits), (new, 2 * columns.digits + 1)];
    for (number, end) in numbers {
        if let Some(number) = number {
            painter.text(
                pos2(area.left() + end as f32 * columns.character, area.top()),
                Align2::RIGHT_TOP,
                number + 1,
                columns.font.clone(),
                weak,
            );
        }
    }
    painter.text(
        pos2(area.left() + columns.sign(), area.top()),
        Align2::LEFT_TOP,
        sign,
        columns.font.clone(),
        color.unwrap_or(weak),
    );
    let source = source.map_or("", |line| line.trim_end());
    let highlight = color.map_or(Color32::TRANSPARENT, |color| {
        color.gamma_multiply(CHANGE_TINT)
    });
    let format = TextFormat::simple(columns.font.clone(), colors.text);
    let job = highlighted(source, changes, format, highlight);
    let galley = painter.layout_job(job);
    painter.galley(
        pos2(area.left() + columns.text(), area.top()),
        galley,
        colors.text,
    );
}

/// `text` in `format`, the byte ranges `changes` of it, in order and apart, on
/// `highlight`.
fn highlighted(
    text: &str,
    changes: &[Range<usize>],
    format: TextFormat,
    highlight: Color32,
) -> LayoutJob {
    let mut sections = Vec::new();
    let mut push = |range: Range<usize>, background: Color32| {
        if !range.is_empty() {
            sections.push(LayoutSection {
                leading_space: 0.0,
                byte_range: ByteIndex(range.start)..ByteIndex(range.end),
                format: TextFormat {
                    background,
                    ..format.clone()
                },
            });
        }
    };
    let mut at = 0;
    for change in changes {
        let start = change.start.clamp(at, text.len());
        let end = change.end.clamp(start, text.len());
        push(at..start, Color32::TRANSPARENT);
        push(start..end, highlight);
        at = end;
    }
    push(at..text.len(), Color32::TRANSPARENT);
    let mut job = LayoutJob {
        text: text.to_owned(),
        sections,
        break_on_newline: false,
        ..LayoutJob::default()
    };
    job.wrap.max_width = f32::INFINITY;
    job
}
