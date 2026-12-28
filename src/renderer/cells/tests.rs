use super::*;
use crate::renderer::glyphs::{FontOptions, GlyphKey, GridSize};
use crate::renderer::scene::RunCell;

const FONT_SIZE: f32 = 14.0;
const SIZE: GridSize = GridSize::new(FONT_SIZE);
const WHITE: [f32; 4] = [1.0; 4];

fn item(c: char, origin: [f32; 2]) -> GlyphInstance {
    GlyphInstance {
        origin,
        key: GlyphKey::grid(c, SIZE, false, false),
        color: WHITE,
    }
}

#[test]
fn quad_is_the_cell_origin_plus_the_glyph_placement() {
    let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
    let glyph = glyphs.get(GlyphKey::grid('M', SIZE, false, false)).unwrap();
    let mut out = Vec::new();
    resolve(&mut glyphs, &[item('M', [16.4, 40.0])], &mut out);
    assert_eq!(
        out,
        vec![CellInstance {
            position: [(16.4 + glyph.left as f32).round(), 40.0 + glyph.top as f32],
            size: [glyph.region.width as f32, glyph.region.height as f32],
            uv: [glyph.region.x as f32, glyph.region.y as f32],
            color: WHITE,
            is_color: 0,
        }]
    );
}

#[test]
fn glyphs_without_pixels_are_skipped() {
    let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
    let mut out = Vec::new();
    resolve(
        &mut glyphs,
        &[item(' ', [0.0, 0.0]), item('a', [10.0, 0.0])],
        &mut out,
    );
    assert_eq!(out.len(), 1);
}

#[test]
fn groups_are_resolved_in_order_into_their_own_ranges() {
    let mut glyphs = Glyphs::new(&FontOptions::default(), FONT_SIZE);
    let mut out = Vec::new();
    let first = [item('a', [0.0, 0.0]), item('b', [10.0, 0.0])];
    let empty = [item(' ', [0.0, 0.0])];
    let last = [item('x', [0.0, 0.0])];
    let groups = [first.as_slice(), &empty, &last].map(GlyphGroup::from);
    let ranges = resolve_groups(&mut glyphs, &groups, &mut out);
    assert_eq!(ranges, [0..2, 2..2, 2..3]);
    assert_eq!(out.len(), 3);
    let x = glyphs.get(GlyphKey::grid('x', SIZE, false, false)).unwrap();
    assert_eq!(out[2].uv, [x.region.x as f32, x.region.y as f32]);
}

#[test]
fn frame_is_resolved_again_after_an_atlas_reset() {
    const ATLAS: u32 = 64;
    let chars: Vec<char> = ('A'..='Z').chain('0'..='9').collect();
    let key = |c: char| GlyphKey::grid(c, SIZE, false, false);
    // How many of `chars` fit a fresh atlas before it resets.
    let mut probe = Glyphs::with_atlas_size(&FontOptions::default(), FONT_SIZE, ATLAS);
    let capacity = chars
        .iter()
        .position(|&c| {
            probe.get(key(c));
            probe.generation() > 0
        })
        .expect("the atlas never filled up");
    assert!(capacity >= 2 && capacity + 2 <= chars.len(), "{capacity}");

    // Leave room for two glyphs: the third glyph of the frame resets the atlas.
    let mut glyphs = Glyphs::with_atlas_size(&FontOptions::default(), FONT_SIZE, ATLAS);
    for &c in &chars[..capacity - 2] {
        glyphs.get(key(c));
    }
    let grid: Vec<_> = chars[capacity - 2..capacity + 2]
        .iter()
        .enumerate()
        .map(|(i, &c)| item(c, [i as f32 * 10.0, 0.0]))
        .collect();
    let mut out = Vec::new();
    resolve_groups(&mut glyphs, &[GlyphGroup::from(grid.as_slice())], &mut out);
    assert_eq!(glyphs.generation(), 1, "the frame did not reset the atlas");
    // Every quad points to the region its glyph holds in the current atlas.
    assert_eq!(out.len(), grid.len());
    for (quad, item) in out.iter().zip(&grid) {
        let glyph = glyphs.get(item.key).unwrap();
        assert_eq!(quad.uv, [glyph.region.x as f32, glyph.region.y as f32]);
    }
}

const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];

fn run(text: &str, origin: [f32; 2], advance: f32) -> TextRun {
    TextRun {
        origin,
        advance,
        cells: text.chars().map(|c| RunCell { c, color: WHITE }).collect(),
        font: SIZE.into(),
        bold: false,
        italic: false,
        cursor: None,
    }
}

fn resolved_runs(glyphs: &mut Glyphs, runs: &[TextRun]) -> Vec<CellInstance> {
    let mut out = Vec::new();
    resolve_runs(glyphs, runs, &mut String::new(), &mut out);
    out
}

#[test]
fn run_without_ligature_is_drawn_like_its_cells() {
    let mut glyphs = Glyphs::with_test_font(&FontOptions::default(), FONT_SIZE);
    let advance = glyphs.cell_size().width;
    let runs = [run("ab", [16.4, 40.0], advance)];
    let mut cells = Vec::new();
    resolve(
        &mut glyphs,
        &[item('a', [16.4, 40.0]), item('b', [16.4 + advance, 40.0])],
        &mut cells,
    );
    assert_eq!(resolved_runs(&mut glyphs, &runs), cells);
}

#[test]
fn run_is_drawn_at_its_size() {
    let mut glyphs = Glyphs::with_test_font(&FontOptions::default(), FONT_SIZE);
    let large = GridSize::new(FONT_SIZE * 2.0);
    let advance = glyphs.cell_size_at(large).width;
    let mut runs = [run("ab", [0.0, 0.0], advance)];
    runs[0].font = large.into();
    let mut cells = Vec::new();
    let items = [
        GlyphInstance {
            key: GlyphKey::grid('a', large, false, false),
            ..item('a', [0.0, 0.0])
        },
        GlyphInstance {
            key: GlyphKey::grid('b', large, false, false),
            ..item('b', [advance, 0.0])
        },
    ];
    resolve(&mut glyphs, &items, &mut cells);
    let quads = resolved_runs(&mut glyphs, &runs);
    assert_eq!(quads, cells);
    runs[0].font = SIZE.into();
    assert_ne!(resolved_runs(&mut glyphs, &runs), quads);
}

#[test]
fn ligature_is_drawn_from_its_cells_in_their_colors() {
    let mut glyphs = Glyphs::with_test_font(&FontOptions::default(), FONT_SIZE);
    let mut arrow = run("->", [0.0, 0.0], 10.0);
    arrow.cells[1].color = RED;
    let quads = resolved_runs(&mut glyphs, &[arrow]);
    let shaped = glyphs.shape_run("->", SIZE.into(), false, false);
    let expected: Vec<_> = shaped
        .iter()
        .filter_map(|run_glyph| {
            let glyph = glyphs.run_glyph(run_glyph)?;
            let cell = f32::from(run_glyph.cell);
            let color = if run_glyph.cell == 1 { RED } else { WHITE };
            Some(quad(glyph, [cell * 10.0, 0.0], color))
        })
        .collect();
    assert!(!expected.is_empty());
    assert_eq!(quads, expected);
    // Not the glyphs of the characters drawn one by one.
    let mut cells = Vec::new();
    resolve(
        &mut glyphs,
        &[item('-', [0.0, 0.0]), item('>', [10.0, 0.0])],
        &mut cells,
    );
    assert_ne!(quads, cells);
}

#[test]
fn group_runs_follow_its_glyphs_in_its_range() {
    let mut glyphs = Glyphs::with_test_font(&FontOptions::default(), FONT_SIZE);
    let single = [item('x', [0.0, 0.0])];
    let runs = [run("ab", [0.0, 20.0], 10.0)];
    let groups = [
        GlyphGroup {
            glyphs: &single,
            runs: &runs,
        },
        GlyphGroup::default(),
        GlyphGroup::from(single.as_slice()),
    ];
    let mut out = Vec::new();
    let ranges = resolve_groups(&mut glyphs, &groups, &mut out);
    assert_eq!(ranges, [0..3, 3..3, 3..4]);
    assert_eq!(out[1..3], resolved_runs(&mut glyphs, &runs)[..]);
}

#[test]
fn runs_are_resolved_again_after_an_atlas_reset() {
    const ATLAS: u32 = 64;
    let chars: String = ('A'..='Z').chain('0'..='9').collect();
    let key = |c: char| GlyphKey::grid(c, SIZE, false, false);
    let mut probe = Glyphs::with_atlas_size(&FontOptions::default(), FONT_SIZE, ATLAS);
    let capacity = chars
        .chars()
        .position(|c| {
            probe.get(key(c));
            probe.generation() > 0
        })
        .expect("the atlas never filled up");
    assert!(capacity >= 2 && capacity + 2 <= chars.len(), "{capacity}");

    // Leave room for two glyphs: the third glyph of the run resets the atlas.
    let mut glyphs = Glyphs::with_atlas_size(&FontOptions::default(), FONT_SIZE, ATLAS);
    for c in chars[..capacity - 2].chars() {
        glyphs.get(key(c));
    }
    let text = &chars[capacity - 2..capacity + 2];
    let runs = [run(text, [0.0, 0.0], 10.0)];
    let mut out = Vec::new();
    let groups = [GlyphGroup {
        glyphs: &[],
        runs: &runs,
    }];
    resolve_groups(&mut glyphs, &groups, &mut out);
    assert_eq!(glyphs.generation(), 1, "the run did not reset the atlas");
    // Every quad points to the region its glyph holds in the current atlas.
    assert_eq!(out.len(), text.len());
    for (quad, c) in out.iter().zip(text.chars()) {
        let glyph = glyphs.get(key(c)).unwrap();
        assert_eq!(quad.uv, [glyph.region.x as f32, glyph.region.y as f32]);
    }
}

/// The quads of the characters of `text` drawn alone from the cells `cells`, `advance`
/// apart from the origin.
fn isolated(
    glyphs: &mut Glyphs,
    text: &str,
    cells: Range<usize>,
    advance: f32,
) -> Vec<CellInstance> {
    let items: Vec<_> = text
        .chars()
        .enumerate()
        .filter(|(index, _)| cells.contains(index))
        .map(|(index, c)| item(c, [index as f32 * advance, 0.0]))
        .collect();
    let mut out = Vec::new();
    resolve(glyphs, &items, &mut out);
    out
}

/// The quads of the run `text` shaped as a whole, drawn from the cells `cells` only.
fn contextual(
    glyphs: &mut Glyphs,
    text: &str,
    cells: Range<usize>,
    advance: f32,
) -> Vec<CellInstance> {
    let shaped = glyphs.shape_run(text, SIZE.into(), false, false);
    shaped
        .iter()
        .filter(|run_glyph| cells.contains(&usize::from(run_glyph.cell)))
        .filter_map(|run_glyph| {
            let glyph = glyphs.run_glyph(run_glyph)?;
            let cell = f32::from(run_glyph.cell);
            Some(quad(glyph, [cell * advance, 0.0], WHITE))
        })
        .collect()
}

#[test]
fn ligature_under_the_cursor_is_drawn_as_isolated_characters() {
    let mut glyphs = Glyphs::with_test_font(&FontOptions::default(), FONT_SIZE);
    assert!(
        glyphs
            .shape_run("-->", SIZE.into(), false, false)
            .iter()
            .all(|g| g.ligated)
    );
    let mut arrow = run("-->", [0.0, 0.0], 10.0);
    arrow.cursor = Some(0);
    let quads = resolved_runs(&mut glyphs, &[arrow]);
    assert_eq!(quads, isolated(&mut glyphs, "-->", 0..3, 10.0));
    assert_ne!(quads, contextual(&mut glyphs, "-->", 0..3, 10.0));
}

#[test]
fn cells_out_of_the_broken_ligature_are_unchanged() {
    let mut glyphs = Glyphs::with_test_font(&FontOptions::default(), FONT_SIZE);
    let shaped = glyphs.shape_run("->a->", SIZE.into(), false, false);
    let ligated: Vec<_> = shaped.iter().map(|g| (g.cell, g.ligated)).collect();
    assert!(ligated.contains(&(0, true)) && ligated.contains(&(3, true)));
    assert!(ligated.contains(&(2, false)));
    let mut text = run("->a->", [0.0, 0.0], 10.0);
    text.cursor = Some(1);
    let quads = resolved_runs(&mut glyphs, &[text]);
    let mut expected = contextual(&mut glyphs, "->a->", 2..5, 10.0);
    expected.extend(isolated(&mut glyphs, "->a->", 0..2, 10.0));
    assert_eq!(quads, expected);
}

#[test]
fn cursor_on_a_cell_without_ligature_changes_nothing() {
    let mut glyphs = Glyphs::with_test_font(&FontOptions::default(), FONT_SIZE);
    let mut text = run("a->", [0.0, 0.0], 10.0);
    let without_cursor = resolved_runs(&mut glyphs, &[text.clone()]);
    text.cursor = Some(0);
    assert_eq!(resolved_runs(&mut glyphs, &[text]), without_cursor);
    assert_eq!(without_cursor, contextual(&mut glyphs, "a->", 0..3, 10.0));
}
