use super::*;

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
