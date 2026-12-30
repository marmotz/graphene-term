//! The families and styles of the bold, italic and bold italic text: the
//! `font.bold_family`, `font.bold_style` and similar keys.

use std::fmt;
use std::ops::{Index, IndexMut};

/// A face of the grid font with its own family and style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontFace {
    Bold,
    Italic,
    BoldItalic,
}

impl FontFace {
    pub const ALL: [Self; 3] = [Self::Bold, Self::Italic, Self::BoldItalic];

    /// The face of a cell in bold and/or italic; `None` for the regular one.
    pub fn of(bold: bool, italic: bool) -> Option<Self> {
        match (bold, italic) {
            (false, false) => None,
            (true, false) => Some(Self::Bold),
            (false, true) => Some(Self::Italic),
            (true, true) => Some(Self::BoldItalic),
        }
    }

    /// The key of its family in `[font]`.
    pub fn family_key(self) -> &'static str {
        match self {
            Self::Bold => "bold_family",
            Self::Italic => "italic_family",
            Self::BoldItalic => "bold_italic_family",
        }
    }

    /// The key of its style in `[font]`.
    pub fn style_key(self) -> &'static str {
        match self {
            Self::Bold => "bold_style",
            Self::Italic => "italic_style",
            Self::BoldItalic => "bold_italic_style",
        }
    }

    /// The style of the face when its key is empty.
    pub fn default_style(self) -> FaceStyle {
        let (weight, slant) = match self {
            Self::Bold => (BOLD, Slant::Upright),
            Self::Italic => (REGULAR, Slant::Italic),
            Self::BoldItalic => (BOLD, Slant::Italic),
        };
        FaceStyle { weight, slant }
    }
}

const REGULAR: u16 = 400;
const BOLD: u16 = 700;

/// The weight names of a style, lightest first.
const WEIGHTS: [(&str, u16); 9] = [
    ("Thin", 100),
    ("ExtraLight", 200),
    ("Light", 300),
    ("Regular", REGULAR),
    ("Medium", 500),
    ("SemiBold", 600),
    ("Bold", BOLD),
    ("ExtraBold", 800),
    ("Black", 900),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Slant {
    Upright,
    Italic,
    Oblique,
}

/// A style as written in the file, `SemiBold Italic`: a weight and a slant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FaceStyle {
    /// From 100 (thin) to 900 (black), in hundreds.
    pub weight: u16,
    pub slant: Slant,
}

impl FaceStyle {
    /// The style of a face of weight `weight`, named after the closest weight name.
    pub fn nearest(weight: u16, slant: Slant) -> Self {
        let weight = (weight.saturating_add(50) / 100).clamp(1, 9) * 100;
        Self { weight, slant }
    }

    /// Reads a weight name, followed or not by `Italic` or `Oblique`, in any case; the
    /// slant alone is the regular weight. `None` for anything else.
    pub fn parse(text: &str) -> Option<Self> {
        let mut words: Vec<String> = text
            .split_whitespace()
            .map(str::to_ascii_lowercase)
            .collect();
        let slant = match words.last().map(String::as_str) {
            Some("italic") => Slant::Italic,
            Some("oblique") => Slant::Oblique,
            _ => Slant::Upright,
        };
        if slant != Slant::Upright {
            words.pop();
        }
        let name = words.concat();
        let weight = if name.is_empty() && slant != Slant::Upright {
            REGULAR
        } else {
            WEIGHTS
                .iter()
                .find(|(known, _)| known.eq_ignore_ascii_case(&name))?
                .1
        };
        Some(Self { weight, slant })
    }
}

impl fmt::Display for FaceStyle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let weight = WEIGHTS
            .iter()
            .find(|(_, weight)| *weight == self.weight)
            .map_or("Regular", |(name, _)| name);
        let slant = match self.slant {
            Slant::Upright => return f.write_str(weight),
            Slant::Italic => "Italic",
            Slant::Oblique => "Oblique",
        };
        if self.weight == REGULAR {
            f.write_str(slant)
        } else {
            write!(f, "{weight} {slant}")
        }
    }
}

/// What the file sets of one face; `None` keeps the default: the family of the terminal
/// font, the style [`FontFace::default_style`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct FaceChoice {
    pub family: Option<String>,
    pub style: Option<FaceStyle>,
}

/// The choices of the three faces, indexed by [`FontFace`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct FaceChoices([FaceChoice; 3]);

impl FaceChoices {
    /// Each key of `self`, else the one of `other`.
    pub fn or(&self, other: &Self) -> Self {
        let mut merged = self.clone();
        for face in FontFace::ALL {
            let choice = &mut merged[face];
            if choice.family.is_none() {
                choice.family.clone_from(&other[face].family);
            }
            choice.style = choice.style.or(other[face].style);
        }
        merged
    }
}

impl Index<FontFace> for FaceChoices {
    type Output = FaceChoice;

    fn index(&self, face: FontFace) -> &FaceChoice {
        &self.0[face as usize]
    }
}

impl IndexMut<FontFace> for FaceChoices {
    fn index_mut(&mut self, face: FontFace) -> &mut FaceChoice {
        &mut self.0[face as usize]
    }
}

#[cfg(test)]
mod tests;
