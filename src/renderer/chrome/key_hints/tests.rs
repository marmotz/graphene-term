use super::*;

const AREA: Rect = Rect {
    x: 0.0,
    y: 20.0,
    width: 800.0,
    height: 580.0,
};

/// Scale 1, lines 20 px high: the badge is 28 px high.
const METRICS: UiMetrics = UiMetrics {
    line_height: 20.0,
    scale: 1.0,
};

/// Every character 10 px wide.
fn width(text: &str) -> f32 {
    text.chars().count() as f32 * 10.0
}

fn entries(count: usize) -> Vec<(String, String)> {
    (0..count)
        .map(|i| (format!("K{i:02}"), "Label".to_owned()))
        .collect()
}

fn layout(count: usize, area: Rect) -> KeyHintsLayout {
    KeyHintsLayout::new("Resize", &entries(count), area, METRICS, width).unwrap()
}

fn inside(outer: Rect, inner: Rect) -> bool {
    inner.x >= outer.x
        && inner.y >= outer.y
        && inner.x + inner.width <= outer.x + outer.width
        && inner.y + inner.height <= outer.y + outer.height
}

#[test]
fn badge_sits_in_the_bottom_right_corner() {
    let layout = layout(0, AREA);
    assert_eq!(
        layout.badge.rect,
        Rect {
            x: 800.0 - 8.0 - 76.0,
            y: 600.0 - 8.0 - 28.0,
            width: 76.0,
            height: 28.0,
        }
    );
    assert_eq!(layout.badge.text_width, 60.0);
    assert_eq!(layout.help, None);
}

#[test]
fn the_badge_holds_a_fractional_text_width() {
    let layout = KeyHintsLayout::new("a", &[], AREA, METRICS, |_| 40.3).unwrap();
    assert!(layout.badge.text_width >= 40.3);
}

#[test]
fn help_is_centered_above_the_badge() {
    let layout = layout(3, AREA);
    let help = layout.help.unwrap();
    // Keys 30 px, gap 10, labels 50, padding 8 each side.
    assert_eq!(help.rect.width, 106.0);
    assert_eq!(help.rect.x, 347.0);
    assert!(help.rect.y + help.rect.height <= layout.badge.rect.y - 8.0);
    assert_eq!(help.lines.len(), 3);
    assert_eq!(help.lines[0].label_x - help.lines[0].key_x, 40.0);
    assert_eq!(help.lines[1].y - help.lines[0].y, 20.0);
    assert_eq!(help.more, None);
}

#[test]
fn a_long_list_takes_columns() {
    let help = layout(24, AREA).help.unwrap();
    assert_eq!(help.lines.len(), 24);
    assert_eq!(help.rect.height, 8.0 * 20.0 + 8.0);
    assert_eq!(help.lines[8].y, help.lines[0].y);
    assert_eq!(help.lines[8].key_x - help.lines[0].key_x, 90.0 + 24.0);
    assert!(inside(AREA, help.rect));
}

#[test]
fn lines_that_do_not_fit_become_an_ellipsis() {
    let small = Rect {
        width: 130.0,
        height: 140.0,
        ..AREA
    };
    let help = layout(24, small).help.unwrap();
    // One column of 4 lines, the last one being the ellipsis.
    assert_eq!(help.lines.len(), 3);
    assert_eq!(
        help.more,
        Some((help.lines[0].key_x, help.lines[2].y + 20.0))
    );
    assert!(inside(small, help.rect));
}

#[test]
fn long_texts_are_truncated_to_the_area() {
    let long = vec![("K".to_owned(), "x".repeat(200))];
    let layout = KeyHintsLayout::new(&"y".repeat(200), &long, AREA, METRICS, width).unwrap();
    assert!(inside(AREA, layout.badge.rect));
    assert_eq!(layout.badge.text_width, 800.0 - 16.0 - 16.0);
    let help = layout.help.unwrap();
    assert!(inside(AREA, help.rect));
    let line = &help.lines[0];
    assert!(line.label_x + line.label_width <= help.rect.x + help.rect.width);
}

#[test]
fn nothing_without_room_and_no_help_without_height() {
    let tiny = Rect {
        height: 30.0,
        ..AREA
    };
    assert!(KeyHintsLayout::new("a", &entries(2), tiny, METRICS, width).is_none());
    let low = Rect {
        height: 60.0,
        ..AREA
    };
    assert_eq!(layout(2, low).help, None);
}
