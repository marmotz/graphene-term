use super::*;

fn with(key: &str, value: u32) -> Appearance {
    let mut appearance = Appearance::default();
    assert!(appearance.set(key, value));
    appearance
}

#[test]
fn color_scheme_values() {
    assert_eq!(with(COLOR_SCHEME, 0), Appearance::DARK);
    assert_eq!(with(COLOR_SCHEME, 1), Appearance::DARK);
    assert_eq!(with(COLOR_SCHEME, 2), Appearance::LIGHT);
    assert_eq!(with(COLOR_SCHEME, 7), Appearance::DARK);
}

#[test]
fn contrast_values() {
    assert!(!with(CONTRAST, 0).high_contrast);
    assert!(with(CONTRAST, 1).high_contrast);
    assert!(!with(CONTRAST, 7).high_contrast);
}

#[test]
fn a_change_of_one_setting_keeps_the_other() {
    let mut appearance = Appearance::default();
    assert!(update(&mut appearance, CONTRAST, Variant::U32(1)));
    assert!(update(&mut appearance, COLOR_SCHEME, Variant::U32(2)));
    assert_eq!(appearance.scheme, ColorScheme::Light);
    assert!(appearance.high_contrast);
}

#[test]
fn another_key_or_type_changes_nothing() {
    let mut appearance = Appearance::default();
    assert!(!update(&mut appearance, "accent-color", Variant::U32(1)));
    assert!(!update(&mut appearance, CONTRAST, Variant::Bool(true)));
    assert_eq!(appearance, Appearance::default());
}

#[test]
fn the_default_is_dark_with_a_normal_contrast() {
    assert_eq!(Appearance::default(), Appearance::DARK);
}

#[test]
fn a_value_is_read_from_a_plain_or_nested_variant() {
    assert_eq!(number(Variant::U32(2)), Some(2));
    let nested = Variant::Variant(Box::new(Variant::Variant(Box::new(Variant::U32(1)))));
    assert_eq!(number(nested), Some(1));
    assert_eq!(number(Variant::Bool(true)), None);
}

#[test]
fn a_picked_theme_wins_over_high_contrast_until_the_next_change() {
    let high = Appearance {
        high_contrast: true,
        ..Appearance::DARK
    };
    let mut state = AppearanceState::default();
    assert!(state.change(high));
    assert_eq!(state.effective(), high);

    assert!(state.pick_theme());
    assert_eq!(state.effective(), Appearance::DARK);
    assert!(!state.pick_theme());
    // The same value again is no change.
    assert!(!state.change(high));
    assert_eq!(state.effective(), Appearance::DARK);

    let light = Appearance {
        high_contrast: true,
        ..Appearance::LIGHT
    };
    assert!(state.change(light));
    assert_eq!(state.effective(), light);
}

#[test]
fn a_theme_picked_without_high_contrast_is_forgotten_when_it_is_asked() {
    let mut state = AppearanceState::default();
    assert!(!state.pick_theme());
    let high = Appearance {
        high_contrast: true,
        ..Appearance::DARK
    };
    assert!(state.change(high));
    assert_eq!(state.effective(), high);
}

/// Needs a session bus with the desktop portal: `cargo test -- --ignored portal`.
#[test]
#[ignore = "needs the XDG desktop portal"]
fn portal_reports_the_current_appearance() {
    let (sender, receiver) = std::sync::mpsc::channel();
    spawn(move |appearance| {
        let _ = sender.send(appearance);
    });
    let appearance = receiver
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("no appearance from the portal");
    eprintln!("system appearance: {appearance:?}");
}
