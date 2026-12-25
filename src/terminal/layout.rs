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
mod tests {
    use super::*;
    use crate::timeline::BlockId;
    use crate::timeline::view::RowSource;
    use alacritty_terminal::index::Line;

    const CELL: CellSize = CellSize {
        width: 10.0,
        height: 20.0,
    };

    /// 80 columns and 20 lines with 8 px of padding on each side: 5 px of margin, 5 px
    /// of card padding left of the grid and 39 px right of it (the 12 px bookmark icon
    /// and chevron, between card paddings).
    const WIDTH: u32 = 865;
    const HEIGHT: u32 = 416;

    fn layout() -> GridLayout {
        GridLayout::new(Rect::from_size(WIDTH, HEIGHT), CELL, 8.0)
    }

    #[test]
    fn an_exact_grid_starts_at_the_corner_whatever_the_room() {
        let rect = Rect {
            x: 30.0,
            y: 50.0,
            width: 95.0,
            height: 45.0,
        };
        let layout = GridLayout::exact(rect, CELL, 9, 2);
        assert_eq!((layout.cell_x(0), layout.content_top()), (30.0, 50.0));
        assert_eq!((layout.columns, layout.lines), (9, 2));
        assert_eq!(layout.grid_right(), 120.0);
        // Never under the minimum of a terminal.
        let layout = GridLayout::exact(rect, CELL, 1, 1);
        assert_eq!((layout.columns, layout.lines), (MIN_COLUMNS, 1));
    }

    #[test]
    fn rect_size_is_the_smallest_rect_holding_the_grid() {
        assert_eq!(GridLayout::rect_size(80, 20, CELL, 8.0), (WIDTH, HEIGHT));
        for (cell, padding) in [
            (CELL, 8.0),
            (
                CellSize {
                    width: 8.4,
                    height: 17.3,
                },
                6.0,
            ),
            (
                CellSize {
                    width: 13.7,
                    height: 29.05,
                },
                0.0,
            ),
        ] {
            for (columns, lines) in [(80, 24), (120, 36), (211, 57)] {
                let (width, height) = GridLayout::rect_size(columns, lines, cell, padding);
                let fits = GridLayout::new(Rect::from_size(width, height), cell, padding);
                assert_eq!((fits.columns, fits.lines), (columns, lines));
                let smaller =
                    GridLayout::new(Rect::from_size(width - 1, height - 1), cell, padding);
                assert_eq!((smaller.columns, smaller.lines), (columns - 1, lines - 1));
            }
        }
    }

    fn row(top: u32, gap_before: bool, block: Option<u64>) -> ViewRow {
        ViewRow {
            source: RowSource::Live,
            block: block.map(BlockId),
            line: Line(0),
            hidden: 0,
            top,
            gap_before,
        }
    }

    /// Rows of a view without gaps.
    fn plain(rows: u32) -> Vec<ViewRow> {
        (0..rows).map(|i| row(2 * i, false, None)).collect()
    }

    /// Block 0's output on rows 0-1, then block 1 (prompt and output) after a gap, with
    /// one leftover half-line at the top: tops 1, 3, 6, 8.
    fn gapped() -> Vec<ViewRow> {
        vec![
            row(1, false, Some(0)),
            row(3, false, Some(0)),
            row(6, true, Some(1)),
            row(8, false, Some(1)),
        ]
    }

    #[test]
    fn computes_grid_from_pixels() {
        let l = layout();
        assert_eq!((l.columns, l.lines), (80, 20));
        assert_eq!(
            (l.margin, l.card_pad, l.chevron_width, l.card_pad_right),
            (5.0, 5.0, 12.0, 39.0)
        );
    }

    #[test]
    fn margin_and_card_paddings_are_always_reserved() {
        // One pixel less loses a column.
        assert_eq!(
            GridLayout::new(Rect::from_size(WIDTH - 1, HEIGHT), CELL, 8.0).columns,
            79
        );
        // Without padding, the card paddings are still reserved: 5 + 5 + 800 + 39.
        let l = GridLayout::new(Rect::from_size(849, HEIGHT), CELL, 0.0);
        assert_eq!((l.card_right(), l.columns), (849.0, 80));
        assert_eq!(
            GridLayout::new(Rect::from_size(848, HEIGHT), CELL, 0.0).columns,
            79
        );
    }

    #[test]
    fn partial_cells_are_dropped() {
        let l = GridLayout::new(Rect::from_size(873, 435), CELL, 8.0);
        assert_eq!((l.columns, l.lines), (80, 20));
    }

    #[test]
    fn exact_fit_has_the_padding_as_origin() {
        assert_eq!(layout().origin, (8.0, 8.0));
    }

    #[test]
    fn leftover_pixels_are_split_evenly_on_both_axes() {
        // 8 px left over horizontally and 18 px vertically: half on each side.
        let l = GridLayout::new(Rect::from_size(WIDTH + 8, HEIGHT + 18), CELL, 8.0);
        assert_eq!((l.columns, l.lines), (80, 20));
        assert_eq!(l.origin, (12.0, 17.0));
        assert_eq!((l.content_left(), l.content_top()), (12.0, 17.0));
        assert_eq!(l.grid_left(), 22.0);
        assert_eq!(l.row_top(0), 17.0);
        // The leftover right of the right padding and below the last row matches the
        // leftover past the padding on the other side.
        let right = (WIDTH + 8) as f32 - l.card_right() - l.padding;
        assert_eq!(right, l.origin.0 - l.padding);
        let bottom = (HEIGHT + 18) as f32 - l.row_top(2 * l.lines as u32);
        assert_eq!(bottom, l.content_top());
    }

    #[test]
    fn odd_leftover_keeps_the_origin_on_whole_pixels() {
        let l = GridLayout::new(Rect::from_size(WIDTH + 9, HEIGHT + 19), CELL, 8.0);
        assert_eq!(l.origin, (12.0, 17.0));
    }

    #[test]
    fn leftover_moves_point_at_hit_and_overflow() {
        let l = GridLayout::new(Rect::from_size(WIDTH + 8, HEIGHT + 18), CELL, 8.0);
        let view = plain(20);
        assert_eq!(l.point_at(22.0, 17.0, &view), (0, 0, Side::Left));
        assert_eq!(l.point_at(61.9, 76.9, &view), (3, 2, Side::Right));
        assert_eq!(l.hit(21.9, 17.0, &view), Hit::Margin { row: 0 });
        assert_eq!(l.vertical_overflow(16.9, &view), -1);
        assert_eq!(l.vertical_overflow(17.0, &view), 0);
        assert_eq!(l.vertical_overflow(416.9, &view), 0);
        assert_eq!(l.vertical_overflow(417.0, &view), 1);
    }

    #[test]
    fn below_minimum_size_the_origin_is_the_padding() {
        let l = GridLayout::new(Rect::from_size(0, 0), CELL, 8.0);
        assert_eq!(l.origin, (8.0, 8.0));
    }

    #[test]
    fn never_smaller_than_minimum() {
        let l = GridLayout::new(Rect::from_size(0, 0), CELL, 8.0);
        assert_eq!((l.columns, l.lines), (MIN_COLUMNS, MIN_SCREEN_LINES));
    }

    #[test]
    fn grid_left_includes_origin_margin_and_card_padding() {
        let l = layout();
        assert_eq!(l.grid_left(), 18.0);
        assert_eq!(l.grid_right(), 818.0);
        assert_eq!(l.cell_x(3), 48.0);
    }

    #[test]
    fn row_top_counts_half_lines() {
        let l = layout();
        assert_eq!(l.row_top(0), 8.0);
        assert_eq!(l.row_top(1), 18.0);
        assert_eq!(l.row_top(4), 48.0);
    }

    #[test]
    fn point_at_maps_pixels_to_cells() {
        let l = layout();
        let view = plain(20);
        assert_eq!(l.point_at(18.0, 8.0, &view), (0, 0, Side::Left));
        assert_eq!(l.point_at(48.0, 48.0, &view), (3, 2, Side::Left));
        assert_eq!(l.point_at(57.9, 67.9, &view), (3, 2, Side::Right));
    }

    #[test]
    fn point_at_splits_cells_in_halves() {
        let l = layout();
        let view = plain(20);
        assert_eq!(l.point_at(22.9, 10.0, &view).2, Side::Left);
        assert_eq!(l.point_at(23.0, 10.0, &view).2, Side::Right);
    }

    #[test]
    fn point_at_clamps_to_grid() {
        let l = layout();
        let view = plain(20);
        // The margin and the left padding clamp to the first column.
        assert_eq!(l.point_at(0.0, 0.0, &view), (0, 0, Side::Left));
        assert_eq!(l.point_at(12.0, 8.0, &view), (0, 0, Side::Left));
        assert_eq!(l.point_at(-50.0, -50.0, &view), (0, 0, Side::Left));
        assert_eq!(l.point_at(10_000.0, 10_000.0, &view), (79, 19, Side::Right));
        assert_eq!(l.point_at(815.0, 410.0, &view), (79, 19, Side::Right));
    }

    #[test]
    fn point_at_follows_the_view_rows() {
        let l = layout();
        let view = gapped();
        // The leftover half-line at the top clamps to the first row.
        assert_eq!(l.point_at(18.0, 10.0, &view).1, 0);
        assert_eq!(l.point_at(18.0, 18.0, &view).1, 0);
        assert_eq!(l.point_at(18.0, 37.9, &view).1, 0);
        assert_eq!(l.point_at(18.0, 38.0, &view).1, 1);
        // The gap (pixels 58..68) maps to the row below it.
        assert_eq!(l.point_at(18.0, 60.0, &view).1, 2);
        assert_eq!(l.point_at(18.0, 68.0, &view).1, 2);
        assert_eq!(l.point_at(18.0, 88.0, &view).1, 3);
        assert_eq!(l.point_at(18.0, 10_000.0, &view).1, 3);
    }

    /// The cell hit on view row `row` of `view`.
    fn cell(column: usize, row: usize, side: Side, view: &[ViewRow]) -> Hit {
        Hit::Cell {
            column,
            row,
            side,
            source: view[row].source,
            line: view[row].line,
            block: view[row].block,
        }
    }

    #[test]
    fn hit_tells_the_margin_from_the_grid() {
        let l = layout();
        let view = plain(20);
        assert_eq!(l.hit(0.0, 8.0, &view), Hit::Margin { row: 0 });
        assert_eq!(l.hit(8.0, 48.0, &view), Hit::Margin { row: 2 });
        assert_eq!(l.hit(17.9, 407.9, &view), Hit::Margin { row: 19 });
        assert_eq!(l.hit(18.0, 8.0, &view), cell(0, 0, Side::Left, &view));
        assert_eq!(l.hit(57.9, 67.9, &view), cell(3, 2, Side::Right, &view));
    }

    #[test]
    fn hit_cell_carries_the_row_source_line_and_block() {
        let l = layout();
        let mut view = gapped();
        view[1].source = RowSource::Output(BlockId(0));
        view[1].line = Line(7);
        assert_eq!(
            l.hit(100.0, 40.0, &view),
            Hit::Cell {
                column: 8,
                row: 1,
                side: Side::Left,
                source: RowSource::Output(BlockId(0)),
                line: Line(7),
                block: Some(BlockId(0)),
            }
        );
    }

    #[test]
    fn hit_below_the_last_row_is_blank() {
        let l = layout();
        // The gapped view ends at pixel row 108: blank below, except the margin, which
        // maps to the last row as a margin click selects its block.
        let view = gapped();
        assert_eq!(l.hit(100.0, 107.9, &view), cell(8, 3, Side::Left, &view));
        assert_eq!(l.hit(100.0, 108.0, &view), Hit::Blank);
        assert_eq!(
            l.hit(0.0, 300.0, &view),
            Hit::Margin {
                row: view.len() - 1
            }
        );
        // The bottom padding of a full view.
        assert_eq!(l.hit(100.0, 408.0, &plain(20)), Hit::Blank);
        // An empty view is blank everywhere.
        assert_eq!(l.hit(100.0, 8.0, &[]), Hit::Blank);
    }

    #[test]
    fn hit_on_a_view_with_gaps() {
        let l = layout();
        let view = gapped();
        // Gap between the cards: pixels 58..68.
        assert_eq!(l.hit(100.0, 58.0, &view), Hit::Gap);
        assert_eq!(l.hit(100.0, 67.9, &view), Hit::Gap);
        assert_eq!(l.hit(0.0, 60.0, &view), Hit::Gap);
        assert_eq!(l.hit(5.0, 70.0, &view), Hit::Margin { row: 2 });
        assert_eq!(l.hit(100.0, 68.0, &view), cell(8, 2, Side::Left, &view));
        assert_eq!(l.hit(100.0, 57.9, &view), cell(8, 1, Side::Left, &view));
    }

    #[test]
    fn hit_on_the_chevron_padding() {
        let l = layout();
        let view = gapped();
        // Right card padding: x 818..857: the bookmark icon up to 835, then the chevron. Block 0's first row at y 18..38, block 1's at
        // y 68..88.
        assert_eq!(l.hit(846.0, 78.0, &view), Hit::Chevron { row: 2 });
        assert_eq!(l.hit(835.0, 68.0, &view), Hit::Chevron { row: 2 });
        assert_eq!(l.hit(856.9, 87.9, &view), Hit::Chevron { row: 2 });
        assert_eq!(l.hit(846.0, 28.0, &view), Hit::Chevron { row: 0 });
        assert_eq!(l.hit(818.0, 68.0, &view), Hit::Bookmark { row: 2 });
        assert_eq!(l.hit(834.9, 78.0, &view), Hit::Bookmark { row: 2 });
        // Right of the card, on the grid, or in the gap above the card.
        assert!(matches!(
            l.hit(858.0, 78.0, &view),
            Hit::Cell { row: 2, .. }
        ));
        assert!(matches!(
            l.hit(815.0, 78.0, &view),
            Hit::Cell { row: 2, .. }
        ));
        assert_eq!(l.hit(846.0, 64.0, &view), Hit::Gap);
        // No chevron on rows outside blocks, nor on a card's other rows.
        assert!(matches!(
            l.hit(846.0, 18.0, &plain(20)),
            Hit::Cell { row: 0, .. }
        ));
        assert!(matches!(
            l.hit(846.0, 48.0, &view),
            Hit::Cell { row: 1, .. }
        ));
    }

    #[test]
    fn vertical_overflow_counts_lines_outside_the_view() {
        let l = layout();
        let view = plain(20);
        // View spans pixel rows 8..408.
        assert_eq!(l.vertical_overflow(8.0, &view), 0);
        assert_eq!(l.vertical_overflow(407.9, &view), 0);
        assert_eq!(l.vertical_overflow(7.9, &view), -1);
        assert_eq!(l.vertical_overflow(-12.0, &view), -1);
        assert_eq!(l.vertical_overflow(-12.1, &view), -2);
        assert_eq!(l.vertical_overflow(408.0, &view), 1);
        assert_eq!(l.vertical_overflow(427.9, &view), 1);
        assert_eq!(l.vertical_overflow(428.0, &view), 2);
        // With a leftover half-line at the top: the view spans 18..108.
        let view = gapped();
        assert_eq!(l.vertical_overflow(17.9, &view), -1);
        assert_eq!(l.vertical_overflow(18.0, &view), 0);
        assert_eq!(l.vertical_overflow(107.9, &view), 0);
        assert_eq!(l.vertical_overflow(108.0, &view), 1);
    }

    /// The layout of `layout()` moved to a rect at (300, 200) of a larger window.
    fn offset() -> GridLayout {
        GridLayout::new(
            Rect {
                x: 300.0,
                y: 200.0,
                width: WIDTH as f32,
                height: HEIGHT as f32,
            },
            CELL,
            8.0,
        )
    }

    #[test]
    fn full_window_rect_keeps_the_window_origin() {
        let l = layout();
        assert_eq!(l.rect, Rect::from_size(WIDTH, HEIGHT));
        assert_eq!((l.content_left(), l.content_top()), (8.0, 8.0));
    }

    #[test]
    fn offset_rect_moves_the_grid_origin() {
        let l = offset();
        // Same cell count: only the origin moves.
        assert_eq!((l.columns, l.lines), (80, 20));
        assert_eq!((l.content_left(), l.content_top()), (308.0, 208.0));
        assert_eq!(l.grid_left(), 318.0);
        assert_eq!(l.grid_right(), 1118.0);
        assert_eq!(l.cell_x(3), 348.0);
        assert_eq!(l.row_top(4), 248.0);
    }

    #[test]
    fn offset_rect_moves_point_at_hit_and_overflow() {
        let l = offset();
        let view = plain(20);
        assert_eq!(l.point_at(318.0, 208.0, &view), (0, 0, Side::Left));
        assert_eq!(l.point_at(357.9, 267.9, &view), (3, 2, Side::Right));
        // Left of the rect clamps to the first cell.
        assert_eq!(l.point_at(0.0, 0.0, &view), (0, 0, Side::Left));
        assert_eq!(l.hit(300.0, 248.0, &view), Hit::Margin { row: 2 });
        assert_eq!(l.hit(318.0, 208.0, &view), cell(0, 0, Side::Left, &view));
        assert_eq!(l.vertical_overflow(207.9, &view), -1);
        assert_eq!(l.vertical_overflow(208.0, &view), 0);
        assert_eq!(l.vertical_overflow(607.9, &view), 0);
        assert_eq!(l.vertical_overflow(608.0, &view), 1);
    }

    #[test]
    fn point_at_is_the_inverse_of_the_cell_origin() {
        let view = plain(20);
        let leftover = GridLayout::new(Rect::from_size(WIDTH + 7, HEIGHT + 13), CELL, 8.0);
        for l in [layout(), offset(), leftover] {
            for column in [0, 1, 40, 79] {
                for row in [0, 7, 19] {
                    let (x, y) = (l.cell_x(column), l.row_top(view[row].top));
                    assert_eq!(l.point_at(x, y, &view), (column, row, Side::Left));
                    let (x, y) = (x + CELL.width - 0.1, y + CELL.height - 0.1);
                    assert_eq!(l.point_at(x, y, &view), (column, row, Side::Right));
                }
            }
        }
    }

    #[test]
    fn contains_excludes_the_right_and_bottom_edges() {
        let l = offset();
        assert!(l.contains(300.0, 200.0));
        assert!(l.contains(1164.9, 615.9));
        assert!(!l.contains(299.9, 300.0));
        assert!(!l.contains(400.0, 199.9));
        assert!(!l.contains(1165.0, 300.0));
        assert!(!l.contains(400.0, 616.0));
    }

    #[test]
    fn window_size_matches_grid() {
        let ws = layout().window_size();
        assert_eq!(
            (ws.num_cols, ws.num_lines, ws.cell_width, ws.cell_height),
            (80, 20, 10, 20)
        );
    }

    #[test]
    fn a_card_button_takes_the_chevron_column_of_its_row() {
        let l = layout();
        assert!(l.over_card_button(l.chevron_left(), l.row_top(2), 2));
        assert!(l.over_card_button(l.card_right() - 0.1, l.row_top(4) - 0.1, 2));
        assert!(!l.over_card_button(l.chevron_left() - 0.1, l.row_top(2), 2));
        assert!(!l.over_card_button(l.card_right(), l.row_top(2), 2));
        assert!(!l.over_card_button(l.chevron_left(), l.row_top(4), 2));
    }
}
