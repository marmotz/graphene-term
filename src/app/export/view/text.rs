//! The text preview: its lines, the marks of what is hidden or restored, and its own
//! selection, whose columns tell what to hide by hand.

use egui::text::{CCursor, LayoutJob};
use egui::text_selection::CCursorRange;
use egui::text_selection::text_cursor_state::is_word_char;
use egui::text_selection::visuals::paint_text_selection;
use egui::{
    Color32, CursorIcon, Event, Galley, PointerButton, Pos2, Rect, Response, ScrollArea, Sense,
    Shape, Stroke, Ui, pos2, vec2,
};
use std::ops::Range;
use std::sync::Arc;

use crate::i18n::{self, Lang, Msg, TerminalMsg, UiText};
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::timeline::export::lines::{Position, Source, Spot};

use super::Request;

/// Thickness of the underline of a mark, in points.
const UNDERLINE: f32 = 1.0;
/// Lengths of the dashes and gaps under a restored value, in points.
const DASH: f32 = 3.0;
const GAP: f32 = 2.0;
/// Lines and characters of a value its tooltip shows.
const TOOLTIP_LINES: usize = 6;
const TOOLTIP_COLUMNS: usize = 60;

/// The selection of the preview, from where it started to where it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selection {
    pub anchor: Position,
    pub head: Position,
}

impl Selection {
    fn new(anchor: Position, head: Position) -> Self {
        Self { anchor, head }
    }

    /// Its ends in the order of the text.
    pub fn ends(&self) -> (Position, Position) {
        (self.anchor.min(self.head), self.anchor.max(self.head))
    }

    /// The columns it takes on the line `number` of `length` characters, `None` out of
    /// its lines.
    fn columns(&self, number: usize, length: usize) -> Option<Range<usize>> {
        let (from, to) = self.ends();
        if number < from.line || number > to.line {
            return None;
        }
        let start = if number == from.line { from.column } else { 0 };
        let end = if number == to.line { to.column } else { length };
        Some(start.min(length)..end.min(length))
    }

    /// The selected text of the lines `line` gives.
    pub fn text(&self, count: usize, line: impl Fn(usize) -> String) -> String {
        let (from, to) = self.ends();
        let lines: Vec<String> = (from.line..=to.line.min(count.saturating_sub(1)))
            .map(|number| {
                let text = line(number);
                let columns = self
                    .columns(number, text.chars().count())
                    .unwrap_or_default();
                text.chars()
                    .skip(columns.start)
                    .take(columns.len())
                    .collect()
            })
            .collect();
        lines.join("\n")
    }
}

/// The lines of a text preview.
pub struct Lines<'a> {
    pub count: usize,
    /// The characters of a line.
    pub text: &'a dyn Fn(usize) -> String,
    /// A line as drawn.
    pub job: &'a dyn Fn(usize) -> LayoutJob,
    /// Where each line comes from, for its marks.
    pub sources: &'a [Option<Source>],
    /// The color of the underlines.
    pub color: Color32,
}

/// A line laid out in the frame.
struct Row {
    number: usize,
    rect: Rect,
    galley: Arc<Galley>,
}

impl Row {
    /// The column of the boundary between characters nearest `x`.
    fn column_at(&self, x: f32) -> usize {
        let at = vec2(x - self.rect.left(), self.galley.rect.center().y);
        self.galley.cursor_from_pos(at).index.0
    }

    /// The horizontal position of the column, on the screen.
    fn x(&self, column: usize) -> f32 {
        self.rect.left() + self.galley.pos_from_cursor(CCursor::new(column)).left()
    }

    /// The mark drawn under `pointer`.
    fn spot_at(&self, sources: &[Option<Source>], pointer: Pos2) -> Option<Spot> {
        if !self.rect.y_range().contains(pointer.y) {
            return None;
        }
        let source = sources.get(self.number)?.as_ref()?;
        source.spots().find(|spot| {
            pointer.x >= self.x(spot.columns.start) && pointer.x < self.x(spot.columns.end)
        })
    }
}

/// The lines in `area`, `row` points high each, only the visible ones laid out: gives
/// what a click on a mark asks for.
pub fn show(
    ui: &mut Ui,
    area: ScrollArea,
    row: f32,
    lines: &Lines<'_>,
    selection: &mut Option<Selection>,
    lang: Lang,
) -> Option<Request> {
    let id = ui.scope_id().with("preview-text");
    let mut request = None;
    area.show_rows(ui, row, lines.count, |ui, range| {
        let rows: Vec<Row> = range
            .map(|number| {
                let mut job = (lines.job)(number);
                job.wrap.max_width = f32::INFINITY;
                let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
                let size = vec2(
                    ui.available_width().max(galley.size().x),
                    row.max(galley.size().y),
                );
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                Row {
                    number,
                    rect,
                    galley,
                }
            })
            .collect();
        // One area over the lines, not focusable: `Tab` must not walk into it. Its
        // identifier stays when the lines scroll under a drag.
        let sense = Sense::click_and_drag() - Sense::FOCUSABLE;
        let response = ui.interact(ui.clip_rect(), id, sense);
        point(ui, &response, &rows, lines, selection);
        if response.clicked()
            && !ui.input(|input| input.modifiers.shift)
            && let Some(pointer) = response.interact_pointer_pos()
        {
            request = rows
                .iter()
                .find_map(|row| row.spot_at(lines.sources, pointer))
                .map(|spot| {
                    if spot.restored {
                        Request::HideAgain(spot.value)
                    } else {
                        Request::Restore(spot.value)
                    }
                });
        }
        paint(ui, &rows, lines, *selection);
        hover(response, &rows, lines, lang);
    });
    if let Some(selection) = selection
        && ui.input(|input| input.events.iter().any(|e| matches!(e, Event::Copy)))
    {
        let text = selection.text(lines.count, lines.text);
        if !text.is_empty() {
            ui.ctx().copy_text(text);
        }
    }
    request
}

/// Moves the selection with the pointer.
fn point(
    ui: &Ui,
    response: &Response,
    rows: &[Row],
    lines: &Lines<'_>,
    selection: &mut Option<Selection>,
) {
    let Some(pointer) = response.interact_pointer_pos() else {
        return;
    };
    let Some(position) = position_at(rows, pointer) else {
        return;
    };
    let (pressed, shift) = ui.input(|input| {
        (
            input.pointer.button_pressed(PointerButton::Primary),
            input.modifiers.shift,
        )
    });
    if response.triple_clicked() {
        let length = (lines.text)(position.line).chars().count();
        *selection = Some(Selection::new(
            Position {
                column: 0,
                ..position
            },
            Position {
                column: length,
                ..position
            },
        ));
    } else if response.double_clicked() {
        let word = word_at(&(lines.text)(position.line), position.column);
        *selection = Some(Selection::new(
            Position {
                column: word.start,
                ..position
            },
            Position {
                column: word.end,
                ..position
            },
        ));
    } else if pressed && response.is_pointer_button_down_on() {
        let anchor = match selection {
            Some(selection) if shift => selection.anchor,
            _ => position,
        };
        *selection = Some(Selection::new(anchor, position));
    } else if response.dragged_by(PointerButton::Primary)
        && let Some(selection) = selection
    {
        selection.head = position;
        // A drag past an edge scrolls towards it.
        let view = ui.clip_rect();
        let past = |at: f32, from: f32, to: f32| (from - at).max(0.0) + (to - at).min(0.0);
        let delta = vec2(
            past(pointer.x, view.left(), view.right()),
            past(pointer.y, view.top(), view.bottom()),
        );
        if delta != egui::Vec2::ZERO {
            ui.scroll_with_delta(delta);
            ui.ctx().request_repaint();
        }
    }
}

/// The position under `pointer`: the start of the first line above them all, the end of
/// the last one below.
fn position_at(rows: &[Row], pointer: Pos2) -> Option<Position> {
    let first = rows.first()?;
    if pointer.y < first.rect.top() {
        return Some(Position {
            line: first.number,
            column: 0,
        });
    }
    let (row, x) = match rows.iter().find(|row| pointer.y < row.rect.bottom()) {
        Some(row) => (row, pointer.x),
        None => (rows.last()?, f32::INFINITY),
    };
    let column = if x.is_finite() {
        row.column_at(x)
    } else {
        row.galley.end().index.0
    };
    Some(Position {
        line: row.number,
        column,
    })
}

/// The columns of the word of `line` at `column`, or of the character there.
fn word_at(line: &str, column: usize) -> Range<usize> {
    let chars: Vec<char> = line.chars().collect();
    let at = column.min(chars.len());
    let word = |index: usize| chars.get(index).copied().is_some_and(is_word_char);
    // Right of the last character of a word, the word is the one meant.
    let at = if !word(at) && at > 0 && word(at - 1) {
        at - 1
    } else {
        at
    };
    if !word(at) {
        return at.min(chars.len())..(at + 1).min(chars.len());
    }
    let start = (0..at).rev().take_while(|&i| word(i)).last().unwrap_or(at);
    let end = (at..chars.len()).take_while(|&i| word(i)).last();
    start..end.map_or(at, |end| end + 1)
}

/// The lines with their selection, and the underline of their marks: dashed once the
/// value is restored.
fn paint(ui: &Ui, rows: &[Row], lines: &Lines<'_>, selection: Option<Selection>) {
    let painter = ui.painter();
    let visuals = ui.visuals();
    for row in rows {
        if !ui.is_rect_visible(row.rect) {
            continue;
        }
        let mut galley = Arc::clone(&row.galley);
        let length = galley.end().index.0;
        if let Some(columns) = selection.and_then(|s| s.columns(row.number, length)) {
            let range = CCursorRange::two(CCursor::new(columns.start), CCursor::new(columns.end));
            paint_text_selection(&mut galley, visuals, &range, None);
        }
        painter.galley(row.rect.min, galley, visuals.text_color());
        let Some(Some(source)) = lines.sources.get(row.number) else {
            continue;
        };
        let stroke = Stroke::new(UNDERLINE, lines.color);
        let y = row.rect.bottom() - UNDERLINE;
        for spot in source.spots() {
            let ends = [
                pos2(row.x(spot.columns.start), y),
                pos2(row.x(spot.columns.end), y),
            ];
            if spot.restored {
                painter.extend(Shape::dashed_line(&ends, stroke, DASH, GAP));
            } else {
                painter.line_segment(ends, stroke);
            }
        }
    }
}

/// Over a mark, its value and what a click does.
fn hover(response: Response, rows: &[Row], lines: &Lines<'_>, lang: Lang) {
    let Some(pointer) = response.hover_pos() else {
        return;
    };
    let spot = rows
        .iter()
        .find_map(|row| row.spot_at(lines.sources, pointer));
    let Some(spot) = spot else {
        response.on_hover_cursor(CursorIcon::Text);
        return;
    };
    let action = if spot.restored {
        TerminalMsg::ExportMarkHide
    } else {
        TerminalMsg::ExportMarkRestore
    };
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_ui_at_pointer(|ui| {
            ui.show_label(UiText::user(excerpt(&spot.value)));
            ui.show_label(i18n::text(lang, &Msg::Terminal(action)).weak().small());
        });
}

/// `value` cut to what a tooltip holds.
fn excerpt(value: &str) -> String {
    let mut lines: Vec<String> = value
        .lines()
        .map(|line| {
            let mut cut: String = line.chars().take(TOOLTIP_COLUMNS).collect();
            if cut.len() < line.len() {
                cut.push('…');
            }
            cut
        })
        .take(TOOLTIP_LINES + 1)
        .collect();
    if lines.len() > TOOLTIP_LINES {
        lines[TOOLTIP_LINES] = "…".to_owned();
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests;
