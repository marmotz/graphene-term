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
mod tests {
    use super::*;
    use crate::snippets::{Origin, Param, Snippet};
    use winit::keyboard::{Key, ModifiersState, NamedKey};

    fn snippet(command: &str, params: &[(&str, &str, &str)]) -> Snippet {
        Snippet {
            name: "Checkout".into(),
            command: command.into(),
            description: "Switch\nbranch".into(),
            tags: Vec::new(),
            author: None,
            url: None,
            mail: None,
            updated: None,
            params: params
                .iter()
                .map(|(name, default, help)| Param {
                    name: (*name).into(),
                    default: (*default).into(),
                    description: (*help).into(),
                })
                .collect(),
            origin: Origin::Global,
        }
    }

    fn fill() -> SnippetFill {
        SnippetFill::new(&snippet(
            "git checkout {{branch}} && git pull {{remote}}",
            &[
                ("branch", "main", "Branch to switch to"),
                ("remote", "", ""),
            ],
        ))
    }

    const METRICS: UiMetrics = UiMetrics {
        line_height: 18.0,
        scale: 1.0,
    };
    const WINDOW: fn() -> Rect = || Rect::from_size(1000, 600);

    /// Every character is 8 pixels wide, a line is 16 pixels high.
    fn laid_out(fill: &SnippetFill, composition: Option<&str>, window: Rect) -> SnippetPopupLayout {
        SnippetPopupLayout::new(
            fill,
            PopupText {
                composition,
                keys: "keys",
            },
            window,
            METRICS,
            LineHeights {
                mono: 16.0,
                hint: 14.0,
            },
            |_, text| text.chars().count() as f32 * 8.0,
        )
    }

    fn text_of(layout: &SnippetPopupLayout) -> Vec<String> {
        layout.runs.iter().map(|run| run.text.clone()).collect()
    }

    fn press(fill: &mut SnippetFill, key: NamedKey) {
        fill.key(&Key::Named(key), None, ModifiersState::empty());
    }

    fn type_text(fill: &mut SnippetFill, text: &str) {
        fill.key(
            &Key::Character(text.into()),
            Some(text),
            ModifiersState::empty(),
        );
    }

    #[test]
    fn layout_is_centered_wider_than_the_palette_and_stacked() {
        let fill = fill();
        let layout = laid_out(&fill, None, WINDOW());
        assert_eq!(layout.rect.width, 760.0);
        assert_eq!(layout.rect.x, 120.0);
        assert_eq!(layout.rect.y, 90.0);
        assert_eq!(layout.title.text, "Checkout");
        let description = layout.description.as_ref().unwrap();
        assert_eq!(description.text, "Switch branch");
        assert!(layout.title.y < description.y);
        assert!(description.y < layout.command.y);
        let param = layout.param.as_ref().unwrap();
        assert_eq!(param.text, "branch");
        assert!(layout.command.y + layout.command.height <= param.y);
        let position = layout.position.as_ref().unwrap();
        assert_eq!(position.text, "1/2");
        assert_eq!(position.y, param.y);
        assert!(position.x > param.x + param.max_width - 1.0);
        let help = layout.help.as_ref().unwrap();
        assert_eq!(help.text, "Branch to switch to");
        assert!(param.y < help.y);
        assert!(help.y < layout.keys.y);
        assert_eq!(layout.keys.text, "keys");
        // Everything is inside the box, the keys above its bottom edge.
        let bottom = layout.rect.y + layout.rect.height;
        assert!(layout.keys.y + 14.0 < bottom);
        for line in [&layout.title, param, help, &layout.keys] {
            assert!(layout.rect.contains(line.x, line.y), "{}", line.text);
        }
        assert!(layout.rect.contains(layout.command.x, layout.command.y));
    }

    #[test]
    fn the_command_is_drawn_in_place_with_its_values_apart() {
        let fill = fill();
        let layout = laid_out(&fill, None, WINDOW());
        assert_eq!(
            text_of(&layout),
            ["git checkout ", "main", " && git pull ", "{{remote}}"]
        );
        let styles: Vec<RunStyle> = layout.runs.iter().map(|run| run.style).collect();
        assert_eq!(styles[0], RunStyle::Plain);
        assert_eq!(
            styles[1],
            RunStyle::Value {
                active: true,
                placeholder: false,
                selected: true
            }
        );
        assert_eq!(
            styles[3],
            RunStyle::Value {
                active: false,
                placeholder: true,
                selected: false
            }
        );
        // The values are one after the other on the same line, 8 pixels per character.
        let first = &layout.runs[0];
        assert_eq!(first.x, layout.command.x + 12.0);
        assert_eq!(layout.runs[1].x, first.x + 13.0 * 8.0);
        assert!(layout.runs.iter().all(|run| run.y == first.y));
        assert_eq!(layout.chips.len(), 2);
        assert!(layout.chips[0].active && !layout.chips[1].active);
        assert_eq!(layout.chips[0].rect.x, layout.runs[1].x);
        assert_eq!(layout.chips[0].rect.width, 32.0);
        assert_eq!(
            layout.chips[1].rect.width, 80.0,
            "the name of a required value"
        );
    }

    #[test]
    fn a_text_is_allowed_the_full_width_of_its_cells_on_a_fractional_grid() {
        // Cells of 8.6 pixels: the positions rounded to the pixel must not cut a text.
        let fill = fill();
        let layout = SnippetPopupLayout::new(
            &fill,
            PopupText {
                composition: None,
                keys: "keys",
            },
            WINDOW(),
            METRICS,
            LineHeights {
                mono: 16.0,
                hint: 14.0,
            },
            |_, text| text.chars().count() as f32 * 8.6,
        );
        for run in &layout.runs {
            let needed = run.text.chars().count() as f32 * 8.6;
            assert!(
                run.max_width >= needed,
                "{:?} needs {needed}, has {}",
                run.text,
                run.max_width
            );
        }
    }

    #[test]
    fn an_emptied_optional_value_keeps_one_blank_cell_to_click_and_type_in() {
        let mut fill = SnippetFill::new(&snippet("a {{x}} b", &[("x", "v", "")]));
        press(&mut fill, NamedKey::Backspace);
        let layout = laid_out(&fill, None, WINDOW());
        assert_eq!(text_of(&layout), ["a ", " ", " b"]);
        assert_eq!(layout.chips[0].rect.width, 8.0);
        assert_eq!(layout.caret.x, layout.chips[0].rect.x);
        assert!(layout.selection.is_empty());
    }

    #[test]
    fn a_required_value_shows_its_name_until_typed() {
        let mut fill = SnippetFill::new(&snippet("ssh {{host}}", &[("host", "", "")]));
        let layout = laid_out(&fill, None, WINDOW());
        assert_eq!(text_of(&layout), ["ssh ", "{{host}}"]);
        assert_eq!(
            layout.runs[1].style,
            RunStyle::Value {
                active: true,
                placeholder: true,
                selected: false
            }
        );
        assert_eq!(layout.caret.x, layout.runs[1].x, "the caret is before it");
        type_text(&mut fill, "db");
        let layout = laid_out(&fill, None, WINDOW());
        assert_eq!(text_of(&layout), ["ssh ", "db"]);
        assert_eq!(layout.caret.x, layout.runs[1].x + 16.0);
    }

    #[test]
    fn the_caret_follows_the_edited_value_and_the_selection_covers_it() {
        let mut fill = fill();
        let layout = laid_out(&fill, None, WINDOW());
        let value = layout.runs[1].clone();
        assert_eq!(layout.selection, vec![layout.chips[0].rect]);
        assert_eq!(layout.caret.x, value.x + 32.0, "after the selected default");
        assert_eq!(layout.caret.y, value.y);
        assert_eq!(layout.caret.height, 16.0);

        press(&mut fill, NamedKey::ArrowLeft);
        let layout = laid_out(&fill, None, WINDOW());
        assert!(layout.selection.is_empty());
        assert_eq!(layout.caret.x, value.x, "at the start");
        press(&mut fill, NamedKey::ArrowRight);
        let layout = laid_out(&fill, None, WINDOW());
        assert_eq!(layout.caret.x, value.x + 8.0, "one character in");

        fill.focus(1);
        let layout = laid_out(&fill, None, WINDOW());
        assert!(layout.chips[1].active);
        assert_eq!(layout.caret.x, layout.runs[3].x);
    }

    #[test]
    fn a_name_used_twice_is_active_on_both_and_the_caret_on_the_first() {
        let fill = SnippetFill::new(&snippet("a {{x}} b {{x}}", &[("x", "v", "")]));
        let layout = laid_out(&fill, None, WINDOW());
        assert_eq!(layout.chips.len(), 2);
        assert!(layout.chips.iter().all(|chip| chip.active));
        assert_eq!(layout.selection.len(), 2);
        assert_eq!(layout.caret.x, layout.chips[0].rect.x + 8.0);
    }

    #[test]
    fn a_partial_selection_covers_its_cells_in_each_occurrence() {
        let mut fill = SnippetFill::new(&snippet("a {{x}} b {{x}}", &[("x", "main", "")]));
        press(&mut fill, NamedKey::End);
        press(&mut fill, NamedKey::ArrowLeft);
        for _ in 0..2 {
            fill.key(
                &Key::Named(NamedKey::ArrowLeft),
                None,
                ModifiersState::SHIFT,
            );
        }
        let layout = laid_out(&fill, None, WINDOW());
        assert_eq!(
            text_of(&layout),
            ["a ", "m", "ai", "n", " b ", "m", "ai", "n"]
        );
        let selected: Vec<bool> = layout
            .runs
            .iter()
            .map(|run| matches!(run.style, RunStyle::Value { selected: true, .. }))
            .collect();
        assert_eq!(
            selected,
            [false, false, true, false, false, false, true, false]
        );
        // One tag per occurrence, the selection on two of its cells.
        assert_eq!(layout.chips.len(), 2);
        assert_eq!(layout.selection.len(), 2);
        for (selection, chip) in layout.selection.iter().zip(&layout.chips) {
            assert_eq!(chip.rect.width, 32.0);
            assert_eq!(selection.x, chip.rect.x + 8.0);
            assert_eq!(selection.width, 16.0);
            assert_eq!(selection.y, chip.rect.y);
        }
        assert_eq!(layout.caret.x, layout.chips[0].rect.x + 8.0);

        // A composed text replaces the selection only.
        let composing = laid_out(&fill, Some("日"), WINDOW());
        assert_eq!(composing.runs[1].text, "m日n");
        assert!(composing.selection.is_empty());
        assert_eq!(composing.caret.x, composing.runs[1].x + 3.0 * 8.0);
    }

    #[test]
    fn a_long_command_wraps_by_columns_and_keeps_its_line_breaks() {
        // Inside the box 760 - 40 - 24 = 696 pixels: 87 columns.
        let long = "x".repeat(100);
        let fill = SnippetFill::new(&snippet(
            &format!("{long}\nend {{{{p}}}}"),
            &[("p", "v", "")],
        ));
        let layout = laid_out(&fill, None, WINDOW());
        let lines: Vec<(f32, usize)> = layout
            .runs
            .iter()
            .filter(|run| run.style == RunStyle::Plain)
            .map(|run| (run.y, run.text.chars().count()))
            .collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].1, 87);
        assert_eq!(lines[1].1, 13, "the rest goes on the next line");
        assert!(lines[0].0 < lines[1].0 && lines[1].0 < lines[2].0);
        assert_eq!(layout.command.height, 3.0 * 16.0 + 8.0);
        // The value is on the third line.
        assert_eq!(layout.chips[0].rect.y, lines[2].0);
    }

    #[test]
    fn wide_characters_take_two_columns() {
        // 87 columns: 43 wide characters fill a line, the 44th goes on the next one.
        let wide = "日".repeat(44);
        let fill = SnippetFill::new(&snippet(&wide, &[]));
        let layout = laid_out(&fill, None, WINDOW());
        assert_eq!(layout.runs.len(), 2);
        assert_eq!(layout.runs[0].text.chars().count(), 43);
        assert_eq!(layout.runs[1].text.chars().count(), 1);
    }

    #[test]
    fn a_value_cut_by_the_wrapping_has_a_tag_on_each_line() {
        let fill = SnippetFill::new(&snippet(
            &format!("{} {{{{p}}}}", "x".repeat(83)),
            &[("p", "abcdefgh", "")],
        ));
        let layout = laid_out(&fill, None, WINDOW());
        let tags: Vec<&Chip> = layout.chips.iter().collect();
        assert_eq!(tags.len(), 2);
        assert!(tags[0].rect.y < tags[1].rect.y);
        assert_eq!(tags[0].param, tags[1].param);
        assert_eq!(layout.selection.len(), 2, "both parts are selected");
    }

    #[test]
    fn many_lines_scroll_to_keep_the_active_value_shown() {
        let command = (0..12)
            .map(|i| format!("line{i} {{{{p{i}}}}}"))
            .collect::<Vec<_>>()
            .join("\n");
        let mut fill = SnippetFill::new(&snippet(&command, &[]));
        let layout = laid_out(&fill, None, Rect::from_size(1000, 900));
        assert_eq!(layout.command.height, 8.0 * 16.0 + 8.0);
        assert!(layout.runs[0].text.starts_with("line0"));
        assert!(layout.runs.iter().all(|run| !run.text.starts_with("line9")));
        fill.focus(11);
        let layout = laid_out(&fill, None, Rect::from_size(1000, 900));
        assert!(
            layout.runs[0].text.starts_with("line4"),
            "{:?}",
            text_of(&layout)
        );
        assert_eq!(layout.chips.len(), 8);
        assert!(layout.chips.last().unwrap().active);
        assert_eq!(layout.caret.y, layout.chips.last().unwrap().rect.y);
        let bottom = layout.command.y + layout.command.height;
        assert!(layout.caret.y + layout.caret.height <= bottom);
    }

    #[test]
    fn a_click_finds_a_value_or_the_box() {
        let fill = fill();
        let layout = laid_out(&fill, None, WINDOW());
        let second = layout.chips[1].rect;
        assert_eq!(
            layout.hit(second.x + 1.0, second.y + 1.0),
            Some(PopupHit::Value {
                param: 1,
                offset: Some(0)
            })
        );
        let first = layout.chips[0].rect;
        assert_eq!(
            layout.hit(first.x + 1.0, first.y + 1.0),
            Some(PopupHit::Value {
                param: 0,
                offset: Some(0)
            })
        );
        assert_eq!(
            layout.hit(layout.rect.x + 1.0, layout.rect.y + 1.0),
            Some(PopupHit::Box)
        );
        assert_eq!(layout.hit(10.0, 10.0), None);
    }

    #[test]
    fn a_click_in_a_value_gives_the_closest_boundary() {
        let fill = SnippetFill::new(&snippet("run {{p}} {{q}}", &[("p", "aé", "")]));
        let layout = laid_out(&fill, None, WINDOW());
        let offset = |x, rect: Rect| match layout.hit(x, rect.y + 1.0) {
            Some(PopupHit::Value { offset, .. }) => offset,
            other => panic!("{other:?}"),
        };
        let value = layout.chips[0].rect;
        let cell = value.width / 2.0;
        assert_eq!(offset(value.x + 1.0, value), Some(0));
        assert_eq!(offset(value.x + cell - 1.0, value), Some(1));
        assert_eq!(offset(value.x + value.width - 1.0, value), Some(3));
        // The name shown in a required value stands for its empty text.
        let missing = layout.chips[1].rect;
        assert_eq!(offset(missing.x + missing.width - 1.0, missing), Some(0));
        // No offset in the value a text is composed in.
        let composing = laid_out(&fill, Some("x"), WINDOW());
        let value = composing.chips[0].rect;
        assert_eq!(
            composing.hit(value.x + 1.0, value.y + 1.0),
            Some(PopupHit::Value {
                param: 0,
                offset: None
            })
        );
    }

    #[test]
    fn composition_is_shown_at_the_caret() {
        let mut fill = fill();
        press(&mut fill, NamedKey::ArrowLeft);
        let plain = laid_out(&fill, None, WINDOW());
        assert_eq!(plain.composition, None);
        assert_eq!(plain.ime_area(), plain.caret);
        let composing = laid_out(&fill, Some("ab"), WINDOW());
        let line = composing.composition.expect("composition line");
        let value = &composing.runs[1];
        assert_eq!(value.text, "abmain", "spliced at the caret");
        assert_eq!(line.x, value.x);
        assert_eq!(line.width, 16.0);
        assert_eq!(composing.caret.x, value.x + 16.0, "after the composition");
        assert_eq!(composing.ime_area().x, line.x);
        assert_eq!(laid_out(&fill, Some(""), WINDOW()).composition, None);

        // Over a selected default, it replaces it.
        let selected = laid_out(&self::fill(), Some("日"), WINDOW());
        assert_eq!(selected.runs[1].text, "日");
        assert!(selected.selection.is_empty());
    }

    #[test]
    fn a_narrow_window_keeps_the_margins() {
        let layout = laid_out(&fill(), None, Rect::from_size(300, 600));
        assert_eq!(layout.rect.width, 268.0);
        assert!(layout.command.width > 0.0);
        assert!(!layout.runs.is_empty());
    }

    #[test]
    fn a_snippet_without_help_has_no_help_line() {
        let fill = SnippetFill::new(&snippet("a {{x}}", &[]));
        let layout = laid_out(&fill, None, WINDOW());
        assert_eq!(layout.help, None);
        assert_eq!(layout.param.as_ref().unwrap().text, "x");
        assert_eq!(layout.position.as_ref().unwrap().text, "1/1");
    }

    #[test]
    fn the_variables_stand_out_on_every_built_in_theme() {
        use crate::theme::{BUILT_IN, HIDDEN};
        use std::path::Path;
        fn contrast(a: Rgb, b: Rgb) -> f64 {
            fn luminance(color: Rgb) -> f64 {
                let channel = |value: u8| {
                    let c = f64::from(value) / 255.0;
                    if c <= 0.039_28 {
                        c / 12.92
                    } else {
                        ((c + 0.055) / 1.055).powf(2.4)
                    }
                };
                0.2126 * channel(color.r) + 0.7152 * channel(color.g) + 0.0722 * channel(color.b)
            }
            let (a, b) = (luminance(a), luminance(b));
            (a.max(b) + 0.05) / (a.min(b) + 0.05)
        }
        for (name, text) in BUILT_IN.iter().chain(HIDDEN) {
            let (palette, _) = crate::theme::parse(text, &Palette::blank(), Path::new(name));
            let ui = palette.ui;
            let colors = PopupColors::of(&palette);
            // The values read on their tag; some themes draw the tag in the very color of
            // the terminal, where the accent alone sets them apart from the text.
            let value = contrast(ui.palette_match, ui.palette_selection_background);
            assert!(value >= 3.0, "theme {name}: value on its tag {value:.2}");
            assert_ne!(
                ui.palette_match, colors.text,
                "theme {name}: values and text share a color"
            );
            let hint = contrast(ui.tab_inactive_text, ui.palette_selection_background);
            assert!(
                hint >= 1.5,
                "theme {name}: placeholder on its tag {hint:.2}"
            );
            // Selected, a value is drawn as the terminal draws selected text.
            let selected = contrast(colors.selected_text, colors.selection);
            assert!(
                selected >= 1.5,
                "theme {name}: selected value {selected:.2}"
            );
        }
    }
}
