//! Toasts: short notices in cards stacked in the bottom right corner of the panes, over
//! them, each closed by a click. Laid out in pixels here, for the drawing and the mouse
//! alike.

use crate::terminal::layout::Rect;

use super::tab_bar::UiMetrics;
use super::tip::{TextLine, wrap};

/// Widest a card gets, in logical pixels.
const WIDTH: f32 = 320.0;
/// Narrowest room for the text: in a smaller area, no toast.
const MIN_TEXT_WIDTH: f32 = 120.0;
/// Width of the icon of the level, in logical pixels.
const ICON_WIDTH: f32 = 16.0;
/// Space between the icon and the text, in logical pixels.
const ICON_GAP: f32 = 8.0;
/// Space between two cards of the stack, in logical pixels.
const GAP: f32 = 8.0;
/// Space between the card and the edges of the panes, in logical pixels.
const MARGIN: f32 = 16.0;
/// Space on the left and right of the content, in logical pixels.
const PADDING: f32 = 14.0;
/// Space above and below the text, in logical pixels.
const VERTICAL_PADDING: f32 = 10.0;
/// Corner radius of the card, in logical pixels.
pub const RADIUS: f32 = 8.0;

/// How much a toast matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastLevel {
    Info,
    /// A failure, which stays until the user closes it.
    Error,
}

/// One toast to lay out.
#[derive(Debug, Clone, Copy)]
pub struct ToastEntry<'a> {
    /// What names the toast for the mouse.
    pub id: u64,
    pub level: ToastLevel,
    pub message: &'a str,
}

/// A toast laid out in the window, in physical pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct ToastLayout {
    pub id: u64,
    pub level: ToastLevel,
    pub rect: Rect,
    /// Where the icon of the level goes, centered on the first line.
    pub icon: Rect,
    /// Scale factor of the window, for the radius and the shadow.
    pub scale: f32,
    /// The message, wrapped.
    pub lines: Vec<TextLine>,
    /// The mouse is over the card, drawn hovered.
    pub hovered: bool,
}

impl ToastLayout {
    /// Lays `entry` out in the bottom right corner of `area`, the card no wider than its
    /// text needs, the text measured by `measure`. `None` when `area` has no room for it.
    pub fn new(
        entry: ToastEntry<'_>,
        area: Rect,
        metrics: UiMetrics,
        mut measure: impl FnMut(&str) -> f32,
    ) -> Option<Self> {
        let scale = metrics.scale;
        let px = |logical: f32| (logical * scale).round();
        let (margin, padding) = (px(MARGIN), px(PADDING));
        let indent = px(ICON_WIDTH) + px(ICON_GAP);
        let room = (px(WIDTH).min(area.width - 2.0 * margin) - 2.0 * padding - indent).floor();
        if room < px(MIN_TEXT_WIDTH) {
            return None;
        }
        let texts = wrap_all(entry.message, room, &mut measure);
        let text_width = texts
            .iter()
            .map(|text| measure(text))
            .fold(0.0, f32::max)
            .ceil()
            .min(room);
        let width = text_width + indent + 2.0 * padding;
        let height = texts.len() as f32 * metrics.line_height + 2.0 * px(VERTICAL_PADDING);
        if texts.is_empty() || height > area.height - 2.0 * margin {
            return None;
        }
        let x = (area.x + area.width - margin - width).round();
        let y = (area.y + area.height - margin - height).round();
        let icon = Rect {
            x: x + padding,
            y: y + px(VERTICAL_PADDING),
            width: px(ICON_WIDTH),
            height: metrics.line_height,
        };
        let lines = texts
            .into_iter()
            .enumerate()
            .map(|(index, text)| TextLine {
                text,
                x: x + padding + indent,
                y: icon.y + index as f32 * metrics.line_height,
                width: text_width,
            })
            .collect();
        Some(Self {
            id: entry.id,
            level: entry.level,
            rect: Rect {
                x,
                y,
                width,
                height,
            },
            icon,
            scale,
            lines,
            hovered: false,
        })
    }
}

/// [`wrap`], then the words wider than `width` cut into pieces: a card shows all of a
/// refused text or of a host name.
fn wrap_all(text: &str, width: f32, mut measure: impl FnMut(&str) -> f32) -> Vec<String> {
    let mut lines = Vec::new();
    for line in wrap(text, width, &mut measure) {
        if measure(&line) <= width {
            lines.push(line);
            continue;
        }
        let mut piece = String::new();
        for c in line.chars() {
            piece.push(c);
            if measure(&piece) > width && piece.chars().count() > 1 {
                piece.pop();
                lines.push(std::mem::replace(&mut piece, c.to_string()));
            }
        }
        lines.push(piece);
    }
    lines
}

/// Widest the column of the cards gets from the right edge of the panes, in physical
/// pixels.
pub fn column_width(metrics: UiMetrics) -> f32 {
    ((WIDTH + MARGIN) * metrics.scale).round()
}

/// Lays `entries`, oldest first, out as a stack in the bottom right corner of `area`, the
/// newest at the bottom. The oldest ones which find no room are left out. The cards are
/// given from the top one to the bottom one.
pub fn stack(
    entries: &[ToastEntry<'_>],
    area: Rect,
    metrics: UiMetrics,
    mut measure: impl FnMut(&str) -> f32,
) -> Vec<ToastLayout> {
    let px = |logical: f32| (logical * metrics.scale).round();
    let mut room = area;
    let mut cards = Vec::new();
    for entry in entries.iter().rev() {
        let Some(card) = ToastLayout::new(*entry, room, metrics, &mut measure) else {
            break;
        };
        room.height = (card.rect.y - px(GAP) + px(MARGIN) - room.y).max(0.0);
        cards.push(card);
    }
    cards.reverse();
    cards
}

#[cfg(test)]
mod tests;
