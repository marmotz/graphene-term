use super::*;

#[test]
fn only_the_hidden_theme_has_a_window_effect() {
    assert_eq!(window_effect(HIDDEN_THEME), Some(BuiltinEffect::Crt));
    for (name, _) in crate::theme::BUILT_IN
        .iter()
        .filter(|(name, _)| *name != HIDDEN_THEME)
    {
        assert_eq!(window_effect(name), None, "{name}");
    }
}

#[test]
fn the_hidden_theme_is_a_hidden_built_in_theme() {
    assert!(crate::theme::is_hidden(HIDDEN_THEME));
    assert!(crate::theme::built_in(HIDDEN_THEME).is_some());
}

/// Clicks at `start + offset` milliseconds, fed one by one; the last result.
fn clicked(start: Instant, offsets: &[u64]) -> (bool, usize) {
    let mut clicks = Vec::new();
    let mut unlocked = false;
    for offset in offsets {
        let now = start + Duration::from_millis(*offset);
        clicks.push(now);
        unlocked = rapid_clicks(&mut clicks, now);
    }
    (unlocked, clicks.len())
}

#[test]
fn only_seven_clicks_within_two_seconds_unlock() {
    let (unlocked, _) = clicked(Instant::now(), &[0, 100, 200, 300, 400, 500]);
    assert!(!unlocked, "six quick clicks");
    let (unlocked, _) = clicked(Instant::now(), &[0, 100, 200, 300, 400, 500, 1900]);
    assert!(unlocked, "seven clicks");
    // Spread, they unlock nothing and the old ones are dropped.
    let (unlocked, left) = clicked(Instant::now(), &[0, 400, 800, 1200, 1600, 2000, 2400]);
    assert!(!unlocked, "seven spread clicks");
    assert_eq!(left, 5);
}
