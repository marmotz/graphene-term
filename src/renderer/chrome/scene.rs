//! Interface of the window the GPU draws (pure, no GPU access): the dividers between the
//! panes of the shown tab and the border of its active pane, drawn while the tab shows
//! several panes, and the colors of the pane title bars.

use super::pane_bar::PaneBarLayout;
use crate::renderer::scene::gpu_color;
use crate::renderer::{RectInstance, UiLayer};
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

pub(crate) fn luminance(color: Rgb) -> f64 {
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

/// The translucent accent rectangle `area` showing where a dragged pane would land:
/// pushed after [`panes`], it covers the pane chrome and the tab bar.
pub fn drop_highlight(area: Rect, colors: &UiColors, srgb_target: bool, ui: &mut UiLayer) {
    let mut color = gpu_color(colors.palette_match, srgb_target);
    color[3] = DROP_HIGHLIGHT;
    ui.rects.push(rect(area, color));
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
