//! The egui drawing of the cards of the tmux control panes ([`TmuxCardLayout`]). It only
//! paints: the window keeps the pointer, which hits the layout.

use egui::Context;
use egui::epaint::ClippedShape;

use super::canvas::{Canvas, color, faded};
use crate::renderer::UiFont;
use crate::renderer::chrome::scene::{BAR_TEXT_CONTRAST, BUTTON_HOVER, blend};
use crate::renderer::chrome::tip::TextLine;
use crate::renderer::chrome::tmux_card::{BUTTON_RADIUS, RADIUS, TmuxButton, TmuxCardLayout};
use crate::terminal::PaneId;
use crate::terminal::layout::Rect;
use crate::theme::contrast::readable_on;
use crate::theme::palette::UiColors;

/// Opacity of the background over the frozen screen of a tmux control pane.
const BACKDROP: f32 = 0.6;

/// Heights of a line of the two fonts of a card, in physical pixels.
#[derive(Debug, Clone, Copy)]
pub struct CardLines {
    pub chrome: f32,
    pub title: f32,
}

/// The shapes of `cards`, each over the frozen screen of its pane: the screen faded, the
/// rounded card and its border, the title, the rows with their labels dimmed, the hint
/// dimmed, then the buttons, **Detach** in the accent color. A disabled button is dimmed,
/// the `hovered` one lightened.
pub fn tmux_cards(
    ctx: &Context,
    cards: &[TmuxCardLayout],
    hovered: Option<(PaneId, TmuxButton)>,
    colors: &UiColors,
    lines: CardLines,
    scale: f32,
) -> Vec<ClippedShape> {
    let mut canvas = Canvas::new(ctx, scale);
    for card in cards {
        let hovered = hovered
            .filter(|&(pane, _)| pane == card.pane)
            .map(|(_, button)| button);
        tmux_card(&mut canvas, card, hovered, colors, lines);
    }
    canvas.finish()
}

/// `r` shrunk by `by` on every side.
fn inset(r: Rect, by: f32) -> Rect {
    Rect {
        x: r.x + by,
        y: r.y + by,
        width: (r.width - 2.0 * by).max(0.0),
        height: (r.height - 2.0 * by).max(0.0),
    }
}

fn tmux_card(
    canvas: &mut Canvas<'_>,
    card: &TmuxCardLayout,
    hovered: Option<TmuxButton>,
    colors: &UiColors,
    lines: CardLines,
) {
    let px = |logical: f32| (logical * card.scale).round();
    let text = color(colors.palette_text);
    let dim = color(colors.tab_inactive_text);
    canvas.clip(card.backdrop);
    canvas.fill(card.backdrop, faded(colors.palette_background, BACKDROP));
    let edge = px(1.0).max(1.0);
    let radius = px(RADIUS);
    canvas.round(card.rect, radius, color(colors.pane_border));
    canvas.round(
        inset(card.rect, edge),
        (radius - edge).max(0.0),
        color(colors.palette_background),
    );
    let chrome = UiFont::Chrome.size();
    let line = |canvas: &mut Canvas<'_>, line: &TextLine, color, size, height| {
        canvas.text(&line.text, line.x, line.y, height, line.width, size, color);
    };
    if !card.title.text.is_empty() {
        let size = UiFont::Palette.size();
        line(canvas, &card.title, text, size, lines.title);
    }
    for label in card.labels.iter().chain(&card.hint) {
        line(canvas, label, dim, chrome, lines.chrome);
    }
    for value in &card.values {
        line(canvas, value, text, chrome, lines.chrome);
    }
    for button in &card.buttons {
        let (fill, label) = match (button.button, button.enabled) {
            (TmuxButton::Detach, true) => (
                colors.palette_match,
                color(readable_on(
                    colors.palette_background,
                    colors.palette_match,
                    BAR_TEXT_CONTRAST,
                )),
            ),
            (_, true) => (colors.tab_bar_background, text),
            (_, false) => (colors.tab_bar_background, dim),
        };
        let fill = if hovered == Some(button.button) && button.enabled {
            blend(fill, colors.palette_text, BUTTON_HOVER)
        } else {
            fill
        };
        let radius = px(BUTTON_RADIUS);
        canvas.round(button.rect, radius, color(colors.pane_border));
        canvas.round(
            inset(button.rect, edge),
            (radius - edge).max(0.0),
            color(fill),
        );
        canvas.centered(
            &button.label.text,
            button.rect,
            button.label.y,
            lines.chrome,
            chrome,
            label,
        );
    }
}

#[cfg(test)]
mod tests;
