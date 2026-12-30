//! WCAG contrast between two colors, and the correction of a text too faint to read on
//! its background.

use alacritty_terminal::vte::ansi::Rgb;

use crate::renderer::frame::blend;

/// Minimum contrast ratio of a readable text (WCAG AA).
pub const READABLE: f64 = 4.5;

/// Minimum contrast ratio of a strongly contrasted text (WCAG AAA).
pub const STRONG: f64 = 7.0;

/// Below this luminance, white contrasts more with a background than black does.
const DARK_BACKGROUND_LUMINANCE: f64 = 0.18;

/// Relative luminance of `color`: 0 for black, 1 for white.
pub fn luminance(color: Rgb) -> f64 {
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

/// Contrast ratio between two colors: 1 for identical ones, 21 for black on white.
pub fn contrast_ratio(a: Rgb, b: Rgb) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `text`, pushed toward white on a dark `background` or toward black on a light one
/// until it reaches the contrast `ratio`, or the extreme when nothing does. A text
/// already contrasted enough is returned as is.
pub fn readable_on(text: Rgb, background: Rgb, ratio: f64) -> Rgb {
    let target = if luminance(background) < DARK_BACKGROUND_LUMINANCE {
        255
    } else {
        0
    };
    let target = Rgb {
        r: target,
        g: target,
        b: target,
    };
    (0..=10)
        .map(|step| blend(text, target, step as f32 / 10.0))
        .find(|candidate| contrast_ratio(*candidate, background) >= ratio)
        .unwrap_or(target)
}

#[cfg(test)]
mod tests;
