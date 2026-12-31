//! The colors a theme file leaves out, and the interface colors of Graphene, derived
//! from the ones it sets.

use std::path::Path;

use alacritty_terminal::vte::ansi::Rgb;

use super::Source;
use crate::renderer::frame::blend;
use crate::theme;
use crate::theme::contrast::contrast_ratio;
use crate::theme::palette::{Palette, UiColors, build_indexed};

const BLACK: Rgb = Rgb { r: 0, g: 0, b: 0 };
const WHITE: Rgb = Rgb {
    r: 0xff,
    g: 0xff,
    b: 0xff,
};

/// Whether text is better written in white than in black on `color`.
fn is_dark(color: Rgb) -> bool {
    contrast_ratio(WHITE, color) >= contrast_ratio(BLACK, color)
}

/// The built-in theme which lends its colors to a dark or a light one.
fn base(dark: bool) -> Palette {
    let default = theme::default_palette();
    match theme::built_in("graphene-day") {
        Some(text) if !dark => theme::parse(text, default, Path::new("graphene-day.toml")).0,
        _ => default.clone(),
    }
}

/// The complete palette of `source`; `None` when it has neither a background nor a
/// foreground color.
pub(super) fn palette(source: &Source) -> Option<Palette> {
    // With one of the two only, the other one comes from the theme of the same kind.
    let dark = match (source.background, source.foreground) {
        (Some(background), _) => is_dark(background),
        (None, Some(foreground)) => !is_dark(foreground),
        (None, None) => return None,
    };
    let base = base(dark);
    let background = source.background.unwrap_or(base.background);
    let foreground = source.foreground.unwrap_or(base.foreground);

    let mut ansi = [BLACK; 16];
    for index in 0..8 {
        ansi[index] = source.ansi[index].unwrap_or(base.indexed[index]);
        // A missing bright color repeats the normal one.
        ansi[index + 8] = source.ansi[index + 8].unwrap_or(ansi[index]);
    }
    let [_, red, _, yellow, ..] = ansi;
    let bright_yellow = ansi[11];
    let bright_cyan = ansi[14];

    let mix = |amount| blend(background, foreground, amount);
    let banner_text = if is_dark(red) { WHITE } else { BLACK };
    let ui = UiColors {
        tab_bar_background: if dark {
            blend(background, BLACK, 0.2)
        } else {
            mix(0.08)
        },
        tab_active_background: mix(0.12),
        tab_active_text: foreground,
        tab_inactive_text: mix(0.65),
        pane_border: mix(0.25),
        pane_broadcast: bright_cyan,
        palette_background: mix(0.08),
        palette_text: foreground,
        palette_match: if dark { bright_yellow } else { yellow },
        palette_selection_background: mix(0.18),
        banner_background: red,
        banner_text,
        search_match_background: blend(background, yellow, 0.3),
        search_current_background: blend(background, yellow, 0.55),
        // The hint colors are set below.
        ..base.ui
    };

    let mut palette = Palette {
        indexed: build_indexed(ansi),
        foreground,
        background,
        cursor: source.cursor.unwrap_or(foreground),
        cursor_text: source.cursor_text.unwrap_or(background),
        selection_background: source.selection_background.unwrap_or_else(|| mix(0.25)),
        selection_foreground: source.selection_foreground,
        ui,
    };
    theme::derive_hint_colors(&mut palette, &[]);
    Some(palette)
}

#[cfg(test)]
mod tests;
