//! The fonts of the system for the characters the fonts of egui lack (CJK above all):
//! egui asks for one the first time it meets such a character, cosmic-text picks it as it
//! does for the terminal.

use std::sync::{Arc, Mutex, PoisonError};

use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping};
use egui::{FallbackRequest, FontData, FontFamily, FontInsert, FontProvider};

/// Finds fallback faces in a font database.
pub struct SystemFonts {
    fonts: Mutex<FontSystem>,
}

impl SystemFonts {
    pub fn new(fonts: FontSystem) -> Self {
        Self {
            fonts: Mutex::new(fonts),
        }
    }
}

impl FontProvider for SystemFonts {
    fn font_for(&self, request: &FallbackRequest<'_>) -> Option<FontInsert> {
        let mut fonts = self.fonts.lock().unwrap_or_else(PoisonError::into_inner);
        let family = if *request.family == FontFamily::Monospace {
            Family::Monospace
        } else {
            Family::SansSerif
        };
        let base = request.cluster.chars().next()?.to_string();
        let mut buffer = Buffer::new(&mut fonts, Metrics::new(14.0, 16.0));
        buffer.set_text(&base, &Attrs::new().family(family), Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut fonts, false);
        let glyph = buffer.layout_runs().next()?.glyphs.first()?;
        // The missing glyph: no font of the system has the character.
        if glyph.glyph_id == 0 {
            return None;
        }
        let id = glyph.font_id;
        let data = fonts.db().with_face_data(id, |data, index| {
            FontData::from_blob(Arc::new(data.to_vec()), index)
        })?;
        Some(FontInsert {
            name: format!("system-{id}"),
            data,
            families: Vec::new(),
        })
    }
}

#[cfg(test)]
mod tests;
