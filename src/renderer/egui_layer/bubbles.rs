//! The egui drawing of the bubbles: the card of a contextual tip ([`TipLayout`]), the
//! toast ([`ToastLayout`]), the key hints ([`KeyHintsLayout`]) and the tooltip
//! ([`TooltipLayout`]). It only paints: the window keeps the pointer, which hits the
//! layouts.

use egui::epaint::ClippedShape;
use egui::{Context, FontFamily, FontId};

use super::canvas::{Canvas, color, faded};
use super::fonts;
use super::key_symbols;
use super::tmux_card::CardLines;
use crate::renderer::UiFont;
use crate::renderer::chrome::key_hints::KeyHintsLayout;
use crate::renderer::chrome::scene::{BUTTON_HOVER, DIALOG_BORDER, blend};
use crate::renderer::chrome::shown_keys::{CapLegend, RADIUS as KEYS_RADIUS, ShownKeysLayout};
use crate::renderer::chrome::tip::{CAP_RADIUS, RADIUS, TextLine, TipHit, TipLayout};
use crate::renderer::chrome::toast::{RADIUS as TOAST_RADIUS, ToastLayout, ToastLevel};
use crate::renderer::chrome::tooltip::TooltipLayout;
use crate::terminal::layout::Rect;
use crate::theme::palette::UiColors;

/// How far down the shadow of a card falls, in logical pixels.
const SHADOW_DROP: f32 = 3.0;
/// How wide that shadow is, in logical pixels.
const SHADOW_BLUR: f32 = 8.0;
/// Opacity of the accent in the pill of the "Tip" label.
const TIP_BADGE_FILL: f32 = 0.16;
/// Share of the dimmed text color in the text of a tip, the rest being the palette text:
/// softer than the title, still well readable.
const TIP_TEXT_SOFTEN: f32 = 0.25;
/// How far above the bottom of the link's area its underline is, in logical pixels.
const TIP_UNDERLINE_LIFT: f32 = 5.0;
/// Room past a text measured for its layout before egui cuts it, in logical pixels: the
/// two do not shape a line to the exact same width.
const MEASURE_SLACK: f32 = 4.0;

/// One bubble to draw.
#[derive(Debug, Clone, Copy)]
pub enum Bubble<'a> {
    KeyHints(&'a KeyHintsLayout),
    ShownKeys(&'a ShownKeysLayout),
    Tip(&'a TipLayout),
    Toast(&'a ToastLayout),
    Tooltip(&'a TooltipLayout),
}

/// The shapes of `bubbles`, in order.
pub fn bubbles(
    ctx: &Context,
    bubbles: &[Bubble<'_>],
    colors: &UiColors,
    lines: CardLines,
    scale: f32,
) -> Vec<ClippedShape> {
    let mut canvas = Canvas::new(ctx, scale);
    for bubble in bubbles {
        match bubble {
            Bubble::KeyHints(hints) => key_hints(&mut canvas, hints, colors, lines),
            Bubble::ShownKeys(card) => shown_keys(&mut canvas, card, colors, lines),
            Bubble::Tip(card) => tip(&mut canvas, card, colors, lines),
            Bubble::Toast(card) => toast(&mut canvas, card, colors, lines),
            Bubble::Tooltip(card) => tooltip(&mut canvas, card, colors, lines),
        }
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

/// A card floating over the panes: a soft shadow, then its border and its face, both
/// rounded.
fn floating_card(
    canvas: &mut Canvas<'_>,
    card: Rect,
    radius: f32,
    scale: f32,
    border: egui::Color32,
    face: egui::Color32,
) {
    let px = |logical: f32| (logical * scale).round();
    canvas.shadow(card, radius, px(SHADOW_DROP), px(SHADOW_BLUR));
    let edge = px(1.0).max(1.0);
    canvas.round(card, radius, border);
    canvas.round(inset(card, edge), (radius - edge).max(0.0), face);
}

/// One line of interface text of `line`'s place, `height` pixels high.
fn text(canvas: &mut Canvas<'_>, line: &TextLine, height: f32, font: UiFont, color: egui::Color32) {
    let slack = MEASURE_SLACK * canvas.scale;
    canvas.text(
        &line.text,
        line.x,
        line.y,
        height,
        line.width + slack,
        font.size(),
        color,
    );
}

/// The badge of the mode or of the keys typed, and the list of the next keys.
fn key_hints(canvas: &mut Canvas<'_>, hints: &KeyHintsLayout, colors: &UiColors, lines: CardLines) {
    let boxes = [
        Some(hints.badge.rect),
        hints.help.as_ref().map(|help| help.rect),
    ];
    for area in boxes.into_iter().flatten() {
        canvas.fill(area, color(colors.tab_bar_background));
        canvas.border(area, DIALOG_BORDER, color(colors.pane_border));
    }
    let mut line = |text: &str, x, y, width: f32, tone| {
        let line = TextLine {
            text: text.to_owned(),
            x,
            y,
            width,
        };
        self::text(canvas, &line, lines.chrome, UiFont::Chrome, color(tone));
    };
    let badge = &hints.badge;
    line(
        &badge.text,
        badge.text_x,
        badge.text_y,
        badge.text_width,
        colors.tab_active_text,
    );
    let Some(help) = &hints.help else {
        return;
    };
    for hint in &help.lines {
        line(
            &hint.key,
            hint.key_x,
            hint.y,
            hint.key_width,
            colors.palette_match,
        );
        line(
            &hint.label,
            hint.label_x,
            hint.y,
            hint.label_width,
            colors.tab_active_text,
        );
    }
    if let Some((x, y)) = help.more {
        let width = help.rect.x + help.rect.width - x;
        line("…", x, y, width, colors.tab_inactive_text);
    }
}

/// The card of a tip: the "Tip" label in an accent pill, the close button, the title,
/// the text, the line over the shortcuts, each shortcut's name and key caps, then the
/// "Learn more" link, underlined while hovered.
fn tip(canvas: &mut Canvas<'_>, tip: &TipLayout, colors: &UiColors, lines: CardLines) {
    let scale = tip.scale;
    let px = |logical: f32| (logical * scale).round();
    let edge = px(1.0).max(1.0);
    let border = color(colors.pane_border);
    floating_card(
        canvas,
        tip.rect,
        px(RADIUS),
        scale,
        border,
        color(colors.palette_background),
    );
    let accent = color(colors.palette_match);
    let body_text = color(colors.palette_text);
    let dim = color(colors.tab_inactive_text);
    let (chrome, title) = (lines.chrome, lines.title);

    canvas.round(
        tip.badge,
        tip.badge.height / 2.0,
        faded(colors.palette_match, TIP_BADGE_FILL),
    );
    text(canvas, &tip.badge_text, chrome, UiFont::Chrome, accent);
    let close_hovered = tip.hovered == Some(TipHit::Close);
    if close_hovered {
        canvas.round(
            tip.close,
            tip.close.height / 2.0,
            faded(colors.palette_text, BUTTON_HOVER),
        );
    }
    canvas.centered(
        &tip.close_text.text,
        tip.close,
        tip.close_text.y,
        title,
        UiFont::Palette.size(),
        if close_hovered { body_text } else { dim },
    );
    for line in &tip.title {
        text(canvas, line, title, UiFont::Palette, body_text);
    }
    let soft = color(blend(
        colors.palette_text,
        colors.tab_inactive_text,
        TIP_TEXT_SOFTEN,
    ));
    for line in &tip.text {
        text(canvas, line, chrome, UiFont::Chrome, soft);
    }
    if let Some(separator) = tip.separator {
        canvas.fill(separator, border);
    }
    for row in &tip.rows {
        for label in &row.label {
            text(canvas, label, chrome, UiFont::Chrome, body_text);
        }
        if let Some(note) = &row.note {
            text(canvas, note, chrome, UiFont::Chrome, dim);
        }
        for cap in &row.caps {
            key_cap(canvas, cap.rect, scale, colors);
            canvas.centered(
                &cap.text.text,
                cap.rect,
                cap.text.y,
                chrome,
                UiFont::Chrome.size(),
                body_text,
            );
        }
    }
    text(canvas, &tip.link_text, chrome, UiFont::Chrome, accent);
    if tip.hovered == Some(TipHit::LearnMore) {
        let underline = Rect {
            x: tip.link_text.x,
            y: tip.link.y + tip.link.height - px(TIP_UNDERLINE_LIFT),
            width: tip.link_text.width,
            height: edge,
        };
        canvas.fill(underline, accent);
    }
}

/// The face of a key cap: its border, a little thicker at the bottom, then its face.
fn key_cap(canvas: &mut Canvas<'_>, cap: Rect, scale: f32, colors: &UiColors) {
    let px = |logical: f32| (logical * scale).round();
    let (edge, radius) = (px(1.0).max(1.0), px(CAP_RADIUS));
    canvas.round(cap, radius, color(colors.pane_border));
    let face = Rect {
        x: cap.x + edge,
        y: cap.y + edge,
        width: cap.width - 2.0 * edge,
        height: cap.height - 3.0 * edge,
    };
    canvas.round(
        face,
        (radius - edge).max(0.0),
        color(colors.tab_bar_background),
    );
}

/// Colors of the keys of the presentation mode: light keyboard keys, whatever the theme.
const KEY_SIDE: egui::Color32 = egui::Color32::from_rgb(168, 168, 170);
const KEY_RIM: egui::Color32 = egui::Color32::from_rgb(214, 214, 216);
const KEY_TOP: egui::Color32 = egui::Color32::from_rgb(246, 246, 247);
const KEY_INK: egui::Color32 = egui::Color32::from_rgb(52, 52, 56);
/// Corner radius of a key, then of its top, in logical pixels.
const KEY_RADIUS: f32 = 7.0;
const KEY_TOP_RADIUS: f32 = 5.0;
/// Side of the square a key symbol is drawn in, as a share of the key's height.
const KEY_SYMBOL: f32 = 0.44;
/// Width of the strokes of a key symbol, as a share of that square.
const KEY_STROKE: f32 = 0.13;

/// The top face of the keyboard key `cap`: higher than its middle, the side showing
/// below it more than above.
fn keyboard_key_top(cap: Rect, scale: f32) -> Rect {
    let px = |logical: f32| (logical * scale).round();
    Rect {
        x: cap.x + px(4.0),
        y: cap.y + px(2.0),
        width: cap.width - px(8.0),
        height: cap.height - px(8.0),
    }
}

/// A keyboard key: its sides, then the rim and the face of its top.
fn keyboard_key(canvas: &mut Canvas<'_>, cap: Rect, scale: f32) {
    let px = |logical: f32| (logical * scale).round();
    canvas.round(cap, px(KEY_RADIUS), KEY_SIDE);
    let top = keyboard_key_top(cap, scale);
    canvas.round(top, px(KEY_TOP_RADIUS), KEY_RIM);
    canvas.round(
        inset(top, px(1.0).max(1.0)),
        px(KEY_TOP_RADIUS - 1.0),
        KEY_TOP,
    );
}

/// The keys of the presentation mode: a floating card holding the keyboard keys pressed.
fn shown_keys(
    canvas: &mut Canvas<'_>,
    card: &ShownKeysLayout,
    colors: &UiColors,
    lines: CardLines,
) {
    floating_card(
        canvas,
        card.rect,
        (KEYS_RADIUS * card.scale).round(),
        card.scale,
        color(colors.pane_border),
        color(colors.palette_background),
    );
    for cap in &card.caps {
        keyboard_key(canvas, cap.rect, card.scale);
        let top = keyboard_key_top(cap.rect, card.scale);
        match &cap.legend {
            CapLegend::Text(line) => {
                // Centered on the top of the key, not on the whole key.
                let y = top.y + (top.height - lines.title) / 2.0;
                canvas.centered(
                    &line.text,
                    top,
                    y,
                    lines.title,
                    UiFont::Palette.size(),
                    KEY_INK,
                );
            }
            CapLegend::Symbol(symbol) => {
                let base = cap.rect.height * KEY_SYMBOL;
                let side = (base * key_symbols::size(*symbol)).round();
                let x = top.x + (top.width - side) / 2.0;
                let y = top.y + (top.height - side) / 2.0;
                for stroke in key_symbols::strokes(*symbol) {
                    let points: Vec<_> = stroke
                        .iter()
                        .map(|&(px, py)| (x + px * side, y + py * side))
                        .collect();
                    canvas.polyline(&points, base * KEY_STROKE, KEY_INK);
                }
            }
        }
    }
    for count in &card.counts {
        text(
            canvas,
            count,
            lines.title,
            UiFont::Palette,
            color(colors.palette_text),
        );
    }
}

/// Icon of a toast of `level`, a Phosphor glyph of the [`fonts::ICONS`] family.
fn toast_icon(level: ToastLevel) -> char {
    match level {
        ToastLevel::Info => '\u{e2ce}',  // info
        ToastLevel::Error => '\u{e4e2}', // warning-circle
    }
}

/// A toast: a soft shadow, the rounded card and its border, highlighted while hovered,
/// then the icon of its level and the message. An error takes the colors of the error
/// banners.
fn toast(canvas: &mut Canvas<'_>, toast: &ToastLayout, colors: &UiColors, lines: CardLines) {
    let (face, tone, icon, hovered) = match toast.level {
        ToastLevel::Info => (
            colors.palette_background,
            colors.palette_text,
            colors.palette_match,
            colors.palette_match,
        ),
        ToastLevel::Error => (
            colors.banner_background,
            colors.banner_text,
            colors.banner_text,
            colors.banner_text,
        ),
    };
    let border = if toast.hovered {
        hovered
    } else {
        colors.pane_border
    };
    floating_card(
        canvas,
        toast.rect,
        (TOAST_RADIUS * toast.scale).round(),
        toast.scale,
        color(border),
        color(face),
    );
    let font = FontId::new(UiFont::Chrome.size(), FontFamily::Name(fonts::ICONS.into()));
    canvas.glyph(toast_icon(toast.level), toast.icon, font, color(icon));
    for line in &toast.lines {
        text(canvas, line, lines.chrome, UiFont::Chrome, color(tone));
    }
}

/// The tooltip: its box and border, then the text.
fn tooltip(canvas: &mut Canvas<'_>, tooltip: &TooltipLayout, colors: &UiColors, lines: CardLines) {
    canvas.fill(tooltip.rect, color(colors.palette_background));
    canvas.border(tooltip.rect, DIALOG_BORDER, color(colors.pane_border));
    let line = TextLine {
        text: tooltip.text.clone(),
        x: tooltip.text_x,
        y: tooltip.text_y,
        width: tooltip.text_width,
    };
    let tone = color(colors.palette_text);
    text(canvas, &line, lines.chrome, UiFont::Chrome, tone);
}

#[cfg(test)]
mod tests;
