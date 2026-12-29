//! The egui drawing of the pane title bars ([`PaneBarLayout`]). It only paints: the
//! window keeps the pointer, which hits the layout, and the hover of a close button comes
//! with it.

use egui::Context;
use egui::epaint::ClippedShape;

use super::canvas::{Canvas, color, faded};
use crate::i18n::UiText;
use crate::renderer::UiFont;
use crate::renderer::chrome::pane_bar::PaneBarLayout;
use crate::renderer::chrome::scene::{
    BUTTON_HOVER, badge_colors, pane_badge_fill, pane_bar_colors, pane_bar_text,
    pane_progress_colors,
};
use crate::theme::palette::UiColors;

/// Character of the close buttons.
const CLOSE: &str = "\u{d7}";

/// The shapes of `bars`, laid out in physical pixels, for a window of `scale`, in
/// `colors` unless a bar has those of its profile, with lines `line_height` pixels high.
pub fn pane_bars(
    ctx: &Context,
    bars: &[PaneBarLayout],
    colors: &UiColors,
    line_height: f32,
    scale: f32,
) -> Vec<ClippedShape> {
    let mut canvas = Canvas::new(ctx, scale);
    for bar in bars {
        pane_bar(
            &mut canvas,
            bar,
            bar.colors.as_ref().unwrap_or(colors),
            line_height,
        );
    }
    canvas.finish()
}

/// One pane title bar: its background, then its title and close button.
fn pane_bar(canvas: &mut Canvas<'_>, bar: &PaneBarLayout, colors: &UiColors, line: f32) {
    let (background, text) =
        pane_bar_colors(colors, bar.background, bar.active, bar.broadcast.is_some());
    let size = UiFont::Chrome.size();
    canvas.fill(bar.rect, color(background));
    if bar.close_hovered {
        canvas.fill(bar.close, faded(text, BUTTON_HOVER));
    }
    if let Some(lock) = bar.private {
        let (fill, ink) = badge_colors(colors, pane_badge_fill(colors, background, text));
        canvas.lock_badge(lock, color(fill), color(ink));
    }
    if let Some(pill) = &bar.pill {
        let (fill, label) = badge_colors(colors, pane_badge_fill(colors, background, text));
        canvas.badge(pill, size, color(fill), color(label));
    }
    if let Some(progress) = &bar.progress {
        canvas.progress(
            progress,
            pane_progress_colors(progress.colors, background, text),
        );
    }
    canvas.text(
        &pane_bar_text(bar),
        bar.title_x,
        bar.title_y,
        line,
        bar.title_width,
        size,
        color(text),
    );
    canvas.centered(
        &UiText::symbol(CLOSE),
        bar.close,
        bar.title_y,
        line,
        size,
        color(text),
    );
}

#[cfg(test)]
mod tests;
