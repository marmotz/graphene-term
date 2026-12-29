//! The fonts of the system for the characters the fonts of egui lack (CJK above all):
//! egui asks for one the first time it meets such a character, cosmic-text picks it as it
//! does for the terminal. Color emoji, which egui cannot draw from a font, are
//! rasterized by cosmic-text too.

use std::sync::{Arc, Mutex, PoisonError};

use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache, SwashContent};
use egui::{
    ColorImage, FallbackRequest, FontData, FontFamily, FontInsert, FontPriority, FontProvider,
    GlyphBitmap, GlyphRasterizer, GlyphRasterizerRequest, RasterizedGlyph, has_emoji_presentation,
    vec2,
};

/// Finds fallback faces and color emoji in a font database.
#[derive(Clone)]
pub struct SystemFonts {
    fonts: Arc<Mutex<FontSystem>>,
}

impl SystemFonts {
    pub fn new(fonts: FontSystem) -> Self {
        Self {
            fonts: Arc::new(Mutex::new(fonts)),
        }
    }

    /// The rasterizer drawing the emoji in color, asked before egui's fonts: they only
    /// hold monochrome ones.
    pub fn color_emoji(&self) -> GlyphRasterizer {
        let fonts = self.clone();
        GlyphRasterizer::new("graphene::color_emoji", move |request| {
            fonts.rasterize(request)
        })
        .with_priority(FontPriority::Highest)
    }

    /// The color glyph of `request`, `None` for what is not an emoji or has no color
    /// font: egui's fonts then draw it.
    fn rasterize(&self, request: &GlyphRasterizerRequest<'_>) -> Option<RasterizedGlyph> {
        if !has_emoji_presentation(request.cluster) {
            return None;
        }
        let mut fonts = self.fonts.lock().unwrap_or_else(PoisonError::into_inner);
        let size = request.font_size_px;
        let mut buffer = Buffer::new(&mut fonts, Metrics::new(size, size));
        let attrs = Attrs::new().family(Family::SansSerif);
        buffer.set_text(request.cluster, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut fonts, false);
        let run = buffer.layout_runs().next()?;
        let glyph = run.glyphs.first()?;
        let image = SwashCache::new()
            .get_image_uncached(&mut fonts, glyph.physical((0.0, 0.0), 1.0).cache_key)?;
        let placement = image.placement;
        let size = [placement.width as usize, placement.height as usize];
        if !matches!(image.content, SwashContent::Color) || size.contains(&0) {
            return None;
        }
        Some(RasterizedGlyph {
            bitmap: GlyphBitmap {
                image: ColorImage::from_rgba_unmultiplied(size, &image.data),
                offset_px: vec2(placement.left as f32, -placement.top as f32),
                is_color: true,
            },
            advance_px: glyph.w,
        })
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
