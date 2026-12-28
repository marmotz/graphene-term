//! Tooltip showing the target of the hovered OSC 8 hyperlink: one line of interface
//! text in a box near the mouse, kept inside the window, the URI truncated to the
//! window width.

use super::tab_bar::UiMetrics;
use crate::terminal::layout::Rect;

/// Horizontal space between the text and the box edges, in logical pixels.
const PADDING: f32 = 6.0;
/// Vertical space between the text and the box edges, in logical pixels.
const VERTICAL_PADDING: f32 = 3.0;
/// Distance from the mouse to the box, below the pointer (or above it when the box does
/// not fit below), in logical pixels: clears the pointer's arrow.
const POINTER_GAP: f32 = 18.0;
/// Space kept between the box and the window edges, in logical pixels.
const MARGIN: f32 = 4.0;

/// The tooltip laid out in the window.
#[derive(Debug, Clone, PartialEq)]
pub struct TooltipLayout {
    pub rect: Rect,
    /// The URI, truncated to `text_width` when drawn.
    pub text: String,
    /// Top-left corner of the text.
    pub text_x: f32,
    pub text_y: f32,
    /// Width the text is truncated to.
    pub text_width: f32,
}

impl TooltipLayout {
    /// Lays the tooltip of `uri` out near the `mouse` position (in physical pixels):
    /// below and to the right of the pointer, moved left to stay inside the `window`,
    /// and above the pointer when it does not fit below. The box is as wide as the text
    /// measured by `measure`, at most the window width minus the margins (the text is
    /// then truncated). `None` when the window has no room for it.
    pub fn new(
        uri: &str,
        mouse: (f32, f32),
        window: Rect,
        metrics: UiMetrics,
        measure: impl FnOnce(&str) -> f32,
    ) -> Option<Self> {
        let scale = metrics.scale;
        let (padding, vertical) = (PADDING * scale, VERTICAL_PADDING * scale);
        let (gap, margin) = (POINTER_GAP * scale, MARGIN * scale);
        let widest = window.width - 2.0 * margin;
        let height = (metrics.line_height + 2.0 * vertical).round();
        if uri.is_empty() || widest <= 2.0 * padding || height > window.height - 2.0 * margin {
            return None;
        }
        let width = (measure(uri) + 2.0 * padding).min(widest).round();

        let (left, right) = (window.x + margin, window.x + window.width - margin);
        let x = mouse.0.min(right - width).max(left).round();
        let (top, bottom) = (window.y + margin, window.y + window.height - margin);
        let below = mouse.1 + gap;
        let y = if below + height <= bottom {
            below.max(top)
        } else {
            // Above the pointer, as close as the window allows.
            (mouse.1 - gap - height).min(bottom - height).max(top)
        }
        .round();

        Some(Self {
            rect: Rect {
                x,
                y,
                width,
                height,
            },
            text: uri.to_owned(),
            text_x: x + padding,
            text_y: y + vertical,
            text_width: (width - 2.0 * padding).max(0.0),
        })
    }
}

#[cfg(test)]
mod tests;
