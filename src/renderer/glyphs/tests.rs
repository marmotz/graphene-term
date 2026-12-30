use super::*;
use crate::config::FaceStyle;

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
    // Braille usually comes from a fallback font.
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

/// The overrides of the family `name` alone.
fn named(name: &str) -> FaceOverrides<'_> {
    FaceOverrides {
        family: Some(name),
        ..FaceOverrides::default()
    }
}

fn spaced(line_height: f32, letter_spacing: f32) -> FontOptions {
    FontOptions {
        line_height,
        letter_spacing,
        ..FontOptions::default()
    }
}

#[test]
fn a_face_set_is_registered_once_and_no_override_is_the_configured_one() {
    let mut glyphs = test_font();
    assert_eq!(
        glyphs.face_set(FaceOverrides::default()),
        FaceSetId::CONFIGURED
    );
    // Writing the configured values changes nothing.
    let same = FaceOverrides {
        family: Some(TEST_FONT_FAMILY),
        line_height: Some(DEFAULT_LINE_HEIGHT),
        letter_spacing: Some(0.0),
        fallback: Some(&[]),
        styled: Some(&FaceChoices::default()),
    };
    assert_eq!(glyphs.face_set(same), FaceSetId::CONFIGURED);
    let first = glyphs.face_set(named("First"));
    let second = glyphs.face_set(named("Second"));
    let taller = glyphs.face_set(FaceOverrides {
        line_height: Some(1.5),
        ..FaceOverrides::default()
    });
    let wider = glyphs.face_set(FaceOverrides {
        letter_spacing: Some(2.0),
        ..FaceOverrides::default()
    });
    let ids = [FaceSetId::CONFIGURED, first, second, taller, wider];
    for (index, id) in ids.iter().enumerate() {
        assert!(!ids[index + 1..].contains(id), "{ids:?}");
    }
    assert_eq!(glyphs.face_set(named("First")), first);
}

#[test]
fn each_face_set_has_its_own_cached_glyphs_and_runs() {
    let mut glyphs = test_font();
    let other = GridFont {
        faces: glyphs.face_set(named("No Such Family")),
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
fn a_font_change_empties_the_registry() {
    let mut glyphs = test_font();
    glyphs.face_set(named("Other"));
    glyphs.set_font(&FontOptions::default(), FONT_SIZE);
    assert_eq!(glyphs.sets.len(), 1);
    // A stale id draws with the configured set.
    let stale = GridFont {
        faces: FaceSetId(7),
        size: SIZE,
    };
    assert_eq!(glyphs.cell_size_at(stale), glyphs.cell_size());
}

#[test]
fn a_pane_changing_font_gets_a_new_grid_in_the_same_rectangle() {
    let mut glyphs = test_font();
    let rect = crate::terminal::layout::Rect::from_size(800, 600);
    let grid = |cell| crate::terminal::layout::GridLayout::new(rect, cell, 0.0);
    let before = grid(glyphs.cell_size_at(SIZE));
    let larger = GridFont {
        faces: glyphs.face_set(named("No Such Family")),
        size: GridSize::new(FONT_SIZE * 2.0),
    };
    let after = grid(glyphs.cell_size_at(larger));
    assert!(after.window_size().num_cols < before.window_size().num_cols);
    assert!(after.window_size().num_lines < before.window_size().num_lines);
}

#[test]
fn the_default_cell_is_the_advance_by_1_3_times_the_size() {
    let mut glyphs = test_font();
    let advance = glyphs.ui_text_width(UiFont::Mono, "M") / PALETTE_FONT_SIZE * FONT_SIZE;
    let cell = glyphs.cell_size();
    assert!((cell.width - advance).abs() < 0.01, "{cell:?} {advance}");
    assert_eq!(cell.height, (FONT_SIZE * 1.3).ceil());
}

#[test]
fn line_height_and_letter_spacing_change_the_cell() {
    let plain = test_font().cell_size();
    let cell = Glyphs::with_test_font(&spaced(2.0, 3.0), FONT_SIZE).cell_size();
    assert_eq!(cell.height, FONT_SIZE * 2.0);
    assert_eq!(cell.width, plain.width + 3.0);
    let cell = Glyphs::with_test_font(&spaced(1.0, -2.0), FONT_SIZE).cell_size();
    assert_eq!(cell.height, FONT_SIZE);
    assert_eq!(cell.width, plain.width - 2.0);
    // A cell stays at least one pixel wide.
    let tiny = Glyphs::with_test_font(&spaced(1.3, -2.0), 1.0).cell_size();
    assert_eq!(tiny.width, 1.0);
}

#[test]
fn letter_spacing_is_scaled_with_the_window() {
    let plain = test_font().cell_size();
    let mut glyphs = Glyphs::with_test_font(&spaced(1.3, 2.0), FONT_SIZE);
    let pane = FaceOverrides {
        letter_spacing: Some(4.0),
        ..FaceOverrides::default()
    };
    glyphs.face_set(pane);
    glyphs.set_ui_scale(2.0);
    assert_eq!(glyphs.sets.len(), 1);
    assert_eq!(glyphs.cell_size().width, plain.width + 4.0);
    let font = GridFont {
        faces: glyphs.face_set(pane),
        size: SIZE,
    };
    assert_eq!(glyphs.cell_size_at(font).width, plain.width + 8.0);
}

#[test]
fn glyphs_are_shifted_by_half_the_letter_spacing() {
    let mut plain = test_font();
    let mut spread = Glyphs::with_test_font(&spaced(1.3, 4.0), FONT_SIZE);
    let left = |glyphs: &mut Glyphs, c| glyphs.get(key(c)).unwrap().left;
    assert_eq!(left(&mut spread, 'a'), left(&mut plain, 'a') + 2);
    let run_lefts = |glyphs: &mut Glyphs| {
        let run = glyphs.shape_run("->", SIZE.into(), false, false);
        run.iter()
            .filter_map(|glyph| Some(glyphs.run_glyph(glyph)?.left))
            .collect::<Vec<_>>()
    };
    let expected: Vec<_> = run_lefts(&mut plain).iter().map(|x| x + 2).collect();
    assert_eq!(run_lefts(&mut spread), expected);
}

#[test]
fn a_detached_copy_keeps_the_face_sets_and_their_cells() {
    let mut glyphs = Glyphs::with_test_font(&spaced(1.5, 2.0), FONT_SIZE);
    glyphs.set_ui_scale(2.0);
    let font = GridFont {
        faces: glyphs.face_set(FaceOverrides {
            line_height: Some(1.8),
            ..FaceOverrides::default()
        }),
        size: SIZE,
    };
    let cell = glyphs.cell_size_at(font);
    let mut copy = glyphs.detached();
    assert_eq!(copy.cell_size(), glyphs.cell_size());
    assert_eq!(copy.cell_size_at(font), cell);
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
        glyphs.sets[0].family,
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
    assert_eq!(glyphs.sets[0].family.as_deref(), Some(TEST_FONT_FAMILY));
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
    assert!(
        glyphs.ui_text_width(UiFont::Palette, "abc") > glyphs.ui_text_width(UiFont::Chrome, "abc")
    );
}

#[test]
fn mono_font_has_the_palette_size_and_a_fixed_advance() {
    let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
    assert_eq!(glyphs.ui_font_size(UiFont::Mono), PALETTE_FONT_SIZE);
    let narrow = glyphs.ui_text_width(UiFont::Mono, "iiii");
    let wide = glyphs.ui_text_width(UiFont::Mono, "MMMM");
    assert!((narrow - wide).abs() < 0.5, "{narrow} != {wide}");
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
            &Attrs::new().family(ui_family(font, &glyphs.sets[0].family)),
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

#[test]
fn box_characters_fill_the_cell_without_the_font() {
    let font = FontOptions {
        line_height: 1.7,
        letter_spacing: 3.0,
        ..FontOptions::default()
    };
    let mut glyphs = Glyphs::with_test_font(&font, FONT_SIZE);
    let cell = glyphs.cell_size();
    for c in ['─', '█', '╭', '\u{E0B0}'] {
        let glyph = glyphs.get(key(c)).expect("drawn by the terminal");
        // No shift for the letter spacing: neighbor cells touch.
        assert_eq!((glyph.left, glyph.top), (0, 0), "{c}");
        assert_eq!(glyph.page, Page::Mask);
        assert_eq!(glyph.region.width, cell.width.round() as u32, "{c}");
        assert_eq!(glyph.region.height, cell.height as u32, "{c}");
    }
    assert!(glyphs.chars.is_empty(), "nothing is shaped");
    let uploads = glyphs.take_uploads();
    assert_eq!(uploads.len(), 4);
    let full = &uploads[1];
    assert!(full.data.iter().all(|&alpha| alpha == 255));
}

#[test]
fn box_characters_ignore_bold_and_italic() {
    let mut glyphs = test_font();
    let regular = glyphs.get(key('┼')).unwrap();
    for (bold, italic) in [(true, false), (false, true), (true, true)] {
        let styled = GlyphKey::grid('┼', SIZE, bold, italic);
        assert_eq!(glyphs.get(styled), Some(regular));
    }
    assert_eq!(glyphs.take_uploads().len(), 1);
}

/// With a fractional cell width, the masks of a row end where the next one starts.
#[test]
fn box_masks_tile_a_row_of_fractional_cells() {
    let mut glyphs = test_font();
    let cell = glyphs.cell_size();
    assert_ne!(
        cell.width.fract(),
        0.0,
        "the test font has a fractional advance"
    );
    for left in [0.0_f32, 7.5, 12.3] {
        let origin = |column: u16| left + f32::from(column) * cell.width;
        for column in 0..80 {
            let glyph = glyphs.get_at(key('█'), origin(column)).unwrap();
            let end = origin(column).round() + glyph.region.width as f32;
            assert_eq!(end, origin(column + 1).round(), "column {column} at {left}");
        }
    }
    // One mask per width, not per cell.
    assert_eq!(glyphs.builtin.len(), 2);
}

#[test]
fn box_masks_are_dropped_with_the_atlas() {
    let mut glyphs = test_font();
    glyphs.get(key('─')).unwrap();
    glyphs.clear();
    assert!(glyphs.builtin.is_empty());
    glyphs.take_uploads();
    glyphs.get(key('─')).unwrap();
    assert_eq!(glyphs.take_uploads().len(), 1);
}

/// Glyphs knowing the test font, then egui's Hack and Ubuntu Light (one upright face
/// each, the second one not even of regular weight), with `fallback`.
fn with_fallback(fallback: &[&str]) -> Glyphs {
    let mut db = fontdb::Database::new();
    db.load_font_file(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/fonts/JetBrainsMono-Regular.ttf"
    ))
    .expect("test font is vendored");
    let egui_fonts = egui::FontDefinitions::default().font_data;
    for name in ["Hack", "Ubuntu-Light"] {
        db.load_font_data((*egui_fonts[name].font).as_ref().to_vec());
    }
    let font = FontOptions {
        family: Some(TEST_FONT_FAMILY.to_owned()),
        fallback: list(fallback),
        ..FontOptions::default()
    };
    let font_system = FontSystem::new_with_locale_and_db("en-US".to_owned(), db);
    Glyphs::with_font_system(font_system, &font, FONT_SIZE, ATLAS_SIZE)
}

fn list(families: &[&str]) -> Vec<String> {
    families.iter().map(|name| (*name).to_owned()).collect()
}

/// The family of the font `raster` comes from.
fn drawn_with(glyphs: &Glyphs, raster: CacheKey) -> String {
    let face = glyphs.font_system.db().face(raster.font_id).unwrap();
    face.families[0].0.clone()
}

fn family_of(glyphs: &mut Glyphs, key: GlyphKey) -> String {
    let shaped = glyphs.shaped(key).expect("a glyph");
    drawn_with(glyphs, shaped.raster)
}

/// In Hack and Ubuntu, not in the test font.
const IN_BOTH: char = '\u{0132}';
/// In Ubuntu only.
const UBUNTU_ONLY: char = '\u{0180}';

#[test]
fn the_first_family_of_the_list_with_the_character_draws_it() {
    for (order, expected) in [
        (["Hack", "Ubuntu"], "Hack"),
        (["Ubuntu", "Hack"], "Ubuntu"),
        (["Not Installed", "Hack"], "Hack"),
    ] {
        let mut glyphs = with_fallback(&order);
        assert_eq!(family_of(&mut glyphs, key(IN_BOTH)), expected, "{order:?}");
    }
}

#[test]
fn the_list_leaves_the_characters_of_the_requested_face_alone() {
    let mut glyphs = with_fallback(&["Hack"]);
    assert_eq!(family_of(&mut glyphs, key('a')), TEST_FONT_FAMILY);
}

#[test]
fn a_character_the_whole_list_lacks_goes_to_the_system_fallback() {
    let mut glyphs = with_fallback(&["Hack"]);
    assert_eq!(family_of(&mut glyphs, key(UBUNTU_ONLY)), "Ubuntu");
    assert_eq!(
        glyphs.fallback_face(FaceSetId::CONFIGURED, UBUNTU_ONLY, false, false),
        None
    );
}

#[test]
fn a_family_without_bold_nor_italic_face_still_draws_styled_text() {
    let mut glyphs = with_fallback(&["Hack"]);
    for (bold, italic) in [(true, false), (false, true), (true, true)] {
        let key = GlyphKey::grid(IN_BOTH, SIZE, bold, italic);
        let shaped = glyphs.shaped(key).expect("a glyph");
        assert_eq!(
            drawn_with(&glyphs, shaped.raster),
            "Hack",
            "{bold} {italic}"
        );
        let slanted = shaped.raster.flags.contains(CacheKeyFlags::FAKE_ITALIC);
        assert_eq!(slanted, italic, "{bold} {italic}");
    }
}

#[test]
fn a_pane_list_replaces_the_configured_one() {
    let mut glyphs = with_fallback(&["Hack"]);
    let ubuntu = list(&["Ubuntu"]);
    let faces = glyphs.face_set(FaceOverrides {
        fallback: Some(&ubuntu),
        ..FaceOverrides::default()
    });
    assert_ne!(faces, FaceSetId::CONFIGURED);
    let font = GridFont { faces, size: SIZE };
    assert_eq!(
        family_of(&mut glyphs, GlyphKey::grid(IN_BOTH, font, false, false)),
        "Ubuntu"
    );
    assert_eq!(family_of(&mut glyphs, key(IN_BOTH)), "Hack");
    // The copy drawing outside the window has the same lists.
    let mut copy = glyphs.detached();
    assert_eq!(copy.sets, glyphs.sets);
    assert_eq!(family_of(&mut copy, key(IN_BOTH)), "Hack");
}

#[test]
fn characters_of_the_list_stay_out_of_ligatures() {
    let mut glyphs = with_fallback(&["Hack"]);
    let text = format!("->{IN_BOTH}->");
    let run = glyphs.shape_run(&text, SIZE.into(), false, false);
    assert_eq!(
        ligated(&run),
        [(0, true), (1, true), (2, false), (3, true), (4, true)]
    );
    assert_eq!(drawn_with(&glyphs, run[2].raster), "Hack");
    assert_eq!(drawn_with(&glyphs, run[3].raster), TEST_FONT_FAMILY);
    let alone = glyphs.shaped(key(IN_BOTH)).unwrap();
    assert_eq!((run[2].raster, run[2].offset), (alone.raster, alone.offset));
}

#[test]
fn a_new_font_forgets_which_family_draws_a_character() {
    let mut glyphs = with_fallback(&["Hack"]);
    assert_eq!(family_of(&mut glyphs, key(IN_BOTH)), "Hack");
    let font = FontOptions {
        family: Some(TEST_FONT_FAMILY.to_owned()),
        fallback: list(&["Ubuntu"]),
        ..FontOptions::default()
    };
    glyphs.set_font(&font, FONT_SIZE);
    assert_eq!(family_of(&mut glyphs, key(IN_BOTH)), "Ubuntu");
}

/// The choice of the family and style of one face.
fn choice(face: FontFace, family: Option<&str>, style: Option<&str>) -> FaceChoices {
    let mut faces = FaceChoices::default();
    faces[face] = FaceChoice {
        family: family.map(str::to_owned),
        style: style.map(|style| FaceStyle::parse(style).expect("a style")),
    };
    faces
}

/// [`with_fallback`] with the face choices `faces`.
fn with_faces(faces: FaceChoices, fallback: &[&str]) -> Glyphs {
    let mut glyphs = with_fallback(fallback);
    let font = FontOptions {
        family: Some(TEST_FONT_FAMILY.to_owned()),
        fallback: list(fallback),
        faces,
        ..FontOptions::default()
    };
    glyphs.set_font(&font, FONT_SIZE);
    glyphs
}

/// The family drawing `c` in bold and/or italic, and whether it is slanted by hand.
fn drawn(glyphs: &mut Glyphs, c: char, bold: bool, italic: bool) -> (String, bool) {
    let shaped = glyphs
        .shaped(GlyphKey::grid(c, SIZE, bold, italic))
        .expect("a glyph");
    let slanted = shaped.raster.flags.contains(CacheKeyFlags::FAKE_ITALIC);
    (drawn_with(glyphs, shaped.raster), slanted)
}

#[test]
fn each_face_is_drawn_with_its_own_family() {
    for (face, bold, italic) in [
        (FontFace::Bold, true, false),
        (FontFace::Italic, false, true),
        (FontFace::BoldItalic, true, true),
    ] {
        // Hack has no bold nor italic face, which does not pass it over.
        let mut glyphs = with_faces(choice(face, Some("Hack"), None), &[]);
        assert_eq!(
            drawn(&mut glyphs, 'a', bold, italic),
            ("Hack".to_owned(), italic),
            "{face:?}"
        );
        assert_eq!(
            drawn(&mut glyphs, 'a', false, false).0,
            TEST_FONT_FAMILY,
            "{face:?}"
        );
        let run = glyphs.shape_run("ab", SIZE.into(), bold, italic);
        assert_eq!(drawn_with(&glyphs, run[1].raster), "Hack", "{face:?}");
    }
    // The bold italic face takes nothing from the two others.
    let mut glyphs = with_faces(choice(FontFace::Bold, Some("Hack"), None), &[]);
    assert_eq!(drawn(&mut glyphs, 'a', true, true).0, TEST_FONT_FAMILY);
}

#[test]
fn an_upright_style_is_not_slanted() {
    let mut glyphs = with_faces(choice(FontFace::Italic, Some("Hack"), Some("Regular")), &[]);
    assert_eq!(
        drawn(&mut glyphs, 'a', false, true),
        ("Hack".to_owned(), false)
    );
}

#[test]
fn a_style_picks_the_face_of_the_family() {
    let mut glyphs = with_fallback(&[]);
    // A second face of the test font, told to be its black one.
    let db = glyphs.font_system.db_mut();
    let regular = db
        .faces()
        .find(|face| face.families[0].0 == TEST_FONT_FAMILY)
        .expect("the test font")
        .clone();
    let black = db.push_face_info(fontdb::FaceInfo {
        weight: Weight::BLACK,
        ..regular.clone()
    });
    for (style, wanted) in [("Black", black), ("Medium", regular.id)] {
        let font = FontOptions {
            family: Some(TEST_FONT_FAMILY.to_owned()),
            faces: choice(FontFace::Bold, None, Some(style)),
            ..FontOptions::default()
        };
        glyphs.set_font(&font, FONT_SIZE);
        let shaped = glyphs
            .shaped(GlyphKey::grid('a', SIZE, true, false))
            .expect("a glyph");
        assert_eq!(shaped.raster.font_id, wanted, "{style}");
    }
}

#[test]
fn a_missing_family_still_draws_the_text() {
    let mut glyphs = with_faces(choice(FontFace::Bold, Some("Not Installed"), None), &[]);
    assert!(
        glyphs
            .shaped(GlyphKey::grid('a', SIZE, true, false))
            .is_some()
    );
}

#[test]
fn the_fallback_list_is_asked_for_the_chosen_face() {
    // Ubuntu has the character, the bold family does not: the list is used.
    let mut glyphs = with_faces(choice(FontFace::Bold, Some("Hack"), None), &["Ubuntu"]);
    assert_eq!(drawn(&mut glyphs, UBUNTU_ONLY, true, false).0, "Ubuntu");
    assert_eq!(
        glyphs.fallback_face(FaceSetId::CONFIGURED, IN_BOTH, true, false),
        None
    );
    // The regular face lacks it: the list serves it, the bold family is not involved.
    assert_eq!(drawn(&mut glyphs, IN_BOTH, false, false).0, "Ubuntu");
    assert_eq!(drawn(&mut glyphs, IN_BOTH, true, false).0, "Hack");
}

#[test]
fn a_pane_face_applies_over_the_configured_one_key_by_key() {
    let mut glyphs = with_faces(choice(FontFace::Bold, Some("Hack"), None), &[]);
    let styled = choice(FontFace::Bold, None, Some("Black"));
    let faces = glyphs.face_set(FaceOverrides {
        styled: Some(&styled),
        ..FaceOverrides::default()
    });
    assert_ne!(faces, FaceSetId::CONFIGURED);
    assert_eq!(
        glyphs.set(faces).styled,
        choice(FontFace::Bold, Some("Hack"), Some("Black"))
    );
    let copy = glyphs.detached();
    assert_eq!(copy.sets, glyphs.sets);
}
