use super::*;

/// The relative luminance of `color` (WCAG 2).
fn luminance(color: Color32) -> f32 {
    let channel = |c: u8| {
        let c = f32::from(c) / 255.0;
        if c <= 0.039_28 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
}

/// The contrast ratio of two colors (WCAG 2): from 1 to 21.
fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// WCAG AA for body text.
const AA: f32 = 4.5;

#[test]
fn the_contrast_of_black_on_white_is_21() {
    assert!((contrast(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.01);
    assert!((contrast(Color32::WHITE, Color32::WHITE) - 1.0).abs() < 0.01);
}

#[test]
fn every_text_of_both_shades_reads_at_least_at_wcag_aa() {
    for theme in [&LIGHT, &DARK] {
        let pairs = [
            ("text", theme.text, theme.background),
            ("heading", theme.heading, theme.background),
            ("muted", theme.muted, theme.background),
            ("muted on surface", theme.muted, theme.surface),
            ("link", theme.accent, theme.background),
            ("link under the mouse", theme.accent_hover, theme.background),
            ("link in a quote", theme.accent, theme.quote_background),
            ("text in a quote", theme.text, theme.quote_background),
            ("code", theme.code, theme.code_background),
            ("inline code", theme.code, theme.inline_code),
            ("text of a striped row", theme.text, theme.stripe),
            ("header of a table", theme.heading, theme.surface),
            ("text found", theme.text, theme.highlight),
            ("text gone to", theme.text, theme.highlight_active),
            ("selected text", theme.text, theme.selection),
            ("field", theme.text, theme.field),
            ("button under the mouse", theme.heading, theme.hover),
        ];
        for (what, fg, bg) in pairs {
            let ratio = contrast(fg, bg);
            assert!(ratio >= AA, "{} {what}: {ratio:.2}", theme.dark);
        }
        // The body text reads at AAA.
        assert!(contrast(theme.text, theme.background) >= 7.0);
    }
}

#[test]
fn every_hue_of_the_version_log_shows_on_the_background_and_carries_it() {
    for theme in [&LIGHT, &DARK] {
        let hues = &theme.hues;
        let all = [
            ("feature", hues.feature),
            ("breaking", hues.breaking),
            ("removed", hues.removed),
            ("deprecated", hues.deprecated),
            ("change", hues.change),
            ("performance", hues.performance),
            ("security", hues.security),
            ("fix", hues.fix),
        ];
        for (what, hue) in all {
            // A badge on the page, and the icon (the background) on the badge.
            let ratio = contrast(hue, theme.background);
            assert!(ratio >= 3.0, "{} {what}: {ratio:.2}", theme.dark);
        }
        // The hues of the kinds are told apart.
        for (index, (_, hue)) in all.iter().enumerate() {
            assert!(all[index + 1..].iter().all(|(_, other)| other != hue));
        }
    }
}

#[test]
fn the_lines_are_seen_without_drawing_the_eye() {
    for theme in [&LIGHT, &DARK] {
        let ratio = contrast(theme.border, theme.background);
        assert!((1.1..2.0).contains(&ratio), "{}: {ratio:.2}", theme.dark);
    }
}

#[test]
fn a_shade_toggles_and_follows_dark_mode() {
    assert_eq!(Shade::of_dark_mode(true), Shade::Dark);
    assert_eq!(Shade::of_dark_mode(false), Shade::Light);
    assert_eq!(Shade::Dark.toggled(), Shade::Light);
    assert_eq!(Shade::Light.toggled(), Shade::Dark);
    assert!(Shade::Dark.theme().dark);
    assert!(!Shade::Light.theme().dark);
}

#[test]
fn the_widgets_take_the_colors_of_the_shade() {
    let visuals = visuals(&DARK);
    assert!(visuals.dark_mode);
    assert_eq!(visuals.panel_fill, DARK.background);
    assert_eq!(visuals.widgets.noninteractive.fg_stroke.color, DARK.text);
    assert_eq!(visuals.widgets.hovered.bg_fill, DARK.hover);
    assert_eq!(visuals.hyperlink_color, DARK.accent);
    assert!(!super::visuals(&LIGHT).dark_mode);
}

#[test]
fn headings_shrink_with_their_level_and_stay_above_the_body() {
    let sizes: Vec<f32> = (1..=4).map(|level| heading(level).text.size).collect();
    assert!(sizes.windows(2).all(|pair| pair[0] > pair[1]), "{sizes:?}");
    assert!(sizes[3] >= BODY.size);
    assert_eq!(heading(6), heading(4));
    for level in 1..=4 {
        let look = heading(level);
        assert!(look.text.line >= look.text.size * 1.2, "{level}");
    }
}

// The body text leaves room between its lines.
const _: () = assert!(BODY.line >= BODY.size * 1.5);

#[test]
fn a_context_without_the_faces_writes_with_the_regular_one() {
    let ctx = egui::Context::default();
    ctx.run_ui(egui::RawInput::default(), |_| {})
        .textures_delta
        .clear();
    let faces = Faces::of(&ctx);
    assert_eq!(faces.bold, FontFamily::Proportional);
    assert_eq!(faces.font(15.0, true, false).size, 15.0);
}
