use super::*;

const AREA: Rect = Rect {
    x: 0.0,
    y: 20.0,
    width: 800.0,
    height: 580.0,
};

const METRICS: UiMetrics = UiMetrics {
    line_height: 20.0,
    scale: 1.0,
};

/// Every character 10 px wide.
fn width(text: &str) -> f32 {
    text.chars().count() as f32 * 10.0
}

#[test]
fn a_short_toast_fits_its_text_in_the_bottom_right_corner() {
    let toast = ToastLayout::new("Removed", AREA, METRICS, width).unwrap();

    assert_eq!(
        toast.rect,
        Rect {
            x: 800.0 - 16.0 - 98.0,
            y: 600.0 - 16.0 - 40.0,
            width: 98.0,
            height: 40.0,
        }
    );
    assert_eq!(toast.lines.len(), 1);
    assert_eq!((toast.lines[0].x, toast.lines[0].y), (700.0, 554.0));
    assert_eq!(toast.lines[0].width, 70.0);
}

#[test]
fn a_long_message_wraps_within_the_widest_card() {
    let message = "Control characters were removed from the pasted text.";

    let toast = ToastLayout::new(message, AREA, METRICS, width).unwrap();

    assert!(toast.lines.len() > 1);
    assert!(toast.rect.width <= WIDTH);
    assert_eq!(
        toast.rect.height,
        toast.lines.len() as f32 * 20.0 + 2.0 * VERTICAL_PADDING
    );
    assert_eq!(toast.rect.x + toast.rect.width, 800.0 - MARGIN);
    assert_eq!(toast.rect.y + toast.rect.height, 600.0 - MARGIN);
    for line in &toast.lines {
        assert!(line.x + line.width <= toast.rect.x + toast.rect.width);
    }
}

#[test]
fn an_area_without_room_has_no_toast() {
    let narrow = Rect {
        width: 150.0,
        ..AREA
    };
    let low = Rect {
        height: 60.0,
        ..AREA
    };

    assert_eq!(ToastLayout::new("Removed", narrow, METRICS, width), None);
    assert_eq!(ToastLayout::new("Removed", low, METRICS, width), None);
}
