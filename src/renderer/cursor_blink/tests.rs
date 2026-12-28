use super::*;

const MS: Duration = Duration::from_millis(1);

#[test]
fn starts_visible() {
    let blink = CursorBlink::new(Instant::now());
    assert!(blink.visible());
}

#[test]
fn toggles_every_interval() {
    let start = Instant::now();
    let mut blink = CursorBlink::new(start);
    assert_eq!(
        blink.update(start + 100 * MS, true),
        (false, Some(start + 500 * MS))
    );
    assert!(blink.visible());
    assert_eq!(
        blink.update(start + 500 * MS, true),
        (true, Some(start + 1000 * MS))
    );
    assert!(!blink.visible());
    assert_eq!(
        blink.update(start + 999 * MS, true),
        (false, Some(start + 1000 * MS))
    );
    assert_eq!(
        blink.update(start + 1000 * MS, true),
        (true, Some(start + 1500 * MS))
    );
    assert!(blink.visible());
}

#[test]
fn reset_shows_the_cursor_for_a_full_interval() {
    let start = Instant::now();
    let mut blink = CursorBlink::new(start);
    blink.update(start + 600 * MS, true);
    assert!(!blink.visible());

    let typed = start + 700 * MS;
    assert!(blink.reset(typed));
    assert!(blink.visible());
    assert_eq!(
        blink.update(start + 1100 * MS, true),
        (false, Some(typed + 500 * MS))
    );
    assert!(blink.visible());
    // Resetting while visible changes nothing.
    assert!(!blink.reset(start + 1150 * MS));
}

#[test]
fn inactive_keeps_the_cursor_visible_without_deadline() {
    let start = Instant::now();
    let mut blink = CursorBlink::new(start);
    blink.update(start + 600 * MS, true);
    assert!(!blink.visible());

    assert_eq!(blink.update(start + 700 * MS, false), (true, None));
    assert!(blink.visible());
    assert_eq!(blink.update(start + 2000 * MS, false), (false, None));
    // Blinking again starts on a full visible phase.
    assert_eq!(
        blink.update(start + 2100 * MS, true),
        (false, Some(start + 2500 * MS))
    );
}
