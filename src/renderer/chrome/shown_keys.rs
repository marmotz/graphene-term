//! The card of the keys shown in presentation mode, at the bottom centre of the panes:
//! one keyboard key per key, the keys of a combination side by side. Laid out in pixels
//! here, for the drawing and the toasts which make room for it.

use crate::input::shown_keys::{KeyGroup, Legend, Symbol};
use crate::terminal::layout::Rect;

use super::tab_bar::UiMetrics;
use super::tip::TextLine;

/// Space between the card and the bottom of the panes, in logical pixels.
const MARGIN: f32 = 16.0;
/// Space around the key caps, in logical pixels.
const PADDING: f32 = 10.0;
/// Space between two keys of a combination, in logical pixels.
const GAP: f32 = 4.0;
/// Space between two key presses, in logical pixels.
const GROUP_GAP: f32 = 16.0;
/// Space on the left and right of the name of a key, in logical pixels.
const CAP_PADDING: f32 = 12.0;
/// Height of a key, in lines of text.
const CAP_LINES: f32 = 2.0;
/// Corner radius of the card, in logical pixels.
pub const RADIUS: f32 = 10.0;

/// What a key cap holds.
#[derive(Debug, Clone, PartialEq)]
pub enum CapLegend {
    Text(TextLine),
    Symbol(Symbol),
}

/// A key of the card.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyCap {
    pub rect: Rect,
    pub legend: CapLegend,
}

/// The card laid out in the window, in physical pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct ShownKeysLayout {
    pub rect: Rect,
    /// Scale factor of the window, for the radius and the shadow.
    pub scale: f32,
    /// Oldest first, from left to right.
    pub caps: Vec<KeyCap>,
    /// The counts of the repeated presses (`×3`), after their keys.
    pub counts: Vec<TextLine>,
}

/// A press measured: the width of each of its keys, with its text, and of its count.
struct Measured<'a> {
    keys: Vec<(&'a Legend, f32, f32)>,
    count: Option<(String, f32)>,
    width: f32,
}

impl ShownKeysLayout {
    /// Lays `groups`, oldest first, out at the bottom centre of `area`, their text
    /// measured by `measure`. The oldest presses which find no room are left out;
    /// `None` when not even the last one does.
    pub fn new(
        groups: &[KeyGroup],
        area: Rect,
        metrics: UiMetrics,
        mut measure: impl FnMut(&str) -> f32,
    ) -> Option<Self> {
        let scale = metrics.scale;
        let px = |logical: f32| (logical * scale).round();
        let (margin, padding) = (px(MARGIN), px(PADDING));
        let (gap, group_gap) = (px(GAP), px(GROUP_GAP));
        let cap_height = (metrics.line_height * CAP_LINES).round();
        let height = cap_height + 2.0 * padding;
        if height > area.height - 2.0 * margin {
            return None;
        }
        let room = area.width - 2.0 * margin - 2.0 * padding;
        let mut used = 0.0;
        let mut kept: Vec<Measured<'_>> = Vec::new();
        for group in groups.iter().rev() {
            let mut width = 0.0;
            let keys: Vec<_> = group
                .legends
                .iter()
                .map(|legend| {
                    let text_width = match legend {
                        Legend::Text(text) => measure(text).ceil(),
                        Legend::Symbol(_) => 0.0,
                    };
                    let cap = (text_width + 2.0 * px(CAP_PADDING)).max(cap_height);
                    width += cap;
                    (legend, text_width, cap)
                })
                .collect();
            width += gap * keys.len().saturating_sub(1) as f32;
            let count = (group.count > 1).then(|| {
                let text = format!("×{}", group.count);
                let text_width = measure(&text).ceil();
                (text, text_width)
            });
            if let Some((_, text_width)) = &count {
                width += gap + text_width;
            }
            let total = if kept.is_empty() {
                width
            } else {
                used + group_gap + width
            };
            if total > room {
                break;
            }
            used = total;
            kept.push(Measured { keys, count, width });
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
        let y = rect.y + padding;
        let text_y = (y + (cap_height - metrics.line_height) / 2.0).round();
        let (mut caps, mut counts) = (Vec::new(), Vec::new());
        let mut start = rect.x + padding;
        for group in kept.into_iter().rev() {
            let mut x = start;
            for (legend, text_width, width) in group.keys {
                let cap = Rect {
                    x,
                    y,
                    width,
                    height: cap_height,
                };
                x += width + gap;
                let legend = match legend {
                    Legend::Text(text) => CapLegend::Text(TextLine {
                        text: text.clone(),
                        x: (cap.x + (width - text_width) / 2.0).round(),
                        y: text_y,
                        width: text_width,
                    }),
                    Legend::Symbol(symbol) => CapLegend::Symbol(*symbol),
                };
                caps.push(KeyCap { rect: cap, legend });
            }
            if let Some((text, width)) = group.count {
                counts.push(TextLine {
                    text,
                    x,
                    y: text_y,
                    width,
                });
            }
            start += group.width + group_gap;
        }
        Some(Self {
            rect,
            scale,
            caps,
            counts,
        })
    }
}

#[cfg(test)]
mod tests;
