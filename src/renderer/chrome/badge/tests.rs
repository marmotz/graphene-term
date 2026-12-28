use super::*;

const METRICS: UiMetrics = UiMetrics {
    line_height: 18.0,
    scale: 1.0,
};

#[test]
fn label_counts_up_to_ninety_nine_then_reads_99_plus() {
    assert_eq!(label(0), None);
    assert_eq!(label(1).as_deref(), Some("1"));
    assert_eq!(label(99).as_deref(), Some("99"));
    assert_eq!(label(100).as_deref(), Some("99+"));
    assert_eq!(label(u32::MAX).as_deref(), Some("99+"));
}

#[test]
fn no_pill_at_zero() {
    assert_eq!(Pill::new(0, 200.0, 6.0, METRICS), None);
}

#[test]
fn pill_ends_before_the_close_button_and_holds_its_label() {
    let pill = Pill::new(3, 200.0, 6.0, METRICS).unwrap();
    // A single digit and the padding, one line high, 5 px before the button.
    assert_eq!(
        pill.rect,
        Rect {
            x: 176.0,
            y: 6.0,
            width: 19.0,
            height: 18.0,
        }
    );
    assert_eq!(pill.label, "3");
    assert!(pill.label_x > pill.rect.x);
    assert!(pill.label_x + 9.0 <= pill.rect.x + pill.rect.width);
    assert_eq!(pill.room(METRICS), 24.0);
}

#[test]
fn longer_labels_widen_the_pill() {
    let one = Pill::new(7, 200.0, 0.0, METRICS).unwrap();
    let two = Pill::new(42, 200.0, 0.0, METRICS).unwrap();
    let many = Pill::new(1000, 200.0, 0.0, METRICS).unwrap();
    assert!(two.rect.width > one.rect.width);
    assert!(many.rect.width > two.rect.width);
    assert_eq!(many.label, "99+");
    // All end at the same place.
    for pill in [one, two, many] {
        assert_eq!(pill.rect.x + pill.rect.width, 195.0);
    }
}

#[test]
fn pill_scales_with_the_window() {
    let hidpi = UiMetrics {
        line_height: 36.0,
        scale: 2.0,
    };
    let pill = Pill::new(5, 400.0, 0.0, hidpi).unwrap();
    assert_eq!(pill.rect.height, 36.0);
    assert_eq!(pill.rect.x + pill.rect.width, 390.0);
}
