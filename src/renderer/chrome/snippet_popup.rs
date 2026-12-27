//! Popup filling a snippet in place (pure, no GPU access): the command with its values
//! edited where they stand, wrapped in a box of fixed-width text, the name and help of the
//! active value and a reminder of the keys, centered like the command palette.

use alacritty_terminal::vte::ansi::Rgb;
use unicode_width::UnicodeWidthChar;

use super::command_palette::{MARGIN, PADDING, ROW_PADDING, TEXT_PADDING, TOP};
use super::tab_bar::UiMetrics;
use crate::renderer::UiFont;
use crate::snippets::fill::{Piece, SnippetFill};
use crate::terminal::layout::Rect;
use crate::theme::palette::Palette;

/// Widest box, in logical pixels: wider than the palette, a command is long.
pub const WIDTH: f32 = 760.0;
/// Most lines of the command shown at once; the active value is always among them.
pub const MAX_ROWS: usize = 8;

/// Colors of the terminal the popup borrows: the command is drawn like the terminal draws
/// text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PopupColors {
    /// Background of the command.
    pub background: Rgb,
    /// Text of the command, outside of the values.
    pub text: Rgb,
    /// Background of the selected value, as a selection of the terminal.
    pub selection: Rgb,
    /// Text on that selection.
    pub selected_text: Rgb,
}

impl PopupColors {
    pub fn of(palette: &Palette) -> Self {
        Self {
            background: palette.background,
            text: palette.foreground,
            selection: palette.selection_background,
            selected_text: palette.selection_foreground.unwrap_or(palette.foreground),
        }
    }
}

/// A line of text and where it starts.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub max_width: f32,
}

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
    pub x: f32,
    pub y: f32,
    pub max_width: f32,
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

/// What is under a pixel of the popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupHit {
    /// A value of the parameter `param`; `offset` is the byte of the value the pixel
    /// points to, `None` while a text is composed in it.
    Value { param: usize, offset: Option<usize> },
    /// The rest of the box.
    Box,
}

/// The popup placed in a window, in physical pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct SnippetPopupLayout {
    pub rect: Rect,
    pub title: Line,
    pub description: Option<Line>,
    /// The frame of the command.
    pub command: Rect,
    /// The command, line by line, the lines that fit from the first one shown.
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
    /// Name of the active parameter.
    pub param: Option<Line>,
    /// Its position among the parameters, such as `2/3`.
    pub position: Option<Line>,
    pub help: Option<Line>,
    /// Reminder of the keys.
    pub keys: Line,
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

/// The texts around the command.
#[derive(Debug, Clone, Copy)]
pub struct PopupText<'a> {
    /// The text being composed by the input method, shown at the caret.
    pub composition: Option<&'a str>,
    /// The reminder of the keys.
    pub keys: &'a str,
}

/// Line heights, in pixels, of the command and of the small texts (help and keys).
#[derive(Debug, Clone, Copy)]
pub struct LineHeights {
    pub mono: f32,
    pub hint: f32,
}

impl SnippetPopupLayout {
    /// Lays `fill` out in a `window`: centered, [`WIDTH`] wide at most, its top at [`TOP`]
    /// of the height. `metrics` are those of the palette font; `measure` gives the width
    /// in pixels of a text in a font.
    #[expect(
        clippy::too_many_lines,
        reason = "geometry of every part of the component"
    )]
    pub fn new(
        fill: &SnippetFill,
        text: PopupText<'_>,
        window: Rect,
        metrics: UiMetrics,
        lines: LineHeights,
        mut measure: impl FnMut(UiFont, &str) -> f32,
    ) -> Self {
        let PopupText { composition, keys } = text;
        let LineHeights {
            mono: mono_line,
            hint: hint_line,
        } = lines;
        let scale = metrics.scale;
        let line = metrics.line_height;
        let hint_line = hint_line.round();
        let mono_line = mono_line.round().max(1.0);
        let (padding, row_padding, text_padding) =
            (PADDING * scale, ROW_PADDING * scale, TEXT_PADDING * scale);
        let width = (WIDTH * scale)
            .min(window.width - 2.0 * MARGIN * scale)
            .max(0.0)
            .round();
        let row_height = (line + 2.0 * row_padding).round();
        let x = (window.x + (window.width - width) / 2.0).round();
        let y = (window.y + window.height * TOP).round();
        let inner_x = x + padding;
        let inner_width = (width - 2.0 * padding).max(0.0);
        let text_width = (inner_width - 2.0 * text_padding).max(0.0);
        let thickness = scale.round().max(1.0);
        let composition = composition.filter(|text| !text.is_empty());

        // The command on a grid of columns.
        let cell_width = measure(UiFont::Mono, "M").max(1.0);
        let columns = ((text_width / cell_width).floor() as usize).max(1);
        let mut grid = Grid {
            columns,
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

        // Vertical layout.
        let mut cursor = y + padding;
        let title = Line {
            text: fill.name().to_owned(),
            x: inner_x + text_padding,
            y: cursor + row_padding,
            max_width: text_width,
        };
        cursor += row_height;
        let description = Some(fill.description())
            .filter(|description| !description.is_empty())
            .map(|text| {
                let described = Line {
                    text,
                    x: inner_x + text_padding,
                    y: cursor - row_padding,
                    max_width: text_width,
                };
                cursor += hint_line;
                described
            });
        cursor += padding;
        let command = Rect {
            x: inner_x,
            y: cursor,
            width: inner_width,
            height: shown_rows as f32 * mono_line + 2.0 * row_padding,
        };
        cursor += command.height + padding;

        let origin_x = command.x + text_padding;
        let origin_y = command.y + row_padding;
        let cell_x = |col: usize| (origin_x + col as f32 * cell_width).round();
        // The width allowed to a text: the pixels of its cells rounded to the grid would
        // cut the last characters (`…`), so half a cell more is left; the next text starts
        // further anyway.
        let ink_width = |col: usize| origin_x + col as f32 * cell_width + cell_width / 2.0;
        let cell_y = |row: usize| origin_y + (row - first_row) as f32 * mono_line;

        // Runs and tags, one per line and value.
        let mut runs: Vec<Run> = Vec::new();
        let mut chips: Vec<Chip> = Vec::new();
        let mut selection: Vec<Rect> = Vec::new();
        let mut stops: Vec<Stop> = Vec::new();
        let mut previous: Option<Previous> = None;
        for cell in grid.cells.iter().filter(|cell| rows.contains(&cell.row)) {
            let continues = previous.is_some_and(|(row, value, end)| {
                row == cell.row && value == cell.value && end == cell.col
            });
            // A value selected in part is drawn in several runs, on one tag.
            match runs.last_mut() {
                Some(run) if continues && run.style == cell.style => {
                    run.text.push(cell.ch);
                    run.max_width = ink_width(cell.col + cell.width) - run.x;
                }
                _ => runs.push(Run {
                    text: cell.ch.to_string(),
                    x: cell_x(cell.col),
                    y: cell_y(cell.row),
                    max_width: ink_width(cell.col + cell.width) - cell_x(cell.col),
                    style: cell.style,
                }),
            }
            if continues {
                if let (Some(chip), Some(_)) = (chips.last_mut(), cell.value) {
                    chip.rect.width = cell_x(cell.col + cell.width) - chip.rect.x;
                }
            } else {
                if let Some((param, _)) = cell.value {
                    chips.push(Chip {
                        rect: Rect {
                            x: cell_x(cell.col),
                            y: cell_y(cell.row),
                            width: cell_x(cell.col + cell.width) - cell_x(cell.col),
                            height: mono_line,
                        },
                        param,
                        active: param == fill.active(),
                    });
                }
            }
            if let (Some((param, _)), Some((before, after))) = (cell.value, cell.bytes) {
                stops.push(Stop {
                    rect: Rect {
                        x: cell_x(cell.col),
                        y: cell_y(cell.row),
                        width: cell_x(cell.col + cell.width) - cell_x(cell.col),
                        height: mono_line,
                    },
                    param,
                    before,
                    after,
                });
            }
            if matches!(cell.style, RunStyle::Value { selected: true, .. }) {
                let (x, y) = (cell_x(cell.col), cell_y(cell.row));
                let width = cell_x(cell.col + cell.width) - x;
                // The cells that follow each other make one rectangle.
                match selection.last_mut() {
                    Some(last) if continues && last.y == y && last.x + last.width == x => {
                        last.width += width;
                    }
                    _ => selection.push(Rect {
                        x,
                        y,
                        width,
                        height: mono_line,
                    }),
                }
            }
            previous = Some((cell.row, cell.value, cell.col + cell.width));
        }

        let caret = Rect {
            x: cell_x(caret_cell.1),
            y: cell_y(caret_cell.0.clamp(rows.start, rows.end - 1)),
            width: thickness,
            height: mono_line,
        };
        let composition = focus.composition.first().map(|&(row, col, _)| {
            let end = focus
                .composition
                .iter()
                .filter(|&&(other, ..)| other == row)
                .map(|&(_, col, width)| col + width)
                .max()
                .unwrap_or(col);
            Rect {
                x: cell_x(col),
                y: (cell_y(row.clamp(rows.start, rows.end - 1)) + mono_line - thickness).round(),
                width: cell_x(end) - cell_x(col),
                height: thickness,
            }
        });

        // The active parameter, its position, its help and the keys.
        let active_param = fill.active_param();
        let position = active_param.map(|_| {
            let text = format!("{}/{}", fill.active() + 1, fill.params().len());
            let wide = measure(UiFont::Chrome, &text).ceil();
            Line {
                text,
                x: inner_x + inner_width - text_padding - wide,
                y: cursor + row_padding,
                max_width: wide,
            }
        });
        let param = active_param.map(|param| Line {
            text: param.name.clone(),
            x: inner_x + text_padding,
            y: cursor + row_padding,
            max_width: (text_width - position.as_ref().map_or(0.0, |p| p.max_width + padding))
                .max(0.0),
        });
        if active_param.is_some() {
            cursor += row_height;
        }
        let help = active_param
            .map(|param| param.description.split_whitespace().collect::<Vec<_>>())
            .filter(|words| !words.is_empty())
            .map(|words| {
                let helped = Line {
                    text: words.join(" "),
                    x: inner_x + text_padding,
                    y: cursor - row_padding,
                    max_width: text_width,
                };
                cursor += hint_line;
                helped
            });
        cursor += padding;
        let keys = Line {
            text: keys.to_owned(),
            x: inner_x + text_padding,
            y: cursor,
            max_width: text_width,
        };
        cursor += hint_line + padding;

        Self {
            rect: Rect {
                x,
                y,
                width,
                height: cursor - y,
            },
            title,
            description,
            command,
            runs,
            chips,
            stops,
            selection,
            caret,
            composition,
            param,
            position,
            help,
            keys,
        }
    }

    /// What is under the pixel (`x`, `y`): a value, the rest of the box, or `None`
    /// outside of it.
    pub fn hit(&self, x: f32, y: f32) -> Option<PopupHit> {
        if !self.rect.contains(x, y) {
            return None;
        }
        let Some(chip) = self.chips.iter().find(|chip| chip.rect.contains(x, y)) else {
            return Some(PopupHit::Box);
        };
        // The boundary of the character closest to the pixel.
        let offset = self
            .stops
            .iter()
            .find(|stop| stop.rect.contains(x, y))
            .map(|stop| {
                if x < stop.rect.x + stop.rect.width / 2.0 {
                    stop.before
                } else {
                    stop.after
                }
            });
        Some(PopupHit::Value {
            param: chip.param,
            offset,
        })
    }

    /// Where the input method places its candidate window: the start of the composition
    /// while there is one, so the window stays put while typing, else the text cursor.
    pub fn ime_area(&self) -> Rect {
        match self.composition {
            Some(line) => Rect {
                x: line.x,
                ..self.caret
            },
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
