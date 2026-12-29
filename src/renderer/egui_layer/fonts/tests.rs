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
        grid: Some(font(3)),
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

/// The characters of a Mac shortcut the fonts of the text may lack.
const MAC_SYMBOLS: &str = "⌃⌥⇧⌘↑↓←→";

#[test]
fn the_mac_fonts_of_egui_have_the_symbols_of_the_shortcuts() {
    let ctx = egui::Context::default();
    ctx.set_fonts(definitions_on(Platform::Mac, Faces::default()));
    // The fonts are applied at the start of a pass.
    let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
    output.textures_delta.clear();
    for family in [
        FontFamily::Proportional,
        FontFamily::Name(BOLD.into()),
        FontFamily::Name(ITALIC.into()),
    ] {
        let id = FontId::new(14.0, family);
        for symbol in MAC_SYMBOLS.chars() {
            assert!(
                ctx.fonts_mut(|fonts| fonts.has_glyph(&id, symbol)),
                "{symbol} in {id:?}"
            );
        }
    }
}

#[test]
fn the_symbol_font_is_installed_on_mac_only() {
    let linux = definitions_on(Platform::Linux, Faces::default());
    assert!(!linux.font_data.contains_key(SYMBOLS));
    let mac = definitions_on(Platform::Mac, Faces::default());
    assert_eq!(mac.families[&FontFamily::Proportional][1], SYMBOLS);
}

#[test]
fn the_grid_family_writes_with_the_face_of_the_terminal_first() {
    let mut db = fontdb::Database::new();
    db.load_font_file(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/fonts/JetBrainsMono-Regular.ttf"
    ))
    .expect("test font is vendored");
    let grid = |faces| {
        let definitions = definitions(faces);
        definitions.families[&FontFamily::Name(GRID.into())].clone()
    };
    let with = grid(Faces::default().with_grid(&db, Some("JetBrains Mono")));
    assert_eq!(with[0], GRID);
    let monospace = definitions(Faces::default()).families[&FontFamily::Monospace].clone();
    assert_eq!(with[1..], monospace[..]);
    // Without the family, egui's monospace fonts alone.
    assert_eq!(
        grid(Faces::default().with_grid(&db, Some("Nope"))),
        monospace
    );
}
