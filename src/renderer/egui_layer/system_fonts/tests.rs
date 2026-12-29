use cosmic_text::fontdb;

use super::*;

/// Fonts holding the test font and the icon font alone.
fn provider() -> SystemFonts {
    let mut db = fontdb::Database::new();
    for file in ["JetBrainsMono-Regular.ttf", "phosphor-subset.ttf"] {
        db.load_font_file(format!(
            "{}/assets/fonts/{file}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .expect("the font is vendored");
    }
    SystemFonts::new(FontSystem::new_with_locale_and_db("en-US".to_owned(), db))
}

fn found(provider: &SystemFonts, cluster: &str) -> Option<FontInsert> {
    provider.font_for(&FallbackRequest {
        cluster,
        family: &FontFamily::Proportional,
    })
}

#[test]
fn the_font_holding_the_character_is_given() {
    let provider = provider();
    let text = found(&provider, "a").unwrap();
    // A glyph of the icon font only.
    let icon = found(&provider, "\u{e1a0}").unwrap();
    assert_ne!(text.name, icon.name);
    assert!(!(*icon.data.font).as_ref().is_empty());
}

#[test]
fn a_character_of_no_font_gives_nothing() {
    assert!(found(&provider(), "日").is_none());
    assert!(found(&provider(), "").is_none());
}

#[test]
fn egui_draws_a_character_of_its_fallback() {
    let ctx = egui::Context::default();
    ctx.set_fonts(egui::FontDefinitions::default());
    ctx.add_font_provider(Arc::new(provider()));
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        let font = egui::FontId::proportional(14.0);
        // A glyph of the icon font, which egui's fonts lack.
        assert!(ui.fonts_mut(|fonts| fonts.has_glyph(&font, '\u{f001}')));
    });
    output.textures_delta.clear();
}
