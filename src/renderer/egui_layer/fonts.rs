//! Text of the egui layer: the command palette's sans-serif font, at the palette's
//! size, so both read alike. Its bold and italic faces are installed as families of
//! their own ([`BOLD`], [`ITALIC`]), for the help panel. The icons of the settings
//! sections come from an embedded font, in the [`ICONS`] family.

use std::collections::BTreeMap;
use std::sync::Arc;

use cosmic_text::fontdb;
use egui::{FontData, FontDefinitions, FontFamily, FontId, TextStyle};

use crate::renderer::UiFont;

/// Name the palette's font is installed under in egui.
const FONT_NAME: &str = "graphene-sans";
/// Name of the bold face of the font, and of its egui family.
pub const BOLD: &str = "graphene-sans-bold";
/// Name of the italic face of the font, and of its egui family.
pub const ITALIC: &str = "graphene-sans-italic";
/// Name of the icon font, and of its egui family.
pub const ICONS: &str = "graphene-icons";
/// Phosphor Regular (MIT, `assets/fonts/LICENSE-PHOSPHOR`), reduced to the glyphs used
/// by `scripts/subset-icon-font.py`.
const ICON_FONT: &[u8] = include_bytes!("../../../assets/fonts/phosphor-subset.ttf");

/// The sans-serif face `db` resolves (the one the palette is shaped with), regular
/// weight; `None` when the family is not installed, egui then keeps its own font.
pub fn sans_serif(db: &fontdb::Database) -> Option<FontData> {
    face(db, fontdb::Weight::NORMAL, fontdb::Style::Normal)
}

/// The face of the sans-serif family of `db` at `weight` and in `style`; `None` when
/// the family has no such face: `db` would give the nearest one, the regular face for
/// a bold one.
fn face(db: &fontdb::Database, weight: fontdb::Weight, style: fontdb::Style) -> Option<FontData> {
    let id = db.query(&fontdb::Query {
        families: &[fontdb::Family::SansSerif],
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

/// The faces of the sans-serif family of a font database.
#[derive(Default)]
pub struct Faces {
    pub regular: Option<FontData>,
    pub bold: Option<FontData>,
    pub italic: Option<FontData>,
}

impl Faces {
    /// The faces of the sans-serif family of `db`.
    pub fn of(db: &fontdb::Database) -> Self {
        Self {
            regular: sans_serif(db),
            bold: face(db, fontdb::Weight::BOLD, fontdb::Style::Normal),
            italic: face(db, fontdb::Weight::NORMAL, fontdb::Style::Italic),
        }
    }
}

/// egui's fonts with `faces`: the regular face in front of the proportional fonts,
/// egui's fonts staying as fallback for the glyphs it lacks; the bold and italic faces
/// each in a family of its own ([`BOLD`], [`ITALIC`]), in front of the same fonts. A
/// missing face leaves its family to the regular one. The [`ICONS`] family holds the
/// icon font alone.
pub fn definitions(faces: Faces) -> FontDefinitions {
    let mut definitions = FontDefinitions::default();
    let mut proportional = definitions
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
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
    definitions
        .font_data
        .insert(ICONS.to_owned(), Arc::new(FontData::from_static(ICON_FONT)));
    definitions
        .families
        .insert(FontFamily::Name(ICONS.into()), vec![ICONS.to_owned()]);
    definitions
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
mod tests {
    use super::*;

    #[test]
    fn body_and_buttons_use_the_palette_size() {
        let styles = text_styles();
        let palette = UiFont::Palette.size();
        assert_eq!(styles[&TextStyle::Body], FontId::proportional(palette));
        assert_eq!(styles[&TextStyle::Button], FontId::proportional(palette));
        assert!(styles[&TextStyle::Heading].size > palette);
        assert!(styles[&TextStyle::Small].size < palette);
    }

    #[test]
    fn small_text_is_four_points_under_the_body() {
        let styles = text_styles();
        assert_eq!(
            styles[&TextStyle::Small].size,
            styles[&TextStyle::Body].size - 4.0
        );
    }

    fn font(bytes: u8) -> FontData {
        FontData::from_owned(vec![bytes; 4])
    }

    #[test]
    fn each_face_heads_its_family_before_the_fonts_of_egui() {
        let definitions = definitions(Faces {
            regular: Some(font(1)),
            bold: Some(font(2)),
            italic: None,
        });
        let family = |name: FontFamily| definitions.families[&name].clone();
        let proportional = family(FontFamily::Proportional);
        assert_eq!(proportional[0], FONT_NAME);
        assert!(proportional.len() > 1, "egui's fonts stay as fallback");
        let bold = family(FontFamily::Name(BOLD.into()));
        assert_eq!(bold[0], BOLD);
        assert_eq!(bold[1..], proportional[..]);
        // No italic face: the family writes with the regular one.
        assert_eq!(family(FontFamily::Name(ITALIC.into())), proportional);
        assert!(definitions.font_data.contains_key(BOLD));
        assert!(!definitions.font_data.contains_key(ITALIC));
    }

    #[test]
    fn the_icon_family_holds_the_embedded_font_alone() {
        let definitions = definitions(Faces::default());
        let family = &definitions.families[&FontFamily::Name(ICONS.into())];
        assert_eq!(family, &[ICONS.to_owned()]);
        assert_eq!(
            definitions.font_data[ICONS].font.as_ref().as_ref(),
            ICON_FONT
        );
    }

    #[test]
    fn missing_sans_serif_family_keeps_the_egui_font() {
        let mut db = fontdb::Database::new();
        db.set_sans_serif_family("No Such Family");
        assert!(sans_serif(&db).is_none());
        let faces = Faces::of(&db);
        assert!(faces.bold.is_none() && faces.italic.is_none());
    }

    #[test]
    fn installed_sans_serif_family_is_loaded() {
        let mut db = cosmic_text::FontSystem::new().db().clone();
        let installed = db
            .faces()
            .find_map(|face| face.families.first())
            .map(|(name, _)| name.clone())
            .expect("tests need at least one system font");
        db.set_sans_serif_family(installed);
        let font = sans_serif(&db).expect("the installed family is found");
        assert!(!font.font.as_ref().as_ref().is_empty());
    }
}
