//! Text of the egui layer: the command palette's sans-serif font, at the palette's
//! size, so both read alike. Its bold and italic faces are installed as families of
//! their own ([`BOLD`], [`ITALIC`]), for the help panel. The icons of the settings
//! sections come from an embedded font, in the [`ICONS`] family.

use std::collections::BTreeMap;
use std::sync::Arc;

use cosmic_text::fontdb;
use egui::{FontData, FontDefinitions, FontFamily, FontId, TextStyle};

use crate::input::platform::Platform;
use crate::renderer::UiFont;

/// Name the palette's font is installed under in egui.
const FONT_NAME: &str = "graphene-sans";
/// Name of the bold face of the font, and of its egui family.
pub const BOLD: &str = "graphene-sans-bold";
/// Name of the italic face of the font, and of its egui family.
pub const ITALIC: &str = "graphene-sans-italic";
/// Name of the face of the terminal grid, and of its egui family.
pub const GRID: &str = "graphene-grid";
/// Name of the icon font, and of its egui family.
pub const ICONS: &str = "graphene-icons";
/// Phosphor Regular (MIT, `assets/fonts/LICENSE-PHOSPHOR`), reduced to the glyphs used
/// by `scripts/subset-icon-font.py`.
const ICON_FONT: &[u8] = include_bytes!("../../../assets/fonts/phosphor-subset.ttf");

/// Name the font of the Mac key symbols is installed under in egui.
const SYMBOLS: &str = "graphene-symbols";
/// JetBrains Mono Regular (OFL, `assets/fonts/LICENSE-JETBRAINS`), embedded on macOS for
/// the symbols of the shortcuts (`⌃⌥⇧⌘` and the arrows), which egui's fonts lack.
#[cfg(any(target_os = "macos", test))]
const SYMBOL_FONT: &[u8] = include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf");

/// The sans-serif face `db` resolves (the one the palette is shaped with), regular
/// weight; `None` when the family is not installed, egui then keeps its own font.
pub fn sans_serif(db: &fontdb::Database) -> Option<FontData> {
    face(
        db,
        fontdb::Family::SansSerif,
        fontdb::Weight::NORMAL,
        fontdb::Style::Normal,
    )
}

/// The face of the sans-serif family of `db` at `weight` and in `style`; `None` when
/// the family has no such face: `db` would give the nearest one, the regular face for
/// a bold one.
fn face(
    db: &fontdb::Database,
    family: fontdb::Family<'_>,
    weight: fontdb::Weight,
    style: fontdb::Style,
) -> Option<FontData> {
    let id = db.query(&fontdb::Query {
        families: &[family],
        weight,
        style,
        ..fontdb::Query::default()
    })?;
    let info = db.face(id)?;
    let bold_enough = weight < fontdb::Weight::SEMIBOLD || info.weight >= fontdb::Weight::SEMIBOLD;
    let slanted = style == fontdb::Style::Normal || info.style != fontdb::Style::Normal;
    if !bold_enough || !slanted {
        return None;
    }
    db.with_face_data(id, |data, index| {
        FontData::from_blob(Arc::new(data.to_vec()), index)
    })
}

/// The faces egui writes with, of a font database.
#[derive(Default)]
pub struct Faces {
    pub regular: Option<FontData>,
    pub bold: Option<FontData>,
    pub italic: Option<FontData>,
    /// The face of the terminal grid.
    pub grid: Option<FontData>,
}

impl Faces {
    /// The faces of the sans-serif family of `db`.
    pub fn of(db: &fontdb::Database) -> Self {
        Self {
            regular: sans_serif(db),
            bold: face(
                db,
                fontdb::Family::SansSerif,
                fontdb::Weight::BOLD,
                fontdb::Style::Normal,
            ),
            italic: face(
                db,
                fontdb::Family::SansSerif,
                fontdb::Weight::NORMAL,
                fontdb::Style::Italic,
            ),
            grid: None,
        }
    }

    /// Adds the face of the terminal grid: that of the family `name` of `db`, else of
    /// its monospace family.
    pub fn with_grid(self, db: &fontdb::Database, name: Option<&str>) -> Self {
        let family = name.map_or(fontdb::Family::Monospace, fontdb::Family::Name);
        Self {
            grid: face(db, family, fontdb::Weight::NORMAL, fontdb::Style::Normal),
            ..self
        }
    }
}

/// egui's fonts with `faces`: the regular face in front of the proportional fonts,
/// egui's fonts staying as fallback for the glyphs it lacks; the bold and italic faces
/// each in a family of its own ([`BOLD`], [`ITALIC`]), in front of the same fonts. A
/// missing face leaves its family to the regular one. The [`ICONS`] family holds the
/// icon font alone. The [`GRID`] family writes with the face of the terminal grid before
/// egui's monospace fonts.
/// On macOS the symbol font follows the first of egui's fonts, for the shortcuts.
pub fn definitions(faces: Faces) -> FontDefinitions {
    definitions_on(Platform::current(), faces)
}

/// [`definitions`] on `platform`.
fn definitions_on(platform: Platform, faces: Faces) -> FontDefinitions {
    let mut definitions = FontDefinitions::default();
    let mut proportional = definitions
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    // Second of the family: the text keeps its font, the symbols all come from one.
    if let Some(symbols) = symbol_font(platform) {
        definitions
            .font_data
            .insert(SYMBOLS.to_owned(), Arc::new(symbols));
        proportional.insert(proportional.len().min(1), SYMBOLS.to_owned());
    }
    if let Some(regular) = faces.regular {
        definitions
            .font_data
            .insert(FONT_NAME.to_owned(), Arc::new(regular));
        proportional.insert(0, FONT_NAME.to_owned());
    }
    for (name, face) in [(BOLD, faces.bold), (ITALIC, faces.italic)] {
        let mut family = proportional.clone();
        if let Some(face) = face {
            definitions
                .font_data
                .insert(name.to_owned(), Arc::new(face));
            family.insert(0, name.to_owned());
        }
        definitions
            .families
            .insert(FontFamily::Name(name.into()), family);
    }
    definitions
        .families
        .insert(FontFamily::Proportional, proportional);
    let mut grid = definitions
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();
    if let Some(face) = faces.grid {
        definitions
            .font_data
            .insert(GRID.to_owned(), Arc::new(face));
        grid.insert(0, GRID.to_owned());
    }
    definitions
        .families
        .insert(FontFamily::Name(GRID.into()), grid);
    definitions
        .font_data
        .insert(ICONS.to_owned(), Arc::new(FontData::from_static(ICON_FONT)));
    definitions
        .families
        .insert(FontFamily::Name(ICONS.into()), vec![ICONS.to_owned()]);
    definitions
}

/// The font of the Mac key symbols, only given on macOS.
#[cfg_attr(
    not(any(target_os = "macos", test)),
    allow(unused_variables, reason = "the symbol font is only embedded on macOS")
)]
fn symbol_font(platform: Platform) -> Option<FontData> {
    #[cfg(any(target_os = "macos", test))]
    if platform == Platform::Mac {
        return Some(FontData::from_static(SYMBOL_FONT));
    }
    None
}

/// Text sizes of the window: body and buttons at the palette's size, the others
/// scaled from egui's defaults by the same ratio, the small text a little larger so
/// the explanations under the controls read easily.
pub fn text_styles() -> BTreeMap<TextStyle, FontId> {
    let body = UiFont::Palette.size();
    let ratio = body / 13.0;
    [
        (
            TextStyle::Small,
            FontId::proportional((9.75 * ratio).round()),
        ),
        (TextStyle::Body, FontId::proportional(body)),
        (TextStyle::Button, FontId::proportional(body)),
        (
            TextStyle::Heading,
            FontId::proportional((18.0 * ratio).round()),
        ),
        (TextStyle::Monospace, FontId::monospace(body)),
    ]
    .into()
}

#[cfg(test)]
mod tests;
