use super::*;

const BLACK: Rgb = Rgb { r: 0, g: 0, b: 0 };
const WHITE: Rgb = Rgb {
    r: 255,
    g: 255,
    b: 255,
};

#[test]
fn a_color_reads_back_from_its_text() {
    let custom = TabColor::Custom(Rgb {
        r: 0xaa,
        g: 0x33,
        b: 0x55,
    });
    for color in NamedTabColor::ALL
        .into_iter()
        .map(TabColor::Named)
        .chain([custom])
    {
        assert_eq!(color.to_string().parse(), Ok(color));
    }
    assert_eq!(custom.to_string(), "#aa3355");
    assert_eq!(
        "#AA3355".parse(),
        Ok(custom),
        "hexadecimal digits in any case"
    );
}

#[test]
fn anything_else_is_not_a_color() {
    for text in ["", "pink", "Red", "#abc", "aa3355", "#gg0000"] {
        assert!(text.parse::<TabColor>().is_err(), "{text:?}");
    }
}

#[test]
fn a_color_is_saved_as_a_string() {
    let color = TabColor::Named(NamedTabColor::Green);
    assert_eq!(serde_json::to_string(&color).unwrap(), "\"green\"");
    assert_eq!(
        serde_json::from_str::<TabColor>("\"green\"").unwrap(),
        color
    );
    assert!(serde_json::from_str::<TabColor>("\"pink\"").is_err());
}

#[test]
fn a_named_color_follows_the_theme_and_a_custom_one_does_not() {
    let palette = Palette::default();
    for named in NamedTabColor::ALL {
        assert_eq!(
            TabColor::Named(named).resolve(&palette),
            palette.indexed[named.ansi_index()]
        );
    }
    assert_eq!(TabColor::Custom(WHITE).resolve(&palette), WHITE);
}

#[test]
fn a_tint_keeps_the_title_readable_whatever_the_color() {
    for (base, text) in [(BLACK, WHITE), (WHITE, BLACK)] {
        for color in [
            BLACK,
            WHITE,
            Rgb {
                r: 255,
                g: 255,
                b: 0,
            },
        ] {
            let tint = tinted(base, color, text, 0.6);
            assert!(
                contrast_ratio(text, tint) >= READABLE,
                "{color:?} on {base:?}"
            );
        }
    }
}

#[test]
fn a_tint_shows_the_color_when_the_title_allows_it() {
    let red = Rgb { r: 200, g: 0, b: 0 };
    assert_eq!(tinted(BLACK, red, WHITE, 0.4), blend(BLACK, red, 0.4));
}
