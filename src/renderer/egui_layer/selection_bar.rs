//! The egui painting of the selection bars ([`SelectionBarLayout`]).

use egui::Context;
use egui::epaint::ClippedShape;

use super::canvas::{Canvas, color};
use crate::renderer::UiFont;
use crate::renderer::chrome::scene::DIALOG_BORDER;
use crate::renderer::chrome::selection_bar::{BUTTON_RADIUS, RADIUS, SelectionBarLayout};
use crate::theme::palette::UiColors;

/// Offset and width of the shadow of the bar, in logical pixels.
const SHADOW_DROP: f32 = 4.0;
const SHADOW_BLUR: f32 = 14.0;

/// The shapes of `bars`, laid out in physical pixels, for a window of `scale`, with lines
/// `line_height` pixels high: each card with its shadow, the count, then the buttons,
/// filled so they read as such, the hovered one highlighted and a greyed out one in the
/// inactive tab text color.
pub fn selection_bars(
    ctx: &Context,
    bars: &[SelectionBarLayout],
    colors: &UiColors,
    line_height: f32,
    scale: f32,
) -> Vec<ClippedShape> {
    let mut canvas = Canvas::new(ctx, scale);
    let text = color(colors.palette_text);
    let dim = color(colors.tab_inactive_text);
    let size = UiFont::Chrome.size();
    for bar in bars {
        canvas.clip(bar.content);
        let radius = RADIUS * scale;
        canvas.shadow(bar.rect, radius, SHADOW_DROP * scale, SHADOW_BLUR * scale);
        // The border is the rounded rectangle left around the background.
        canvas.round(bar.rect, radius, color(colors.pane_border));
        let mut inner = bar.rect;
        inner.x += DIALOG_BORDER;
        inner.y += DIALOG_BORDER;
        inner.width -= 2.0 * DIALOG_BORDER;
        inner.height -= 2.0 * DIALOG_BORDER;
        canvas.round(
            inner,
            radius - DIALOG_BORDER,
            color(colors.palette_background),
        );
        if let Some((count, x)) = &bar.count {
            let right = bar
                .buttons
                .first()
                .map_or(bar.rect.x + bar.rect.width, |button| button.rect.x);
            canvas.text(
                count,
                *x,
                bar.text_y,
                line_height,
                (right - x).max(0.0),
                size,
                dim,
            );
        }
        for button in &bar.buttons {
            if button.enabled {
                let fill = if bar.hovered == Some(button.hit) {
                    colors.palette_selection_background
                } else {
                    colors.tab_bar_background
                };
                canvas.round(button.rect, BUTTON_RADIUS * scale, color(fill));
            }
            canvas.text(
                &button.label,
                button.label_x,
                bar.text_y,
                line_height,
                button.label_width,
                size,
                if button.enabled { text } else { dim },
            );
        }
    }
    canvas.finish()
}

#[cfg(test)]
mod tests;
