//! Interface of the window the GPU draws (pure, no GPU access): the dividers between the
//! panes of the shown tab and the border of its active pane, drawn while the tab shows
//! several panes, the help of the hint mode, the bubbles and the toast, and the colors of
//! the pane title bars.

use super::key_hints::KeyHintsLayout;
use super::pane_bar::PaneBarLayout;
use super::tab_bar::UiMetrics;
use super::tip::{CAP_RADIUS as TIP_CAP_RADIUS, RADIUS as TIP_RADIUS, TextLine, TipHit, TipLayout};
use super::toast::{RADIUS as TOAST_RADIUS, ToastLayout};
use super::tooltip::TooltipLayout;
use crate::renderer::scene::gpu_color;
use crate::renderer::{RectInstance, UiFont, UiLayer, UiTextItem};
use crate::terminal::PaneId;
use crate::terminal::layout::Rect;
use crate::terminal::progress::ProgressColors;
use crate::theme::palette::UiColors;
use crate::workspace::tree::Layout;
use alacritty_terminal::vte::ansi::Rgb;

/// Thickness of the active pane border, in physical pixels.
pub const ACTIVE_BORDER: f32 = 2.0;

/// Opacity of the inactive tab text color in the dividers, to keep them discreet yet
/// easy to find with the mouse. That color stands out from the background even through
/// a translucent window, where the pane border color blends into it.
pub const DIVIDER_OPACITY: f32 = 0.35;

/// Share of the broadcast color in the background of an inactive pane bar in the
/// broadcast set, the rest being the tab bar background: the panes receiving the input
/// stand out at a glance.
pub const INACTIVE_BROADCAST_BAR: f32 = 0.3;

/// Share of the shown tab's text color in the background of a pane bar, the rest being
/// the terminal background: lighter than the pane on a dark theme, darker on a light one.
pub const PANE_BAR_TINT: f32 = 0.1;

/// Opacity of the accent rectangle showing where a dragged pane would land.
pub const DROP_HIGHLIGHT: f32 = 0.3;

/// Thickness of the border of a box, in physical pixels.
pub const DIALOG_BORDER: f32 = 1.0;

/// Opacity of the text color in the background of a hovered button.
pub const BUTTON_HOVER: f32 = 0.2;

/// Background and text colors of a pane bar over the terminal background `terminal`.
/// The bar is that background tinted toward the text color: the title of the active
/// pane takes the shown tab's text color, the others the hidden tabs' one, both pushed
/// further from the bar when a theme makes them too faint to read. In the
/// broadcast set, the active pane's bar is filled with `pane_broadcast` and labelled in
/// the palette background, and an inactive one mixes some of it into the tab bar
/// background. Built-in themes keep them all readable.
pub fn pane_bar_colors(
    colors: &UiColors,
    terminal: Rgb,
    active: bool,
    broadcast: bool,
) -> (Rgb, Rgb) {
    let neutral = blend(terminal, colors.tab_active_text, PANE_BAR_TINT);
    match (broadcast, active) {
        (false, true) => (neutral, readable_on(colors.tab_active_text, neutral)),
        (false, false) => (neutral, readable_on(colors.tab_inactive_text, neutral)),
        (true, true) => (colors.pane_broadcast, colors.palette_background),
        (true, false) => {
            let background = blend(
                colors.tab_bar_background,
                colors.pane_broadcast,
                INACTIVE_BROADCAST_BAR,
            );
            (background, readable_on(colors.tab_active_text, background))
        }
    }
}

/// Minimum WCAG contrast ratio for the text of a pane bar.
const BAR_TEXT_CONTRAST: f64 = 4.5;

/// `text`, pushed toward white on a dark `background` or toward black on a light one
/// until it reaches [`BAR_TEXT_CONTRAST`] (or the extreme): a pane bar must stay
/// readable whatever the theme's own text color is.
pub fn readable_on(text: Rgb, background: Rgb) -> Rgb {
    let target = if luminance(background) < 0.18 { 255 } else { 0 };
    let target = Rgb {
        r: target,
        g: target,
        b: target,
    };
    (0..=10)
        .map(|step| blend(text, target, step as f32 / 10.0))
        .find(|candidate| contrast_ratio(*candidate, background) >= BAR_TEXT_CONTRAST)
        .unwrap_or(target)
}

fn luminance(color: Rgb) -> f64 {
    let channel = |value: u8| {
        let c = f64::from(value) / 255.0;
        if c <= 0.039_28 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(color.r) + 0.7152 * channel(color.g) + 0.0722 * channel(color.b)
}

fn contrast_ratio(a: Rgb, b: Rgb) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Glyph announcing the broadcast set, followed by its size, before the title.
const BROADCAST_GLYPH: &str = "»";

/// The text of a pane bar: the broadcast badge, when the pane is in the set, then the title.
pub fn pane_bar_text(bar: &PaneBarLayout) -> String {
    match bar.broadcast {
        Some(count) => format!("{BROADCAST_GLYPH}{count} {}", bar.title),
        None => bar.title.clone(),
    }
}

/// `highlight` over `background` at `opacity`.
pub fn blend(background: Rgb, highlight: Rgb, opacity: f32) -> Rgb {
    let channel = |background: u8, highlight: u8| {
        (f32::from(background) * (1.0 - opacity) + f32::from(highlight) * opacity).round() as u8
    };
    Rgb {
        r: channel(background.r, highlight.r),
        g: channel(background.g, highlight.g),
        b: channel(background.b, highlight.b),
    }
}

/// Share of the appearance of the help of the hint mode spent reaching its color.
const HINT_FLASH: f32 = 1.0 / 3.0;

/// The help of the hint mode, over the tab bar, which the mode leaves unused: one line
/// over a horizontal bar; over a side bar, `lines` wrapped to its width, at its bottom.
/// The terminal rows are never covered. `fade` goes from 0 to 1 as it appears.
pub fn hint_bar(
    bar: Rect,
    lines: &[String],
    fade: f32,
    metrics: UiMetrics,
    colors: &UiColors,
    srgb_target: bool,
    ui: &mut UiLayer,
) {
    let color = |c| gpu_color(c, srgb_target);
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
    ui.overlay_rects.push(rect(strip, color(background)));
    ui.overlay_rects.extend(border(
        strip,
        ACTIVE_BORDER,
        color(colors.hint_label_background),
    ));
    let top = ((strip.height - lines.len() as f32 * metrics.line_height) / 2.0).round();
    for (index, line) in lines.iter().enumerate() {
        ui.overlay_texts.push(UiTextItem {
            text: line.clone(),
            x: strip.x + padding,
            y: strip.y + top + index as f32 * metrics.line_height,
            color: color(blend(background, colors.palette_text, shown)),
            max_width: (strip.width - 2.0 * padding).max(0.0),
            font: UiFont::Chrome,
        });
    }
}

/// The translucent accent rectangle `area` showing where a dragged pane would land:
/// pushed after [`build`], it covers the pane chrome and the tab bar, under the overlay.
pub fn drop_highlight(area: Rect, colors: &UiColors, srgb_target: bool, ui: &mut UiLayer) {
    let mut color = gpu_color(colors.palette_match, srgb_target);
    color[3] = DROP_HIGHLIGHT;
    ui.rects.push(rect(area, color));
}

/// The link tooltip, last in the overlay so it shows over the dialog or palette: its
/// box and border, then the URI.
pub fn tooltip(tooltip: &TooltipLayout, colors: &UiColors, srgb_target: bool, ui: &mut UiLayer) {
    let color = |c| gpu_color(c, srgb_target);
    ui.overlay_rects
        .push(rect(tooltip.rect, color(colors.palette_background)));
    ui.overlay_rects.extend(border(
        tooltip.rect,
        DIALOG_BORDER,
        color(colors.pane_border),
    ));
    ui.overlay_texts.push(UiTextItem {
        text: tooltip.text.clone(),
        x: tooltip.text_x,
        y: tooltip.text_y,
        color: color(colors.palette_text),
        max_width: tooltip.text_width,
        font: UiFont::Chrome,
    });
}

/// The badge of the mode or of the keys typed, and the list of the next keys.
pub fn key_hints(hints: &KeyHintsLayout, colors: &UiColors, srgb_target: bool, ui: &mut UiLayer) {
    let color = |c| gpu_color(c, srgb_target);
    let boxes = [
        Some(hints.badge.rect),
        hints.help.as_ref().map(|help| help.rect),
    ];
    for area in boxes.into_iter().flatten() {
        ui.rects.push(rect(area, color(colors.tab_bar_background)));
        ui.rects
            .extend(border(area, DIALOG_BORDER, color(colors.pane_border)));
    }
    let mut text = |text: &str, x, y, max_width, tone| {
        ui.texts.push(UiTextItem {
            text: text.to_owned(),
            x,
            y,
            color: color(tone),
            max_width,
            font: UiFont::Chrome,
        });
    };
    let badge = &hints.badge;
    text(
        &badge.text,
        badge.text_x,
        badge.text_y,
        badge.text_width,
        colors.tab_active_text,
    );
    let Some(help) = &hints.help else {
        return;
    };
    for line in &help.lines {
        let accent = colors.palette_match;
        text(&line.key, line.key_x, line.y, line.key_width, accent);
        let tone = colors.tab_active_text;
        text(&line.label, line.label_x, line.y, line.label_width, tone);
    }
    if let Some((x, y)) = help.more {
        let width = help.rect.x + help.rect.width - x;
        text("…", x, y, width, colors.tab_inactive_text);
    }
}

/// Layers of the soft shadow under the bubble of a tip, each one logical pixel wider.
const TIP_SHADOW_LAYERS: usize = 6;
/// Opacity of each layer of that shadow.
const TIP_SHADOW_OPACITY: f32 = 0.045;
/// How far down the shadow falls, in logical pixels.
const TIP_SHADOW_DROP: f32 = 3.0;
/// Opacity of the accent in the pill of the "Tip" label.
const TIP_BADGE_FILL: f32 = 0.16;
/// Share of the dimmed text color in the text of a tip, the rest being the palette text:
/// softer than the title, still well readable.
const TIP_TEXT_SOFTEN: f32 = 0.25;

/// The bubble of a contextual tip, in the overlay: a soft shadow, the card and its
/// border, both rounded, the "Tip" label in an accent pill, the close button, the title,
/// the text, the line over the shortcuts, each shortcut's name and key caps, then the
/// "Learn more" link, underlined while hovered.
pub fn tip(tip: &TipLayout, colors: &UiColors, srgb_target: bool, ui: &mut UiLayer) {
    let color = |c| gpu_color(c, srgb_target);
    let with_alpha = |c, alpha: f32| {
        let mut c = color(c);
        c[3] = alpha;
        c
    };
    let scale = tip.scale;
    let px = |logical: f32| (logical * scale).round();
    let radius = px(TIP_RADIUS);
    let card = tip.rect;
    floating_card(
        card,
        radius,
        scale,
        color(colors.pane_border),
        color(colors.palette_background),
        &mut ui.overlay_rects,
    );
    let border_width = px(1.0).max(1.0);

    let accent = colors.palette_match;
    ui.overlay_rects.push(
        rect(tip.badge, with_alpha(accent, TIP_BADGE_FILL)).with_radius(tip.badge.height / 2.0),
    );
    let text = color(colors.palette_text);
    let dim = color(colors.tab_inactive_text);
    let close_hovered = tip.hovered == Some(TipHit::Close);
    if close_hovered {
        let [r, g, b, _] = text;
        ui.overlay_rects
            .push(rect(tip.close, [r, g, b, BUTTON_HOVER]).with_radius(tip.close.height / 2.0));
    }
    let mut line = |line: &TextLine, color: [f32; 4], font: UiFont| {
        ui.overlay_texts.push(UiTextItem {
            text: line.text.clone(),
            x: line.x,
            y: line.y,
            color,
            max_width: line.width,
            font,
        });
    };
    line(&tip.badge_text, color(accent), UiFont::Chrome);
    line(
        &tip.close_text,
        if close_hovered { text } else { dim },
        UiFont::Palette,
    );
    for title in &tip.title {
        line(title, text, UiFont::Palette);
    }
    let body = color(blend(
        colors.palette_text,
        colors.tab_inactive_text,
        TIP_TEXT_SOFTEN,
    ));
    for body_line in &tip.text {
        line(body_line, body, UiFont::Chrome);
    }
    for row in &tip.rows {
        for label in &row.label {
            line(label, text, UiFont::Chrome);
        }
        if let Some(note) = &row.note {
            line(note, dim, UiFont::Chrome);
        }
        for cap in &row.caps {
            line(&cap.text, text, UiFont::Chrome);
        }
    }
    let link_hovered = tip.hovered == Some(TipHit::LearnMore);
    line(&tip.link_text, color(accent), UiFont::Chrome);

    if let Some(separator) = tip.separator {
        ui.overlay_rects
            .push(rect(separator, color(colors.pane_border)));
    }
    // A key cap: its border, a little thicker at the bottom, then its face.
    let cap_radius = px(TIP_CAP_RADIUS);
    for cap in tip.rows.iter().flat_map(|row| &row.caps) {
        ui.overlay_rects
            .push(rect(cap.rect, color(colors.pane_border)).with_radius(cap_radius));
        let face = Rect {
            x: cap.rect.x + border_width,
            y: cap.rect.y + border_width,
            width: cap.rect.width - 2.0 * border_width,
            height: cap.rect.height - 3.0 * border_width,
        };
        ui.overlay_rects.push(
            rect(face, color(colors.tab_bar_background))
                .with_radius((cap_radius - border_width).max(0.0)),
        );
    }
    if link_hovered {
        let underline = Rect {
            x: tip.link_text.x,
            y: tip.link.y + tip.link.height - px(TIP_UNDERLINE_LIFT),
            width: tip.link_text.width,
            height: border_width,
        };
        ui.overlay_rects.push(rect(underline, color(accent)));
    }
}

/// A toast, over the panes: a soft shadow, the rounded card and its border, in the
/// accent color while hovered, then the message.
pub fn toast(toast: &ToastLayout, colors: &UiColors, srgb_target: bool, ui: &mut UiLayer) {
    let color = |c| gpu_color(c, srgb_target);
    let border_color = if toast.hovered {
        colors.palette_match
    } else {
        colors.pane_border
    };
    floating_card(
        toast.rect,
        (TOAST_RADIUS * toast.scale).round(),
        toast.scale,
        color(border_color),
        color(colors.palette_background),
        &mut ui.rects,
    );
    ui.texts.extend(toast.lines.iter().map(|line| UiTextItem {
        text: line.text.clone(),
        x: line.x,
        y: line.y,
        color: color(colors.palette_text),
        max_width: line.width,
        font: UiFont::Chrome,
    }));
}

/// A card floating over the panes: a soft shadow, then its border and its face, both
/// rounded.
fn floating_card(
    card: Rect,
    radius: f32,
    scale: f32,
    border_color: [f32; 4],
    face_color: [f32; 4],
    rects: &mut Vec<RectInstance>,
) {
    let px = |logical: f32| (logical * scale).round();
    for layer in (1..=TIP_SHADOW_LAYERS).rev() {
        let spread = px(layer as f32);
        let shadow = Rect {
            x: card.x - spread,
            y: card.y - spread + px(TIP_SHADOW_DROP),
            width: card.width + 2.0 * spread,
            height: card.height + 2.0 * spread,
        };
        rects.push(rect(shadow, [0.0, 0.0, 0.0, TIP_SHADOW_OPACITY]).with_radius(radius + spread));
    }
    let border_width = px(1.0).max(1.0);
    rects.push(rect(card, border_color).with_radius(radius));
    rects.push(
        rect(inset(card, border_width), face_color).with_radius((radius - border_width).max(0.0)),
    );
}

/// How far above the bottom of the link's area its underline is, in logical pixels.
const TIP_UNDERLINE_LIFT: f32 = 5.0;

/// `r` shrunk by `by` on every side.
fn inset(r: Rect, by: f32) -> Rect {
    Rect {
        x: r.x + by,
        y: r.y + by,
        width: (r.width - 2.0 * by).max(0.0),
        height: (r.height - 2.0 * by).max(0.0),
    }
}

/// The lines over the panes of `layout`, while it shows several of them: its dividers,
/// in the translucent inactive tab text color, and the border of the `active` pane,
/// inside its rectangle, in the accent color (the one highlighting command palette
/// matches). The title bars under them are drawn by egui
/// ([`crate::renderer::egui_layer::pane_bar`]).
pub fn panes(
    layout: &Layout,
    active: Option<PaneId>,
    colors: &UiColors,
    srgb_target: bool,
    ui: &mut UiLayer,
) {
    if layout.panes.len() < 2 {
        return;
    }
    // In a tmux window the grids touch their edges: the bar alone tells the active pane.
    let active = active.filter(|_| layout.title_bar.is_none());
    let [r, g, b, _] = gpu_color(colors.tab_inactive_text, srgb_target);
    let divider = [r, g, b, DIVIDER_OPACITY];
    ui.rects
        .extend(layout.dividers.iter().map(|d| rect(d.rect, divider)));
    if let Some(pane) = active.and_then(|id| layout.rect_of(id)) {
        let accent = gpu_color(colors.palette_match, srgb_target);
        ui.rects.extend(border(pane, ACTIVE_BORDER, accent));
    }
}

/// Colors of the progress bar of a pane bar: the accent of a percentage or of an
/// indeterminate progress takes the bar's text color on a bar filled with that same
/// color (a theme whose bar background is the accent), where it would not show.
pub fn pane_progress_colors(colors: ProgressColors, background: Rgb, text: Rgb) -> ProgressColors {
    if colors.normal == background {
        ProgressColors {
            normal: text,
            ..colors
        }
    } else {
        colors
    }
}

/// Fill of the badge of a pane bar: the accent color, unless the bar is filled with that
/// same color (a theme whose bar background is the accent), where the pill takes the
/// bar's text color.
pub fn pane_badge_fill(colors: &UiColors, background: Rgb, text: Rgb) -> Rgb {
    if background == colors.palette_match {
        text
    } else {
        colors.palette_match
    }
}

/// Fill and label colors of a badge filled with `fill`: the label is the palette
/// background, made readable on the fill.
pub fn badge_colors(colors: &UiColors, fill: Rgb) -> (Rgb, Rgb) {
    (fill, readable_on(colors.palette_background, fill))
}

fn rect(r: Rect, color: [f32; 4]) -> RectInstance {
    RectInstance::new([r.x, r.y], [r.width, r.height], color)
}

/// The four sides of a `thickness` pixels border inside `r`: top, bottom, left, right.
fn border(r: Rect, thickness: f32, color: [f32; 4]) -> [RectInstance; 4] {
    let side = |x: f32, y: f32, width: f32, height: f32| {
        rect(
            Rect {
                x,
                y,
                width,
                height,
            },
            color,
        )
    };
    let inner = (r.height - 2.0 * thickness).max(0.0);
    [
        side(r.x, r.y, r.width, thickness),
        side(r.x, r.y + r.height - thickness, r.width, thickness),
        side(r.x, r.y + thickness, thickness, inner),
        side(r.x + r.width - thickness, r.y + thickness, thickness, inner),
    ]
}

#[cfg(test)]
mod tests;
