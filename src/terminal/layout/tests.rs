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
            let smaller = GridLayout::new(Rect::from_size(width - 1, height - 1), cell, padding);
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
    // An odd leftover keeps the origin on whole pixels.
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
fn never_smaller_than_minimum() {
    let l = GridLayout::new(Rect::from_size(0, 0), CELL, 8.0);
    assert_eq!((l.columns, l.lines), (MIN_COLUMNS, MIN_SCREEN_LINES));
    // The origin stays at the padding.
    assert_eq!(l.origin, (8.0, 8.0));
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
    // The two halves of a cell.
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

const ALL_BUTTONS: BarButtons = BarButtons {
    stop_watch: false,
    rerun: false,
    copy_command: true,
    copy_output: true,
    menu: true,
    before_checkbox: false,
};

/// The hit of the middle of grid column `column` on the first row of a card, a header
/// bar offering `buttons`.
fn bar_hit(column: usize, buttons: BarButtons) -> Hit {
    let layout = layout();
    let mut view = plain(2);
    view[0].source = RowSource::Bar(BlockId(0));
    let (x, y) = (layout.cell_x(column) + 5.0, layout.content_top() + 5.0);
    layout.with_button(layout.hit(x, y, &view), x, |_| buttons)
}

#[test]
fn the_buttons_of_a_header_bar_take_three_columns_each_from_the_right() {
    let button = |column, buttons| match bar_hit(column, buttons) {
        Hit::Button {
            button,
            row: 0,
            block: BlockId(0),
        } => Some(button),
        Hit::Cell { .. } => None,
        hit => panic!("{hit:?}"),
    };
    assert_eq!(button(79, ALL_BUTTONS), Some(BarButton::Menu));
    assert_eq!(button(77, ALL_BUTTONS), Some(BarButton::Menu));
    assert_eq!(button(76, ALL_BUTTONS), Some(BarButton::CopyOutput));
    assert_eq!(button(73, ALL_BUTTONS), Some(BarButton::CopyCommand));
    assert_eq!(button(71, ALL_BUTTONS), Some(BarButton::CopyCommand));
    assert_eq!(button(70, ALL_BUTTONS), None);
    let with_rerun = BarButtons {
        rerun: true,
        ..ALL_BUTTONS
    };
    assert_eq!(button(70, with_rerun), Some(BarButton::Rerun));
    assert_eq!(button(68, with_rerun), Some(BarButton::Rerun));
    assert_eq!(button(67, with_rerun), None);
    // Without output to copy, the command button moves up to the menu.
    // Left of a checkbox, the buttons move by its three columns.
    let left_of_checkbox = BarButtons {
        before_checkbox: true,
        ..ALL_BUTTONS
    };
    assert_eq!(button(79, left_of_checkbox), None);
    assert_eq!(button(76, left_of_checkbox), Some(BarButton::Menu));
    let running = BarButtons {
        copy_output: false,
        ..ALL_BUTTONS
    };
    assert_eq!(button(76, running), Some(BarButton::CopyCommand));
    assert_eq!(button(73, running), None);
    assert_eq!(button(79, BarButtons::default()), None);
}

#[test]
fn only_a_header_bar_has_buttons() {
    let layout = layout();
    let view = plain(2);
    let x = layout.cell_x(79) + 5.0;
    let hit = layout.hit(x, layout.content_top() + 5.0, &view);
    assert_eq!(layout.with_button(hit, x, |_| ALL_BUTTONS), hit);
    // Right of the grid, the controls of the card keep their press.
    let x = layout.card_right() - 1.0;
    let hit = bar_hit(80, ALL_BUTTONS);
    assert!(!matches!(hit, Hit::Button { .. }), "{hit:?} at {x}");
}

#[test]
fn only_a_cell_of_a_header_line_names_its_block() {
    let id = BlockId(3);
    let cell = |source| Hit::Cell {
        column: 0,
        row: 0,
        side: Side::Left,
        source,
        line: Line(0),
        block: Some(id),
    };
    assert_eq!(cell(RowSource::Bar(id)).header_block(), Some(id));
    assert_eq!(cell(RowSource::Header(id)).header_block(), None);
    assert_eq!(cell(RowSource::Live).header_block(), None);
    let button = Hit::Button {
        row: 0,
        block: id,
        button: BarButton::Menu,
    };
    for hit in [button, Hit::Margin { row: 0 }, Hit::Chevron { row: 0 }] {
        assert_eq!(hit.header_block(), None, "{hit:?}");
    }
}

#[test]
fn a_checkbox_takes_three_columns_of_its_row() {
    let layout = layout();
    let mut view = plain(2);
    view[0].block = Some(BlockId(0));
    let hit = |column: usize, checkbox: Option<usize>| {
        let (x, y) = (layout.cell_x(column) + 5.0, layout.content_top() + 5.0);
        layout.with_checkbox(layout.hit(x, y, &view), x, |_| checkbox)
    };
    let checkbox = Hit::Checkbox {
        row: 0,
        block: BlockId(0),
    };
    assert_eq!(hit(10, Some(10)), checkbox);
    assert_eq!(hit(12, Some(10)), checkbox);
    assert!(matches!(hit(9, Some(10)), Hit::Cell { .. }));
    assert!(matches!(hit(13, Some(10)), Hit::Cell { .. }));
    assert!(matches!(hit(10, None), Hit::Cell { .. }));
    assert_eq!(checkbox.header_block(), None);
}

#[test]
fn the_stop_button_of_a_watch_stays_rightmost_when_the_others_show() {
    let watched = BarButtons {
        stop_watch: true,
        ..ALL_BUTTONS
    };
    for buttons in [
        watched,
        BarButtons {
            stop_watch: true,
            ..BarButtons::default()
        },
    ] {
        assert!(matches!(
            bar_hit(79, buttons),
            Hit::Button {
                button: BarButton::StopWatch,
                ..
            }
        ));
    }
    assert!(matches!(
        bar_hit(76, watched),
        Hit::Button {
            button: BarButton::Menu,
            ..
        }
    ));
}
