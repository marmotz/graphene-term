//! The egui drawing of the strips across the window: the banners at its top
//! ([`PaintedBanner`]) and the help of the hint mode over the tab bar. It only paints:
//! the window keeps the pointer, which hits the banner layouts.

use egui::Context;
use egui::epaint::ClippedShape;

use super::canvas::{Canvas, color};
use crate::renderer::UiFont;
use crate::renderer::banner::PaintedBanner;
use crate::renderer::chrome::scene::{ACTIVE_BORDER, blend};
use crate::renderer::chrome::tab_bar::UiMetrics;
use crate::terminal::layout::Rect;
use crate::theme::palette::UiColors;

/// Share of the appearance of the help of the hint mode spent reaching its color.
const HINT_FLASH: f32 = 1.0 / 3.0;

/// The shapes of `banners`: each its strip, then its message and its actions, in lines
/// of `line_height` pixels centered in the strip.
pub fn banners(
    ctx: &Context,
    banners: &[PaintedBanner],
    line_height: f32,
    scale: f32,
) -> Vec<ClippedShape> {
    let mut canvas = Canvas::new(ctx, scale);
    for banner in banners {
        let strip = &banner.layout.rect;
        let strip = Rect {
            x: strip.x,
            y: strip.y,
            width: strip.width,
            height: strip.height,
        };
        canvas.clip(strip);
        canvas.fill(strip, color(banner.background));
        let y = strip.y + (strip.height - line_height) / 2.0;
        for text in &banner.layout.texts {
            canvas.text(
                &text.text,
                text.x,
                y,
                line_height,
                strip.x + strip.width - text.x,
                UiFont::Chrome.size(),
                color(banner.text),
            );
        }
    }
    canvas.finish()
}

/// The help of the hint mode, over the tab bar `bar`, which the mode leaves unused: one
/// line over a horizontal bar; over a side bar, `lines` wrapped to its width, at its
/// bottom. The terminal rows are never covered. `fade` goes from 0 to 1 as it appears.
pub fn hint_help(
    ctx: &Context,
    bar: Rect,
    lines: &[String],
    fade: f32,
    metrics: UiMetrics,
    colors: &UiColors,
    scale: f32,
) -> Vec<ClippedShape> {
    let mut canvas = Canvas::new(ctx, scale);
    let padding = metrics.padding();
    let needed = lines.len() as f32 * metrics.line_height + 2.0 * padding;
    let strip = if bar.width >= bar.height {
        bar
    } else {
        let height = needed.min(bar.height);
        Rect {
            y: bar.y + bar.height - height,
            height,
            ..bar
        }
    };
    // The first third turns the strip to the label color, the rest back, the text
    // appearing: the eye is drawn to it.
    let flash = if fade < HINT_FLASH {
        fade / HINT_FLASH
    } else {
        (1.0 - fade) / (1.0 - HINT_FLASH)
    }
    .clamp(0.0, 1.0);
    let background = blend(
        colors.palette_background,
        colors.hint_label_background,
        flash,
    );
    let shown = ((fade - HINT_FLASH) / (1.0 - HINT_FLASH)).clamp(0.0, 1.0);
    canvas.fill(strip, color(background));
    canvas.border(strip, ACTIVE_BORDER, color(colors.hint_label_background));
    let top = ((strip.height - lines.len() as f32 * metrics.line_height) / 2.0).round();
    for (index, line) in lines.iter().enumerate() {
        canvas.text(
            line,
            strip.x + padding,
            strip.y + top + index as f32 * metrics.line_height,
            metrics.line_height,
            strip.width - 2.0 * padding,
            UiFont::Chrome.size(),
            color(blend(background, colors.palette_text, shown)),
        );
    }
    canvas.finish()
}

#[cfg(test)]
mod tests;
