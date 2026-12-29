//! Counter badge (pure, no GPU access): the pill showing how many notifications of a
//! pane, or of the panes of a tab, are still unseen, laid out at the right end of a
//! title, just before the close button.

use super::tab_bar::UiMetrics;
use crate::terminal::layout::Rect;

/// Largest count shown as is: above, the badge reads `99+`.
pub const MAX_SHOWN: u32 = 99;

/// Width of a digit of the interface font, relative to its line height. The font is
/// proportional: an estimate that keeps the pill around its label.
const DIGIT_WIDTH: f32 = 0.5;

/// Space between the pill and the close button after it, and between the title and
/// the pill, relative to the padding of the bar.
const GAP: f32 = 0.5;

/// The text of a badge counting `count`, `None` at 0: nothing to show.
pub fn label(count: u32) -> Option<String> {
    match count {
        0 => None,
        1..=MAX_SHOWN => Some(count.to_string()),
        _ => Some(format!("{MAX_SHOWN}+")),
    }
}

/// A badge laid out in a bar.
#[derive(Debug, Clone, PartialEq)]
pub struct Pill {
    /// Rounded rectangle of the badge, one text line high.
    pub rect: Rect,
    pub label: String,
    /// Left edge of the label, centered in the pill.
    pub label_x: f32,
}

impl Pill {
    /// The badge counting `count`, ending `GAP` before `right` (the left edge of the
    /// close button), its line starting at `line_y`. `None` at 0.
    pub fn new(count: u32, right: f32, line_y: f32, metrics: UiMetrics) -> Option<Self> {
        let label = label(count)?;
        let line = metrics.line_height;
        let padding = metrics.padding();
        let text_width = label.chars().count() as f32 * line * DIGIT_WIDTH;
        let width = (text_width + padding).max(line).round();
        let x = (right - padding * GAP - width).round();
        Some(Self {
            rect: Rect {
                x,
                y: line_y,
                width,
                height: line,
            },
            label_x: (x + (width - text_width) / 2.0).round(),
            label,
        })
    }

    /// Width the pill takes from the title before it, gap included.
    pub fn room(&self, metrics: UiMetrics) -> f32 {
        self.rect.width + metrics.padding() * GAP
    }
}

/// Side of the lock of a private pane or tab, relative to the line height.
const LOCK_SIDE: f32 = 0.9;

/// The lock badge of a private pane or tab, put before a title starting at `title_x`
/// with `title_width` of room, centered on `middle`: its square and the room it takes
/// from the title. A title too narrow for it gets an empty square, taking none.
pub fn lock_before(title_x: f32, title_width: f32, middle: f32, metrics: UiMetrics) -> (Rect, f32) {
    let side = (metrics.line_height * LOCK_SIDE).round();
    let room = side + (metrics.padding() * GAP).round();
    let (side, room) = if room <= title_width {
        (side, room)
    } else {
        (0.0, 0.0)
    };
    let rect = Rect {
        x: title_x.round(),
        y: (middle - side / 2.0).round(),
        width: side,
        height: side,
    };
    (rect, room)
}

#[cfg(test)]
mod tests;
