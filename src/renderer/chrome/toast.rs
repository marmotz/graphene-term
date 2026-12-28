//! A toast: a short notice in a card in the bottom right corner of the panes, over them,
//! closed by a click. Laid out in pixels here, for the drawing and the mouse alike.

use crate::terminal::layout::Rect;

use super::tab_bar::UiMetrics;
use super::tip::{TextLine, wrap};

/// Widest the card gets, in logical pixels.
const WIDTH: f32 = 320.0;
/// Narrowest room for the text: in a smaller area, no toast.
const MIN_TEXT_WIDTH: f32 = 120.0;
/// Space between the card and the edges of the panes, in logical pixels.
const MARGIN: f32 = 16.0;
/// Space on the left and right of the text, in logical pixels.
const PADDING: f32 = 14.0;
/// Space above and below the text, in logical pixels.
const VERTICAL_PADDING: f32 = 10.0;
/// Corner radius of the card, in logical pixels.
pub const RADIUS: f32 = 8.0;

/// The toast laid out in the window, in physical pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct ToastLayout {
    pub rect: Rect,
    /// Scale factor of the window, for the radius and the shadow.
    pub scale: f32,
    /// The message, wrapped.
    pub lines: Vec<TextLine>,
    /// The mouse is over the card, drawn hovered.
    pub hovered: bool,
}

impl ToastLayout {
    /// Lays `message` out in the bottom right corner of `area`, the card no wider than
    /// its text needs, the text measured by `measure`. `None` when `area` has no room
    /// for it.
    pub fn new(
        message: &str,
        area: Rect,
        metrics: UiMetrics,
        mut measure: impl FnMut(&str) -> f32,
    ) -> Option<Self> {
        let scale = metrics.scale;
        let px = |logical: f32| (logical * scale).round();
        let (margin, padding) = (px(MARGIN), px(PADDING));
        let room = (px(WIDTH).min(area.width - 2.0 * margin) - 2.0 * padding).floor();
        if room < px(MIN_TEXT_WIDTH) {
            return None;
        }
        let texts = wrap(message, room, &mut measure);
        let text_width = texts
            .iter()
            .map(|text| measure(text))
            .fold(0.0, f32::max)
            .ceil()
            .min(room);
        let width = text_width + 2.0 * padding;
        let height = texts.len() as f32 * metrics.line_height + 2.0 * px(VERTICAL_PADDING);
        if texts.is_empty() || height > area.height - 2.0 * margin {
            return None;
        }
        let x = (area.x + area.width - margin - width).round();
        let y = (area.y + area.height - margin - height).round();
        let lines = texts
            .into_iter()
            .enumerate()
            .map(|(index, text)| TextLine {
                text,
                x: x + padding,
                y: y + px(VERTICAL_PADDING) + index as f32 * metrics.line_height,
                width: text_width,
            })
            .collect();
        Some(Self {
            rect: Rect {
                x,
                y,
                width,
                height,
            },
            scale,
            lines,
            hovered: false,
        })
    }
}

#[cfg(test)]
mod tests;
