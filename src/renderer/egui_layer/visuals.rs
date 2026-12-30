//! egui look of the egui layer, built from the active theme.

use alacritty_terminal::vte::ansi::Rgb;
use egui::{Color32, Context, Id, Stroke, Theme, Ui, Visuals};

use crate::renderer::frame::blend;
use crate::theme::contrast::{STRONG, contrast_ratio, readable_on};
use crate::theme::palette::Palette;

/// Least contrast of the accent on the fill of a selected control, whose text it colors.
const SELECTED_TEXT_CONTRAST: f64 = 1.5;
/// Contrast of the text on the background from which a theme is a high contrast one:
/// black on white or the reverse, or very close to it.
const HIGH_CONTRAST_THEME: f64 = 18.0;
/// Opacity of the disabled controls of a light high contrast theme. egui's half leaves
/// their text below 2:1 on a white background.
const HIGH_CONTRAST_DISABLED_ALPHA: f32 = 0.8;

/// egui theme matching a background: dark when its luminance is below half.
pub fn theme(background: Rgb) -> Theme {
    // Rec. 709 luma of the gamma-encoded channels: enough to pick dark or light.
    let luma = 0.2126 * f32::from(background.r)
        + 0.7152 * f32::from(background.g)
        + 0.0722 * f32::from(background.b);
    if luma < 127.5 {
        Theme::Dark
    } else {
        Theme::Light
    }
}

/// The egui visuals of `palette`: egui's dark or light base, recolored with the
/// theme's background, text, accent and borders.
pub fn visuals(palette: &Palette) -> Visuals {
    let ui = &palette.ui;
    let mut visuals = match theme(palette.background) {
        Theme::Dark => Visuals::dark(),
        Theme::Light => Visuals::light(),
    };
    let background = color(palette.background);
    let text = color(palette.foreground);
    let accent = color(ui.palette_match);
    let border = Stroke::new(1.0, color(ui.pane_border));
    // Controls at rest: the text dimmed halfway toward the background, visible on it.
    let rest_border = Stroke::new(
        1.0,
        color(blend(palette.foreground, palette.background, 0.5)),
    );

    visuals.panel_fill = background;
    visuals.window_fill = color(ui.palette_background);
    visuals.window_stroke = border;
    visuals.faint_bg_color = color(ui.tab_bar_background);
    visuals.extreme_bg_color = color(ui.tab_bar_background);
    visuals.hyperlink_color = accent;
    // egui writes the text of a selected control in the accent. A theme whose selection
    // is as strong as its accent takes the quieter background of the palette instead.
    let selected = if contrast_ratio(ui.palette_match, palette.selection_background)
        < SELECTED_TEXT_CONTRAST
    {
        ui.palette_selection_background
    } else {
        palette.selection_background
    };
    visuals.selection.bg_fill = color(selected);
    visuals.selection.stroke = Stroke::new(1.0, accent);

    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = background;
    widgets.noninteractive.weak_bg_fill = background;
    widgets.noninteractive.bg_stroke = border;
    widgets.noninteractive.fg_stroke.color = text;
    for state in [&mut widgets.inactive, &mut widgets.open] {
        state.bg_fill = color(ui.tab_bar_background);
        state.weak_bg_fill = color(ui.tab_bar_background);
        state.fg_stroke.color = text;
        state.bg_stroke = rest_border;
    }
    for state in [&mut widgets.hovered, &mut widgets.active] {
        state.bg_fill = color(ui.tab_active_background);
        state.weak_bg_fill = color(ui.tab_active_background);
        state.bg_stroke = Stroke::new(1.0, accent);
        state.fg_stroke.color = color(ui.tab_active_text);
    }
    if contrast_ratio(palette.foreground, palette.background) >= HIGH_CONTRAST_THEME {
        strengthen(&mut visuals, palette);
    }
    visuals
}

/// Brings the secondary, warning, error and disabled texts of a high contrast theme up
/// to it: egui's defaults are too faint there.
fn strengthen(visuals: &mut Visuals, palette: &Palette) {
    // The side column of the settings has the least contrasted background.
    let side = palette.ui.tab_bar_background;
    let readable = |text: Rgb| color(readable_on(text, side, STRONG));
    let rgb = |text: Color32| Rgb {
        r: text.r(),
        g: text.g(),
        b: text.b(),
    };
    let weak = blend(palette.foreground, palette.background, 0.6);
    visuals.weak_text_color = Some(readable(weak));
    visuals.warn_fg_color = readable(rgb(visuals.warn_fg_color));
    visuals.error_fg_color = readable(rgb(visuals.error_fg_color));
    // A faded light text stays readable on a dark background, not the reverse.
    if !visuals.dark_mode {
        visuals.disabled_alpha = HIGH_CONTRAST_DISABLED_ALPHA;
    }
}

/// Keeps in `ctx` the background of the texts found by a search, as in the scrollback:
/// [`Visuals`] has no color for them.
pub fn set_match_background(ctx: &Context, palette: &Palette) {
    let background = color(palette.ui.search_match_background);
    ctx.data_mut(|data| data.insert_temp(match_background_id(), background));
}

/// The background of the texts found by a search, see [`set_match_background`]; that of
/// a selection before any theme is set.
pub fn match_background(ui: &Ui) -> Color32 {
    ui.data(|data| data.get_temp(match_background_id()))
        .unwrap_or(ui.visuals().selection.bg_fill)
}

fn match_background_id() -> Id {
    Id::unique("match_background")
}

pub(crate) fn color(rgb: Rgb) -> Color32 {
    Color32::from_rgb(rgb.r, rgb.g, rgb.b)
}

#[cfg(test)]
mod tests;
