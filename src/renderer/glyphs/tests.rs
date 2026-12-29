use super::*;

const FONT_SIZE: f32 = 14.0;
const SIZE: GridSize = GridSize::new(FONT_SIZE);

fn key(c: char) -> GlyphKey {
    GlyphKey::grid(c, SIZE, false, false)
}

#[test]
fn configured_family_is_kept() {
    let db = fontdb::Database::new();
    assert_eq!(
        resolve_family(&db, Some("Fira Code".into())),
        Some("Fira Code".into())
    );
}

#[test]
fn system_monospace_family_is_resolved_to_its_name() {
    let mut db = FontSystem::new().db().clone();
    let installed = db
        .faces()
        .find_map(|face| face.families.first())
        .map(|(name, _)| name.clone())
        .expect("tests need at least one system font");
    db.set_monospace_family(installed.clone());
    assert_eq!(resolve_family(&db, None), Some(installed));
}

#[test]
fn missing_system_monospace_family_keeps_the_generic_lookup() {
    let mut db = fontdb::Database::new();
    db.set_monospace_family("No Such Family");
    assert_eq!(resolve_family(&db, None), None);
}

#[test]
fn cache_hit_returns_the_same_glyph_without_new_upload() {
    let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
    let first = glyphs.get(key('a')).expect("'a' has pixels");
    assert_eq!(glyphs.take_uploads().len(), 1);
    assert_eq!(glyphs.get(key('a')), Some(first));
    assert!(glyphs.take_uploads().is_empty());
}

#[test]
fn upload_matches_the_region() {
    let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
    let glyph = glyphs.get(key('W')).unwrap();
    let uploads = glyphs.take_uploads();
    let upload = &uploads[0];
    assert_eq!((upload.page, upload.region), (glyph.page, glyph.region));
    assert_eq!(glyph.page, Page::Mask);
    let expected = glyph.region.width * glyph.region.height * glyph.page.bytes_per_pixel();
    assert_eq!(upload.data.len(), expected as usize);
}

#[test]
fn glyph_sits_inside_its_cell() {
    let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
    let cell = glyphs.cell_size();
    let glyph = glyphs.get(key('M')).unwrap();
    assert!(glyph.left >= -1 && glyph.top >= 0, "{glyph:?}");
    assert!(glyph.left as f32 + glyph.region.width as f32 <= cell.width + 1.0);
    assert!(glyph.top as f32 + glyph.region.height as f32 <= cell.height);
}

#[test]
fn bold_and_italic_are_distinct_entries() {
    // Whether the font has bold and italic faces depends on the system fonts: a
    // style without its face falls back to the same raster glyph, which then shares
    // one atlas region. Regions must differ exactly when the raster glyphs differ.
    let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
    let keys = [
        key('a'),
        GlyphKey {
            bold: true,
            ..key('a')
        },
        GlyphKey {
            italic: true,
            ..key('a')
        },
    ];
    let entries: Vec<_> = keys
        .iter()
        .map(|&k| {
            let region = glyphs.get(k).unwrap().region;
            (glyphs.shaped(k).unwrap().raster, region)
        })
        .collect();
    assert_eq!(glyphs.chars.len(), 3);
    for (i, a) in entries.iter().enumerate() {
        for b in &entries[i + 1..] {
            assert_eq!(a.0 == b.0, a.1 == b.1);
        }
    }
    let distinct: std::collections::HashSet<_> = entries.iter().map(|entry| entry.0).collect();
    assert_eq!(glyphs.take_uploads().len(), distinct.len());
}

#[test]
fn space_has_nothing_to_draw() {
    let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
    assert_eq!(glyphs.get(key(' ')), None);
    assert!(glyphs.take_uploads().is_empty());
}

#[test]
fn missing_glyph_falls_back_without_panic() {
    let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
    // Private use area: no font is expected to cover it.
    let _ = glyphs.get(key('\u{10FFFD}'));
    // Box drawing and braille usually come from a fallback font.
    let _ = glyphs.get(key('─'));
    let _ = glyphs.get(key('⣿'));
    assert!(glyphs.get(key('a')).is_some());
}

#[test]
fn metrics_match_the_reference_glyph() {
    let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
    let cell = glyphs.cell_size();
    assert_eq!(cell.height, (FONT_SIZE * 1.3).ceil());
    assert_eq!(glyphs.metrics(), Metrics::new(FONT_SIZE, cell.height));

    // Same computation as before the glyph cache: advance of a shaped "M".
    let (font_system, attrs) = glyphs.text_system();
    let mut buffer = Buffer::new(font_system, Metrics::new(FONT_SIZE, cell.height));
    buffer.set_text("M", &attrs, Shaping::Advanced, None);
    buffer.shape_until_scroll(font_system, false);
    let advance = buffer.layout_runs().next().unwrap().glyphs[0].w;
    assert_eq!(cell.width, advance);
}

#[test]
fn font_size_change_updates_the_base_metrics_and_keeps_the_other_sizes() {
    let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
    let small = glyphs.get(key('a')).unwrap();
    glyphs.take_uploads();
    let generation = glyphs.generation();
    glyphs.set_font_size(FONT_SIZE * 2.0);
    assert_eq!(glyphs.font_size(), GridSize::new(FONT_SIZE * 2.0));
    assert_eq!(glyphs.cell_size().height, (FONT_SIZE * 2.0 * 1.3).ceil());
    assert_eq!(
        glyphs.metrics(),
        Metrics::new(FONT_SIZE * 2.0, (FONT_SIZE * 2.0 * 1.3).ceil())
    );
    // The glyphs of the former base size are still cached.
    assert_eq!(glyphs.generation(), generation);
    assert_eq!(glyphs.get(key('a')), Some(small));
    assert!(glyphs.take_uploads().is_empty());
    let large = glyphs
        .get(GlyphKey::grid('a', glyphs.font_size(), false, false))
        .unwrap();
    assert!(large.region.height > small.region.height);
    assert_eq!(glyphs.take_uploads().len(), 1);
}

#[test]
fn each_size_has_its_own_cell() {
    let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
    let base = glyphs.cell_size();
    assert_eq!(glyphs.cell_size_at(SIZE), base);
    let large = glyphs.cell_size_at(GridSize::new(FONT_SIZE * 2.0));
    assert_eq!(large.height, (FONT_SIZE * 2.0 * 1.3).ceil());
    assert!(large.width > base.width);
    // Measuring another size keeps the base one.
    assert_eq!(glyphs.cell_size(), base);
    assert_eq!(glyphs.font_size(), SIZE);
}

#[test]
fn a_character_at_two_sizes_gives_two_glyphs() {
    let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
    let small = glyphs.get(key('a')).unwrap();
    let large = glyphs
        .get(GlyphKey::grid(
            'a',
            GridSize::new(FONT_SIZE * 2.0),
            false,
            false,
        ))
        .unwrap();
    assert_ne!(small.region, large.region);
    assert!(large.region.height > small.region.height);
    assert_eq!(glyphs.take_uploads().len(), 2);
}

#[test]
fn shaped_runs_are_cached_per_size() {
    let mut glyphs = test_font();
    let large = GridSize::new(FONT_SIZE * 2.0);
    let small_run = glyphs.shape_run("->", SIZE.into(), false, false);
    let large_run = glyphs.shape_run("->", large.into(), false, false);
    assert!(!Rc::ptr_eq(&small_run, &large_run));
    assert_ne!(small_run[1].raster, large_run[1].raster);
    assert!(Rc::ptr_eq(
        &large_run,
        &glyphs.shape_run("->", large.into(), false, false)
    ));
    assert_eq!(glyphs.cached_runs, 2);
}

#[test]
fn interface_keys_ignore_the_grid_size() {
    assert_eq!(GlyphKey::ui(UiFont::Chrome, 'a').font, GridFont::UI);
}

#[test]
fn a_family_is_registered_once_and_none_is_the_configured_one() {
    let mut glyphs = test_font();
    assert_eq!(glyphs.family_id(None), FamilyId::CONFIGURED);
    let first = glyphs.family_id(Some("First"));
    let second = glyphs.family_id(Some("Second"));
    assert_ne!(first, FamilyId::CONFIGURED);
    assert_ne!(first, second);
    assert_eq!(glyphs.family_id(Some("First")), first);
}

#[test]
fn each_family_has_its_own_cached_glyphs_and_runs() {
    let mut glyphs = test_font();
    let other = GridFont {
        family: glyphs.family_id(Some("No Such Family")),
        size: SIZE,
    };
    glyphs.cell_size_at(other);
    glyphs.get(key('a'));
    glyphs.get(GlyphKey::grid('a', other, false, false));
    glyphs.shape_run("ab", SIZE.into(), false, false);
    glyphs.shape_run("ab", other, false, false);
    assert!(glyphs.grids.contains_key(&other));
    assert!(glyphs.chars.contains_key(&key('a')));
    assert!(
        glyphs
            .chars
            .contains_key(&GlyphKey::grid('a', other, false, false))
    );
    assert_eq!(glyphs.runs.len(), 2);
}

#[test]
fn a_font_change_keeps_the_ids_of_the_other_families() {
    let mut glyphs = test_font();
    let id = glyphs.family_id(Some("Other"));
    glyphs.set_font(&FontOptions::default(), FONT_SIZE);
    assert_eq!(glyphs.family_id(Some("Other")), id);
}

#[test]
fn a_pane_changing_font_gets_a_new_grid_in_the_same_rectangle() {
    let mut glyphs = test_font();
    let rect = crate::terminal::layout::Rect::from_size(800, 600);
    let grid = |cell| crate::terminal::layout::GridLayout::new(rect, cell, 0.0);
    let before = grid(glyphs.cell_size_at(SIZE));
    let larger = GridFont {
        family: glyphs.family_id(Some("No Such Family")),
        size: GridSize::new(FONT_SIZE * 2.0),
    };
    let after = grid(glyphs.cell_size_at(larger));
    assert!(after.window_size().num_cols < before.window_size().num_cols);
    assert!(after.window_size().num_lines < before.window_size().num_lines);
}

#[test]
fn font_change_measures_the_sizes_again() {
    let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
    glyphs.cell_size_at(GridSize::new(FONT_SIZE * 2.0));
    glyphs.set_font(&FontOptions::default(), FONT_SIZE);
    assert_eq!(glyphs.grids.len(), 1);
    assert_eq!(glyphs.cell_size_at(SIZE), glyphs.cell_size());
}

#[test]
fn font_change_updates_the_family_and_metrics_and_clears_the_cache() {
    let font = FontOptions {
        family: Some("No Such Family".into()),
        ..FontOptions::default()
    };
    let mut glyphs = Glyphs::new(&font, FONT_SIZE);
    glyphs.get(key('a')).unwrap();
    let generation = glyphs.generation();
    glyphs.set_font(&FontOptions::default(), FONT_SIZE * 2.0);
    assert_eq!(
        glyphs.families[0],
        resolve_family(glyphs.font_system.db(), None)
    );
    assert_eq!(glyphs.cell_size().height, (FONT_SIZE * 2.0 * 1.3).ceil());
    assert!(glyphs.generation() > generation);
}

fn with_features(tags: &[&[u8; 4]]) -> FontOptions {
    let mut features = FontFeatures::new();
    for tag in tags {
        features.enable(cosmic_text::FeatureTag::new(tag));
    }
    FontOptions {
        features,
        ..FontOptions::default()
    }
}

/// Pixels of the glyph `key`, as uploaded to the atlas.
fn pixels(glyphs: &mut Glyphs, key: GlyphKey) -> Vec<u8> {
    glyphs.get(key).expect("glyph has pixels");
    glyphs
        .take_uploads()
        .pop()
        .expect("glyph was uploaded")
        .data
}

#[test]
fn test_font_is_the_only_font_loaded() {
    let glyphs = Glyphs::with_test_font(&FontOptions::default(), FONT_SIZE);
    assert_eq!(glyphs.families[0].as_deref(), Some(TEST_FONT_FAMILY));
    let families: Vec<_> = glyphs
        .font_system
        .db()
        .faces()
        .flat_map(|face| face.families.iter().map(|(name, _)| name.clone()))
        .collect();
    assert_eq!(families, [TEST_FONT_FAMILY]);
}

#[test]
fn opentype_feature_changes_the_grid_glyph() {
    let mut plain = Glyphs::with_test_font(&FontOptions::default(), FONT_SIZE);
    let mut zero = Glyphs::with_test_font(&with_features(&[b"zero"]), FONT_SIZE);
    // `zero` swaps the dotted zero of JetBrains Mono for a slashed one.
    assert_ne!(pixels(&mut plain, key('0')), pixels(&mut zero, key('0')));
    // Other characters are untouched.
    assert_eq!(pixels(&mut plain, key('a')), pixels(&mut zero, key('a')));
}

#[test]
fn opentype_features_are_not_applied_to_the_interface_font() {
    let mut plain = Glyphs::with_test_font(&FontOptions::default(), FONT_SIZE);
    let mut zero = Glyphs::with_test_font(&with_features(&[b"zero"]), FONT_SIZE);
    let mono = GlyphKey::ui(UiFont::Mono, '0');
    assert_eq!(pixels(&mut plain, mono), pixels(&mut zero, mono));
}

#[test]
fn features_change_reloads_the_font_and_clears_the_cache() {
    let mut glyphs = Glyphs::with_test_font(&FontOptions::default(), FONT_SIZE);
    let dotted = pixels(&mut glyphs, key('0'));
    let generation = glyphs.generation();
    let font = FontOptions {
        family: Some(TEST_FONT_FAMILY.to_owned()),
        ..with_features(&[b"zero"])
    };
    glyphs.set_font(&font, FONT_SIZE);
    assert!(glyphs.generation() > generation);
    assert_eq!(glyphs.features, font.features);
    assert_ne!(pixels(&mut glyphs, key('0')), dotted);
}

#[test]
fn ligatures_option_is_kept_by_set_font() {
    let mut glyphs = Glyphs::with_test_font(&FontOptions::default(), FONT_SIZE);
    assert!(glyphs.ligatures);
    let font = FontOptions {
        family: Some(TEST_FONT_FAMILY.to_owned()),
        ligatures: false,
        ..FontOptions::default()
    };
    glyphs.set_font(&font, FONT_SIZE);
    assert!(!glyphs.ligatures);
}

#[test]
fn full_atlas_resets_and_drops_the_cache() {
    let mut glyphs = Glyphs::with_atlas_size(&FontOptions::default(), FONT_SIZE, 48);
    let first = glyphs.get(key('A')).unwrap();
    let generation = glyphs.generation();
    for c in 'B'..='Z' {
        glyphs.get(key(c));
    }
    assert!(glyphs.generation() > generation, "atlas never filled up");
    // Uploads from before the reset are gone; the cache was dropped too, so 'A' is
    // rasterized and uploaded again.
    let uploads_after_reset = glyphs.take_uploads().len();
    assert!(uploads_after_reset < 25);
    let again = glyphs.get(key('A')).unwrap();
    assert_eq!(glyphs.take_uploads().len(), 1);
    assert_eq!(again.region.width, first.region.width);
}

#[test]
fn glyph_larger_than_the_atlas_is_skipped() {
    let mut glyphs = Glyphs::with_atlas_size(&FontOptions::default(), FONT_SIZE, 4);
    assert_eq!(glyphs.get(key('M')), None);
    assert!(glyphs.take_uploads().is_empty());
}

#[test]
fn ui_font_has_a_fixed_size_scaled_to_the_window() {
    let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
    assert_eq!(glyphs.ui_font_size(UiFont::Chrome), UI_FONT_SIZE);
    glyphs.set_font_size(FONT_SIZE * 3.0);
    assert_eq!(glyphs.ui_font_size(UiFont::Chrome), UI_FONT_SIZE);
    let generation = glyphs.generation();
    glyphs.set_ui_scale(2.0);
    assert_eq!(glyphs.ui_font_size(UiFont::Chrome), UI_FONT_SIZE * 2.0);
    assert_eq!(
        glyphs.ui_line_height(UiFont::Chrome),
        (UI_FONT_SIZE * 2.0 * 1.3).ceil()
    );
    assert!(glyphs.generation() > generation);
    // Same scale: the cache is kept.
    let generation = glyphs.generation();
    glyphs.set_ui_scale(2.0);
    assert_eq!(glyphs.generation(), generation);
}

#[test]
fn palette_font_is_larger_than_the_chrome_font() {
    let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
    glyphs.set_ui_scale(2.0);
    assert_eq!(
        glyphs.ui_font_size(UiFont::Palette),
        PALETTE_FONT_SIZE * 2.0
    );
    assert!(glyphs.ui_line_height(UiFont::Palette) > glyphs.ui_line_height(UiFont::Chrome));
    let chrome = glyphs.get(GlyphKey::ui(UiFont::Chrome, 'M')).unwrap();
    let palette = glyphs.get(GlyphKey::ui(UiFont::Palette, 'M')).unwrap();
    assert!(palette.region.height > chrome.region.height);
    assert!(
        glyphs.shape_ui(UiFont::Palette, "abc").width
            > glyphs.shape_ui(UiFont::Chrome, "abc").width
    );
}

#[test]
fn mono_font_has_the_palette_size_and_a_fixed_advance() {
    let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
    assert_eq!(glyphs.ui_font_size(UiFont::Mono), PALETTE_FONT_SIZE);
    let narrow = glyphs.shape_ui(UiFont::Mono, "iiii").width;
    let wide = glyphs.shape_ui(UiFont::Mono, "MMMM").width;
    assert!((narrow - wide).abs() < 0.5, "{narrow} != {wide}");
    let mono = glyphs.get(GlyphKey::ui(UiFont::Mono, 'M')).unwrap();
    let palette = glyphs.get(GlyphKey::ui(UiFont::Palette, 'M')).unwrap();
    assert_ne!(mono.region, palette.region);
}

#[test]
fn ui_glyphs_are_distinct_from_grid_glyphs() {
    let mut glyphs = Glyphs::new(&FontOptions::default(), 30.0);
    let grid = glyphs
        .get(GlyphKey::grid('a', glyphs.font_size(), false, false))
        .unwrap();
    let ui = glyphs.get(GlyphKey::ui(UiFont::Chrome, 'a')).unwrap();
    assert_ne!(grid.region, ui.region);
    // The interface font is smaller than this grid font.
    assert!(ui.region.height < grid.region.height);
    assert_eq!(glyphs.take_uploads().len(), 2);
}

#[test]
fn shaped_ui_line_places_each_character() {
    let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
    let line = glyphs.shape_ui(UiFont::Chrome, "ab c");
    let chars: Vec<char> = line.glyphs.iter().map(|&(_, c)| c).collect();
    assert_eq!(chars, ['a', 'b', ' ', 'c']);
    assert_eq!(line.glyphs[0].0, 0.0);
    assert!(line.glyphs.windows(2).all(|pair| pair[0].0 < pair[1].0));
    assert!(line.width > line.glyphs[3].0);
    assert_eq!(glyphs.shape_ui(UiFont::Chrome, ""), UiLine::default());
}

#[test]
fn interface_text_keeps_every_character_of_a_ligature() {
    // The sans-serif fonts join "fi" and "fl" into one glyph by default.
    let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
    for font in [UiFont::Chrome, UiFont::Palette] {
        let text = "first flag, office";
        let line = glyphs.shape_ui(font, text);
        let chars: String = line.glyphs.iter().map(|&(_, c)| c).collect();
        assert_eq!(chars, text, "{font:?}");
    }
}

fn test_font() -> Glyphs {
    Glyphs::with_test_font(&FontOptions::default(), FONT_SIZE)
}

fn ligated(run: &[RunGlyph]) -> Vec<(u16, bool)> {
    run.iter()
        .map(|glyph| (glyph.cell, glyph.ligated))
        .collect()
}

#[test]
fn programming_ligatures_are_ligated() {
    let mut glyphs = test_font();
    assert_eq!(
        ligated(&glyphs.shape_run("->", SIZE.into(), false, false)),
        [(0, true), (1, true)]
    );
    assert_eq!(
        ligated(&glyphs.shape_run("===", SIZE.into(), false, false)),
        [(0, true), (1, true), (2, true)]
    );
}

#[test]
fn plain_text_is_not_ligated_and_keeps_the_glyphs_of_its_characters() {
    let mut glyphs = test_font();
    let run = glyphs.shape_run("ab", SIZE.into(), false, false);
    assert_eq!(ligated(&run), [(0, false), (1, false)]);
    for (glyph, c) in run.iter().zip(['a', 'b']) {
        let alone = glyphs.get(key(c));
        assert_eq!(glyphs.run_glyph(glyph), alone);
    }
}

#[test]
fn ligature_glyphs_differ_from_the_characters_alone() {
    let mut glyphs = test_font();
    let run = glyphs.shape_run("->", SIZE.into(), false, false);
    let arrow: Vec<_> = run.iter().map(|g| glyphs.run_glyph(g)).collect();
    let alone = [glyphs.get(key('-')), glyphs.get(key('>'))];
    assert_ne!(arrow, alone);
}

#[test]
fn shaped_runs_are_served_from_the_cache() {
    let mut glyphs = test_font();
    let first = glyphs.shape_run("->", SIZE.into(), false, false);
    assert!(Rc::ptr_eq(
        &first,
        &glyphs.shape_run("->", SIZE.into(), false, false)
    ));
    // The style is part of the key.
    assert!(!Rc::ptr_eq(
        &first,
        &glyphs.shape_run("->", SIZE.into(), true, false)
    ));
    assert_eq!(glyphs.cached_runs, 2);
    glyphs.clear();
    assert_eq!(glyphs.cached_runs, 0);
    assert!(!Rc::ptr_eq(
        &first,
        &glyphs.shape_run("->", SIZE.into(), false, false)
    ));
}

#[test]
fn run_cache_is_dropped_past_its_limit() {
    let mut glyphs = test_font();
    let first = glyphs.shape_run("a0", SIZE.into(), false, false);
    for index in 1..MAX_CACHED_RUNS {
        glyphs.shape_run(&format!("a{index}"), SIZE.into(), false, false);
    }
    assert_eq!(glyphs.cached_runs, MAX_CACHED_RUNS);
    assert!(Rc::ptr_eq(
        &first,
        &glyphs.shape_run("a0", SIZE.into(), false, false)
    ));
    glyphs.shape_run("full", SIZE.into(), false, false);
    assert_eq!(glyphs.cached_runs, 1);
    assert!(!Rc::ptr_eq(
        &first,
        &glyphs.shape_run("a0", SIZE.into(), false, false)
    ));
}

#[test]
fn features_change_drops_the_shaped_runs() {
    let mut glyphs = test_font();
    assert!(glyphs.shape_run("->", SIZE.into(), false, false)[0].ligated);
    let mut font = FontOptions {
        family: Some(TEST_FONT_FAMILY.to_owned()),
        ..FontOptions::default()
    };
    font.features.disable(cosmic_text::FeatureTag::new(b"calt"));
    glyphs.set_font(&font, FONT_SIZE);
    assert_eq!(
        ligated(&glyphs.shape_run("->", SIZE.into(), false, false)),
        [(0, false), (1, false)]
    );
}

#[test]
fn atlas_reset_keeps_the_shaping_and_rasterizes_again() {
    let mut glyphs = test_font();
    let run = glyphs.shape_run("->", SIZE.into(), false, false);
    // JetBrains Mono draws the arrow from its last cell.
    glyphs.run_glyph(&run[1]).expect("ligature has pixels");
    glyphs.take_uploads();
    let generation = glyphs.generation();
    glyphs.reset_atlas();
    assert!(glyphs.generation() > generation);
    assert!(Rc::ptr_eq(
        &run,
        &glyphs.shape_run("->", SIZE.into(), false, false)
    ));
    glyphs.run_glyph(&run[1]).expect("ligature has pixels");
    assert_eq!(glyphs.take_uploads().len(), 1);
}

/// The renderer draws the Mac shortcuts with the fonts of the system, so only macOS can
/// tell whether they have the symbols.
#[cfg(target_os = "macos")]
#[test]
fn the_system_fonts_have_the_symbols_of_the_mac_shortcuts() {
    let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
    for font in [UiFont::Chrome, UiFont::Palette, UiFont::Mono] {
        let metrics = glyphs.ui_metrics(font);
        let mut buffer = Buffer::new(&mut glyphs.font_system, metrics);
        buffer.set_text(
            "⌃⌥⇧⌘↑↓←→",
            &Attrs::new().family(ui_family(font, &glyphs.families[0])),
            Shaping::Advanced,
            None,
        );
        buffer.shape_until_scroll(&mut glyphs.font_system, false);
        let run = buffer.layout_runs().next().expect("a line");
        assert_eq!(run.glyphs.len(), 8, "{font:?}");
        assert!(
            run.glyphs.iter().all(|glyph| glyph.glyph_id != 0),
            "{font:?}"
        );
    }
}

#[test]
fn another_font_system_reads_the_database_already_scanned() {
    let glyphs = Glyphs::with_test_font(&FontOptions::default(), FONT_SIZE);
    let ids = |db: &fontdb::Database| db.faces().map(|face| face.id).collect::<Vec<_>>();
    let other = glyphs.font_system();
    assert_eq!(ids(other.db()), ids(glyphs.font_database()));
    assert_eq!(ids(glyphs.font_database()).len(), 1);
}
