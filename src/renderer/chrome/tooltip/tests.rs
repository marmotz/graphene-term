use super::*;

const WINDOW: Rect = Rect {
    x: 0.0,
    y: 0.0,
    width: 800.0,
    height: 600.0,
};

/// Scale 1, lines 20 px high: the box is 26 px high.
const METRICS: UiMetrics = UiMetrics {
    line_height: 20.0,
    scale: 1.0,
};

/// Every character 10 px wide.
fn width(text: &str) -> f32 {
    text.chars().count() as f32 * 10.0
}

fn layout(uri: &str, mouse: (f32, f32)) -> TooltipLayout {
    TooltipLayout::new(uri, mouse, WINDOW, METRICS, width).unwrap()
}

#[test]
fn box_is_below_and_right_of_the_pointer_and_fits_the_text() {
    let tooltip = layout("https://a.b", (100.0, 50.0));
    // 11 characters, plus the 6 px padding each side.
    assert_eq!(
        tooltip.rect,
        Rect {
            x: 100.0,
            y: 68.0,
            width: 122.0,
            height: 26.0,
        }
    );
    assert_eq!((tooltip.text_x, tooltip.text_y), (106.0, 71.0));
    assert_eq!(tooltip.text_width, 110.0);
    assert_eq!(tooltip.text, "https://a.b");
}

#[test]
fn box_moves_left_to_stay_inside_the_window() {
    let tooltip = layout("https://a.b", (790.0, 50.0));
    assert_eq!(tooltip.rect.x, 800.0 - 4.0 - 122.0);
    assert_eq!(tooltip.text_x, tooltip.rect.x + 6.0);
}

#[test]
fn box_goes_above_the_pointer_at_the_bottom_of_the_window() {
    let tooltip = layout("https://a.b", (100.0, 580.0));
    assert_eq!(tooltip.rect.y, 580.0 - 18.0 - 26.0);
    assert!(tooltip.rect.y + tooltip.rect.height <= 600.0);
}

#[test]
fn box_stays_inside_a_window_too_short_for_above_or_below() {
    let short = Rect {
        height: 40.0,
        ..WINDOW
    };
    let tooltip = TooltipLayout::new("x", (10.0, 20.0), short, METRICS, width).unwrap();
    assert_eq!(tooltip.rect.y, 4.0);
    assert!(tooltip.rect.y + tooltip.rect.height <= 40.0 - 4.0);
}

#[test]
fn long_uri_is_truncated_to_the_window_width() {
    let uri = format!("https://example.com/{}", "a".repeat(200));
    let tooltip = layout(&uri, (300.0, 50.0));
    assert_eq!(tooltip.rect.x, 4.0);
    assert_eq!(tooltip.rect.width, 800.0 - 8.0);
    assert_eq!(tooltip.text_width, 800.0 - 8.0 - 12.0);
    // The whole URI is kept: the text is cut with an ellipsis when drawn.
    assert_eq!(tooltip.text, uri);
}

#[test]
fn layout_follows_the_scale_factor() {
    let metrics = UiMetrics {
        line_height: 40.0,
        scale: 2.0,
    };
    let tooltip = TooltipLayout::new("ab", (100.0, 50.0), WINDOW, metrics, width).unwrap();
    assert_eq!(tooltip.rect.y, 50.0 + 36.0);
    assert_eq!(tooltip.rect.height, 40.0 + 12.0);
    assert_eq!(tooltip.rect.width, 20.0 + 24.0);
}

#[test]
fn no_tooltip_without_room_or_text() {
    let tiny = Rect {
        width: 10.0,
        ..WINDOW
    };
    assert!(TooltipLayout::new("x", (0.0, 0.0), tiny, METRICS, width).is_none());
    let flat = Rect {
        height: 20.0,
        ..WINDOW
    };
    assert!(TooltipLayout::new("x", (0.0, 0.0), flat, METRICS, width).is_none());
    assert!(TooltipLayout::new("", (0.0, 0.0), WINDOW, METRICS, width).is_none());
}

#[test]
fn box_inside_a_window_offset_from_the_origin() {
    let window = Rect {
        x: 100.0,
        y: 50.0,
        width: 300.0,
        height: 200.0,
    };
    let tooltip = TooltipLayout::new("ab", (0.0, 0.0), window, METRICS, width).unwrap();
    assert_eq!((tooltip.rect.x, tooltip.rect.y), (104.0, 54.0));
}
