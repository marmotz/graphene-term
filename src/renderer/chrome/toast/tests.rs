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

fn entry(id: u64, message: &str) -> ToastEntry<'_> {
    ToastEntry {
        id,
        level: ToastLevel::Info,
        message,
    }
}

#[test]
fn a_short_toast_fits_its_text_in_the_bottom_right_corner() {
    let toast = ToastLayout::new(entry(7, "Removed"), AREA, METRICS, width).unwrap();

    assert_eq!(
        toast.rect,
        Rect {
            x: 800.0 - 16.0 - 122.0,
            y: 600.0 - 16.0 - 40.0,
            width: 122.0,
            height: 40.0,
        }
    );
    assert_eq!(toast.lines.len(), 1);
    assert_eq!((toast.id, toast.level), (7, ToastLevel::Info));
    assert_eq!(
        toast.icon,
        Rect {
            x: 676.0,
            y: 554.0,
            width: 16.0,
            height: 20.0,
        }
    );
    assert_eq!((toast.lines[0].x, toast.lines[0].y), (700.0, 554.0));
    assert_eq!(toast.lines[0].width, 70.0);
}

#[test]
fn a_long_message_wraps_within_the_widest_card() {
    let message = "Control characters were removed from the pasted text.";

    let toast = ToastLayout::new(entry(0, message), AREA, METRICS, width).unwrap();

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

    assert_eq!(
        ToastLayout::new(entry(0, "Removed"), narrow, METRICS, width),
        None
    );
    assert_eq!(
        ToastLayout::new(entry(0, "Removed"), low, METRICS, width),
        None
    );
}

#[test]
fn toasts_stack_upwards_from_the_newest_without_overlapping() {
    let entries = [entry(0, "First"), entry(1, "Second"), entry(2, "Third")];

    let cards = stack(&entries, AREA, METRICS, width);

    assert_eq!(
        cards.iter().map(|card| card.id).collect::<Vec<_>>(),
        [0, 1, 2]
    );
    assert_eq!(cards[2].rect.y + cards[2].rect.height, 600.0 - MARGIN);
    for pair in cards.windows(2) {
        assert_eq!(pair[0].rect.y + pair[0].rect.height, pair[1].rect.y - GAP);
    }
    assert!(
        cards
            .iter()
            .all(|card| card.rect.x + card.rect.width == 800.0 - MARGIN)
    );
}

#[test]
fn the_oldest_toasts_without_room_are_left_out() {
    let entries = [entry(0, "First"), entry(1, "Second"), entry(2, "Third")];
    let low = Rect {
        height: 2.0 * 40.0 + GAP + 2.0 * MARGIN,
        ..AREA
    };

    let cards = stack(&entries, low, METRICS, width);

    assert_eq!(cards.iter().map(|card| card.id).collect::<Vec<_>>(), [1, 2]);
    assert_eq!(cards[0].rect.y, low.y + MARGIN);
}

#[test]
fn a_word_wider_than_the_card_is_cut_into_lines() {
    let excerpt = format!("{}<U+202E>{}", "a".repeat(30), "b".repeat(30));

    let toast = ToastLayout::new(entry(0, &excerpt), AREA, METRICS, width).unwrap();

    assert!(toast.lines.len() > 1);
    assert!(
        toast
            .lines
            .iter()
            .all(|line| width(&line.text) <= line.width)
    );
    let shown: String = toast.lines.iter().map(|line| line.text.as_str()).collect();
    assert_eq!(shown, excerpt);
}
