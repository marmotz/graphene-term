//! The color a tab is given: one of six names following the theme, or a free `#rrggbb`,
//! and the tint it puts behind a tab title.

use std::fmt;
use std::str::FromStr;

use alacritty_terminal::vte::ansi::Rgb;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::renderer::frame::blend;
use crate::theme::contrast::{READABLE, contrast_ratio};
use crate::theme::palette::Palette;
use crate::theme::{format_color, parse_color};

/// Share of the contrast of a title on its plain background which a tint keeps at least,
/// when that contrast is under [`READABLE`] already.
const KEPT_CONTRAST: f64 = 0.75;
/// Steps a tint is weakened by until its title is readable.
const TINT_STEPS: u8 = 20;

/// A tab color named after an ANSI color of the theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum NamedTabColor {
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
}

impl NamedTabColor {
    /// Every name, in the order of the ANSI colors 1 to 6.
    pub const ALL: [Self; 6] = [
        Self::Red,
        Self::Green,
        Self::Yellow,
        Self::Blue,
        Self::Magenta,
        Self::Cyan,
    ];

    /// The name written in files.
    pub fn name(self) -> &'static str {
        match self {
            Self::Red => "red",
            Self::Green => "green",
            Self::Yellow => "yellow",
            Self::Blue => "blue",
            Self::Magenta => "magenta",
            Self::Cyan => "cyan",
        }
    }

    /// Index of the color in the 256 colors of a theme.
    pub fn ansi_index(self) -> usize {
        match self {
            Self::Red => 1,
            Self::Green => 2,
            Self::Yellow => 3,
            Self::Blue => 4,
            Self::Magenta => 5,
            Self::Cyan => 6,
        }
    }
}

/// The color of a tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabColor {
    Named(NamedTabColor),
    Custom(Rgb),
}

impl TabColor {
    /// The color shown with the theme `palette`.
    pub fn resolve(self, palette: &Palette) -> Rgb {
        match self {
            Self::Named(named) => palette.indexed[named.ansi_index()],
            Self::Custom(rgb) => rgb,
        }
    }
}

impl fmt::Display for TabColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Named(named) => f.write_str(named.name()),
            Self::Custom(rgb) => f.write_str(&format_color(*rgb)),
        }
    }
}

/// What a tab color action or menu entry gives the tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TabColorChoice {
    Named(NamedTabColor),
    /// A `#rrggbb` color typed by the user.
    Custom,
    /// No color of its own.
    Default,
}

impl TabColorChoice {
    /// The word naming the choice in action ids and messages.
    pub fn name(self) -> &'static str {
        match self {
            Self::Named(named) => named.name(),
            Self::Custom => "custom",
            Self::Default => "default",
        }
    }
}

/// A text which is neither a color name nor `#rrggbb`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidTabColor(pub String);

impl fmt::Display for InvalidTabColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid tab color `{}`", self.0)
    }
}

impl std::error::Error for InvalidTabColor {}

impl FromStr for TabColor {
    type Err = InvalidTabColor;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        NamedTabColor::ALL
            .into_iter()
            .find(|named| named.name() == text)
            .map(Self::Named)
            .or_else(|| parse_color(text).map(Self::Custom))
            .ok_or_else(|| InvalidTabColor(text.to_owned()))
    }
}

impl Serialize for TabColor {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for TabColor {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

/// The background of a tab of color `color`, over its plain background `base`: `strength`
/// of the color, less when the title written in `text` would get too faint on it.
pub fn tinted(base: Rgb, color: Rgb, text: Rgb, strength: f32) -> Rgb {
    let floor = READABLE.min(contrast_ratio(text, base) * KEPT_CONTRAST);
    (0..TINT_STEPS)
        .map(|step| {
            let share = strength * f32::from(TINT_STEPS - step) / f32::from(TINT_STEPS);
            blend(base, color, share)
        })
        .find(|candidate| contrast_ratio(text, *candidate) >= floor)
        .unwrap_or(base)
}

#[cfg(test)]
mod tests;
