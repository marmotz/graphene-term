use super::*;

/// Cell sizes the shapes are checked at: odd and even sides, narrow and tall cells.
const SIZES: [(u32, u32); 6] = [(5, 13), (8, 19), (9, 19), (11, 26), (17, 34), (30, 61)];

/// A mask with its size.
struct Mask {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

fn draw(c: char, (width, height): (u32, u32)) -> Mask {
    let pixels = mask(c, width, height);
    assert_eq!(pixels.len(), (width * height) as usize);
    Mask {
        width,
        height,
        pixels,
    }
}

impl Mask {
    fn at(&self, x: u32, y: u32) -> u8 {
        self.pixels[(y * self.width + x) as usize]
    }

    /// The fully covered columns of the row `y`, or rows of the column `x`.
    fn row(&self, y: u32) -> Vec<u32> {
        (0..self.width).filter(|&x| self.at(x, y) == 255).collect()
    }

    fn column(&self, x: u32) -> Vec<u32> {
        (0..self.height).filter(|&y| self.at(x, y) == 255).collect()
    }

    /// Positions of the ink on the top, right, bottom and left edges.
    fn edges(&self) -> [Vec<u32>; 4] {
        [
            self.row(0),
            self.column(self.width - 1),
            self.row(self.height - 1),
            self.column(0),
        ]
    }
}

#[test]
fn only_box_block_and_powerline_characters_are_drawn_by_the_terminal() {
    for c in ['\u{2500}', '\u{257F}', '\u{259F}', '\u{E0B0}', '\u{E0B3}'] {
        assert!(is_builtin(c), "{c:?}");
    }
    for c in [
        'a', '\u{24FF}', '\u{25A0}', '\u{E0B4}', '\u{E0A0}', '⣿', '🬀',
    ] {
        assert!(!is_builtin(c), "{c:?}");
    }
}

#[test]
fn every_character_draws_something_at_every_size() {
    let characters = ('\u{2500}'..='\u{259F}').chain('\u{E0B0}'..='\u{E0B3}');
    for c in characters {
        for size in SIZES.into_iter().chain([(1, 1), (2, 3)]) {
            let drawn = draw(c, size);
            if size.0 >= 5 {
                assert!(drawn.pixels.iter().any(|&p| p > 0), "{c:?} {size:?}");
            }
        }
    }
}

/// Each line character has its ink on the edges its arms point to, and on the same
/// pixels as the straight line of the same style, so neighbor cells join.
#[test]
fn strokes_reach_the_edges_and_match_the_straight_lines() {
    const LINES: [[char; 2]; 3] = [['│', '─'], ['┃', '━'], ['║', '═']];
    for size in SIZES {
        for code in 0x2500..=0x257F_u32 {
            let arms = ARMS[(code - 0x2500) as usize];
            if arms == 0 {
                continue;
            }
            let c = char::from_u32(code).unwrap();
            let edges = draw(c, size).edges();
            for (side, unit) in [1000, 100, 10, 1].into_iter().enumerate() {
                let arm = (arms / unit % 10) as usize;
                if arm == 0 {
                    // Nothing on an edge without arm, but for the pixels of the
                    // perpendicular strokes, which never span it.
                    continue;
                }
                let line = draw(LINES[arm - 1][side % 2], size).edges();
                assert_eq!(edges[side], line[side], "{c} {size:?} side {side}");
                assert!(!edges[side].is_empty(), "{c} {size:?} side {side}");
            }
        }
    }
}

#[test]
fn an_edge_without_arm_is_left_empty() {
    for size in SIZES {
        for (c, empty) in [
            ('─', [0, 2]),
            ('│', [1, 3]),
            ('┌', [0, 3]),
            ('╝', [1, 2]),
            ('╴', [0, 1]),
            ('╭', [0, 3]),
            ('╯', [1, 2]),
        ] {
            let edges = draw(c, size).edges();
            for side in empty {
                assert!(edges[side].is_empty(), "{c} {size:?} side {side}");
            }
        }
    }
}

#[test]
fn arcs_reach_their_edges_where_the_straight_lines_are() {
    for size in SIZES {
        let [_, horizontal, ..] = draw('─', size).edges();
        let [vertical, ..] = draw('│', size).edges();
        for (c, row_side, column_side) in [('╭', 1, 2), ('╮', 3, 2), ('╯', 3, 0), ('╰', 1, 0)]
        {
            let edges = draw(c, size).edges();
            assert_eq!(edges[row_side], horizontal, "{c} {size:?}");
            assert_eq!(edges[column_side], vertical, "{c} {size:?}");
        }
    }
}

#[test]
fn line_thickness_does_not_depend_on_the_width() {
    for height in [13, 19, 24, 40] {
        let rows = |width| draw('─', (width, height)).column(0);
        let heavy = |width| draw('━', (width, height)).column(0);
        for width in [8, 11, 12, 23, 24] {
            assert_eq!(rows(width), rows(width + 1), "{width}x{height}");
            assert_eq!(heavy(width), heavy(width + 1), "{width}x{height}");
        }
        assert_eq!(heavy(9).len(), 2 * rows(9).len());
    }
}

#[test]
fn double_junctions_keep_their_inside_open() {
    // 9x19: light strokes of 1 px, rails at columns 3 and 5, rows 8 and 10.
    let cross = draw('╬', (9, 19));
    assert_eq!(cross.row(0), [3, 5]);
    assert_eq!(cross.column(0), [8, 10]);
    assert!(cross.row(9).is_empty());
    assert!(cross.column(4).is_empty());

    let corner = draw('╔', (9, 19));
    assert_eq!(corner.row(8), [3, 4, 5, 6, 7, 8]);
    assert_eq!(corner.row(10), [3, 5, 6, 7, 8]);
    assert_eq!(corner.column(3), (8..19).collect::<Vec<_>>());
    assert_eq!(
        corner.column(5),
        [8].into_iter().chain(10..19).collect::<Vec<_>>()
    );

    // A single stem stops at the rail on its side.
    let tee = draw('╟', (9, 19));
    assert_eq!(tee.row(9), [3, 5, 6, 7, 8]);
    let tee = draw('╧', (9, 19));
    assert_eq!(tee.column(4), [0, 1, 2, 3, 4, 5, 6, 7, 8, 10]);
}

#[test]
fn dashes_cut_the_line() {
    for size in SIZES {
        for (c, count) in [('┄', 3), ('┅', 3), ('┈', 4), ('╌', 2)] {
            let drawn = draw(c, size);
            let row = drawn.row(size.1 / 2);
            let runs = 1 + row.windows(2).filter(|w| w[1] > w[0] + 1).count();
            // The narrowest cells cannot show every gap of four dashes.
            if size.0 >= 2 * count as u32 {
                assert_eq!(runs, count, "{c} {size:?} {row:?}");
            }
        }
    }
}

#[test]
fn diagonals_join_opposite_corners() {
    for size in SIZES {
        let (w, h) = (size.0 - 1, size.1 - 1);
        let rising = draw('╱', size);
        assert!(rising.at(0, h) > 0 && rising.at(w, 0) > 0, "{size:?}");
        assert_eq!((rising.at(0, 0), rising.at(w, h)), (0, 0), "{size:?}");
        let falling = draw('╲', size);
        assert!(falling.at(0, 0) > 0 && falling.at(w, h) > 0, "{size:?}");
        let cross = draw('╳', size);
        assert!(cross.at(0, 0) > 0 && cross.at(w, 0) > 0, "{size:?}");
    }
}

#[test]
fn blocks_fill_their_part_of_the_cell() {
    for size in SIZES {
        let (width, height) = size;
        assert!(draw('█', size).pixels.iter().all(|&p| p == 255));
        // Halves and quadrants complete each other without overlap.
        for (a, b) in [('▀', '▄'), ('▌', '▐'), ('▚', '▞'), ('▛', '▗')] {
            let (a, b) = (draw(a, size), draw(b, size));
            for (&a, &b) in a.pixels.iter().zip(&b.pixels) {
                assert_eq!(u16::from(a) + u16::from(b), 255, "{size:?}");
            }
        }
        // The eighths grow to a full cell, along the bottom and the left edges.
        let mut lower = 0;
        for c in '▁'..='█' {
            let drawn = draw(c, size);
            let rows = drawn.column(0);
            assert_eq!(rows.last(), Some(&(height - 1)), "{c} {size:?}");
            assert_eq!(drawn.row(height - 1).len(), width as usize);
            assert!(rows.len() >= lower, "{c} {size:?}");
            lower = rows.len();
        }
        let mut left = width as usize;
        for c in '█'..='▏' {
            let drawn = draw(c, size);
            let columns = drawn.row(0);
            assert_eq!(columns.first(), Some(&0), "{c} {size:?}");
            assert_eq!(drawn.column(0).len(), height as usize);
            assert!(columns.len() <= left, "{c} {size:?}");
            left = columns.len();
        }
        assert_eq!(draw('▔', size).column(0).first(), Some(&0));
        assert_eq!(draw('▕', size).row(0).last(), Some(&(width - 1)));
    }
}

#[test]
fn shades_cover_the_whole_cell_evenly() {
    for (c, alpha) in [('░', 63), ('▒', 127), ('▓', 191)] {
        assert!(draw(c, (9, 19)).pixels.iter().all(|&p| p == alpha), "{c}");
    }
}

#[test]
fn powerline_separators_span_the_cell() {
    for size in SIZES {
        let (width, height) = size;
        let (middle, last) = (height / 2, width - 1);
        for (solid, thin, base, tip) in [
            ('\u{E0B0}', '\u{E0B1}', 0, last),
            ('\u{E0B2}', '\u{E0B3}', last, 0),
        ] {
            let solid = draw(solid, size);
            // The base covers its edge but for the corners, and the tip reaches the
            // other one in the middle.
            assert!((1..height - 1).all(|y| solid.at(base, y) > 0), "{size:?}");
            assert_eq!(solid.at(base, middle), 255, "{size:?}");
            assert!(solid.at(tip, middle) > 0, "{size:?}");
            assert_eq!(solid.at(tip, 0), 0, "{size:?}");
            let thin = draw(thin, size);
            assert!(thin.at(tip, middle) > 0, "{size:?}");
            assert!(thin.at(base, 0) > 0 && thin.at(base, height - 1) > 0);
            assert_eq!(thin.at(base, middle), 0, "{size:?}");
        }
    }
}
