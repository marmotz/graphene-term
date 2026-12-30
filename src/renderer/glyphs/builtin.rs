//! Box drawing, block elements and Powerline separators, drawn by the terminal instead
//! of taken from a font (pure): an alpha mask of the size of the cell, so that the
//! strokes of neighbor cells touch whatever the font, line height and letter spacing.
//!
//! Positions of straight strokes are whole pixels and depend on the size of the mask
//! alone. The thickness of a stroke depends on the height only: cells of one row differ
//! by a pixel in width when the cell width is fractional, and must still line up.

/// Whether `c` is drawn by the terminal: U+2500 to U+259F and U+E0B0 to U+E0B3.
pub fn is_builtin(c: char) -> bool {
    matches!(c, '\u{2500}'..='\u{259F}' | '\u{E0B0}'..='\u{E0B3}')
}

/// Arm of a box drawing character: none.
const NONE: u8 = 0;
/// Arm of one light stroke.
const LIGHT: u8 = 1;
/// Arm of one heavy stroke, twice as thick.
const HEAVY: u8 = 2;
/// Arm of two light strokes, a light stroke apart.
const DOUBLE: u8 = 3;

/// Arms of U+2500 to U+257F, as the digits `up right down left`. 0 for the dashes, arcs
/// and diagonals, drawn apart.
#[rustfmt::skip]
const ARMS: [u16; 128] = [
    // U+2500
    101, 202, 1010, 2020, 0, 0, 0, 0, 0, 0, 0, 0, 110, 210, 120, 220,
    // U+2510
    11, 12, 21, 22, 1100, 1200, 2100, 2200, 1001, 1002, 2001, 2002, 1110, 1210, 2110, 1120,
    // U+2520
    2120, 2210, 1220, 2220, 1011, 1012, 2011, 1021, 2021, 2012, 1022, 2022, 111, 112, 211, 212,
    // U+2530
    121, 122, 221, 222, 1101, 1102, 1201, 1202, 2101, 2102, 2201, 2202, 1111, 1112, 1211, 1212,
    // U+2540
    2111, 1121, 2121, 2112, 2211, 1122, 1221, 2212, 1222, 2122, 2221, 2222, 0, 0, 0, 0,
    // U+2550
    303, 3030, 310, 130, 330, 13, 31, 33, 1300, 3100, 3300, 1003, 3001, 3003, 1310, 3130,
    // U+2560
    3330, 1013, 3031, 3033, 313, 131, 333, 1303, 3101, 3303, 1313, 3131, 3333, 0, 0, 0,
    // U+2570
    0, 0, 0, 0, 1, 1000, 100, 10, 2, 2000, 200, 20, 201, 1020, 102, 2010,
];

/// The alpha mask of `c`, a character of [`is_builtin`], in a cell of `width` x `height`
/// pixels, row by row.
pub fn mask(c: char, width: u32, height: u32) -> Vec<u8> {
    let mut canvas = Canvas::new(width as i32, height as i32);
    match u32::from(c) {
        code @ 0x2504..=0x250B => {
            let index = code - 0x2504;
            let dashes = if index < 4 { 3 } else { 4 };
            canvas.dashes(dashes, index % 2 == 1, index % 4 >= 2);
        }
        code @ 0x254C..=0x254F => {
            let index = code - 0x254C;
            canvas.dashes(2, index % 2 == 1, index >= 2);
        }
        0x256D => canvas.arc(1.0, 1.0),
        0x256E => canvas.arc(-1.0, 1.0),
        0x256F => canvas.arc(-1.0, -1.0),
        0x2570 => canvas.arc(1.0, -1.0),
        0x2571 => canvas.diagonal(false),
        0x2572 => canvas.diagonal(true),
        0x2573 => {
            canvas.diagonal(false);
            canvas.diagonal(true);
        }
        code @ 0x2500..=0x257F => canvas.arms(ARMS[(code - 0x2500) as usize]),
        code @ 0x2580..=0x259F => canvas.block(code),
        0xE0B0 => canvas.triangle(false),
        0xE0B2 => canvas.triangle(true),
        0xE0B1 => canvas.chevron(false),
        0xE0B3 => canvas.chevron(true),
        _ => {}
    }
    canvas.pixels
}

/// The arms of a line character, each [`NONE`], [`LIGHT`], [`HEAVY`] or [`DOUBLE`].
#[derive(Debug, Clone, Copy)]
struct Arms {
    up: u8,
    right: u8,
    down: u8,
    left: u8,
}

/// A mask being drawn.
struct Canvas {
    width: i32,
    height: i32,
    pixels: Vec<u8>,
}

impl Canvas {
    fn new(width: i32, height: i32) -> Self {
        Self {
            width,
            height,
            pixels: vec![0; (width * height).max(0) as usize],
        }
    }

    /// Thickness of a light stroke.
    fn light(&self) -> i32 {
        ((self.height + 8) / 16).max(1)
    }

    fn thickness(&self, arm: u8) -> i32 {
        match arm {
            HEAVY => 2 * self.light(),
            _ => self.light(),
        }
    }

    /// First column of a vertical stroke `thickness` wide, centered.
    fn column(&self, thickness: i32) -> i32 {
        (self.width - thickness) / 2
    }

    /// First row of a horizontal stroke `thickness` high, centered.
    fn row(&self, thickness: i32) -> i32 {
        (self.height - thickness) / 2
    }

    /// Fills the columns `x0..x1` of the rows `y0..y1` with `alpha`, clipped.
    fn fill(&mut self, [x0, x1]: [i32; 2], [y0, y1]: [i32; 2], alpha: u8) {
        let (x0, x1) = (x0.max(0), x1.min(self.width));
        for y in y0.max(0)..y1.min(self.height) {
            for x in x0..x1 {
                self.pixels[(y * self.width + x) as usize] = alpha;
            }
        }
    }

    fn rect(&mut self, x: [i32; 2], y: [i32; 2]) {
        self.fill(x, y, u8::MAX);
    }

    /// Covers each pixel with `coverage` of its center, from 0 to 1, over what is there.
    fn paint(&mut self, coverage: impl Fn(f32, f32) -> f32) {
        for y in 0..self.height {
            for x in 0..self.width {
                let value = coverage(x as f32 + 0.5, y as f32 + 0.5).clamp(0.0, 1.0);
                let pixel = &mut self.pixels[(y * self.width + x) as usize];
                *pixel = (*pixel).max((value * 255.0).round() as u8);
            }
        }
    }

    /// The lines and junctions of `code`, see [`ARMS`].
    fn arms(&mut self, code: u16) {
        let [up, right, down, left] = [1000, 100, 10, 1].map(|unit| (code / unit % 10) as u8);
        let arms = Arms {
            up,
            right,
            down,
            left,
        };
        self.horizontal_arms(arms);
        self.vertical_arms(arms);
    }

    /// The left and right arms of a line character.
    fn horizontal_arms(&mut self, arms: Arms) {
        let Arms {
            up,
            right,
            down,
            left,
        } = arms;
        let light = self.light();
        // Rails of the double strokes: left and right columns, top and bottom rows.
        let (cx, cy) = (self.column(light), self.row(light));
        let (near_x, far_x) = (cx - light, cx + light);
        let (near_y, far_y) = (cy - light, cy + light);
        // A single arm reaches across the thickest vertical stroke.
        let across = |own: u8| match (up, down) {
            (NONE, NONE) => self.thickness(own),
            _ => self.thickness(up).max(self.thickness(down)),
        };
        let (across_right, across_left) = (across(right), across(left));
        let double_x = up == DOUBLE || down == DOUBLE;
        // A single stem ending on a double line stops at the rail on its side.
        let tee_x = up == DOUBLE && down == DOUBLE;
        let width = self.width;

        match right {
            NONE => {}
            DOUBLE => {
                for (y, same, opposite) in [(near_y, up, down), (far_y, down, up)] {
                    let start = match (same, opposite) {
                        (DOUBLE, _) => far_x,
                        (_, DOUBLE) => near_x,
                        _ => cx,
                    };
                    self.rect([start, width], [y, y + light]);
                }
            }
            arm => {
                let thickness = self.thickness(arm);
                let start = match (double_x, tee_x && left == NONE) {
                    (_, true) => far_x,
                    (true, false) => near_x,
                    (false, _) => self.column(across_right),
                };
                let y = self.row(thickness);
                self.rect([start, width], [y, y + thickness]);
            }
        }
        match left {
            NONE => {}
            DOUBLE => {
                for (y, same, opposite) in [(near_y, up, down), (far_y, down, up)] {
                    let end = match (same, opposite) {
                        (DOUBLE, _) => near_x,
                        (_, DOUBLE) => far_x,
                        _ => cx,
                    };
                    self.rect([0, end + light], [y, y + light]);
                }
            }
            arm => {
                let thickness = self.thickness(arm);
                let end = match (double_x, tee_x && right == NONE) {
                    (_, true) => near_x + light,
                    (true, false) => far_x + light,
                    (false, _) => self.column(across_left) + across_left,
                };
                let y = self.row(thickness);
                self.rect([0, end], [y, y + thickness]);
            }
        }
    }

    /// The top and bottom arms of a line character.
    fn vertical_arms(&mut self, arms: Arms) {
        let Arms {
            up,
            right,
            down,
            left,
        } = arms;
        let light = self.light();
        let (cx, cy) = (self.column(light), self.row(light));
        let (near_x, far_x) = (cx - light, cx + light);
        let (near_y, far_y) = (cy - light, cy + light);
        let across = |own: u8| match (left, right) {
            (NONE, NONE) => self.thickness(own),
            _ => self.thickness(left).max(self.thickness(right)),
        };
        let (across_up, across_down) = (across(up), across(down));
        let double_y = left == DOUBLE || right == DOUBLE;
        let tee_y = left == DOUBLE && right == DOUBLE;
        let height = self.height;

        match down {
            NONE => {}
            DOUBLE => {
                for (x, same, opposite) in [(near_x, left, right), (far_x, right, left)] {
                    let start = match (same, opposite) {
                        (DOUBLE, _) => far_y,
                        (_, DOUBLE) => near_y,
                        _ => cy,
                    };
                    self.rect([x, x + light], [start, height]);
                }
            }
            arm => {
                let thickness = self.thickness(arm);
                let start = match (double_y, tee_y && up == NONE) {
                    (_, true) => far_y,
                    (true, false) => near_y,
                    (false, _) => self.row(across_down),
                };
                let x = self.column(thickness);
                self.rect([x, x + thickness], [start, height]);
            }
        }
        match up {
            NONE => {}
            DOUBLE => {
                for (x, same, opposite) in [(near_x, left, right), (far_x, right, left)] {
                    let end = match (same, opposite) {
                        (DOUBLE, _) => near_y,
                        (_, DOUBLE) => far_y,
                        _ => cy,
                    };
                    self.rect([x, x + light], [0, end + light]);
                }
            }
            arm => {
                let thickness = self.thickness(arm);
                let end = match (double_y, tee_y && down == NONE) {
                    (_, true) => near_y + light,
                    (true, false) => far_y + light,
                    (false, _) => self.row(across_up) + across_up,
                };
                let x = self.column(thickness);
                self.rect([x, x + thickness], [0, end]);
            }
        }
    }

    /// A line cut in `count` dashes, each in the middle of its share of the cell.
    fn dashes(&mut self, count: i32, heavy: bool, vertical: bool) {
        let thickness = self.thickness(if heavy { HEAVY } else { LIGHT });
        let length = if vertical { self.height } else { self.width };
        for index in 0..count {
            let (start, end) = (length * index / count, length * (index + 1) / count);
            let share = end - start;
            let gap = self.light().max(share / 4).min(share - 1);
            let dash = [start + gap / 2, end - (gap - gap / 2)];
            if vertical {
                let x = self.column(thickness);
                self.rect([x, x + thickness], dash);
            } else {
                let y = self.row(thickness);
                self.rect(dash, [y, y + thickness]);
            }
        }
    }

    /// A rounded corner: a quarter circle joining the middles of two edges, `side_x` and
    /// `side_y` telling towards which (1 for right and bottom, -1 for left and top).
    fn arc(&mut self, side_x: f32, side_y: f32) {
        let light = self.light();
        let half = light as f32 / 2.0;
        // Center lines of the straight strokes, which the arc continues.
        let x = self.column(light) as f32 + half;
        let y = self.row(light) as f32 + half;
        // Half a pixel short of the nearest edge, so that the edge pixels are those of
        // the straight stroke.
        let nearest = x
            .min(self.width as f32 - x)
            .min(y)
            .min(self.height as f32 - y);
        let radius = (nearest - 0.5).max(0.0);
        self.paint(|px, py| {
            let (dx, dy) = (side_x * (px - x), side_y * (py - y));
            let distance = if dx < radius && dy < radius {
                (radius - (radius - dx).hypot(radius - dy)).abs()
            } else if dx >= radius && dy >= radius {
                f32::INFINITY
            } else if dx >= radius {
                dy.abs()
            } else {
                dx.abs()
            };
            half + 0.5 - distance
        });
    }

    /// A line from a corner to the opposite one, from the top left one when `falling`.
    fn diagonal(&mut self, falling: bool) {
        let (width, height) = (self.width as f32, self.height as f32);
        let half = self.light() as f32 / 2.0;
        let length = width.hypot(height);
        self.paint(|x, y| {
            let x = if falling { x } else { width - x };
            half + 0.5 - (x * height - y * width).abs() / length
        });
    }

    /// A block element or a shade, U+2580 to U+259F.
    fn block(&mut self, code: u32) {
        let (width, height) = (self.width, self.height);
        // `eighths` eighths of `length`, rounded.
        let part = |length: i32, eighths: i32| (length * eighths + 4) / 8;
        let (middle_x, middle_y) = (part(width, 4), part(height, 4));
        let all_x = [0, width];
        let all_y = [0, height];
        match code {
            0x2580 => self.rect(all_x, [0, middle_y]),
            // Lower eighths, one to a full block.
            0x2581..=0x2588 => {
                let eighths = (code - 0x2580) as i32;
                let top = part(height, 8 - eighths).min(height - 1);
                self.rect(all_x, [top, height]);
            }
            // Left eighths, seven to one.
            0x2589..=0x258F => {
                let eighths = (0x2590 - code) as i32;
                self.rect([0, part(width, eighths).max(1)], all_y);
            }
            0x2590 => self.rect([middle_x, width], all_y),
            // Shades, as an even alpha so that neighbor cells show no seam.
            0x2591..=0x2593 => {
                let quarters = code - 0x2590;
                self.fill(all_x, all_y, (quarters * 255 / 4) as u8);
            }
            0x2594 => self.rect(all_x, [0, part(height, 1).max(1)]),
            0x2595 => self.rect([width - part(width, 1).max(1), width], all_y),
            _ => {
                // Quadrants of U+2596 to U+259F: upper left, upper right, lower left
                // and lower right, as bits.
                const QUADRANTS: [u8; 10] = [
                    0b0100, 0b1000, 0b0001, 0b1101, 0b1001, 0b0111, 0b1011, 0b0010, 0b0110, 0b1110,
                ];
                let quadrants = QUADRANTS[(code - 0x2596) as usize];
                let (left, right) = ([0, middle_x], [middle_x, width]);
                let (top, bottom) = ([0, middle_y], [middle_y, height]);
                for (bit, x, y) in [
                    (0b0001, left, top),
                    (0b0010, right, top),
                    (0b0100, left, bottom),
                    (0b1000, right, bottom),
                ] {
                    if quadrants & bit != 0 {
                        self.rect(x, y);
                    }
                }
            }
        }
    }

    /// The solid Powerline separator: a triangle on the whole height of the left edge
    /// (the right one when `mirrored`), its tip in the middle of the opposite one.
    fn triangle(&mut self, mirrored: bool) {
        /// Samples per pixel side.
        const SAMPLES: u8 = 4;
        let (width, height) = (self.width as f32, self.height as f32);
        let offset = |sample: u8| (f32::from(sample) + 0.5) / f32::from(SAMPLES) - 0.5;
        self.paint(|x, y| {
            let x = if mirrored { width - x } else { x };
            let inside = (0..SAMPLES)
                .flat_map(|i| (0..SAMPLES).map(move |j| (offset(i), offset(j))))
                .filter(|&(dx, dy)| {
                    let reach = 1.0 - (2.0 * (y + dy) / height - 1.0).abs();
                    x + if mirrored { -dx } else { dx } <= width * reach
                })
                .count();
            inside as f32 / f32::from(SAMPLES * SAMPLES)
        });
    }

    /// The thin Powerline separator: the two free sides of [`Self::triangle`].
    fn chevron(&mut self, mirrored: bool) {
        let (width, height) = (self.width as f32, self.height as f32);
        let half = self.light() as f32 / 2.0;
        let middle = height / 2.0;
        self.paint(|x, y| {
            let x = if mirrored { width - x } else { x };
            // Both sides are the same segment, mirrored around the middle row.
            let y = middle - (y - middle).abs();
            let along = ((x * width + y * middle) / (width * width + middle * middle)).min(1.0);
            let distance = (x - along * width).hypot(y - along * middle);
            half + 0.5 - distance
        });
    }
}

#[cfg(test)]
mod tests;
