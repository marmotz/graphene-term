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
