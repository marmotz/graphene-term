use super::*;

fn rgb(r: u8, g: u8, b: u8) -> Rgb {
    Rgb { r, g, b }
}

#[test]
fn contrast_ratio_matches_wcag_in_any_order() {
    let (black, white) = (rgb(0, 0, 0), rgb(255, 255, 255));
    assert!((contrast_ratio(black, white) - 21.0).abs() < 1e-9);
    assert!((contrast_ratio(white, white) - 1.0).abs() < 1e-9);
    assert_eq!(contrast_ratio(black, white), contrast_ratio(white, black));
}

#[test]
fn a_readable_text_is_left_alone() {
    let good = rgb(240, 240, 240);
    assert_eq!(readable_on(good, rgb(10, 40, 45), READABLE), good);
    assert_eq!(readable_on(good, rgb(10, 40, 45), STRONG), good);
}

#[test]
fn a_dim_text_reaches_each_ratio_on_a_dark_background() {
    let (background, dim) = (rgb(10, 40, 45), rgb(90, 110, 110));
    for ratio in [READABLE, STRONG] {
        let fixed = readable_on(dim, background, ratio);
        assert!(contrast_ratio(fixed, background) >= ratio);
        assert!(luminance(fixed) > luminance(dim));
    }
    let readable = readable_on(dim, background, READABLE);
    let strong = readable_on(dim, background, STRONG);
    assert!(luminance(strong) > luminance(readable));
}

#[test]
fn a_pale_text_is_darkened_on_a_light_background() {
    let (background, pale) = (rgb(235, 230, 215), rgb(170, 165, 150));
    for ratio in [READABLE, STRONG] {
        let fixed = readable_on(pale, background, ratio);
        assert!(contrast_ratio(fixed, background) >= ratio);
        assert!(luminance(fixed) < luminance(pale));
    }
}

#[test]
fn an_unreachable_ratio_gives_the_most_contrasted_extreme() {
    let gray = rgb(118, 118, 118);
    assert_eq!(readable_on(gray, gray, STRONG), rgb(0, 0, 0));
    let darker = rgb(100, 100, 100);
    assert_eq!(readable_on(darker, darker, STRONG), rgb(255, 255, 255));
}
