//! The egui drawing of the search bars ([`SearchBarLayout`]), their field being the
//! shared [`super::text_field`]. It only paints: the window keeps the keys, the input
//! method and the pointer, which hits the layout.

use alacritty_terminal::vte::ansi::Rgb;
use egui::epaint::ClippedShape;
use egui::{Context, FontId, vec2};

use super::canvas::{Canvas, color};
use super::text_field::{FieldColors, FieldView, field_shapes};
use crate::renderer::UiFont;
use crate::renderer::chrome::scene::{BAR_TEXT_CONTRAST, DIALOG_BORDER};
use crate::renderer::chrome::search_bar::SearchBarLayout;
use crate::theme::contrast::readable_on;
use crate::theme::palette::UiColors;

/// What [`search_bars`] drew.
pub struct SearchBars {
    pub shapes: Vec<ClippedShape>,
    /// Where the input method places its candidate window, in points: in the field of
    /// the bar having the keyboard.
    pub ime_area: Option<egui::Rect>,
}

/// The shapes of `bars`, laid out in physical pixels, for a window of `scale`, with lines
/// `line_height` pixels high: each box and border (in `error`, the terminal red, while
/// the regex is invalid), the field, the counter, then the toggles, selectors and
/// buttons, an active one filled with the accent and a greyed out one in the inactive tab
/// text color. `preedit` is the text the input method composes in the bar having the
/// keyboard.
pub fn search_bars(
    ctx: &Context,
    bars: &[SearchBarLayout],
    preedit: Option<&str>,
    colors: &UiColors,
    error: Rgb,
    line_height: f32,
    scale: f32,
) -> SearchBars {
    let mut canvas = Canvas::new(ctx, scale);
    let mut ime_area = None;
    let text = color(colors.palette_text);
    let dim = color(colors.tab_inactive_text);
    let size = UiFont::Chrome.size();
    for bar in bars {
        canvas.clip(bar.rect);
        canvas.fill(bar.rect, color(colors.palette_background));
        let painted = field_shapes(
            ctx,
            &FieldView {
                rect: canvas.rect(bar.field),
                padding: vec2(bar.text_padding / scale, 0.0),
                field: &bar.query,
                preedit: preedit.filter(|_| bar.focused),
                hint: &bar.placeholder,
                font: FontId::proportional(size),
                colors: FieldColors {
                    text,
                    hint: dim,
                    background: color(colors.tab_bar_background),
                    selection: color(colors.palette_selection_background),
                },
                radius: 0,
                caret: bar.focused,
            },
        );
        canvas.clip(bar.field);
        for shape in painted.shapes {
            canvas.push(shape);
        }
        if bar.focused {
            ime_area = Some(painted.ime_area);
        }
        canvas.clip(bar.rect);
        if !bar.counter.is_empty() {
            let first_button = bar
                .buttons
                .first()
                .map_or(bar.rect.x + bar.rect.width, |button| button.rect.x);
            canvas.text(
                &bar.counter,
                bar.counter_x,
                bar.text_y,
                line_height,
                (first_button - bar.counter_x).max(0.0),
                size,
                if bar.invalid { color(error) } else { dim },
            );
        }
        for button in &bar.buttons {
            let label = if button.active {
                canvas.fill(button.rect, color(colors.palette_match));
                color(readable_on(
                    colors.palette_background,
                    colors.palette_match,
                    BAR_TEXT_CONTRAST,
                ))
            } else if button.enabled {
                text
            } else {
                dim
            };
            canvas.centered(
                &button.label,
                button.rect,
                bar.text_y,
                line_height,
                size,
                label,
            );
        }
        let edge = if bar.invalid {
            error
        } else if bar.focused {
            colors.palette_match
        } else {
            colors.pane_border
        };
        canvas.border(bar.rect, DIALOG_BORDER, color(edge));
    }
    SearchBars {
        shapes: canvas.finish(),
        ime_area,
    }
}

#[cfg(test)]
mod tests;
