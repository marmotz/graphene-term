use super::*;
use crate::platform::clock::{LocalDate, LocalDateTime};
use crate::renderer::frame::HintBadge;
use crate::renderer::frame::{
    BakedBlock, BlockColors, Card, CardButton, CardButtons, Checkbox, CursorAnchor,
    ExplanationContent, ExplanationRow, Fold, FrameCell, FrameCursor, HeaderBar, RowDecoration,
    ScrollBar, StartTime,
};
use crate::renderer::rects::Shape;
use crate::terminal::layout::CellSize;
use crate::terminal::layout::{BarButton, BarButtons};
use crate::terminal::progress::{
    PROGRESS_TRACK_OPACITY, ProgressColors, ProgressState, ProgressView,
};
use crate::timeline::Status;
use crate::timeline::explanation::{Button, ButtonKind, CommandRow};
use crate::timeline::structured::Format;
use std::time::Duration;

const BG: Rgb = Rgb { r: 0, g: 0, b: 0 };
const FG: Rgb = Rgb {
    r: 255,
    g: 255,
    b: 255,
};
const RED: Rgb = Rgb { r: 255, g: 0, b: 0 };

fn cell(c: char) -> FrameCell {
    FrameCell {
        c,
        fg: FG,
        bg: BG,
        bold: false,
        italic: false,
        underline: false,
        strikeout: false,
        spacer: false,
        image: None,
    }
}

/// 10 x 20 px cells, no padding and no centring: the grid starts after the 5 px
/// margin and the 5 px card padding.
fn margin_layout() -> GridLayout {
    GridLayout {
        origin: (0.0, 0.0),
        ..GridLayout::new(
            Rect::from_size(100, 100),
            CellSize {
                width: 10.0,
                height: 20.0,
            },
            0.0,
        )
    }
}

/// Base size of the grid font of the tests.
const SIZE: GridSize = GridSize::new(10.0);

/// The scene of `frame`, its grid at the base size.
fn build_base(frame: &Frame, layout: &GridLayout, srgb_target: bool, ligatures: bool) -> Scene {
    build(
        frame,
        layout,
        SIZE.into(),
        srgb_target,
        ligatures,
        CursorPaint::Scene,
    )
}

/// Same cells, with the grid at the origin.
fn layout() -> GridLayout {
    GridLayout {
        margin: 0.0,
        card_pad: 0.0,
        ..margin_layout()
    }
}

const GREEN: Rgb = Rgb { r: 0, g: 255, b: 0 };
const YELLOW: Rgb = Rgb {
    r: 255,
    g: 255,
    b: 0,
};
const GREY: Rgb = Rgb {
    r: 128,
    g: 128,
    b: 128,
};
const CARD_TINT: Rgb = Rgb {
    r: 200,
    g: 210,
    b: 220,
};
/// The card color as drawn: the tint at the card opacity.
fn card_color(alpha: f32) -> [f32; 4] {
    let mut color = gpu_color(CARD_TINT, false);
    color[3] = alpha;
    color
}
const ACCENT: Rgb = Rgb {
    r: 0,
    g: 100,
    b: 255,
};
const PROGRESS_COLORS: ProgressColors = ProgressColors {
    normal: ACCENT,
    error: RED,
    paused: YELLOW,
    track: FG,
};

fn card(rows: std::ops::Range<usize>, status: Option<Status>) -> Card {
    Card {
        rows,
        clipped_top: false,
        bar: None,
        buttons: None,
        checkbox: None,
        status,
        chevron: None,
        bookmark: None,
        assistant: None,
        reconnect: None,
        fold_progress: 1.0,
        selected: false,
        status_bar_hovered: false,
        scroll: None,
        progress: None,
        host: None,
    }
}

fn frame(rows: Vec<Vec<FrameCell>>) -> Frame {
    Frame {
        badges: Vec::new(),
        decorations: vec![RowDecoration::default(); rows.len()],
        cards: Vec::new(),
        explanations: Vec::new(),
        row_tops: (0..rows.len() as u32).map(|row| 2 * row).collect(),
        block_colors: BlockColors {
            success: GREEN,
            failure: RED,
            running: YELLOW,
            dim: GREY,
            card_tint: CARD_TINT,
        },
        rows,
        cursor: None,
        ligature_break: None,
        anchor: None,
        background: BG,
        lang: crate::i18n::Lang::EnUs,
        images: Vec::new(),
        progress_colors: PROGRESS_COLORS,
        progress_thickness: 2.0,
        failure_dashes: false,
    }
}

fn image_cell(row: u32, col: u32) -> FrameCell {
    FrameCell {
        image: Some(ImageCell {
            image: 7,
            placement: 1,
            row,
            col,
        }),
        ..cell(' ')
    }
}

/// Image 7 placement 1: a 4 x 4 px image in a box of 2 x 2 cells (20 x 40 px).
fn with_image(mut frame: Frame) -> Frame {
    frame.images.push(FrameImage {
        image: 7,
        placement: 1,
        cols: 2,
        rows: 2,
        source: crate::renderer::graphics::SourceRect {
            x: 0,
            y: 0,
            width: 4,
            height: 4,
        },
        pixels: Pixels::new(4, 4, vec![0; 64]).unwrap(),
    });
    frame
}

fn quad_geometry(scene: &Scene) -> Vec<([f32; 2], [f32; 2], [f32; 4])> {
    scene
        .images
        .iter()
        .map(|quad| (quad.position, quad.size, quad.uv))
        .collect()
}

#[test]
fn image_is_fit_in_its_box_and_centered_one_quad_per_row() {
    let frame = with_image(frame(vec![
        vec![cell('a'), image_cell(0, 0), image_cell(0, 1)],
        vec![cell('b'), image_cell(1, 0), image_cell(1, 1)],
    ]));
    let scene = build_base(&frame, &layout(), false, false);
    // Scaled 5 times to 20 x 20 px, 10 px from the box top.
    assert_eq!(
        quad_geometry(&scene),
        vec![
            ([10.0, 10.0], [20.0, 10.0], [0.0, 0.0, 1.0, 0.5]),
            ([10.0, 20.0], [20.0, 10.0], [0.0, 0.5, 1.0, 1.0]),
        ]
    );
    // Image cells draw no glyph and no background.
    let drawn: Vec<char> = scene.glyphs.iter().map(|glyph| glyph.key.c).collect();
    assert_eq!(drawn, vec!['a', 'b']);
    assert!(scene.under.is_empty());
}

#[test]
fn a_cut_image_shows_the_part_of_its_cells() {
    // Only the second column of the first row, at the left edge.
    let frame = with_image(frame(vec![vec![image_cell(0, 1), cell('c')]]));
    let scene = build_base(&frame, &layout(), false, false);
    assert_eq!(
        quad_geometry(&scene),
        vec![([0.0, 10.0], [10.0, 10.0], [0.5, 0.0, 1.0, 0.5])]
    );
}

#[test]
fn image_cells_without_their_image_draw_nothing() {
    let scene = build_base(
        &frame(vec![vec![image_cell(0, 0), image_cell(0, 1)]]),
        &layout(),
        false,
        false,
    );
    assert!(scene.images.is_empty());
    assert!(scene.glyphs.is_empty());
}

#[test]
fn a_plain_frame_draws_its_glyphs_only() {
    // No cell background, no card without blocks, nothing over the text.
    let scene = build_base(
        &frame(vec![vec![cell('a'), cell('b')]; 3]),
        &margin_layout(),
        false,
        false,
    );
    assert!(scene.under.is_empty());
    assert!(scene.over.is_empty());
    assert!(scene.overlay_rects.is_empty());
    assert!(scene.overlay.is_empty());
    assert_eq!(scene.clear, [0.0, 0.0, 0.0, 1.0]);
}

#[test]
fn adjacent_backgrounds_are_merged() {
    let mut row = vec![cell('a'), cell('b'), cell('c')];
    row[1].bg = RED;
    row[2].bg = RED;
    let scene = build_base(&frame(vec![row]), &layout(), false, false);
    assert_eq!(scene.under.len(), 1);
    assert_eq!(scene.under[0].position, [10.0, 0.0]);
    assert_eq!(scene.under[0].size, [20.0, 20.0]);
}

/// (origin, character) of each glyph of `glyphs`.
fn placed(glyphs: &[GlyphInstance]) -> Vec<([f32; 2], char)> {
    glyphs.iter().map(|g| (g.origin, g.key.c)).collect()
}

#[test]
fn rows_are_placed_at_their_view_offset() {
    let mut f = frame(vec![vec![cell('a')], vec![cell('b')], vec![cell('c')]]);
    // One leftover half-line at the top, a gap before the last row.
    f.row_tops = vec![1, 3, 6];
    f.rows[2][0].bg = RED;
    f.cursor = Some(FrameCursor {
        column: 0,
        line: 2,
        shape: CursorShape::Beam,
        color: RED,
    });
    let scene = build_base(&f, &layout(), false, false);
    assert_eq!(
        placed(&scene.glyphs),
        vec![([0.0, 10.0], 'a'), ([0.0, 30.0], 'b'), ([0.0, 60.0], 'c')]
    );
    assert_eq!(scene.under[0].position, [0.0, 60.0]);
    assert_eq!(scene.over[0].position, [0.0, 60.0]);
}

#[test]
fn glyphs_are_anchored_at_their_cell_origin_with_style() {
    let mut row = vec![cell('a'), cell('b')];
    row[1].fg = RED;
    row[1].bold = true;
    row[1].italic = true;
    let scene = build_base(&frame(vec![vec![cell('x')], row]), &layout(), false, false);
    assert_eq!(
        placed(&scene.glyphs),
        vec![([0.0, 0.0], 'x'), ([0.0, 20.0], 'a'), ([10.0, 20.0], 'b')]
    );
    let b = scene.glyphs[2];
    assert_eq!(b.key, GlyphKey::grid('b', SIZE, true, true));
    assert_eq!(b.color, [1.0, 0.0, 0.0, 1.0]);
}

#[test]
fn spaces_draw_no_glyph() {
    let mut row = vec![cell('a'), cell(' '), cell(' '), cell('b')];
    row[1].fg = RED;
    row[2].bg = RED;
    let scene = build_base(&frame(vec![row]), &layout(), false, false);
    assert_eq!(
        placed(&scene.glyphs),
        vec![([0.0, 0.0], 'a'), ([30.0, 0.0], 'b')]
    );
}

#[test]
fn wide_char_is_drawn_once_and_keeps_the_next_cell_aligned() {
    let mut row = vec![cell('日'), cell(' '), cell('c')];
    row[1].spacer = true;
    let scene = build_base(&frame(vec![row]), &layout(), false, false);
    assert_eq!(
        placed(&scene.glyphs),
        vec![([0.0, 0.0], '日'), ([20.0, 0.0], 'c')]
    );
}

#[test]
fn underline_and_beam_cursor_go_over_text() {
    let mut row = vec![cell('a'), cell('b')];
    row[0].underline = true;
    let mut f = frame(vec![row]);
    f.cursor = Some(FrameCursor {
        column: 1,
        line: 0,
        shape: CursorShape::Beam,
        color: RED,
    });
    let scene = build_base(&f, &layout(), false, false);
    assert_eq!(scene.over.len(), 2);
    assert_eq!(scene.over[1].position, [10.0, 0.0]);
}

fn paint(frame: &Frame, cursor_paint: CursorPaint) -> Scene {
    build(frame, &layout(), SIZE.into(), false, false, cursor_paint)
}

#[test]
fn an_effect_takes_the_cursor_rect_over() {
    let mut f = frame(vec![row("ab")]);
    let effect = CursorPaint::Effect { block_opacity: 1.0 };
    let bare = paint(&f, effect).over;
    f.cursor = Some(FrameCursor {
        column: 0,
        line: 0,
        shape: CursorShape::Beam,
        color: RED,
    });
    assert_eq!(paint(&f, CursorPaint::Scene).over.len(), bare.len() + 1);
    assert_eq!(paint(&f, effect).over, bare);
}

#[test]
fn a_faded_block_goes_back_to_the_cell_colors() {
    let mut f = with_block_cursor("ab", 0);
    f.anchor = Some(CursorAnchor {
        line: 0,
        column: 0,
        block: Some(BakedBlock {
            color: f.rows[0][0].bg,
            text: f.rows[0][0].fg,
            fg: FG,
            bg: f.background,
        }),
        shape: CursorShape::Block,
    });
    let at = |block_opacity| paint(&f, CursorPaint::Effect { block_opacity });
    let shown = at(1.0);
    assert_eq!(shown.under.len(), 1);
    assert_eq!(shown.under, paint(&f, CursorPaint::Scene).under);
    let gone = at(0.0);
    assert!(gone.under.is_empty());
    assert_eq!(gone.glyphs[0].color, gpu_color(FG, false));
    assert_ne!(at(0.5).under[0].color, shown.under[0].color);
}

#[test]
fn hint_badges_are_drawn_over_the_cells_and_the_margin() {
    let mut f = frame(vec![vec![cell('a')]]);
    f.badges = vec![HintBadge {
        row: 0,
        column: -1,
        text: vec![('s', FG)],
        background: RED,
    }];
    let layout = layout();
    let scene = build_base(&f, &layout, false, false);
    // This layout has no margin: the badge is pushed back inside the pane.
    let x = (layout.cell_x(0) - layout.cell.width).max(layout.rect.x);
    assert_eq!(scene.overlay_rects[0].position, [x, layout.row_top(0)]);
    assert_eq!(placed(&scene.overlay), [([x, layout.row_top(0)], 's')]);
    assert_eq!(placed(&scene.glyphs), [([0.0, 0.0], 'a')]);
}

#[test]
fn grid_is_drawn_at_the_pane_size() {
    let large = GridSize::new(20.0);
    let pane = GridLayout {
        cell: CellSize {
            width: 20.0,
            height: 40.0,
        },
        ..layout()
    };
    // Room after the content for the hidden-rows summary, drawn in the grid font.
    let mut f = frame(vec![row("a->b c          ")]);
    f.decorations = vec![RowDecoration {
        summary: Some(1),
        ..RowDecoration::default()
    }];
    for ligatures in [false, true] {
        let paint = CursorPaint::Scene;
        let scene = build(&f, &pane, large.into(), false, ligatures, paint);
        assert!(!scene.glyphs.is_empty());
        assert!(
            scene
                .glyphs
                .iter()
                .all(|glyph| glyph.key.font.size == large)
        );
        assert!(scene.runs.iter().all(|run| run.font.size == large));
        assert_eq!(scene.runs.is_empty(), !ligatures);
    }
}

/// (position, size, color, radius, shape) of a rect.
type Drawn = ([f32; 2], [f32; 2], [f32; 4], f32, u32);

fn shapes(rects: &[RectInstance]) -> Vec<Drawn> {
    rects
        .iter()
        .map(|r| (r.position, r.size, r.color, r.radius, r.shape))
        .collect()
}

#[test]
fn card_background_and_status_stripe_below_the_cells() {
    let mut f = frame(vec![vec![cell('a')]; 5]);
    // A gap before the second card: rows at half-lines 0, 2 | 5, 7, 9.
    f.row_tops = vec![0, 2, 5, 7, 9];
    f.rows[3][0].bg = RED;
    f.cards = vec![
        card(0..2, Some(Status::Success)),
        card(2..5, Some(Status::Failure(2))),
    ];
    let l = margin_layout();
    let scene = build_base(&f, &l, false, false);
    let rgb = |c: Rgb| gpu_color(c, false);
    // Cards from the margin edge (5 px) to the grid right edge plus the 39 px right
    // card padding, radius a quarter of the cell height. Stripes 2 px wide (a sixth
    // of the cell width, at least 2), centered in the 5 px margin, round ends.
    let width = l.grid_right() + 39.0 - 5.0;
    assert_eq!(
        shapes(&scene.under),
        vec![
            ([5.0, 0.0], [width, 40.0], card_color(CARD_ALPHA), 5.0, 0),
            ([2.0, 0.0], [2.0, 40.0], rgb(GREEN), 1.0, 0),
            ([5.0, 50.0], [width, 60.0], card_color(CARD_ALPHA), 5.0, 0),
            ([2.0, 50.0], [2.0, 60.0], rgb(RED), 1.0, 0),
            // The cell background comes after the cards.
            ([10.0, 70.0], [10.0, 20.0], rgb(RED), 0.0, 0),
        ]
    );
    // The grid itself starts after the margin and the card padding.
    assert_eq!(placed(&scene.glyphs)[0], ([10.0, 0.0], 'a'));
}

#[test]
fn scroll_indicator_beside_the_output_rows_in_the_dim_color() {
    let mut f = frame(vec![vec![cell('a')]; 4]);
    f.row_tops = vec![0, 2, 4, 6];
    f.cards = vec![Card {
        // Output on rows 1 to 3 (pixels 20..80), the middle quarter shown.
        scroll: Some(ScrollBar {
            rows: 1..4,
            start: 0.5,
            length: 0.25,
        }),
        ..card(0..4, Some(Status::Success))
    }];
    let l = margin_layout();
    let scene = build_base(&f, &l, false, false);
    // Card, stripe, then the 2 px thumb centered in the chevron's 22 px zone,
    // under it: a quarter of the 60 px track, halfway down.
    assert_eq!(scene.under.len(), 3);
    assert_eq!(
        shapes(&scene.under[2..]),
        vec![(
            [l.grid_right() + 27.0, 50.0],
            [2.0, 15.0],
            gpu_color(GREY, false),
            1.0,
            0
        )]
    );
}

#[test]
fn scroll_indicator_keeps_a_minimum_length_inside_its_track() {
    let mut f = frame(vec![vec![cell('a')]; 4]);
    f.row_tops = vec![0, 2, 4, 6];
    f.cards = vec![Card {
        scroll: Some(ScrollBar {
            rows: 1..4,
            start: 1.0,
            length: 0.001,
        }),
        ..card(0..4, None)
    }];
    let scene = build_base(&f, &margin_layout(), false, false);
    // No stripe on a neutral card: the thumb follows the card background.
    let thumb = &scene.under[1];
    assert_eq!((thumb.position[1], thumb.size[1]), (78.0, 2.0));
}

#[test]
fn neutral_card_has_no_stripe_and_a_selected_card_is_brighter() {
    let mut f = frame(vec![vec![cell('a')]; 2]);
    f.cards = vec![card(0..1, None), card(1..2, Some(Status::Running))];
    f.cards[1].selected = true;
    let scene = build_base(&f, &margin_layout(), false, false);
    let colors: Vec<_> = scene.under.iter().map(|r| r.color).collect();
    assert_eq!(
        colors,
        [
            card_color(CARD_ALPHA),
            card_color(CARD_SELECTED_ALPHA),
            gpu_color(YELLOW, false)
        ]
    );
}

/// A frame of one card of `me@prod` over two rows, the first one holding `command`
/// followed by blanks up to `columns`, and its host label glyphs.
fn host_scene(host: &str, command: &str, columns: usize) -> (Vec<([f32; 2], char)>, f32) {
    let row = |text: &str| -> Vec<FrameCell> {
        let blanks = std::iter::repeat_n(' ', columns - text.chars().count());
        text.chars().chain(blanks).map(cell).collect()
    };
    let mut f = frame(vec![row(command), row("")]);
    f.cards = vec![Card {
        host: Some(host.into()),
        ..card(0..2, Some(Status::Success))
    }];
    let l = GridLayout {
        margin: 0.0,
        card_pad: 0.0,
        origin: (0.0, 0.0),
        ..GridLayout::new(
            Rect::from_size(400, 100),
            CellSize {
                width: 10.0,
                height: 20.0,
            },
            0.0,
        )
    };
    let small = GridSize::new(SIZE.pixels() * HOST_SCALE);
    let glyphs: Vec<_> = build_base(&f, &l, false, false)
        .glyphs
        .into_iter()
        .filter(|glyph| glyph.key.font.size == small)
        .collect();
    assert!(
        glyphs
            .iter()
            .all(|glyph| glyph.color == gpu_color(GREY, false))
    );
    (placed(&glyphs), l.grid_right())
}

fn label(glyphs: &[([f32; 2], char)]) -> String {
    glyphs.iter().map(|&(_, c)| c).collect()
}

#[test]
fn remote_card_names_its_host_small_at_the_end_of_its_first_row() {
    let (glyphs, right) = host_scene("me@prod", "ls", 36);
    assert_eq!(label(&glyphs), "me@prod");
    // 8 px characters, 0.8 of a cell, ending at the grid edge, centered in the row.
    assert_eq!(glyphs[0].0, [right - 7.0 * 8.0, 2.0]);
    assert_eq!(glyphs[6].0, [right - 8.0, 2.0]);
}

#[test]
fn host_label_is_cut_at_a_quarter_of_the_card() {
    let (glyphs, right) = host_scene("someone@very-long-host-name", "ls", 36);
    let text = label(&glyphs);
    assert!(text.ends_with('…') && text.starts_with("someone"), "{text}");
    assert!(right - glyphs[0].0[0] <= 100.0, "{glyphs:?}");
}

#[test]
fn host_label_gives_way_to_the_command() {
    let (glyphs, _) = host_scene("me@prod", "find / -type f -name core -print0", 36);
    assert!(glyphs.is_empty(), "{glyphs:?}");
}

/// The glyphs of the header bar row of a card `columns` wide showing `bar`, with a
/// bookmark `name`: the column, character and color of each.
fn bar_row(bar: HeaderBar, name: Option<&str>, columns: usize) -> Vec<(usize, char, [f32; 4])> {
    let mut f = frame(vec![vec![cell(' '); columns]; 2]);
    f.cards = vec![Card {
        bar: Some(bar),
        bookmark: name.map(|name| BookmarkMark::Set {
            name: Some(name.into()),
        }),
        ..card(0..2, Some(Status::Failure(127)))
    }];
    let l = margin_layout();
    let mut glyphs: Vec<_> = build_base(&f, &l, false, false)
        .glyphs
        .iter()
        .filter(|glyph| glyph.origin[1] == l.row_top(0))
        .map(|glyph| {
            let column = ((glyph.origin[0] - l.grid_left()) / l.cell.width).round() as usize;
            (column, glyph.key.c, glyph.color)
        })
        .collect();
    glyphs.sort_by_key(|glyph| glyph.0);
    glyphs
}

/// The characters of `glyphs` at their columns, blanks between them.
fn row_of(glyphs: &[(usize, char, [f32; 4])]) -> String {
    let mut row = String::new();
    for &(column, c, _) in glyphs {
        while row.chars().count() < column {
            row.push(' ');
        }
        row.push(c);
    }
    row
}

const FAILED: HeaderBar = HeaderBar {
    watching: false,
    exit_code: Some(127),
    interrupted: false,
    duration: Some(Duration::from_secs(72)),
    start: None,
    buttons: 0,
};

#[test]
fn the_header_bar_shows_the_exit_code_then_the_duration_from_the_left() {
    let glyphs = bar_row(FAILED, None, 30);
    assert_eq!(row_of(&glyphs), "✗ 127  1 min 12 s");
    let color = |column| glyphs.iter().find(|g| g.0 == column).unwrap().2;
    assert_eq!(color(0), gpu_color(RED, false));
    assert_eq!(color(7), gpu_color(GREY, false));
}

#[test]
fn the_header_bar_of_an_interrupted_command_says_so_before_its_duration() {
    let bar = HeaderBar {
        exit_code: None,
        interrupted: true,
        ..FAILED
    };
    let glyphs = bar_row(bar, None, 30);
    assert_eq!(row_of(&glyphs), "interrupted  1 min 12 s");
    let color = |column| glyphs.iter().find(|g| g.0 == column).unwrap().2;
    assert_eq!(color(0), gpu_color(RED, false));
    assert_eq!(color(13), gpu_color(GREY, false));
}

#[test]
fn a_narrow_header_bar_drops_the_duration_and_keeps_the_exit_code() {
    // The duration ends at column 17, the checkbox takes the last four.
    assert_eq!(row_of(&bar_row(FAILED, None, 21)), "✗ 127  1 min 12 s");
    assert_eq!(row_of(&bar_row(FAILED, None, 20)), "✗ 127");
    // A bookmark name takes the right end, the duration keeping two columns off it.
    assert_eq!(
        row_of(&bar_row(FAILED, Some("builds"), 29)),
        "✗ 127  1 min 12 s  builds"
    );
    assert_eq!(
        row_of(&bar_row(FAILED, Some("builds"), 28)),
        "✗ 127             builds"
    );
}

#[test]
fn a_long_bookmark_name_leaves_the_exit_code_on_the_header_bar() {
    assert_eq!(
        row_of(&bar_row(FAILED, Some("a very long bookmark name"), 20)),
        "✗ 127 a very lo…"
    );
}

/// Started at 14:32, today or on March 7.
fn started(today: bool) -> Option<StartTime> {
    Some(StartTime {
        at: LocalDateTime {
            date: LocalDate {
                year: 2026,
                month: 3,
                day: 7,
            },
            hour: 14,
            minute: 32,
        },
        today,
    })
}

#[test]
fn the_start_time_follows_the_duration_of_the_header_bar() {
    let bar = HeaderBar {
        start: started(true),
        buttons: 0,
        ..FAILED
    };
    let glyphs = bar_row(bar, None, 30);
    // The narrow space of the English time draws nothing and takes its column.
    assert_eq!(row_of(&glyphs), "✗ 127  1 min 12 s  2:32 PM");
    let color = |column| glyphs.iter().find(|g| g.0 == column).unwrap().2;
    assert_eq!(color(19), gpu_color(GREY, false));
    let older = HeaderBar {
        start: started(false),
        buttons: 0,
        ..FAILED
    };
    assert_eq!(
        row_of(&bar_row(older, None, 45)),
        "✗ 127  1 min 12 s  Mar 7, 2026, 2:32 PM"
    );
    // Without a duration, the time takes its place.
    let short = HeaderBar {
        duration: None,
        ..bar
    };
    assert_eq!(row_of(&bar_row(short, None, 30)), "✗ 127  2:32 PM");
}

#[test]
fn a_narrow_header_bar_drops_the_start_time_before_the_duration() {
    let bar = HeaderBar {
        start: started(true),
        buttons: 0,
        ..FAILED
    };
    // The time ends at column 26, the checkbox takes the last four.
    assert_eq!(
        row_of(&bar_row(bar, None, 30)),
        "✗ 127  1 min 12 s  2:32 PM"
    );
    assert_eq!(row_of(&bar_row(bar, None, 29)), "✗ 127  1 min 12 s");
    assert_eq!(row_of(&bar_row(bar, None, 20)), "✗ 127");
    assert_eq!(
        row_of(&bar_row(bar, Some("builds"), 30)),
        "✗ 127  1 min 12 s   builds"
    );
}

#[test]
fn running_card_shows_its_progress_on_its_bottom_edge() {
    let mut f = frame(vec![vec![cell('a')]; 2]);
    f.cards = vec![Card {
        progress: Some(ProgressView {
            state: ProgressState::Error,
            value: 50,
            offset: 0.0,
        }),
        ..card(0..2, Some(Status::Running))
    }];
    let l = margin_layout();
    let scene = build_base(&f, &l, false, false);
    // Card, stripe, then the 2 px track and bar on the card's bottom edge (40 px),
    // between its 5 px rounded corners.
    let inner = l.grid_right() + 39.0 - 5.0 - 10.0;
    let [r, g, b, _] = gpu_color(FG, false);
    assert_eq!(
        shapes(&scene.under[2..4]),
        vec![
            (
                [10.0, 38.0],
                [inner, 2.0],
                [r, g, b, PROGRESS_TRACK_OPACITY],
                0.0,
                0
            ),
            // The first dash of the failed fill.
            ([10.0, 38.0], [8.0, 2.0], gpu_color(RED, false), 0.0, 0),
        ]
    );
    let dashes = &scene.under[3..];
    assert!(dashes.len() > 1);
    let last = dashes.last().unwrap();
    assert!(last.position[0] + last.size[0] <= 10.0 + inner / 2.0);
}

#[test]
fn card_clipped_at_the_top_starts_above_the_view() {
    let mut f = frame(vec![vec![cell('a')]; 2]);
    f.cards = vec![Card {
        clipped_top: true,
        bar: None,
        buttons: None,
        checkbox: None,
        ..card(0..2, Some(Status::Success))
    }];
    let scene = build_base(&f, &margin_layout(), false, false);
    // Background and stripe start one radius (5 px) above the first row.
    assert_eq!(scene.under[0].position[1], -5.0);
    assert_eq!(scene.under[0].size[1], 45.0);
    assert_eq!(scene.under[1].position[1], -5.0);
}

#[test]
fn chevron_in_the_right_card_padding_of_the_first_row_above_the_glyphs() {
    let mut f = frame(vec![vec![cell('a')]; 4]);
    f.row_tops = vec![0, 2, 5, 7];
    f.cards = vec![
        Card {
            chevron: Some(Fold::Folded),
            bookmark: None,
            assistant: None,
            reconnect: None,
            ..card(0..2, Some(Status::Failure(1)))
        },
        Card {
            chevron: Some(Fold::Unfolded),
            bookmark: None,
            assistant: None,
            reconnect: None,
            fold_progress: 0.5,
            selected: true,
            status_bar_hovered: false,
            ..card(2..4, Some(Status::Unknown))
        },
    ];
    let l = margin_layout();
    let scene = build_base(&f, &l, false, false);
    let rgb = |c: Rgb| gpu_color(c, false);
    // A 12 x 6 box (4 px of bend, a 2 px stroke) centered in its 22 px zone at the
    // right of the card padding and on the first row (10 px below the card top at 0, then at 50).
    let x = l.grid_right() + 28.0 - 6.0;
    assert_eq!(
        shapes(&scene.over),
        vec![
            ([x, 7.0], [12.0, 6.0], rgb(RED), 1.0, Shape::Chevron as u32),
            // `Unknown`: the dim color.
            (
                [x, 57.0],
                [12.0, 6.0],
                rgb(GREY),
                1.0,
                Shape::Chevron as u32
            ),
        ]
    );
    // Folded: a V pointing up. Halfway through unfolding: a straight line.
    assert_eq!(scene.over[0].bend, -1.0);
    assert_eq!(scene.over[1].bend, 0.0);
    // No glyph is drawn for the chevrons.
    assert_eq!(scene.glyphs.len(), 4);
}

#[test]
fn opacity_premultiplies_the_clear_color_in_the_target_space() {
    let background = Rgb {
        r: 128,
        g: 255,
        b: 0,
    };
    let linear = premultiplied(gpu_color(background, false), 0.5);
    assert!((linear[0] - 128.0 / 255.0 * 0.5).abs() < 1e-6);
    assert_eq!(linear[1..], [0.5, 0.0, 0.5]);
    let srgb = premultiplied(gpu_color(background, true), 0.5);
    assert!((srgb[0] - 0.2158 * 0.5).abs() < 0.001);
    assert_eq!(srgb[1..], [0.5, 0.0, 0.5]);
    let opaque = gpu_color(background, true);
    assert_eq!(premultiplied(opaque, 1.0), opaque);
    assert_eq!(premultiplied(opaque, 0.0), [0.0; 4]);
}

#[test]
fn backgrounds_and_cursor_stay_opaque() {
    // Explicit background (also how the selection is drawn) and cursor.
    let mut row = vec![cell('a'), cell('b')];
    row[1].bg = RED;
    let mut f = frame(vec![row]);
    f.cursor = Some(FrameCursor {
        column: 0,
        line: 0,
        shape: CursorShape::Block,
        color: FG,
    });
    let scene = build_base(&f, &layout(), true, false);
    let rects: Vec<_> = scene
        .under
        .iter()
        .chain(&scene.over)
        .chain(&scene.overlay_rects)
        .collect();
    assert!(rects.len() >= 2);
    assert!(rects.iter().all(|rect| rect.color[3] == 1.0));
}

fn placed_refs(glyphs: &[&GlyphInstance]) -> Vec<([f32; 2], char)> {
    glyphs.iter().map(|g| (g.origin, g.key.c)).collect()
}

#[test]
fn summary_after_the_row_content() {
    let mut frame = frame(vec![
        vec![
            cell('$'),
            cell(' '),
            cell('l'),
            cell('s'),
            cell(' '),
            cell(' '),
        ],
        vec![cell('$'); 6],
    ]);
    frame.decorations[0].summary = Some(12);
    let scene = build_base(&frame, &margin_layout(), false, false);
    let grey = gpu_color(GREY, false);
    // "12 lines hidden" from column 5 (two after "ls"), cut at the grid edge (6
    // columns): only "1" fits.
    let summary: Vec<_> = scene
        .glyphs
        .iter()
        .filter(|g| g.color == grey && g.origin[1] == 0.0)
        .collect();
    assert_eq!(placed_refs(&summary), [([10.0 + 5.0 * 10.0, 0.0], '1')]);
}

#[test]
fn bookmark_icon_left_of_the_chevron_filled_when_marked() {
    let mut f = frame(vec![vec![cell('a')]; 4]);
    f.row_tops = vec![0, 2, 5, 7];
    f.cards = vec![
        Card {
            bookmark: Some(BookmarkMark::Set { name: None }),
            ..card(0..2, Some(Status::Success))
        },
        Card {
            bookmark: Some(BookmarkMark::Offered),
            ..card(2..4, Some(Status::Unknown))
        },
    ];
    let l = margin_layout();
    let scene = build_base(&f, &l, false, false);
    // An 8 x 11 ribbon centered in the 12 px icon zone, right of the card padding.
    let x = l.grid_right() + 5.0 + 6.0 - 4.0;
    let icon = Shape::Bookmark as u32;
    let shapes = shapes(&scene.over);
    assert_eq!(
        shapes
            .iter()
            .map(|s| (s.0[0], s.1, s.4))
            .collect::<Vec<_>>(),
        vec![(x, [8.0, 11.0], icon), (x, [8.0, 11.0], icon)]
    );
    // Filled on the marked block, outlined where marking is offered.
    assert_eq!(shapes[0].3, 0.0);
    assert!(shapes[1].3 > 0.0);
}

#[test]
fn a_bookmark_name_ends_at_the_grid_edge_over_the_content() {
    let mut full = vec![cell('a'); 12];
    full[11].bg = RED;
    full[11].underline = true;
    let mut f = frame(vec![full, vec![cell('b'); 12]]);
    f.cards = vec![Card {
        bookmark: Some(BookmarkMark::Set {
            name: Some("builds".into()),
        }),
        ..card(0..2, Some(Status::Success))
    }];
    let l = margin_layout();
    let scene = build_base(&f, &l, false, false);
    let top = l.row_top(0);
    let columns: Vec<f32> = scene
        .glyphs
        .iter()
        .filter(|g| g.origin[1] == top)
        .map(|g| g.origin[0])
        .collect();
    // Content left of the gap, then the name cut to a third of the row, at the edge.
    let cells: Vec<f32> = (0..7).chain(8..12).map(|c| l.cell_x(c)).collect();
    assert_eq!(columns, cells);
    // Nothing of the covered cells shows behind the name.
    assert!(
        scene
            .over
            .iter()
            .all(|r| r.position[1] < top + l.cell.height / 2.0)
    );
    assert!(
        !scene
            .under
            .iter()
            .any(|r| r.position == [l.cell_x(11), top])
    );
    // The next row is untouched.
    let below = scene.glyphs.iter().filter(|g| g.origin[1] == l.row_top(2));
    assert_eq!(below.count(), 12);
}

#[test]
fn summary_is_translated() {
    let mut row = vec![cell(' '); 31];
    row[0] = cell('$');
    let mut frame = frame(vec![row]);
    frame.decorations[0].summary = Some(1);
    frame.lang = crate::i18n::Lang::Fr;
    let layout = GridLayout::new(
        Rect::from_size(400, 100),
        CellSize {
            width: 10.0,
            height: 20.0,
        },
        0.0,
    );
    let scene = build_base(&frame, &layout, false, false);
    let grey = gpu_color(GREY, false);
    let summary: Vec<_> = scene.glyphs.iter().filter(|g| g.color == grey).collect();
    let text: String = summary.iter().map(|g| g.key.c).collect();
    // Spaces draw no glyph.
    assert_eq!(text, "1lignemasquée");
    // 35 columns leave 1 px over: the grid stays on the margin and card padding.
    assert_eq!(summary[0].origin, [10.0 + 2.0 * 10.0, 0.0]);
}

/// The glyphs of a 20 column row holding `text` with a JSON label, as
/// (column, character).
fn badge_scene(text: &str, open: bool) -> Vec<(usize, char)> {
    let mut row = vec![cell(' '); 20];
    for (column, c) in text.chars().enumerate() {
        row[column] = cell(c);
    }
    let mut frame = frame(vec![row]);
    frame.decorations[0].badge = Some(frame::Badge {
        format: Format::Json,
        open,
        warn: false,
    });
    let layout = GridLayout::new(
        Rect::from_size(400, 100),
        CellSize {
            width: 10.0,
            height: 20.0,
        },
        0.0,
    );
    let scene = build_base(&frame, &layout, false, false);
    scene
        .glyphs
        .iter()
        .map(|glyph| {
            let column = ((glyph.origin[0] - layout.cell_x(0)) / 10.0).round() as usize;
            (column, glyph.key.c)
        })
        .collect()
}

fn shown(glyphs: &[(usize, char)]) -> String {
    let mut line = vec![' '; 20];
    for &(column, c) in glyphs {
        assert_eq!(line[column], ' ', "two glyphs at {column}");
        line[column] = c;
    }
    line.into_iter().collect::<String>().trim_end().to_owned()
}

#[test]
fn a_structured_view_label_follows_the_command_or_covers_the_end_of_a_full_row() {
    assert_eq!(shown(&badge_scene("$ cat a", false)), "$ cat a JSON");
    assert_eq!(shown(&badge_scene("$ cat a", true)), "$ cat a Text");
    let glyphs = badge_scene("abcdefghijklmnopqrst", false);
    assert_eq!(shown(&glyphs), "abcdefghijklmno JSON");
}

/// (origin, text, bold, italic) of each run of `scene`.
fn runs(scene: &Scene) -> Vec<([f32; 2], String, bool, bool)> {
    scene
        .runs
        .iter()
        .map(|run| {
            let text = run.cells.iter().map(|cell| cell.c).collect();
            (run.origin, text, run.bold, run.italic)
        })
        .collect()
}

fn row(text: &str) -> Vec<FrameCell> {
    text.chars().map(cell).collect()
}

#[test]
fn characters_drawn_by_the_terminal_are_left_out_of_ligature_runs() {
    let row = "ab──cd\u{E0B0}█ef".chars().map(cell).collect();
    let scene = build_base(&frame(vec![row]), &layout(), false, true);
    let shaped: Vec<_> = runs(&scene).into_iter().map(|run| run.1).collect();
    assert_eq!(shaped, ["ab", "cd", "ef"]);
    let alone: String = scene.glyphs.iter().map(|g| g.key.c).collect();
    assert_eq!(alone, "──\u{E0B0}█");
}

#[test]
fn without_ligatures_every_cell_is_drawn_on_its_own() {
    let scene = build_base(&frame(vec![row("a->b")]), &layout(), false, false);
    assert!(scene.runs.is_empty());
    assert_eq!(scene.glyphs.len(), 4);
}

#[test]
fn ligatures_group_the_cells_into_runs_cut_at_spaces() {
    let scene = build_base(
        &frame(vec![row("a->b x  ==="), row("c")]),
        &layout(),
        false,
        true,
    );
    assert_eq!(
        runs(&scene),
        vec![
            ([0.0, 0.0], "a->b".into(), false, false),
            ([80.0, 0.0], "===".into(), false, false),
        ]
    );
    // Runs of one cell stay single glyphs.
    assert_eq!(
        placed(&scene.glyphs),
        vec![([50.0, 0.0], 'x'), ([0.0, 20.0], 'c')]
    );
    let run = &scene.runs[0];
    assert_eq!(run.advance, 10.0);
    assert_eq!(run.cursor, None);
    assert!(run.cells.iter().all(|cell| cell.color == [1.0; 4]));
}

#[test]
fn runs_start_at_the_grid_origin() {
    let scene = build_base(&frame(vec![row(" ->")]), &margin_layout(), false, true);
    assert_eq!(runs(&scene), vec![([20.0, 0.0], "->".into(), false, false)]);
}

#[test]
fn a_style_change_cuts_the_run() {
    let styled = |change: fn(&mut FrameCell)| {
        let mut cells = row("->>");
        change(&mut cells[2]);
        let scene = build_base(&frame(vec![cells]), &layout(), false, true);
        (runs(&scene), placed(&scene.glyphs))
    };
    let changes: [fn(&mut FrameCell); 6] = [
        |c| c.fg = RED,
        |c| c.bg = RED,
        |c| c.bold = true,
        |c| c.italic = true,
        |c| c.underline = true,
        |c| c.strikeout = true,
    ];
    for change in changes {
        assert_eq!(
            styled(change),
            (
                vec![([0.0, 0.0], "->".into(), false, false)],
                vec![([20.0, 0.0], '>')]
            )
        );
    }
}

#[test]
fn runs_keep_their_style_and_the_color_of_each_cell() {
    let mut cells = row("=>");
    for cell in &mut cells {
        cell.bold = true;
        cell.italic = true;
        cell.fg = RED;
    }
    let scene = build_base(&frame(vec![cells]), &layout(), false, true);
    assert_eq!(runs(&scene), vec![([0.0, 0.0], "=>".into(), true, true)]);
    assert!(
        scene.runs[0]
            .cells
            .iter()
            .all(|cell| cell.color == [1.0, 0.0, 0.0, 1.0])
    );
}

#[test]
fn wide_characters_and_image_cells_stay_out_of_runs() {
    let mut cells = row("ab日 cd");
    cells[3].spacer = true;
    cells.push(FrameCell {
        c: 'x',
        ..image_cell(0, 0)
    });
    cells.extend(row("ef"));
    let scene = build_base(&frame(vec![cells]), &layout(), false, true);
    assert_eq!(
        runs(&scene),
        vec![
            ([0.0, 0.0], "ab".into(), false, false),
            ([40.0, 0.0], "cd".into(), false, false),
            ([70.0, 0.0], "ef".into(), false, false),
        ]
    );
    assert_eq!(
        placed(&scene.glyphs),
        vec![([20.0, 0.0], '日'), ([60.0, 0.0], 'x')]
    );
}

/// The row `text` with the block cursor baked into the cell `column`.
fn with_block_cursor(text: &str, column: usize) -> Frame {
    let mut cells = row(text);
    cells[column].bg = RED;
    cells[column].fg = GREY;
    let mut frame = frame(vec![cells]);
    frame.ligature_break = Some((0, column));
    frame
}

#[test]
fn the_block_cursor_does_not_cut_the_run() {
    for column in 0..3 {
        let scene = build_base(&with_block_cursor("-->", column), &layout(), false, true);
        assert_eq!(runs(&scene), vec![([0.0, 0.0], "-->".into(), false, false)]);
        let run = &scene.runs[0];
        assert_eq!(run.cursor, Some(column));
        // The cursor cell keeps its own color.
        assert_eq!(run.cells[column].color, gpu_color(GREY, false));
    }
}

#[test]
fn the_cursor_keeps_the_other_style_cuts() {
    // The cells around the cursor still differ in color.
    let mut frame = with_block_cursor("->>", 1);
    frame.rows[0][2].fg = RED;
    let scene = build_base(&frame, &layout(), false, true);
    assert_eq!(runs(&scene), vec![([0.0, 0.0], "->".into(), false, false)]);
    assert_eq!(scene.runs[0].cursor, Some(1));

    // A bold cursor cell cuts the run.
    let mut frame = with_block_cursor("->>", 1);
    frame.rows[0][1].bold = true;
    let scene = build_base(&frame, &layout(), false, true);
    assert!(scene.runs.is_empty());
}

#[test]
fn only_the_run_holding_the_cursor_records_it() {
    let mut frame = frame(vec![row("-> =="), row("=>")]);
    frame.ligature_break = Some((0, 3));
    let scene = build_base(&frame, &layout(), false, true);
    let cursors: Vec<_> = scene.runs.iter().map(|run| run.cursor).collect();
    assert_eq!(cursors, [None, Some(0), None]);
}

#[test]
fn the_assistant_button_is_a_mark_over_a_disc_in_the_chevron_column() {
    let mut f = frame(vec![vec![cell(' ')]; 2]);
    f.row_tops = vec![0, 2];
    let l = margin_layout();
    let button = |hovered| Card {
        assistant: Some(CardButton { row: 1, hovered }),
        reconnect: None,
        ..card(0..2, Some(Status::Failure(1)))
    };
    let drawn = |f: &Frame| {
        let scene = build_base(f, &l, false, false);
        (scene.over[0], scene.glyphs.len())
    };
    f.cards = vec![button(false)];
    let (disc, glyphs) = drawn(&f);
    let center = (l.chevron_left() + l.card_right()) / 2.0;
    let row = l.row_top(2)..l.row_top(4);
    assert!((disc.position[0] + disc.size[0] / 2.0 - center).abs() <= 1.0);
    assert!(disc.position[1] >= row.start && disc.position[1] + disc.size[1] <= row.end);
    assert!(disc.position[0] >= l.chevron_left());
    assert!(disc.position[0] + disc.size[0] <= l.card_right());
    assert_eq!(glyphs, 1);
    f.cards = vec![button(true)];
    assert!(drawn(&f).0.color[3] > disc.color[3]);
}

#[test]
fn the_reconnect_button_is_an_arrow_over_a_disc_in_the_chevron_column() {
    let mut f = frame(vec![vec![cell(' ')]; 2]);
    f.row_tops = vec![0, 2];
    let l = margin_layout();
    f.cards = vec![Card {
        reconnect: Some(CardButton {
            row: 1,
            hovered: false,
        }),
        ..card(0..2, Some(Status::Failure(255)))
    }];
    let scene = build_base(&f, &l, false, false);
    let (disc, icon) = (scene.over[0], scene.over[1]);
    assert_eq!(icon.shape, Shape::Rerun as u32);
    assert!(disc.position[0] >= l.chevron_left());
    assert!(disc.position[0] + disc.size[0] <= l.card_right());
    assert!(icon.position[0] >= disc.position[0]);
    assert!(icon.position[0] + icon.size[0] <= disc.position[0] + disc.size[0]);
    assert!(icon.position[1] >= l.row_top(2));
    assert!(scene.glyphs.is_empty());
}

/// [`margin_layout`] with a grid of 30 columns.
fn buttons_layout() -> GridLayout {
    GridLayout {
        origin: (0.0, 0.0),
        ..GridLayout::new(
            Rect::from_size(349, 100),
            CellSize {
                width: 10.0,
                height: 20.0,
            },
            0.0,
        )
    }
}

/// A failed card 30 columns wide, its bar keeping room for `count` buttons, showing
/// `buttons`.
fn button_frame(count: usize, buttons: Option<CardButtons>) -> Frame {
    let mut f = frame(vec![vec![cell(' '); 30]; 2]);
    f.cards = vec![Card {
        bar: Some(HeaderBar {
            buttons: count,
            ..FAILED
        }),
        buttons,
        ..card(0..2, Some(Status::Failure(127)))
    }];
    f
}

const EVERY_BUTTON: BarButtons = BarButtons {
    stop_watch: false,
    rerun: false,
    copy_command: true,
    copy_output: true,
    menu: true,
    before_checkbox: false,
};

fn button_rects(buttons: Option<CardButtons>) -> Vec<RectInstance> {
    let l = buttons_layout();
    let before = build_base(&button_frame(3, None), &l, false, false).over;
    let after = build_base(&button_frame(3, buttons), &l, false, false).over;
    after
        .into_iter()
        .filter(|rect| !before.contains(rect))
        .collect()
}

#[test]
fn the_buttons_are_drawn_at_the_right_of_the_header_bar() {
    let l = buttons_layout();
    let rects = button_rects(Some(CardButtons {
        shown: EVERY_BUTTON,
        hovered: None,
        rerun_disabled: false,
    }));
    // Three dots, the output icon, then the command icon, from the right.
    let shapes: Vec<u32> = rects.iter().map(|rect| rect.shape).collect();
    let dot = Shape::Rect as u32;
    assert_eq!(
        shapes,
        [
            dot,
            dot,
            dot,
            Shape::CopyOutput as u32,
            Shape::CopyCommand as u32
        ]
    );
    for rect in &rects {
        assert!(rect.position[0] >= l.cell_x(30 - 9), "{rect:?}");
        assert!(
            rect.position[0] + rect.size[0] <= l.grid_right(),
            "{rect:?}"
        );
        assert!(rect.position[1] >= l.row_top(0), "{rect:?}");
        assert!(rect.position[1] + rect.size[1] <= l.row_top(2), "{rect:?}");
    }
    // Each icon in its own columns, without overlap.
    let (output, command) = (rects[3], rects[4]);
    assert!(command.position[0] + command.size[0] < output.position[0]);
    assert!(output.position[0] + output.size[0] < rects[0].position[0]);
}

#[test]
fn the_rerun_button_stands_left_of_the_copies_and_fades_when_it_cannot_act() {
    let l = buttons_layout();
    let rerun = |rerun_disabled| {
        let rects = button_rects(Some(CardButtons {
            shown: BarButtons {
                rerun: true,
                ..EVERY_BUTTON
            },
            hovered: Some(BarButton::Rerun),
            rerun_disabled,
        }));
        let icon = *rects.last().expect("buttons");
        assert_eq!(icon.shape, Shape::Rerun as u32);
        assert!(icon.position[0] < l.cell_x(30 - 9), "{icon:?}");
        (rects.len(), icon.color[3])
    };
    let (enabled, opaque) = rerun(false);
    let (disabled, faded) = rerun(true);
    // No hover background on a button which cannot act.
    assert_eq!(disabled + 1, enabled);
    assert!(faded < opaque);
}

#[test]
fn the_button_under_the_pointer_has_a_background() {
    let l = buttons_layout();
    let rects = button_rects(Some(CardButtons {
        shown: EVERY_BUTTON,
        hovered: Some(BarButton::CopyOutput),
        rerun_disabled: false,
    }));
    assert_eq!(rects.len(), 6);
    let background = rects[3];
    assert_eq!(background.position, [l.cell_x(30 - 6), l.row_top(0)]);
    assert_eq!(background.size, [3.0 * l.cell.width, l.cell.height]);
    assert!(background.color[3] < rects[4].color[3]);
}

#[test]
fn the_bookmark_name_and_the_header_bar_leave_room_for_the_buttons() {
    let l = buttons_layout();
    let glyphs_of = |count| {
        let mut f = button_frame(count, None);
        f.cards[0].bookmark = Some(BookmarkMark::Set {
            name: Some("builds".into()),
        });
        build_base(&f, &l, false, false).glyphs
    };
    let column_of = |glyphs: &[GlyphInstance], c: char| {
        glyphs
            .iter()
            .find(|glyph| glyph.key.c == c)
            .map(|glyph| ((glyph.origin[0] - l.grid_left()) / l.cell.width).round() as usize)
    };
    assert_eq!(column_of(&glyphs_of(0), 'b'), Some(20));
    let with = glyphs_of(3);
    assert_eq!(column_of(&with, 'b'), Some(11));
    // The duration no longer fits before the name.
    assert_eq!(column_of(&with, 'm'), None);
    assert_eq!(column_of(&with, '✗'), Some(0));
}

/// A frame of two explanation rows, a sentence then `df -h`, in a 30-column pane.
fn explanation_frame(enabled: bool, hovered: Option<ButtonKind>) -> Frame {
    let mut f = frame(vec![vec![cell(' '); 30]; 2]);
    f.cards = vec![card(0..2, Some(Status::Failure(1)))];
    f.explanations = vec![
        ExplanationRow {
            row: 0,
            content: ExplanationContent::Text("Full".into()),
        },
        ExplanationRow {
            row: 1,
            content: ExplanationContent::Command {
                command: CommandRow {
                    command: "df -h".into(),
                    shown: "df -h".into(),
                    buttons: vec![Button {
                        kind: ButtonKind::Insert,
                        column: 9,
                        width: 8,
                        label: "Insert".into(),
                    }],
                },
                enabled,
                hovered,
            },
        },
    ];
    f
}

#[test]
fn an_explanation_is_drawn_in_a_panel_with_its_button() {
    let l = buttons_layout();
    let scene = build_base(&explanation_frame(true, None), &l, false, false);
    let height = 2.0 * l.cell.height;
    let panel = scene
        .under
        .iter()
        .find(|rect| rect.size == [l.grid_right() - l.grid_left(), height])
        .expect("panel");
    assert_eq!(panel.position, [l.grid_left(), l.row_top(0)]);
    let accent = scene
        .under
        .iter()
        .find(|rect| rect.position == [l.grid_left(), l.row_top(0)] && rect.size[0] < l.cell.width)
        .expect("accent bar");
    assert!(accent.color[3] > panel.color[3]);
    let pill = scene
        .under
        .iter()
        .find(|rect| rect.position == [l.cell_x(9), l.row_top(2) + 1.0])
        .expect("button");
    assert_eq!(pill.size, [8.0 * l.cell.width, l.cell.height - 2.0]);

    // Text and command from the third column, the label inside the button.
    let at = |c: char| {
        scene
            .glyphs
            .iter()
            .find(|glyph| glyph.key.c == c)
            .map(|glyph| glyph.origin)
            .expect("glyph")
    };
    assert_eq!(at('F'), [l.cell_x(2), l.row_top(0)]);
    assert_eq!(at('d'), [l.cell_x(2), l.row_top(2)]);
    assert_eq!(at('I'), [l.cell_x(10), l.row_top(2)]);
}

#[test]
fn the_insert_button_shows_whether_it_can_be_pressed() {
    let l = buttons_layout();
    let look = |enabled, hovered| {
        let scene = build_base(&explanation_frame(enabled, hovered), &l, false, false);
        let pill = scene
            .under
            .iter()
            .find(|rect| rect.position == [l.cell_x(9), l.row_top(2) + 1.0])
            .expect("button");
        let label = scene
            .glyphs
            .iter()
            .find(|glyph| glyph.key.c == 'I')
            .expect("label");
        (pill.color[3], label.color)
    };
    let (rest, text) = look(true, None);
    let (under_pointer, _) = look(true, Some(ButtonKind::Insert));
    let (disabled, dim) = look(false, None);
    assert!(under_pointer > rest);
    assert!(disabled < rest);
    assert_ne!(dim, text);
}

/// (position, size, shape) of the status marks of the first card of `frame`: all it
/// draws below the cells but the card background.
fn status_marks_of(frame: &Frame, layout: &GridLayout) -> Vec<([f32; 2], [f32; 2], u32)> {
    let scene = build_base(frame, layout, false, false);
    scene.under[1..]
        .iter()
        .map(|r| (r.position, r.size, r.shape))
        .collect()
}

/// A frame of one card of `status` over two rows, with dashes on failures.
fn marked_frame(status: Status) -> Frame {
    let mut f = frame(vec![vec![cell('a')]; 2]);
    f.cards = vec![card(0..2, Some(status))];
    f.failure_dashes = true;
    f
}

const RECT: u32 = Shape::Rect as u32;

#[test]
fn a_failed_card_has_a_dashed_stripe() {
    let scene = build_base(
        &marked_frame(Status::Failure(1)),
        &margin_layout(),
        false,
        false,
    );
    // 7 px dashes 3 px apart over the whole card (40 px), nothing else in the margin.
    let dash = |top| ([2.0, top], [2.0, 7.0], gpu_color(RED, false), 1.0, RECT);
    assert_eq!(
        shapes(&scene.under[1..]),
        vec![dash(0.0), dash(10.0), dash(20.0), dash(30.0)]
    );
    // The grid does not move.
    assert_eq!(placed(&scene.glyphs)[0], ([10.0, 0.0], 'a'));
}

#[test]
fn only_failed_cards_are_marked() {
    for status in [Status::Success, Status::Running, Status::Unknown] {
        assert_eq!(
            status_marks_of(&marked_frame(status), &margin_layout()),
            [([2.0, 0.0], [2.0, 40.0], RECT)],
            "{status:?}"
        );
    }
}

#[test]
fn a_hovered_status_bar_fills_the_margin() {
    let mut f = marked_frame(Status::Success);
    f.cards[0].status_bar_hovered = true;
    // The 2 px stripe widens to the 5 px margin, which the grid does not leave.
    let scene = build_base(&f, &margin_layout(), false, false);
    assert_eq!(
        shapes(&scene.under[1..]),
        vec![([0.0, 0.0], [5.0, 40.0], gpu_color(GREEN, false), 2.5, RECT)]
    );
    assert_eq!(placed(&scene.glyphs)[0], ([10.0, 0.0], 'a'));
}

#[test]
fn a_neutral_card_shows_a_dim_bar_under_the_pointer() {
    let mut f = marked_frame(Status::Success);
    f.cards[0].status = None;
    assert!(status_marks_of(&f, &margin_layout()).is_empty());
    f.cards[0].status_bar_hovered = true;
    let scene = build_base(&f, &margin_layout(), false, false);
    assert_eq!(
        shapes(&scene.under[1..]),
        vec![([0.0, 0.0], [5.0, 40.0], gpu_color(GREY, false), 2.5, RECT)]
    );
}

#[test]
fn a_hovered_failed_bar_keeps_its_dashes() {
    let mut f = marked_frame(Status::Failure(1));
    f.cards[0].status_bar_hovered = true;
    let marks = status_marks_of(&f, &margin_layout());
    assert_eq!(marks.len(), 4);
    assert!(marks.iter().all(|(_, size, _)| size[0] == 5.0));
}

#[test]
fn the_dashes_can_be_turned_off() {
    let mut f = marked_frame(Status::Failure(1));
    f.failure_dashes = false;
    assert_eq!(
        status_marks_of(&f, &margin_layout()),
        [([2.0, 0.0], [2.0, 40.0], RECT)]
    );
}

#[test]
fn the_filter_label_is_drawn_after_the_format_label() {
    let mut row = vec![cell(' '); 20];
    for (column, c) in "$ cat".chars().enumerate() {
        row[column] = cell(c);
    }
    let mut frame = frame(vec![row]);
    frame.decorations[0].badge = Some(frame::Badge {
        format: Format::Json,
        open: false,
        warn: false,
    });
    frame.decorations[0].filter = Some(false);
    let layout = GridLayout::new(
        Rect::from_size(400, 100),
        CellSize {
            width: 10.0,
            height: 20.0,
        },
        0.0,
    );
    let glyphs: Vec<(usize, char)> = build_base(&frame, &layout, false, false)
        .glyphs
        .iter()
        .map(|glyph| {
            let column = ((glyph.origin[0] - layout.cell_x(0)) / 10.0).round() as usize;
            (column, glyph.key.c)
        })
        .collect();
    assert_eq!(shown(&glyphs), "$ cat JSON  Filter");
}

/// The rects the checkbox of `card` adds over a 30-column row of text.
fn checkbox_rects(card: Card, hovered: bool) -> (Scene, Vec<RectInstance>) {
    let l = buttons_layout();
    let mut f = frame(vec![vec![cell('x'); 30]; 2]);
    f.cards = vec![card.clone()];
    let before = build_base(&f, &l, false, false).over;
    f.cards = vec![Card {
        checkbox: Some(Checkbox {
            column: 27,
            hovered,
        }),
        ..card
    }];
    let scene = build_base(&f, &l, false, false);
    let rects = scene
        .over
        .iter()
        .filter(|rect| !before.contains(rect))
        .copied()
        .collect();
    (scene, rects)
}

#[test]
fn a_checkbox_is_a_square_in_its_columns_checked_when_the_card_is_selected() {
    let l = buttons_layout();
    let unselected = card(0..2, Some(Status::Success));
    let (_, rects) = checkbox_rects(unselected.clone(), false);
    let [square] = rects[..] else {
        panic!("{rects:?}");
    };
    assert_eq!(square.shape, Shape::Checkbox as u32);
    assert_eq!(square.size[0], square.size[1]);
    assert!(square.position[0] > l.cell_x(27));
    assert!(square.position[0] + square.size[0] < l.grid_right());
    assert!(square.position[1] > l.row_top(0));
    assert!(square.position[1] + square.size[1] < l.row_top(2));

    let selected = Card {
        selected: true,
        ..unselected
    };
    let (_, rects) = checkbox_rects(selected, true);
    let shapes: Vec<u32> = rects.iter().map(|rect| rect.shape).collect();
    // A background under the pointer, then the checked box.
    assert_eq!(shapes, [Shape::Rect as u32, Shape::CheckedBox as u32]);
    assert_eq!(rects[0].position[0], l.cell_x(27).round());
}

#[test]
fn a_checkbox_without_a_header_bar_hides_the_text_under_it() {
    let l = buttons_layout();
    let (scene, _) = checkbox_rects(card(0..2, None), false);
    let drawn = |row: u32| {
        scene
            .glyphs
            .iter()
            .filter(|glyph| glyph.origin[1] == l.row_top(row))
            .count()
    };
    assert_eq!(drawn(0), 27);
    assert_eq!(drawn(2), 30);
}

#[test]
fn a_bookmark_name_on_a_header_bar_leaves_the_checkbox_columns() {
    let glyphs = bar_row(FAILED, Some("build"), 30);
    assert_eq!(row_of(&glyphs), "✗ 127  1 min 12 s    build");
}

#[test]
fn the_watched_bar_says_so_and_draws_a_square_stopping_it_at_the_right() {
    let l = buttons_layout();
    let mut watched = button_frame(1, None);
    if let Some(bar) = &mut watched.cards[0].bar {
        bar.watching = true;
    }
    let plain = build_base(&button_frame(1, None), &l, false, false);
    let drawn = build_base(&watched, &l, false, false);
    assert!(drawn.glyphs.len() > plain.glyphs.len(), "the label");

    watched.cards[0].buttons = Some(CardButtons {
        shown: BarButtons {
            stop_watch: true,
            ..BarButtons::default()
        },
        hovered: None,
        rerun_disabled: false,
    });
    let with_button = build_base(&watched, &l, false, false).over;
    let added: Vec<_> = with_button
        .iter()
        .filter(|rect| !drawn.over.contains(rect))
        .collect();
    let [stop] = added[..] else {
        panic!("{added:?}");
    };
    assert_eq!(stop.size[0], stop.size[1]);
    assert!(stop.position[0] >= l.cell_x(30 - 3), "{stop:?}");
    assert!(
        stop.position[0] + stop.size[0] <= l.grid_right(),
        "{stop:?}"
    );
}
