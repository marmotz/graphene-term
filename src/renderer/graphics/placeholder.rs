//! Image anchoring with kitty's Unicode placeholders.
//!
//! An image on screen is a rectangle of cells holding [`PLACEHOLDER`]: the image id in
//! the foreground color (low 24 bits, most significant byte in a third diacritic), the
//! placement id in the underline color, and the cell's row and column in the image as
//! diacritics. `Term` then scrolls, erases, keeps in history and clears these cells like
//! text, and the renderer draws the image over them.

use std::collections::BTreeSet;

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::Term;
use alacritty_terminal::term::cell::Cell;
use alacritty_terminal::vte::ansi::{Color, Handler as _, Rgb};

use super::diacritics::DIACRITICS;

/// Character of the cells covered by an image.
pub const PLACEHOLDER: char = '\u{10EEEE}';

/// Largest row or column a diacritic can encode, plus one: an image is clipped to that
/// many rows and columns.
pub const MAX_CELLS: u32 = DIACRITICS.len() as u32;

/// Number encoded by the diacritic `c`, `None` when `c` is not one.
pub fn diacritic_value(c: char) -> Option<u32> {
    DIACRITICS.binary_search(&c).ok().map(|index| index as u32)
}

/// One cell of an image, as decoded from its placeholder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ImageCell {
    pub image: u32,
    /// 0 when the cell names no placement.
    pub placement: u32,
    /// Row of the image shown by the cell.
    pub row: u32,
    /// Column of the image shown by the cell.
    pub col: u32,
}

/// What one placeholder cell says by itself, before the missing row and column are
/// inferred from its left neighbour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Raw {
    image_low: u32,
    placement: u32,
    row: Option<u32>,
    col: Option<u32>,
    image_high: Option<u32>,
}

/// 24-bit number carried by a color: an RGB color, or a 256-color index.
fn color_number(color: Color) -> Option<u32> {
    match color {
        Color::Spec(Rgb { r, g, b }) => Some(u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b)),
        Color::Indexed(index) => Some(u32::from(index)),
        Color::Named(_) => None,
    }
}

fn color_of(number: u32) -> Color {
    Color::Spec(Rgb {
        r: (number >> 16) as u8,
        g: (number >> 8) as u8,
        b: number as u8,
    })
}

fn raw(cell: &Cell) -> Option<Raw> {
    if cell.c != PLACEHOLDER {
        return None;
    }
    let image_low = color_number(cell.fg)?;
    let placement = cell.underline_color().and_then(color_number).unwrap_or(0);
    let mut numbers = cell
        .zerowidth()
        .unwrap_or_default()
        .iter()
        .map(|&c| diacritic_value(c));
    let mut next = || numbers.next().flatten();
    let row = next();
    let col = row.and(next());
    let image_high = col.and(next());
    Some(Raw {
        image_low,
        placement,
        row,
        col,
        image_high,
    })
}

/// Image cells of a row of cells, `None` for the cells that are not placeholders. A
/// missing row, column or id high byte is inferred from the left neighbour when it
/// shows the same image and placement (column + 1), as the protocol allows; else they
/// are 0.
pub fn row_cells<'a>(cells: impl IntoIterator<Item = &'a Cell>) -> Vec<Option<ImageCell>> {
    let mut out: Vec<Option<ImageCell>> = Vec::new();
    for cell in cells {
        let decoded = raw(cell).map(|raw| {
            let left = out.last().copied().flatten().filter(|left| {
                left.image & 0x00ff_ffff == raw.image_low
                    && left.placement == raw.placement
                    && raw.row.is_none_or(|row| row == left.row)
                    && raw.image_high.is_none_or(|high| high == left.image >> 24)
            });
            let row = raw.row.or(left.map(|left| left.row)).unwrap_or(0);
            let col = raw.col.or(left.map(|left| left.col + 1)).unwrap_or(0);
            let high = raw
                .image_high
                .or(left.map(|left| left.image >> 24))
                .unwrap_or(0);
            ImageCell {
                image: high << 24 | raw.image_low,
                placement: raw.placement,
                row,
                col,
            }
        });
        out.push(decoded);
    }
    out
}

/// Image and placement of a placeholder cell, without inference from its neighbours.
fn cell_ids(cell: &Cell) -> Option<(u32, u32)> {
    raw(cell).map(|raw| {
        (
            raw.image_high.unwrap_or(0) << 24 | raw.image_low,
            raw.placement,
        )
    })
}

/// Where [`place`] leaves the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorMove {
    /// Where it was (kitty `C=1`), on the same text when the image scrolled the screen.
    Keep,
    /// After the image's last column, on its last row (kitty).
    After,
    /// On the line below the image, at its first column (sixel).
    Below,
}

/// Writes placement `placement` of image `image`, `cols` x `rows` cells, at the cursor
/// of `term`: the rows go down from the cursor line (scrolling at the bottom of the
/// scroll region like printed text), and each is clipped at the right edge, never
/// wrapped. The cursor template is restored, and the cursor left as `cursor` says.
pub fn place<L: EventListener>(
    term: &mut Term<L>,
    image: u32,
    placement: u32,
    cols: u32,
    rows: u32,
    cursor: CursorMove,
) {
    let cols = cols.min(MAX_CELLS);
    let rows = rows.min(MAX_CELLS);
    if cols == 0 || rows == 0 {
        return;
    }
    let saved = term.grid().cursor.clone();
    let start = saved.point.column;
    let fit = (cols as usize).min(term.columns().saturating_sub(start.0)) as u32;

    let mut template = Cell {
        fg: color_of(image & 0x00ff_ffff),
        ..Cell::default()
    };
    if placement != 0 {
        template.set_underline_color(Some(color_of(placement)));
    }
    term.grid_mut().cursor.template = template;

    let high = DIACRITICS[(image >> 24) as usize];
    let mut scrolled = 0;
    for row in 0..rows {
        if row > 0 {
            scrolled += linefeed(term);
        }
        go_to_column(term, start);
        for col in 0..fit {
            term.input(PLACEHOLDER);
            term.input(DIACRITICS[row as usize]);
            term.input(DIACRITICS[col as usize]);
            term.input(high);
        }
    }

    term.grid_mut().cursor.template = saved.template.clone();
    match cursor {
        CursorMove::Keep => {
            let line = saved.point.line - scrolled as i32;
            let grid = term.grid_mut();
            grid.cursor.point.line = line.max(Line(0));
            grid.cursor.point.column = start;
            grid.cursor.input_needs_wrap = saved.input_needs_wrap;
        }
        CursorMove::After => {
            let column = start.0 + cols as usize;
            let last = term.columns() - 1;
            let grid = term.grid_mut();
            grid.cursor.point.column = Column(column.min(last));
            grid.cursor.input_needs_wrap = column > last;
        }
        CursorMove::Below => {
            linefeed(term);
            go_to_column(term, start);
        }
    }
}

/// Moves the cursor one line down, scrolling at the bottom of the scroll region.
/// Returns 1 when the screen scrolled, 0 when the cursor moved.
fn linefeed<L: EventListener>(term: &mut Term<L>) -> u32 {
    let before = term.grid().cursor.point.line;
    term.linefeed();
    u32::from(term.grid().cursor.point.line == before)
}

fn go_to_column<L: EventListener>(term: &mut Term<L>, column: Column) {
    let grid = term.grid_mut();
    grid.cursor.point.column = column;
    grid.cursor.input_needs_wrap = false;
}

/// Blanks the placeholder cells of `image` (of its placement `placement` only when
/// given) on the screen and in the history of `term`. Returns how many were blanked.
pub fn erase<L>(term: &mut Term<L>, image: u32, placement: Option<u32>) -> usize {
    let grid = term.grid_mut();
    let top = grid.topmost_line();
    let bottom = grid.bottommost_line();
    let columns = grid.columns();
    let mut erased = 0;
    let mut line = top;
    while line <= bottom {
        let row = &mut grid[line];
        for column in 0..columns {
            let cell = &mut row[Column(column)];
            let matches = cell_ids(cell).is_some_and(|(id, place)| {
                id == image && placement.is_none_or(|placement| placement == place)
            });
            if matches {
                *cell = Cell::default();
                erased += 1;
            }
        }
        line += 1;
    }
    erased
}

/// Image and placement ids of the placeholder cells of the screen (not the history)
/// at the points `select` accepts.
pub fn on_screen<L>(term: &Term<L>, mut select: impl FnMut(Point) -> bool) -> BTreeSet<(u32, u32)> {
    let grid = term.grid();
    let mut ids = BTreeSet::new();
    for line in 0..grid.screen_lines() as i32 {
        for (column, cell) in row_cells(&grid[Line(line)]).into_iter().enumerate() {
            if let Some(cell) = cell
                && select(Point::new(Line(line), Column(column)))
            {
                ids.insert((cell.image, cell.placement));
            }
        }
    }
    ids
}

#[cfg(test)]
mod tests;
