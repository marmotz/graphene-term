use super::*;

fn rgb(r: u8, g: u8, b: u8) -> Rgb {
    Rgb { r, g, b }
}

#[test]
fn dark_or_light_follows_the_background() {
    assert_eq!(theme(rgb(0x1e, 0x1e, 0x2e)), Theme::Dark);
    assert_eq!(theme(rgb(0, 0, 0)), Theme::Dark);
    assert_eq!(theme(rgb(0xfa, 0xfa, 0xfa)), Theme::Light);
    // Bright pure blue is still dark.
    assert_eq!(theme(rgb(0, 0, 0xff)), Theme::Dark);
}

#[test]
fn visuals_take_the_theme_colors() {
    let mut palette = Palette {
        background: rgb(10, 20, 30),
        foreground: rgb(200, 210, 220),
        selection_background: rgb(1, 2, 3),
        ..Palette::default()
    };
    palette.ui.palette_match = rgb(250, 100, 0);
    palette.ui.pane_border = rgb(60, 60, 60);
    palette.ui.tab_bar_background = rgb(5, 5, 5);
    palette.ui.tab_active_background = rgb(40, 40, 40);
    palette.ui.tab_active_text = rgb(255, 255, 255);
    palette.ui.palette_background = rgb(15, 15, 15);

    let visuals = visuals(&palette);
    assert!(visuals.dark_mode);
    assert_eq!(visuals.panel_fill, Color32::from_rgb(10, 20, 30));
    assert_eq!(visuals.window_fill, Color32::from_rgb(15, 15, 15));
    assert_eq!(visuals.extreme_bg_color, Color32::from_rgb(5, 5, 5));
    assert_eq!(visuals.hyperlink_color, Color32::from_rgb(250, 100, 0));
    assert_eq!(visuals.selection.bg_fill, Color32::from_rgb(1, 2, 3));
    let widgets = &visuals.widgets;
    assert_eq!(
        widgets.noninteractive.fg_stroke.color,
        Color32::from_rgb(200, 210, 220)
    );
    assert_eq!(
        widgets.noninteractive.bg_stroke.color,
        Color32::from_rgb(60, 60, 60)
    );
    assert_eq!(widgets.inactive.bg_fill, Color32::from_rgb(5, 5, 5));
    // Halfway between the text (200, 210, 220) and the background (10, 20, 30).
    for state in [&widgets.inactive, &widgets.open] {
        assert_eq!(state.bg_stroke.color, Color32::from_rgb(105, 115, 125));
        assert!(state.bg_stroke.width > 0.0);
    }
    assert_eq!(widgets.hovered.bg_fill, Color32::from_rgb(40, 40, 40));
    assert_eq!(
        widgets.active.fg_stroke.color,
        Color32::from_rgb(255, 255, 255)
    );
    assert_eq!(
        widgets.hovered.bg_stroke.color,
        Color32::from_rgb(250, 100, 0)
    );
}

#[test]
fn a_light_background_gives_light_visuals() {
    let palette = Palette {
        background: rgb(0xff, 0xff, 0xf0),
        ..Palette::default()
    };
    assert!(!visuals(&palette).dark_mode);
}

#[test]
fn a_selection_as_strong_as_the_accent_is_replaced_under_selected_controls() {
    let mut palette = Palette {
        selection_background: rgb(0xff, 0xd7, 0),
        ..Palette::default()
    };
    palette.ui.palette_match = rgb(0xff, 0xd7, 0);
    palette.ui.palette_selection_background = rgb(0x33, 0x33, 0x33);
    assert_eq!(
        visuals(&palette).selection.bg_fill,
        Color32::from_rgb(0x33, 0x33, 0x33)
    );
}

#[test]
fn the_high_contrast_themes_keep_selected_controls_readable() {
    for name in ["graphene-contrast-dark", "graphene-contrast-light"] {
        let palette = crate::theme::load(name, None).0;
        let visuals = visuals(&palette);
        let fill = visuals.selection.bg_fill;
        let fill = rgb(fill.r(), fill.g(), fill.b());
        // The accent writes the selected entries, the text the filled buttons.
        for text in [palette.ui.palette_match, palette.foreground] {
            let ratio = contrast_ratio(text, fill);
            assert!(ratio >= 4.5, "{name}: {ratio}");
        }
    }
}

#[test]
fn the_high_contrast_themes_write_secondary_texts_at_the_strong_ratio() {
    for name in ["graphene-contrast-dark", "graphene-contrast-light"] {
        let visuals = visuals(&crate::theme::load(name, None).0);
        let as_rgb = |color: Color32| rgb(color.r(), color.g(), color.b());
        let texts = [
            visuals.weak_text_color(),
            visuals.warn_fg_color,
            visuals.error_fg_color,
        ];
        let fills = [
            visuals.panel_fill,
            visuals.window_fill,
            visuals.faint_bg_color,
        ];
        for text in texts {
            for fill in fills {
                let ratio = contrast_ratio(as_rgb(text), as_rgb(fill));
                assert!(ratio >= STRONG, "{name}: {text:?} on {fill:?}: {ratio}");
            }
        }
    }
}

#[test]
fn only_the_light_high_contrast_theme_fades_disabled_controls_less() {
    let alpha = |name: &str| visuals(&crate::theme::load(name, None).0).disabled_alpha;
    assert_eq!(
        alpha("graphene-contrast-light"),
        HIGH_CONTRAST_DISABLED_ALPHA
    );
    assert_eq!(
        alpha("graphene-contrast-dark"),
        Visuals::dark().disabled_alpha
    );
    assert_eq!(alpha("graphene-day"), Visuals::light().disabled_alpha);
}

#[test]
fn only_the_high_contrast_themes_are_strengthened() {
    for (name, _) in crate::theme::BUILT_IN {
        let visuals = visuals(&crate::theme::load(name, None).0);
        assert_eq!(
            visuals.weak_text_color.is_some(),
            name.starts_with("graphene-contrast-"),
            "{name}"
        );
    }
}
