//! Bar of the selected blocks (pure, no GPU access): a floating strip at the bottom
//! center of the pane content, over its rows, holding the number of selected blocks and
//! the Copy, Export and Cancel buttons. Nothing reflows under it.
//!
//! A narrow pane shortens the count to its number, then drops it; in a narrower one
//! still, the buttons share the width and their labels are truncated.

use super::tab_bar::UiMetrics;
use crate::terminal::PaneId;
use crate::terminal::layout::Rect;

/// Gap between the bar and the edges of the pane content, in logical pixels.
pub const MARGIN: f32 = 8.0;
/// Room between the edge of the bar and its buttons, in logical pixels.
pub const INSET: f32 = 4.0;
/// Room above and below a line of text in a button, in logical pixels.
pub const ROW_PADDING: f32 = 3.0;
/// Room on each side of a label, in logical pixels.
pub const TEXT_PADDING: f32 = 10.0;
/// Gap between two buttons, in logical pixels.
pub const GAP: f32 = 4.0;
/// Corner radius of the bar, in logical pixels.
pub const RADIUS: f32 = 8.0;
/// Corner radius of a button, in logical pixels.
pub const BUTTON_RADIUS: f32 = 5.0;

/// What the mouse is over in a selection bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionBarHit {
    Copy,
    Export,
    Cancel,
    /// The rest of the bar: the count, the gaps, a greyed out button.
    Bar,
}

/// What the bar shows, read from the pane's block selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectionBarView {
    /// Number of selected blocks.
    pub count: usize,
    /// "N blocks selected".
    pub label: String,
    pub copy: String,
    pub export: String,
    pub cancel: String,
    /// A selected block can be exported; Export is greyed out otherwise.
    pub exportable: bool,
}

/// A button of the bar.
#[derive(Debug, Clone, PartialEq)]
pub struct SelectionButton {
    pub hit: SelectionBarHit,
    pub rect: Rect,
    pub label: String,
    /// Where the label starts, and the width it is truncated to.
    pub label_x: f32,
    pub label_width: f32,
    pub enabled: bool,
}

/// The selection bar of one pane, in physical pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct SelectionBarLayout {
    pub pane: PaneId,
    /// The pane content the bar floats over, which it never leaves.
    pub content: Rect,
    pub rect: Rect,
    /// The count and where it starts; `None` in a pane too narrow for it.
    pub count: Option<(String, f32)>,
    /// Top of every line of text in the bar.
    pub text_y: f32,
    pub buttons: Vec<SelectionButton>,
    /// The button under the mouse, drawn hovered.
    pub hovered: Option<SelectionBarHit>,
}

impl SelectionBarLayout {
    /// The bar of `pane` showing `view` at the bottom of `content`, the pane's content
    /// under its title bar. Texts are measured by `measure` in pixels. `None` in a pane
    /// without room for it.
    pub fn new(
        pane: PaneId,
        content: Rect,
        view: &SelectionBarView,
        metrics: UiMetrics,
        mut measure: impl FnMut(&str) -> f32,
    ) -> Option<Self> {
        let scale = metrics.scale;
        let (margin, inset) = (MARGIN * scale, INSET * scale);
        let (row_padding, text_padding) = (ROW_PADDING * scale, TEXT_PADDING * scale);
        let gap = GAP * scale;
        let available = (content.width - 2.0 * margin).floor();

        let labels = [
            (SelectionBarHit::Copy, &view.copy, true),
            (SelectionBarHit::Export, &view.export, view.exportable),
            (SelectionBarHit::Cancel, &view.cancel, true),
        ]
        .map(|(hit, label, enabled)| (hit, label, enabled, measure(label)));
        let gaps = gap * (labels.len() - 1) as f32;
        let buttons_width = labels
            .iter()
            .map(|label| (label.3 + 2.0 * text_padding).round())
            .sum::<f32>()
            + gaps;
        let short = view.count.to_string();
        let count = [view.label.as_str(), short.as_str()]
            .into_iter()
            .map(|text| (text, (measure(text) + 2.0 * text_padding).round()))
            .find(|(_, width)| 2.0 * inset + width + buttons_width <= available);
        let count_width = count.map_or(0.0, |(_, width)| width);
        let width = (2.0 * inset + count_width + buttons_width).min(available);
        // How much each button gives up where they do not fit.
        let excess = (2.0 * inset + count_width + buttons_width - width) / labels.len() as f32;
        if width <= 2.0 * inset + gaps {
            return None;
        }

        let button_height = (metrics.line_height + 2.0 * row_padding).round();
        let height = (button_height + 2.0 * inset).round().min(content.height);
        let rect = Rect {
            x: (content.x + (content.width - width) / 2.0).round(),
            y: (content.y + content.height - margin - height)
                .max(content.y)
                .round(),
            width: width.round(),
            height,
        };
        let text_y = rect.y + inset + row_padding;
        let count = count.map(|(text, _)| (text.to_owned(), rect.x + inset + text_padding));
        let mut x = rect.x + inset + count_width;
        let buttons = labels
            .into_iter()
            .map(|(hit, label, enabled, label_width)| {
                let width = ((label_width + 2.0 * text_padding).round() - excess).max(0.0);
                let rect = Rect {
                    x,
                    y: rect.y + inset,
                    width,
                    height: button_height,
                };
                x += width + gap;
                // Centered; in a button too narrow, from its left edge, truncated.
                let spare = ((width - label_width) / 2.0).max(text_padding.min(width / 8.0));
                SelectionButton {
                    hit,
                    rect,
                    label: label.clone(),
                    label_x: rect.x + spare,
                    label_width: (width - spare).max(0.0),
                    enabled,
                }
            })
            .collect();

        Some(Self {
            pane,
            content,
            rect,
            count,
            text_y,
            buttons,
            hovered: None,
        })
    }

    /// What is under the pixel `(x, y)`: a button, else the rest of the bar. A greyed
    /// out button is the bar.
    pub fn hit(&self, x: f32, y: f32) -> Option<SelectionBarHit> {
        if !self.rect.contains(x, y) || !self.content.contains(x, y) {
            return None;
        }
        let hit = self
            .buttons
            .iter()
            .find(|button| button.rect.contains(x, y))
            .filter(|button| button.enabled)
            .map_or(SelectionBarHit::Bar, |button| button.hit);
        Some(hit)
    }
}

#[cfg(test)]
mod tests;
