use super::*;
use crate::renderer::FontOptions;

/// Every character 10 px wide.
fn width(text: &str) -> f32 {
    text.chars().count() as f32 * 10.0
}

#[test]
fn text_that_fits_is_kept() {
    assert_eq!(truncate("hello", 50.0, width), "hello");
    assert_eq!(truncate("", 0.0, width), "");
}

#[test]
fn long_text_is_cut_with_an_ellipsis() {
    assert_eq!(truncate("hello world", 50.0, width), "hell…");
    assert_eq!(truncate("hello world", 49.0, width), "hel…");
    // The space before the cut is dropped.
    assert_eq!(truncate("hello world", 70.0, width), "hello…");
}

#[test]
fn narrow_width_keeps_the_ellipsis_alone_or_nothing() {
    assert_eq!(truncate("hello", 10.0, width), "…");
    assert_eq!(truncate("hello", 9.0, width), "");
}

#[test]
fn multibyte_characters_are_cut_on_character_boundaries() {
    assert_eq!(truncate("ééééé", 30.0, width), "éé…");
}

fn item(text: &str, max_width: f32) -> UiTextItem {
    UiTextItem {
        text: text.to_owned(),
        x: 100.0,
        y: 20.0,
        color: [1.0; 4],
        max_width,
        font: UiFont::Chrome,
    }
}

#[test]
fn items_become_ui_glyphs_at_their_position() {
    let mut glyphs = Glyphs::new(&FontOptions::default(), 14.0);
    let mut text = UiText::default();
    let mut out = Vec::new();
    text.glyphs(&mut glyphs, &[item("a b", 1000.0)], &mut out);
    let chars: Vec<char> = out.iter().map(|g| g.key.c).collect();
    assert_eq!(chars, ['a', 'b']);
    assert!(
        out.iter()
            .all(|g| g.key.ui == Some(UiFont::Chrome) && g.origin[1] == 20.0)
    );
    assert_eq!(out[0].origin[0], 100.0);
    assert!(out[1].origin[0] > out[0].origin[0]);
}

#[test]
fn items_are_truncated_to_their_width() {
    let mut glyphs = Glyphs::new(&FontOptions::default(), 14.0);
    let full = glyphs.shape_ui(UiFont::Chrome, "a long tab title").width;
    let mut text = UiText::default();
    let mut out = Vec::new();
    text.glyphs(
        &mut glyphs,
        &[item("a long tab title", full / 2.0)],
        &mut out,
    );
    assert_eq!(out.last().map(|g| g.key.c), Some(ELLIPSIS));
    assert!(out.len() < "a long tab title".len());
}

#[test]
fn items_keep_their_font_and_each_font_is_cached_apart() {
    let mut glyphs = Glyphs::new(&FontOptions::default(), 14.0);
    let mut text = UiText::default();
    let palette = UiTextItem {
        font: UiFont::Palette,
        ..item("ab", 1000.0)
    };
    let mut out = Vec::new();
    text.glyphs(&mut glyphs, &[item("ab", 1000.0), palette], &mut out);
    let fonts: Vec<_> = out.iter().map(|g| g.key.ui).collect();
    assert_eq!(
        fonts,
        [
            Some(UiFont::Chrome),
            Some(UiFont::Chrome),
            Some(UiFont::Palette),
            Some(UiFont::Palette)
        ]
    );
    // The larger palette font puts its second character further.
    assert!(out[3].origin[0] > out[1].origin[0]);
}
