//! The card of the keys shown in presentation mode, at the bottom centre of the panes,
//! one key cap per key. Laid out in pixels here, for the drawing and the toasts which
//! make room for it.

use crate::terminal::layout::Rect;

use super::tab_bar::UiMetrics;
use super::tip::TextLine;

/// Space between the card and the bottom of the panes, in logical pixels.
const MARGIN: f32 = 16.0;
/// Space around the key caps, in logical pixels.
const PADDING: f32 = 10.0;
/// Space between two key caps, in logical pixels.
const GAP: f32 = 8.0;
/// Space on the left and right of the name of a key, in logical pixels.
const CAP_PADDING: f32 = 12.0;
/// Space above and below the name of a key, in logical pixels.
const CAP_VERTICAL_PADDING: f32 = 5.0;
/// Corner radius of the card, in logical pixels.
pub const RADIUS: f32 = 10.0;

/// A key of the card.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyCap {
    pub rect: Rect,
    pub text: TextLine,
}

/// The card laid out in the window, in physical pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct ShownKeysLayout {
    pub rect: Rect,
    /// Scale factor of the window, for the radius and the shadow.
    pub scale: f32,
    /// Oldest first, from left to right.
    pub caps: Vec<KeyCap>,
}

impl ShownKeysLayout {
    /// Lays `labels`, oldest first, out at the bottom centre of `area`, their text
    /// measured by `measure`. The oldest ones which find no room are left out; `None`
    /// when not even the last one does.
    pub fn new(
        labels: &[String],
        area: Rect,
        metrics: UiMetrics,
        mut measure: impl FnMut(&str) -> f32,
    ) -> Option<Self> {
        let scale = metrics.scale;
        let px = |logical: f32| (logical * scale).round();
        let (margin, padding, gap) = (px(MARGIN), px(PADDING), px(GAP));
        let cap_height = metrics.line_height + 2.0 * px(CAP_VERTICAL_PADDING);
        let height = cap_height + 2.0 * padding;
        if height > area.height - 2.0 * margin {
            return None;
        }
        let room = area.width - 2.0 * margin - 2.0 * padding;
        let mut used = 0.0;
        let mut kept = Vec::new();
        for label in labels.iter().rev() {
            let text_width = measure(label).ceil();
            let width = (text_width + 2.0 * px(CAP_PADDING)).max(cap_height);
            let total = if kept.is_empty() {
                width
            } else {
                used + gap + width
            };
            if total > room {
                break;
            }
            used = total;
            kept.push((label, text_width, width));
        }
        if kept.is_empty() {
            return None;
        }
        let rect = Rect {
            x: (area.x + (area.width - used) / 2.0 - padding).round(),
            y: (area.y + area.height - margin - height).round(),
            width: used + 2.0 * padding,
            height,
        };
        let mut x = rect.x + padding;
        let caps = kept
            .into_iter()
            .rev()
            .map(|(label, text_width, width)| {
                let cap = Rect {
                    x,
                    y: rect.y + padding,
                    width,
                    height: cap_height,
                };
                x += width + gap;
                KeyCap {
                    rect: cap,
                    text: TextLine {
                        text: label.clone(),
                        x: (cap.x + (width - text_width) / 2.0).round(),
                        y: cap.y + px(CAP_VERTICAL_PADDING),
                        width: text_width,
                    },
                }
            })
            .collect();
        Some(Self { rect, scale, caps })
    }
}

#[cfg(test)]
mod tests;
