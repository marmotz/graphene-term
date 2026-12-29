//! The command of a snippet put on a grid of fixed-width columns (pure): the cells of
//! its texts and values, wrapped, then placed where they are drawn.

use std::ops::Range;

use egui::{Pos2, Rect, Vec2, pos2, vec2};
use unicode_width::UnicodeWidthChar;

use crate::snippets::fill::{Piece, SnippetFill};

/// Most lines of the command shown at once; the active value is always among them.
pub const MAX_ROWS: usize = 8;

/// How a run of the command is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunStyle {
    /// Text of the command, outside of the values.
    Plain,
    /// A value, the active one or not; `placeholder` is the name of a required value that
    /// is still empty, `selected` a selected part of it, so drawn over the selection of
    /// the terminal.
    Value {
        active: bool,
        placeholder: bool,
        selected: bool,
    },
}

/// A piece of one line of the command, in a single style.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub text: String,
    pub pos: Pos2,
    pub style: RunStyle,
}

/// The tag behind a value, on one line (a value cut by the wrapping has one per line).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Chip {
    pub rect: Rect,
    /// Index of the parameter.
    pub param: usize,
    pub active: bool,
}

/// Where a character of a value is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Stop {
    rect: Rect,
    param: usize,
    /// Bytes of the value before and after the character, equal for the empty value and
    /// for the name shown in a required one.
    before: usize,
    after: usize,
}

/// A character of the command put on the grid of the box.
#[derive(Debug, Clone, Copy)]
struct Cell {
    ch: char,
    row: usize,
    col: usize,
    width: usize,
    style: RunStyle,
    /// The parameter and the occurrence the character belongs to, `None` outside of the
    /// values.
    value: Option<(usize, usize)>,
    /// The bytes of the value before and after the character, `None` outside of the
    /// values and while a text is composed in one.
    bytes: Option<(usize, usize)>,
}

/// The grid of the command: characters put one after the other, wrapped at `columns`.
struct Grid {
    columns: usize,
    row: usize,
    col: usize,
    cells: Vec<Cell>,
}

impl Grid {
    fn newline(&mut self) {
        self.row += 1;
        self.col = 0;
    }

    /// Where the next character goes, if it fits.
    fn at(&self) -> (usize, usize) {
        if self.col >= self.columns {
            (self.row + 1, 0)
        } else {
            (self.row, self.col)
        }
    }

    /// Puts `ch` after the previous one, on the next line when it does not fit; returns
    /// its position.
    fn put(
        &mut self,
        ch: char,
        style: RunStyle,
        value: Option<(usize, usize)>,
        bytes: Option<(usize, usize)>,
    ) -> (usize, usize) {
        let width = ch.width().unwrap_or(1).clamp(1, self.columns);
        if self.col + width > self.columns {
            self.newline();
        }
        let position = (self.row, self.col);
        self.cells.push(Cell {
            ch,
            row: self.row,
            col: self.col,
            width,
            style,
            value,
            bytes,
        });
        self.col += width;
        position
    }
}

/// The last character placed: its line, its value and where the next one would follow.
type Previous = (usize, Option<(usize, usize)>, usize);

/// Where the caret and the composition of the first occurrence of the active value fall.
#[derive(Debug, Default)]
struct Focus {
    caret: Option<(usize, usize)>,
    composition: Vec<(usize, usize, usize)>,
}

/// The command of a fill on its grid, and the lines of it to show.
#[derive(Debug)]
pub struct CommandGrid {
    cells: Vec<Cell>,
    /// The lines shown.
    rows: Range<usize>,
    /// Line and column of the text cursor.
    caret: (usize, usize),
    /// Line, column and width of each character composed by the input method.
    composition: Vec<(usize, usize, usize)>,
    /// Index of the active parameter.
    active: usize,
}

impl CommandGrid {
    /// Puts the command of `fill` on `columns` columns, `composition` being the text
    /// composed by the input method, shown at the caret.
    #[expect(clippy::too_many_lines, reason = "one pass over the pieces")]
    pub fn new(fill: &SnippetFill, composition: Option<&str>, columns: usize) -> Self {
        let composition = composition.filter(|text| !text.is_empty());
        let mut grid = Grid {
            columns: columns.max(1),
            row: 0,
            col: 0,
            cells: Vec::new(),
        };
        let mut focus = Focus::default();
        // The selected characters of the active value, none while a text is composed.
        let selected_chars = fill.active_value().and_then(|value| {
            let range = value.selection()?;
            let chars = |at| shown_chars(value.text(), at);
            Some(chars(range.start)..chars(range.end))
        });
        let mut occurrences = vec![0_usize; fill.params().len()];
        for piece in fill.pieces() {
            match piece {
                Piece::Text(text) => {
                    for ch in text.chars() {
                        match ch {
                            '\n' => grid.newline(),
                            '\r' => {}
                            _ => {
                                grid.put(ch, RunStyle::Plain, None, None);
                            }
                        }
                    }
                }
                Piece::Value {
                    param,
                    text,
                    placeholder,
                } => {
                    let active = param == fill.active();
                    let occurrence = occurrences[param];
                    occurrences[param] += 1;
                    let first = active && occurrence == 0;
                    // What is shown, the character the caret is before and the part
                    // being composed, in characters.
                    let mut shown = text;
                    let mut placeholder = placeholder;
                    let mut caret = if placeholder {
                        0
                    } else {
                        fill.active_value()
                            .map_or(0, |value| shown_chars(&shown, value.caret()))
                    };
                    let mut composing = 0..0;
                    if first && let Some(composed) = composition {
                        let length = composed.chars().count();
                        if placeholder {
                            shown = composed.to_owned();
                            caret = 0;
                        } else {
                            // Over the selection, else at the caret.
                            let replaced = selected_chars.clone().unwrap_or(caret..caret);
                            let offset = |shown: &str, at| {
                                shown
                                    .char_indices()
                                    .nth(at)
                                    .map_or(shown.len(), |(index, _)| index)
                            };
                            let bytes =
                                offset(&shown, replaced.start)..offset(&shown, replaced.end);
                            shown.replace_range(bytes, composed);
                            caret = replaced.start;
                        }
                        placeholder = false;
                        composing = caret..caret + length;
                        caret += length;
                    }
                    let composed_here = !composing.is_empty();
                    // An empty value shows a space or its name: a click goes to its start.
                    let empty = placeholder || shown.is_empty();
                    if shown.is_empty() {
                        // An empty value still has a place to click and to type in.
                        shown.push(' ');
                    }
                    let selected = selected_chars
                        .clone()
                        .filter(|_| active && composition.is_none());
                    let value = Some((param, occurrence));
                    for (index, (at, ch)) in shown.char_indices().enumerate() {
                        let style = RunStyle::Value {
                            active,
                            placeholder,
                            selected: selected.as_ref().is_some_and(|r| r.contains(&index)),
                        };
                        let bytes = (!composed_here).then(|| {
                            if empty {
                                (0, 0)
                            } else {
                                (at, at + ch.len_utf8())
                            }
                        });
                        let position = grid.put(ch, style, value, bytes);
                        if first {
                            if index == caret {
                                focus.caret = Some(position);
                            }
                            if composing.contains(&index) {
                                let width = ch.width().unwrap_or(1).max(1);
                                focus.composition.push((position.0, position.1, width));
                            }
                        }
                    }
                    if first && focus.caret.is_none() {
                        focus.caret = Some(grid.at());
                    }
                }
            }
        }

        // The lines shown: the active value stays among them.
        let total = grid.cells.last().map_or(1, |cell| cell.row + 1);
        let caret_cell = focus.caret.unwrap_or((0, 0));
        let total = total.max(caret_cell.0 + 1);
        let shown_rows = total.min(MAX_ROWS);
        let first_row = (caret_cell.0 + 1)
            .saturating_sub(shown_rows)
            .min(total - shown_rows);
        let rows = first_row..first_row + shown_rows;

        Self {
            cells: grid.cells,
            rows,
            caret: caret_cell,
            composition: focus.composition,
            active: fill.active(),
        }
    }

    /// The number of lines shown.
    pub fn rows(&self) -> usize {
        self.rows.len()
    }

    /// Places the lines shown: the first one at `origin`, cells of size `cell`.
    pub fn place(&self, origin: Pos2, cell_size: Vec2) -> Placed {
        let rows = &self.rows;
        let cell_x = |col: usize| origin.x + col as f32 * cell_size.x;
        let cell_y = |row: usize| {
            origin.y + (row.clamp(rows.start, rows.end - 1) - rows.start) as f32 * cell_size.y
        };
        let cell_rect = |row: usize, col: usize, width: usize| {
            Rect::from_min_size(
                pos2(cell_x(col), cell_y(row)),
                vec2(width as f32 * cell_size.x, cell_size.y),
            )
        };
        let mut placed = Placed {
            runs: Vec::new(),
            chips: Vec::new(),
            stops: Vec::new(),
            selection: Vec::new(),
            caret: Rect::ZERO,
            composition: None,
        };
        let mut previous: Option<Previous> = None;
        // Whether the last run holds characters one column wide of the fixed-width font
        // only, whose advances keep them on the grid.
        let mut plain_run = false;
        for cell in self.cells.iter().filter(|cell| rows.contains(&cell.row)) {
            let continues = previous.is_some_and(|(row, value, end)| {
                row == cell.row && value == cell.value && end == cell.col
            });
            let rect = cell_rect(cell.row, cell.col, cell.width);
            // A value selected in part is drawn in several runs, on one tag.
            match placed.runs.last_mut() {
                Some(run)
                    if continues && plain_run && cell.ch.is_ascii() && run.style == cell.style =>
                {
                    run.text.push(cell.ch);
                }
                _ => {
                    placed.runs.push(Run {
                        text: cell.ch.to_string(),
                        pos: rect.min,
                        style: cell.style,
                    });
                    plain_run = cell.ch.is_ascii();
                }
            }
            if let Some((param, _)) = cell.value {
                match placed.chips.last_mut() {
                    Some(chip) if continues => chip.rect.max.x = rect.max.x,
                    _ => placed.chips.push(Chip {
                        rect,
                        param,
                        active: param == self.active,
                    }),
                }
            }
            if let (Some((param, _)), Some((before, after))) = (cell.value, cell.bytes) {
                placed.stops.push(Stop {
                    rect,
                    param,
                    before,
                    after,
                });
            }
            if matches!(cell.style, RunStyle::Value { selected: true, .. }) {
                // The cells that follow each other make one rectangle.
                match placed.selection.last_mut() {
                    Some(last)
                        if continues && last.min.y == rect.min.y && last.max.x == rect.min.x =>
                    {
                        last.max.x = rect.max.x;
                    }
                    _ => placed.selection.push(rect),
                }
            }
            previous = Some((cell.row, cell.value, cell.col + cell.width));
        }

        placed.caret = Rect::from_min_size(
            pos2(cell_x(self.caret.1), cell_y(self.caret.0)),
            vec2(CARET_WIDTH, cell_size.y),
        );
        placed.composition = self.composition.first().map(|&(row, col, _)| {
            let end = self
                .composition
                .iter()
                .filter(|&&(other, ..)| other == row)
                .map(|&(_, col, width)| col + width)
                .max()
                .unwrap_or(col);
            Rect::from_min_size(
                pos2(cell_x(col), cell_y(row) + cell_size.y - CARET_WIDTH),
                vec2(cell_x(end) - cell_x(col), CARET_WIDTH),
            )
        });
        placed
    }
}

/// Width of the text cursor and thickness of the composition line, in points.
const CARET_WIDTH: f32 = 1.0;

/// The command placed, in points.
#[derive(Debug)]
pub struct Placed {
    /// The command, line by line, the lines shown.
    pub runs: Vec<Run>,
    /// One tag per value and line shown.
    pub chips: Vec<Chip>,
    /// The characters of the values shown, to place the caret on a click.
    stops: Vec<Stop>,
    /// Highlight behind the selected part of the active value, in each of its
    /// occurrences.
    pub selection: Vec<Rect>,
    /// The text cursor, in the first occurrence of the active value.
    pub caret: Rect,
    /// The line under the composition of the input method, while there is one.
    pub composition: Option<Rect>,
}

impl Placed {
    /// The value under `at`: its parameter and the byte of the value `at` points to,
    /// `None` while a text is composed in it.
    pub fn hit(&self, at: Pos2) -> Option<(usize, Option<usize>)> {
        let chip = self.chips.iter().find(|chip| chip.rect.contains(at))?;
        // The boundary of the character closest to the pointer.
        let offset = self
            .stops
            .iter()
            .find(|stop| stop.rect.contains(at))
            .map(|stop| {
                if at.x < stop.rect.center().x {
                    stop.before
                } else {
                    stop.after
                }
            });
        Some((chip.param, offset))
    }

    /// Where the input method places its candidate window: the start of the composition
    /// while there is one, so the window stays put while typing, else the text cursor.
    pub fn ime_area(&self) -> Rect {
        match self.composition {
            Some(line) => {
                Rect::from_min_size(pos2(line.min.x, self.caret.min.y), self.caret.size())
            }
            None => self.caret,
        }
    }
}

/// The number of characters of `text` before the byte offset `caret`.
fn shown_chars(text: &str, caret: usize) -> usize {
    text.get(..caret).map_or(0, |before| before.chars().count())
}

#[cfg(test)]
mod tests;
