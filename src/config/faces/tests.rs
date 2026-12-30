use super::*;

fn style(weight: u16, slant: Slant) -> FaceStyle {
    FaceStyle { weight, slant }
}

#[test]
fn a_style_is_a_weight_name_followed_or_not_by_a_slant() {
    for (text, wanted) in [
        ("Thin", style(100, Slant::Upright)),
        ("ExtraLight Italic", style(200, Slant::Italic)),
        ("light oblique", style(300, Slant::Oblique)),
        ("Regular", style(400, Slant::Upright)),
        ("Italic", style(400, Slant::Italic)),
        ("Oblique", style(400, Slant::Oblique)),
        ("Medium", style(500, Slant::Upright)),
        ("Semi Bold Italic", style(600, Slant::Italic)),
        ("  BOLD  ", style(700, Slant::Upright)),
        ("ExtraBold", style(800, Slant::Upright)),
        ("Black Italic", style(900, Slant::Italic)),
    ] {
        assert_eq!(FaceStyle::parse(text), Some(wanted), "{text}");
    }
}

#[test]
fn anything_else_is_no_style() {
    for text in ["", "Heavy", "Italic Bold", "Bold Slanted", "700"] {
        assert_eq!(FaceStyle::parse(text), None, "{text:?}");
    }
}

#[test]
fn a_style_is_written_as_it_is_read_back() {
    for (_, weight) in WEIGHTS {
        for slant in [Slant::Upright, Slant::Italic, Slant::Oblique] {
            let written = style(weight, slant).to_string();
            assert_eq!(FaceStyle::parse(&written), Some(style(weight, slant)));
        }
    }
    assert_eq!(style(400, Slant::Italic).to_string(), "Italic");
}

#[test]
fn the_default_styles_are_those_of_the_faces() {
    let written = FontFace::ALL.map(|face| face.default_style().to_string());
    assert_eq!(written, ["Bold", "Italic", "Bold Italic"]);
}

#[test]
fn a_weight_between_two_names_takes_the_closest() {
    assert_eq!(FaceStyle::nearest(450, Slant::Upright).weight, 500);
    assert_eq!(FaceStyle::nearest(350, Slant::Upright).weight, 400);
    assert_eq!(FaceStyle::nearest(10, Slant::Upright).weight, 100);
    assert_eq!(FaceStyle::nearest(1000, Slant::Upright).weight, 900);
}

#[test]
fn choices_are_merged_key_by_key() {
    let mut first = FaceChoices::default();
    first[FontFace::Bold].family = Some("First".into());
    let mut second = FaceChoices::default();
    second[FontFace::Bold].family = Some("Second".into());
    second[FontFace::Bold].style = FaceStyle::parse("Black");
    second[FontFace::Italic].family = Some("Second".into());
    let merged = first.or(&second);
    assert_eq!(merged[FontFace::Bold].family.as_deref(), Some("First"));
    assert_eq!(merged[FontFace::Bold].style, FaceStyle::parse("Black"));
    assert_eq!(merged[FontFace::Italic].family.as_deref(), Some("Second"));
    assert_eq!(merged[FontFace::BoldItalic], FaceChoice::default());
}
