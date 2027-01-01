//! Geometry: conversion between pixel sizes and terminal grid dimensions.

use alacritty_terminal::event::WindowSize;
use alacritty_terminal::index::{Line, Side};
use alacritty_terminal::term::{MIN_COLUMNS, MIN_SCREEN_LINES};

use crate::timeline::BlockId;
use crate::timeline::view::{RowSource, ViewRow};

/// Size of a single character cell, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CellSize {
    pub width: f32,
    pub height: f32,
}

/// A rectangle of the window, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    /// The whole surface of the given physical size, from the window corner.
    pub fn from_size(width: u32, height: u32) -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: width as f32,
            height: height as f32,
        }
    }

    /// Whether the physical pixel (`x`, `y`) lies in the rectangle (right and bottom
    /// edges excluded).
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }
}

/// Placement of the terminal grid inside a pane rectangle of the window.
///
/// The rectangle holds, from the left: the padding, the margin (status stripe of the
/// command block cards), the card padding, the grid, the right card padding (wider: it
/// holds the bookmark icon and the fold chevron on the card's first row), then the right padding. All of it
/// is always reserved, so a block never reflows the grid.
///
/// Vertically, rows are placed by the view in half-lines ([`ViewRow::top`]): a gap of
/// half a line separates two cards.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridLayout {
    /// Rectangle of the window the grid is laid out in.
    pub rect: Rect,
    pub cell: CellSize,
    /// Minimum inner padding around the content, in physical pixels.
    pub padding: f32,
    /// Offset of the content's top-left corner from the rectangle's corner, in physical
    /// pixels: the padding plus half of the pixels left over by the whole cells, on each
    /// axis, so the content is centred in the rectangle.
    pub origin: (f32, f32),
    /// Width of the margin left of the cards, in physical pixels: half a cell.
    pub margin: f32,
    /// Horizontal padding inside a card left of the grid: half a cell.
    pub card_pad: f32,
    /// Width of the fold chevron, drawn in the right card padding of a card's first row.
    pub chevron_width: f32,
    /// Width of the bookmark icon, drawn left of the chevron.
    pub bookmark_width: f32,
    /// Horizontal padding inside a card right of the grid: the bookmark icon and the
    /// chevron, with the card padding around each.
    pub card_pad_right: f32,
    pub columns: usize,
    pub lines: usize,
}

/// Widths reserved around the grid of a [`GridLayout`], from the cell size.
struct Chrome {
    margin: f32,
    card_pad: f32,
    chevron_width: f32,
    bookmark_width: f32,
    card_pad_right: f32,
}

impl Chrome {
    fn new(cell: CellSize) -> Self {
        let card_pad = (cell.width / 2.0).round();
        let chevron_width = (cell.height * 0.6).round();
        Self {
            margin: (cell.width / 2.0).round(),
            card_pad,
            chevron_width,
            bookmark_width: chevron_width,
            card_pad_right: 3.0 * card_pad + 2.0 * chevron_width,
        }
    }
}

/// Columns each button of a header bar takes.
pub const BUTTON_COLUMNS: usize = 3;

/// A button of the header bar of the hovered block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarButton {
    /// Stops the watch, on the card of the watched block.
    StopWatch,
    Rerun,
    CopyCommand,
    CopyOutput,
    Menu,
}

/// The buttons a header bar offers, drawn in this order up to the right end of the grid.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BarButtons {
    /// The rightmost one, always shown while its block is watched.
    pub stop_watch: bool,
    pub rerun: bool,
    pub copy_command: bool,
    pub copy_output: bool,
    pub menu: bool,
    /// A checkbox keeps the right end of the bar: the buttons stand left of it.
    pub before_checkbox: bool,
}

impl BarButtons {
    /// The buttons offered, from the rightmost one.
    pub fn right_to_left(self) -> impl Iterator<Item = BarButton> {
        [
            (self.stop_watch, BarButton::StopWatch),
            (self.menu, BarButton::Menu),
            (self.copy_output, BarButton::CopyOutput),
            (self.copy_command, BarButton::CopyCommand),
            (self.rerun, BarButton::Rerun),
        ]
        .into_iter()
        .filter_map(|(offered, button)| offered.then_some(button))
    }
}

/// What lies under a pixel of the window. `row` is a view row index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// Left of the grid (margin, left card padding or left padding).
    Margin { row: usize },
    /// In the right card padding of view row `row`, the first row of its card: where its
    /// fold chevron is drawn.
    Chevron { row: usize },
    /// Left of the chevron in the right card padding of a card's first row: where its
    /// bookmark icon is drawn.
    Bookmark { row: usize },
    /// On a button of the header bar of block `block`, on view row `row`.
    Button {
        row: usize,
        block: BlockId,
        button: BarButton,
    },
    /// On the checkbox selecting block `block`, on view row `row`, the first row of its
    /// card.
    Checkbox { row: usize, block: BlockId },
    /// In the gap between two cards.
    Gap,
    /// Below the last view row, right of the margin: the blank space under the cards, or
    /// the bottom padding.
    Blank,
    /// A grid cell, with the half of the cell the pixel falls in, and what the view row
    /// shows: its source, the line in that source and its block (`None` on the
    /// alternate screen).
    Cell {
        column: usize,
        row: usize,
        side: Side,
        source: RowSource,
        line: Line,
        block: Option<BlockId>,
    },
}

impl Hit {
    /// Block of the header line under a hit, its buttons, chevron and bookmark aside.
    pub fn header_block(&self) -> Option<BlockId> {
        match *self {
            Self::Cell {
                source: RowSource::Bar(block),
                ..
            } => Some(block),
            _ => None,
        }
    }
}

/// Where a pixel row falls in the view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RowAt {
    Row(usize),
    Gap(usize),
}

impl GridLayout {
    /// Computes how many cells fit in the rectangle `rect` of the window, keeping at
    /// least `padding` around the content, and centres the content in the rectangle
    /// with the pixels left over by the whole cells.
    pub fn new(rect: Rect, cell: CellSize, padding: f32) -> Self {
        let Chrome {
            margin,
            card_pad,
            chevron_width,
            bookmark_width,
            card_pad_right,
        } = Chrome::new(cell);
        let horizontal = rect.width - 2.0 * padding - margin - card_pad - card_pad_right;
        let vertical = rect.height - 2.0 * padding;
        let columns = ((horizontal.max(0.0) / cell.width).floor() as usize).max(MIN_COLUMNS);
        let lines = ((vertical.max(0.0) / cell.height).floor() as usize).max(MIN_SCREEN_LINES);
        // Half of the leftover, on whole pixels so glyphs stay crisp. Below the minimum
        // grid size, nothing is left over.
        let half_leftover = |room: f32, cells: usize, size: f32| {
            ((room - cells as f32 * size).max(0.0) / 2.0).floor()
        };
        Self {
            rect,
            cell,
            padding,
            origin: (
                padding + half_leftover(horizontal, columns, cell.width),
                padding + half_leftover(vertical, lines, cell.height),
            ),
            margin,
            card_pad,
            chevron_width,
            bookmark_width,
            card_pad_right,
            columns,
            lines,
        }
    }

    /// The grid of `columns` x `lines` cells filling `rect` from its corner, without
    /// padding nor margins: that of a tmux pane, whose size is not ours.
    pub fn exact(rect: Rect, cell: CellSize, columns: usize, lines: usize) -> Self {
        Self {
            rect,
            cell,
            padding: 0.0,
            origin: (0.0, 0.0),
            margin: 0.0,
            card_pad: 0.0,
            chevron_width: 0.0,
            bookmark_width: 0.0,
            card_pad_right: 0.0,
            columns: columns.max(MIN_COLUMNS),
            lines: lines.max(MIN_SCREEN_LINES),
        }
    }

    /// Smallest rectangle size, in whole physical pixels, in which [`GridLayout::new`]
    /// lays out `columns` x `lines` cells: the inverse of `new`. Below the minimum grid
    /// size, `new` still lays out the minimum.
    pub fn rect_size(columns: usize, lines: usize, cell: CellSize, padding: f32) -> (u32, u32) {
        let chrome = Chrome::new(cell);
        let width = columns as f32 * cell.width
            + 2.0 * padding
            + chrome.margin
            + chrome.card_pad
            + chrome.card_pad_right;
        let height = lines as f32 * cell.height + 2.0 * padding;
        (width.ceil() as u32, height.ceil() as u32)
    }

    /// Left pixel edge of the content: the rectangle's left edge plus the horizontal
    /// origin (padding and half of the leftover pixels).
    pub fn content_left(&self) -> f32 {
        self.rect.x + self.origin.0
    }

    /// Top pixel edge of the content: the rectangle's top edge plus the vertical origin
    /// (padding and half of the leftover pixels).
    pub fn content_top(&self) -> f32 {
        self.rect.y + self.origin.1
    }

    /// Whether the physical pixel (`x`, `y`) lies in the layout's rectangle.
    pub fn contains(&self, x: f32, y: f32) -> bool {
        self.rect.contains(x, y)
    }

    /// Left pixel edge of the grid.
    pub fn grid_left(&self) -> f32 {
        self.content_left() + self.margin + self.card_pad
    }

    /// Right pixel edge of the grid.
    pub fn grid_right(&self) -> f32 {
        self.grid_left() + self.columns as f32 * self.cell.width
    }

    /// Right pixel edge of the cards: the grid's right edge plus the right card padding.
    pub fn card_right(&self) -> f32 {
        self.grid_right() + self.card_pad_right
    }

    /// Left pixel edge of the chevron's zone in the right card padding: the chevron
    /// with the card padding on each side.
    pub fn chevron_left(&self) -> f32 {
        self.card_right() - 2.0 * self.card_pad - self.chevron_width
    }

    /// Whether the pixel (`x`, `y`) is over the button drawn in the right card padding
    /// of the row placed `top` half-lines below the view top.
    pub fn over_card_button(&self, x: f32, y: f32, top: u32) -> bool {
        let top = self.row_top(top);
        (self.chevron_left()..self.card_right()).contains(&x)
            && (top..top + self.cell.height).contains(&y)
    }

    /// Left pixel edge of the button of a header bar with `from_right` buttons on its
    /// right.
    pub fn bar_button_left(&self, from_right: usize) -> f32 {
        self.grid_right() - ((from_right + 1) * BUTTON_COLUMNS) as f32 * self.cell.width
    }

    /// `hit` with the button of a header bar under the pixel column `x`: `buttons` are
    /// those of the block of the bar.
    pub fn with_button(
        &self,
        hit: Hit,
        x: f32,
        buttons: impl FnOnce(BlockId) -> BarButtons,
    ) -> Hit {
        let Hit::Cell {
            source: RowSource::Bar(block),
            row,
            ..
        } = hit
        else {
            return hit;
        };
        let buttons = buttons(block);
        let button = buttons.right_to_left().enumerate().find(|&(index, _)| {
            let left = self.bar_button_left(index + usize::from(buttons.before_checkbox));
            let width = BUTTON_COLUMNS as f32 * self.cell.width;
            (left..left + width).contains(&x)
        });
        match button {
            Some((_, button)) => Hit::Button { row, block, button },
            None => hit,
        }
    }

    /// `hit` with the checkbox under the pixel column `x`: `column` is the first grid
    /// column of the checkbox of a view row, `None` on a row without one. A checkbox
    /// takes the columns of a header bar button.
    pub fn with_checkbox(
        &self,
        hit: Hit,
        x: f32,
        column: impl FnOnce(usize) -> Option<usize>,
    ) -> Hit {
        let Hit::Cell {
            row,
            block: Some(block),
            ..
        } = hit
        else {
            return hit;
        };
        let over = column(row).is_some_and(|column| {
            let width = BUTTON_COLUMNS as f32 * self.cell.width;
            (self.cell_x(column)..self.cell_x(column) + width).contains(&x)
        });
        if over {
            Hit::Checkbox { row, block }
        } else {
            hit
        }
    }

    /// Left pixel edge of grid column `column`.
    pub fn cell_x(&self, column: usize) -> f32 {
        self.grid_left() + column as f32 * self.cell.width
    }

    /// Top pixel edge of a row placed `units` half-lines below the view top.
    pub fn row_top(&self, units: u32) -> f32 {
        self.content_top() + units as f32 * self.cell.height / 2.0
    }

    /// View row under the pixel row `y`, clamped to the view, or the gap above a row.
    fn row_at(&self, y: f32, view: &[ViewRow]) -> RowAt {
        let units = (y - self.content_top()) / (self.cell.height / 2.0);
        for (index, row) in view.iter().enumerate() {
            let top = row.top as f32;
            if units < top {
                return if index > 0 && row.gap_before && units >= top - 1.0 {
                    RowAt::Gap(index)
                } else {
                    RowAt::Row(index)
                };
            }
            if units < top + 2.0 {
                return RowAt::Row(index);
            }
        }
        RowAt::Row(view.len().saturating_sub(1))
    }

    /// Whether a card starts on view row `row`: a block row right below a row of another
    /// block, or the first view row.
    fn starts_card(view: &[ViewRow], row: usize) -> bool {
        let Some(block) = view[row].block else {
            return false;
        };
        row == 0 || view[row - 1].block != Some(block)
    }

    /// What lies under the physical pixel (`x`, `y`) of the view `view`: a fold chevron,
    /// a gap between cards, the blank space below the last row, the margin left of the
    /// grid, or a grid cell. Above the first row, the row is clamped to it; right of the
    /// grid, the column is clamped to the last one.
    pub fn hit(&self, x: f32, y: f32, view: &[ViewRow]) -> Hit {
        let at = self.row_at(y, view);
        if let RowAt::Gap(_) = at {
            return Hit::Gap;
        }
        if let RowAt::Row(row) = at
            && let Some(shown) = view.get(row)
        {
            let top = self.row_top(shown.top);
            let control = (self.grid_right()..self.card_right()).contains(&x)
                && (top..top + self.cell.height).contains(&y);
            if control && Self::starts_card(view, row) {
                return if x < self.chevron_left() {
                    Hit::Bookmark { row }
                } else {
                    Hit::Chevron { row }
                };
            }
        }
        match view.last() {
            Some(last) if y < self.row_top(last.top + 2) => {}
            // The margin below the cards still belongs to the last row's block.
            Some(_) if x < self.grid_left() => {
                return Hit::Margin {
                    row: view.len() - 1,
                };
            }
            _ => return Hit::Blank,
        }
        let (column, row, side) = self.point_at(x, y, view);
        if x < self.grid_left() {
            return Hit::Margin { row };
        }
        let shown = view[row];
        Hit::Cell {
            column,
            row,
            side,
            source: shown.source,
            line: shown.line,
            block: shown.block,
        }
    }

    /// View cell (column, view row) under the physical pixel (`x`, `y`), clamped to the
    /// grid, with the half of the cell the pixel falls in. A pixel in a gap maps to the
    /// row below it.
    pub fn point_at(&self, x: f32, y: f32, view: &[ViewRow]) -> (usize, usize, Side) {
        let column_pos = (x - self.grid_left()) / self.cell.width;
        let column = (column_pos.max(0.0) as usize).min(self.columns - 1);
        let row = match self.row_at(y, view) {
            RowAt::Row(row) | RowAt::Gap(row) => row,
        };
        let side = if column_pos - (column as f32) < 0.5 {
            Side::Left
        } else {
            Side::Right
        };
        (column, row, side)
    }

    /// Number of lines between the pixel row `y` and the rows of `view`: negative above,
    /// positive below, 0 inside.
    pub fn vertical_overflow(&self, y: f32, view: &[ViewRow]) -> i32 {
        let (Some(first), Some(last)) = (view.first(), view.last()) else {
            return 0;
        };
        let top = self.row_top(first.top);
        let bottom = self.row_top(last.top + 2);
        if y < top {
            -(((top - y) / self.cell.height).ceil() as i32)
        } else if y >= bottom {
            ((y - bottom) / self.cell.height).floor() as i32 + 1
        } else {
            0
        }
    }

    /// Size information expected by the PTY.
    pub fn window_size(&self) -> WindowSize {
        WindowSize {
            num_lines: self.lines as u16,
            num_cols: self.columns as u16,
            cell_width: self.cell.width.round() as u16,
            cell_height: self.cell.height.round() as u16,
        }
    }
}

#[cfg(test)]
mod tests;
