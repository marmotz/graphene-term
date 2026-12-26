use super::*;

#[test]
fn color_scheme_values() {
    assert_eq!(Appearance::from_color_scheme(0), Appearance::Dark);
    assert_eq!(Appearance::from_color_scheme(1), Appearance::Dark);
    assert_eq!(Appearance::from_color_scheme(2), Appearance::Light);
    assert_eq!(Appearance::from_color_scheme(7), Appearance::Dark);
}

#[test]
fn the_default_is_dark() {
    assert_eq!(Appearance::default(), Appearance::Dark);
}

#[test]
fn color_scheme_is_read_from_a_plain_or_nested_variant() {
    assert_eq!(color_scheme(Variant::U32(2)), Some(2));
    let nested = Variant::Variant(Box::new(Variant::Variant(Box::new(Variant::U32(1)))));
    assert_eq!(color_scheme(nested), Some(1));
    assert_eq!(color_scheme(Variant::Bool(true)), None);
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
