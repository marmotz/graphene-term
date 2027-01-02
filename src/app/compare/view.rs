//! Drawing of a comparison tab: what ran on each side, the bar with the counter of the
//! lines changed and the buttons, and the difference, unified or side by side, its
//! identical stretches folded.

use std::ops::Range;
use std::path::Path;

use std::borrow::Cow;

use egui::text::{ByteIndex, LayoutJob, LayoutSection, TextFormat};
use egui::{
    Align2, Button, Color32, CornerRadius, CursorIcon, FontId, Frame, Label, Rect, ScrollArea,
    Sense, Stroke, TextStyle, Ui, UiBuilder, pos2, vec2,
};
use unicode_width::UnicodeWidthStr;

use crate::i18n::{self, Lang, Msg, TerminalMsg, UiText, format_start_time};
use crate::platform::clock::{self, LocalDate};
use crate::platform::notifications::format_duration;
use crate::renderer::chrome::command_palette::abbreviate;
use crate::renderer::egui_layer::text::{Shown, Style, Texts};
use crate::renderer::egui_layer::visuals;
use crate::renderer::frame::redact::{ScreenMask, masked_range};
use crate::state::compare::{CompareState, ViewMode};
use crate::theme::palette::Palette;
use crate::timeline::Status;
use crate::timeline::compare::{Comparison, Half, Line, Pair, Row};

use super::{Ask, CompareTab, Jump, MaskedSides, Scroll, Side};

/// Room around the content of the tab, in points.
const MARGIN: i8 = 12;
/// Room between the two sides of the header, in points.
const GAP: f32 = 24.0;
/// Opacity of the background of a changed line, and of its changed characters.
const LINE_TINT: f32 = 0.16;
const CHANGE_TINT: f32 = 0.42;
/// Identical lines kept in view above the difference moved to.
const LEAD: usize = 3;
/// Width of the mark of the difference moved to, in points.
const MARK: f32 = 3.0;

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

/// Draws `tab` over `rect`, which it fills, with the choices `shown`. Returns what a button
/// asks of the session.
pub(in crate::app) fn show(
    ui: &mut Ui,
    rect: Rect,
    tab: &mut CompareTab,
    shown: CompareState,
    lang: Lang,
    palette: &Palette,
    mask: ScreenMask<'_>,
) -> Option<Ask> {
    let colors = Colors::of(palette);
    ui.painter()
        .rect_filled(rect, CornerRadius::ZERO, colors.background);
    let builder = UiBuilder::new()
        .max_rect(rect)
        .id_salt(("comparison", tab.id));
    let mut asked = None;
    ui.scope_builder(builder, |ui| {
        ui.set_clip_rect(rect);
        Frame::new().inner_margin(MARGIN).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            header(ui, tab, lang, colors, mask);
            if tab.has_recorded_side() {
                let note = text(lang, TerminalMsg::CompareSecretsHidden);
                ui.show_label(note.weak().small());
            }
            ui.separator();
            asked = bar(ui, tab, shown, lang, colors);
            ui.add_space(4.0);
            body(ui, tab, shown.view, lang, colors, mask);
        });
    });
    asked
}

/// The two sides, side by side: the older one on the left.
fn header(ui: &mut Ui, tab: &CompareTab, lang: Lang, colors: Colors, mask: ScreenMask<'_>) {
    let today = clock::local_date();
    let width = ((ui.available_width() - GAP) / 2.0).max(0.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        let mut names = [TerminalMsg::CompareOlder, TerminalMsg::CompareNewer];
        if tab.swapped {
            names.reverse();
        }
        let [left, right] = names;
        let sides = [
            (&tab.old, '−', left, colors.removed),
            (&tab.new, '+', right, colors.added),
        ];
        for (side, sign, name, color) in sides {
            ui.vertical(|ui| {
                ui.set_width(width);
                side_header(ui, side, (sign, text(lang, name), color), today, lang, mask);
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
    mask: ScreenMask<'_>,
) {
    let title = UiText::user(format!("{sign} {name}"));
    ui.show_label(title.small().color(color));
    let command = side.command.as_ref().map_or_else(
        || text(lang, TerminalMsg::CompareNoCommand).weak(),
        |command| UiText::user(mask.text(command).replace('\n', " ")).strong(),
    );
    truncated(ui, command, TextStyle::Monospace);
    truncated(
        ui,
        UiText::user(mask.text(&details(side, today, lang)).into_owned()).weak(),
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

/// The counter, the moves between differences, the layout, the swap, the noise and the
/// copy, on one line which wraps in a narrow window.
fn bar(
    ui: &mut Ui,
    tab: &mut CompareTab,
    shown: CompareState,
    lang: Lang,
    colors: Colors,
) -> Option<Ask> {
    let mut asked = None;
    ui.horizontal_wrapped(|ui| {
        if let Some(comparison) = &tab.comparison {
            let (added, removed) = comparison.counts();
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
            ui.separator();
        }
        let count = tab
            .comparison
            .as_ref()
            .map_or(0, |comparison| comparison.differences.len());
        let moves = [
            (
                Jump::Previous,
                TerminalMsg::ComparePrevious,
                TerminalMsg::ComparePreviousTip,
            ),
            (
                Jump::Next,
                TerminalMsg::CompareNext,
                TerminalMsg::CompareNextTip,
            ),
        ];
        for (jump, label, tip) in moves {
            let useful = jump.from(tab.current, count) != tab.current;
            let button = Button::new(text(lang, label).into_string());
            let response = ui
                .add_enabled(useful, button)
                .on_hover_text(text(lang, tip).into_string());
            if response.clicked() {
                tab.jump = Some(jump);
            }
        }
        if count > 0 {
            let position = tab
                .current
                .map_or_else(|| "-".to_owned(), |current| (current + 1).to_string());
            ui.show_label(UiText::user(format!("{position}/{count}")).weak());
        }
        ui.separator();
        let modes = [
            (ViewMode::Unified, TerminalMsg::CompareUnified),
            (ViewMode::SideBySide, TerminalMsg::CompareSideBySide),
        ];
        for (choice, label) in modes {
            let selected = choice == shown.view;
            if ui.show_selectable(selected, text(lang, label)).clicked() && !selected {
                asked = Some(Ask::View(choice));
            }
        }
        ui.separator();
        if ui
            .show_button(text(lang, TerminalMsg::CompareSwap))
            .clicked()
        {
            asked = Some(Ask::Swap);
        }
        ui.separator();
        // Identical outputs have no difference to copy.
        let button = Button::new(text(lang, TerminalMsg::CompareCopy).into_string());
        if ui.add_enabled(count > 0, button).clicked() {
            asked = Some(Ask::Copy);
        }
    });
    // On its own row: the buttons above stay on one line in a narrow window.
    let mut ignore_noise = shown.ignore_noise;
    let label = text(lang, TerminalMsg::CompareIgnoreNoise).into_string();
    if ui.checkbox(&mut ignore_noise, label).changed() {
        asked = Some(Ask::IgnoreNoise(ignore_noise));
    }
    asked
}

/// The difference; a message while there is none to show.
fn body(
    ui: &mut Ui,
    tab: &mut CompareTab,
    mode: ViewMode,
    lang: Lang,
    colors: Colors,
    mask: ScreenMask<'_>,
) {
    let masked = tab.masked_sides(mask);
    let Some(comparison) = &tab.comparison else {
        ui.centered_and_justified(|ui| {
            ui.show_label(text(lang, TerminalMsg::CompareComputing).weak());
        });
        return;
    };
    if comparison.differences.is_empty() {
        let message = if tab.ignore_noise {
            TerminalMsg::CompareIdenticalNoise
        } else {
            TerminalMsg::CompareIdentical
        };
        ui.show_label(text(lang, message).weak());
        ui.add_space(4.0);
    }
    let lines = match mode {
        ViewMode::Unified => Lines::Unified(comparison.unified(&tab.unfolded)),
        ViewMode::SideBySide => Lines::SideBySide(comparison.side_by_side(&tab.unfolded)),
    };
    let mut target = None;
    if let Some(jump) = tab.jump.take() {
        tab.current = jump.from(tab.current, comparison.differences.len());
        target = tab
            .current
            .and_then(|current| comparison.differences.get(current))
            .and_then(|rows| lines.first_of(rows));
        // The bar, drawn above, shows the former place.
        ui.ctx().request_repaint();
    }
    let compared = Compared {
        tab,
        comparison,
        masked: masked.as_deref(),
    };
    let unfold = rows(ui, compared, &lines, target, lang, colors);
    tab.scroll = None;
    if let Some(fold) = unfold {
        tab.unfolded.insert(fold);
        ui.ctx().request_repaint();
    }
}

/// The comparison the rows show.
#[derive(Clone, Copy)]
struct Compared<'a> {
    tab: &'a CompareTab,
    comparison: &'a Comparison,
    /// The lines as shown while secrets are masked.
    masked: Option<&'a MaskedSides>,
}

impl<'a> Compared<'a> {
    /// The line `index` of the old side, else of the new one: as it is, and as shown.
    fn line(self, old: bool, index: usize) -> Option<(&'a str, &'a str)> {
        let side = if old { &self.tab.old } else { &self.tab.new };
        let original = side.lines.get(index)?.as_str();
        let shown = self.masked.and_then(|masked| {
            let lines = if old { &masked.old } else { &masked.new };
            lines.get(index)
        });
        Some((original, shown.map_or(original, String::as_str)))
    }
}

/// The lines of either layout.
enum Lines {
    Unified(Vec<Line>),
    SideBySide(Vec<Pair>),
}

impl Lines {
    fn len(&self) -> usize {
        match self {
            Lines::Unified(lines) => lines.len(),
            Lines::SideBySide(pairs) => pairs.len(),
        }
    }

    /// The row of a difference the line `index` shows.
    fn row(&self, index: usize) -> Option<usize> {
        match self {
            Lines::Unified(lines) => lines.get(index)?.row(),
            Lines::SideBySide(pairs) => pairs.get(index)?.row(),
        }
    }

    /// The fold the line `index` stands for.
    fn fold(&self, index: usize) -> Option<usize> {
        match self {
            Lines::Unified(lines) => match lines.get(index)? {
                Line::Fold(fold) => Some(*fold),
                _ => None,
            },
            Lines::SideBySide(pairs) => match pairs.get(index)? {
                Pair::Fold(fold) => Some(*fold),
                _ => None,
            },
        }
    }

    /// The first line showing one of `rows`.
    fn first_of(&self, rows: &Range<usize>) -> Option<usize> {
        (0..self.len()).find(|&index| self.row(index).is_some_and(|row| rows.contains(&row)))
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

    /// Where the sign of a half starts, which has one line number only.
    fn half_sign(&self) -> f32 {
        (self.digits + 1) as f32 * self.character
    }

    fn half_text(&self) -> f32 {
        self.half_sign() + 2.0 * self.character
    }
}

/// The lines, only those in view being laid out, scrolled to the line `target`.
/// Returns the fold clicked.
fn rows(
    ui: &mut Ui,
    compared: Compared<'_>,
    lines: &Lines,
    target: Option<usize>,
    lang: Lang,
    colors: Colors,
) -> Option<usize> {
    let Compared {
        tab, comparison, ..
    } = compared;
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
    let longest = (longest + 1) as f32 * character;
    ui.spacing_mut().item_spacing.y = 0.0;
    let current = tab
        .current
        .and_then(|current| comparison.differences.get(current));
    let mut area = ScrollArea::both()
        .id_salt(("comparison rows", tab.id))
        .auto_shrink(false);
    if let Some(target) = target {
        let end = (lines.len() as f32 * height - ui.available_height()).max(0.0);
        let offset = target.saturating_sub(LEAD) as f32 * height;
        area = area.vertical_scroll_offset(offset.min(end));
    }
    // Where the view starts: the content moves left of it when scrolled sideways.
    let left = ui.cursor().left();
    let mut unfold = None;
    area.show_rows(ui, height, lines.len(), |ui, range| {
        scroll(ui, tab.scroll, &columns);
        let view = ui.available_width();
        // Side by side, each half stays in place and its text scrolls under it, so the
        // content is wider than the view by what the halves cut.
        let width = match lines {
            Lines::Unified(_) => (columns.text() + longest).max(view),
            Lines::SideBySide(_) => view + (longest - (view / 2.0 - columns.half_text())).max(0.0),
        };
        for index in range {
            let (area, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
            if let Some(fold) = lines.fold(index) {
                let count = comparison.folds.get(fold).map_or(0, Range::len);
                fold_row(
                    ui,
                    area,
                    text(lang, TerminalMsg::CompareFolded { count }),
                    &columns,
                );
                if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    unfold = Some(fold);
                }
                continue;
            }
            match lines {
                Lines::Unified(lines) => {
                    if let Some(&line) = lines.get(index) {
                        line_row(ui, area, compared, line, &columns, colors);
                    }
                }
                Lines::SideBySide(pairs) => {
                    if let Some(&pair) = pairs.get(index) {
                        let across =
                            Rect::from_min_size(pos2(left, area.top()), vec2(view, height));
                        let offset = (left - area.left()).max(0.0);
                        pair_row(ui, across, offset, compared, pair, &columns, colors);
                    }
                }
            }
            if lines
                .row(index)
                .is_some_and(|row| current.is_some_and(|rows| rows.contains(&row)))
            {
                let mark = Rect::from_min_size(pos2(left, area.top()), vec2(MARK, height));
                let color = ui.visuals().selection.stroke.color;
                ui.painter().rect_filled(mark, CornerRadius::ZERO, color);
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

/// The byte ranges changed in the side of the row `row`, empty unless it is modified.
fn changes(comparison: &Comparison, row: usize, removed: bool) -> &[Range<usize>] {
    match comparison.rows.get(row) {
        Some(Row::Modified {
            old_changes,
            new_changes,
            ..
        }) => {
            if removed {
                old_changes
            } else {
                new_changes
            }
        }
        _ => &[],
    }
}

/// A line of the unified view: its numbers, its sign, its text, the changed characters
/// highlighted.
fn line_row(
    ui: &Ui,
    area: Rect,
    compared: Compared<'_>,
    line: Line,
    columns: &Columns,
    colors: Colors,
) {
    let (old, new, sign, source, changed, color) = match line {
        Line::Equal { old, new } => (
            Some(old),
            Some(new),
            ' ',
            {
                let (side, index) = compared.tab.equal_line(old, new);
                compared.line(side, index)
            },
            &[][..],
            None,
        ),
        Line::Removed { old, row } => (
            Some(old),
            None,
            '-',
            compared.line(true, old),
            changes(compared.comparison, row, true),
            Some(colors.removed),
        ),
        Line::Added { new, row } => (
            None,
            Some(new),
            '+',
            compared.line(false, new),
            changes(compared.comparison, row, false),
            Some(colors.added),
        ),
        Line::Fold(_) => return,
    };
    let painter = ui.painter();
    if let Some(color) = color {
        painter.rect_filled(area, CornerRadius::ZERO, color.gamma_multiply(LINE_TINT));
    }
    let numbers = [(old, columns.digits), (new, 2 * columns.digits + 1)];
    for (number, end) in numbers {
        if let Some(number) = number {
            line_number(ui, area, end, number, columns);
        }
    }
    let text = Text {
        sign,
        source,
        changed,
        color,
    };
    text.paint(
        ui,
        area,
        (columns.sign(), columns.text()),
        0.0,
        columns,
        colors,
    );
}

/// A line of the side by side view: the older side in the left half of `area`, the
/// newer one in the right half, their texts moved left by `offset`.
fn pair_row(
    ui: &Ui,
    area: Rect,
    offset: f32,
    compared: Compared<'_>,
    pair: Pair,
    columns: &Columns,
    colors: Colors,
) {
    let changed = |half: Option<Half>, removed: bool| {
        half.map(|half| {
            let color = if removed {
                colors.removed
            } else {
                colors.added
            };
            let sign = if removed { '-' } else { '+' };
            let changed = changes(compared.comparison, half.row, removed);
            (half.line, sign, changed, Some(color))
        })
    };
    let halves = match pair {
        Pair::Equal { old, new } => [
            Some((old, ' ', &[][..], None)),
            Some((new, ' ', &[][..], None)),
        ],
        Pair::Changed { old, new } => [changed(old, true), changed(new, false)],
        Pair::Fold(_) => return,
    };
    let (left, right) = area.split_left_right_at_x(area.center().x);
    for ((half, old), rect) in halves.into_iter().zip([true, false]).zip([left, right]) {
        let Some((line, sign, changed, color)) = half else {
            // Nothing faces the line of the other side.
            let fill = ui.visuals().faint_bg_color;
            ui.painter().rect_filled(rect, CornerRadius::ZERO, fill);
            continue;
        };
        if let Some(color) = color {
            let tint = color.gamma_multiply(LINE_TINT);
            ui.painter().rect_filled(rect, CornerRadius::ZERO, tint);
        }
        line_number(ui, rect, columns.digits, line, columns);
        let text = Text {
            sign,
            source: compared.line(old, line),
            changed,
            color,
        };
        let starts = (columns.half_sign(), columns.half_text());
        text.paint(ui, rect, starts, offset, columns, colors);
    }
    let stroke: Stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    ui.painter().vline(area.center().x, area.y_range(), stroke);
}

/// The number of the line `index`, ending `end` characters from the left of `area`.
fn line_number(ui: &Ui, area: Rect, end: usize, index: usize, columns: &Columns) {
    ui.painter().text(
        pos2(area.left() + end as f32 * columns.character, area.top()),
        Align2::RIGHT_TOP,
        index + 1,
        columns.font.clone(),
        ui.visuals().weak_text_color(),
    );
}

/// The sign and the text of one side of a line.
struct Text<'a> {
    sign: char,
    /// The line, and the same as shown: masked or not.
    source: Option<(&'a str, &'a str)>,
    changed: &'a [Range<usize>],
    /// `None` for an identical line.
    color: Option<Color32>,
}

impl Text<'_> {
    /// Draws them in `area`, at `sign` and `text` points from its left, the text moved
    /// left by `offset` and cut where it starts.
    fn paint(
        &self,
        ui: &Ui,
        area: Rect,
        (sign, text): (f32, f32),
        offset: f32,
        columns: &Columns,
        colors: Colors,
    ) {
        let painter = ui.painter();
        painter.text(
            pos2(area.left() + sign, area.top()),
            Align2::LEFT_TOP,
            self.sign,
            columns.font.clone(),
            self.color.unwrap_or_else(|| ui.visuals().weak_text_color()),
        );
        let (original, shown) = self.source.unwrap_or_default();
        let source = shown.trim_end();
        let changed: Cow<'_, [Range<usize>]> = if original == shown {
            Cow::Borrowed(self.changed)
        } else {
            // A bullet takes more bytes than the character it hides.
            self.changed
                .iter()
                .map(|range| masked_range(original, shown, range))
                .collect()
        };
        let highlight = self.color.map_or(Color32::TRANSPARENT, |color| {
            color.gamma_multiply(CHANGE_TINT)
        });
        let format = TextFormat::simple(columns.font.clone(), colors.text);
        let job = highlighted(source, &changed, format, highlight);
        let galley = painter.layout_job(job);
        let mut visible = area;
        visible.min.x += text;
        painter
            .with_clip_rect(visible.intersect(ui.clip_rect()))
            .galley(
                pos2(visible.left() - offset, area.top()),
                galley,
                colors.text,
            );
    }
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
