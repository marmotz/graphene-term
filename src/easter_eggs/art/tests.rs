use super::*;

/// Every character 10 px wide.
fn width(text: &str) -> f32 {
    text.chars().count() as f32 * 10.0
}

const METRICS: UiMetrics = UiMetrics {
    line_height: 20.0,
    scale: 1.0,
};

fn inside(inner: Rect, outer: Rect) -> bool {
    inner.x >= outer.x
        && inner.y >= outer.y
        && inner.x + inner.width <= outer.x + outer.width
        && inner.y + inner.height <= outer.y + outer.height
}

#[test]
fn art_lines_are_ascii_and_of_the_same_length() {
    let length = GRAPHENE_ART[0].len();
    assert!(GRAPHENE_ART.len() >= 6);
    for line in GRAPHENE_ART {
        assert!(line.is_ascii(), "{line:?}");
        assert_eq!(line.len(), length, "{line:?}");
    }
    assert!(GRAPHENE_ART.iter().any(|line| line.contains(r"\__/")));
    assert!(GRAPHENE_ART.iter().any(|line| line.trim() == "graphene"));
}

#[test]
fn layout_is_centered_and_holds_every_line() {
    let window = Rect::from_size(1000, 800);
    let layout = ArtLayout::new(window, METRICS, width);
    let rect = layout.rect;
    assert!(inside(rect, window));
    assert_eq!(
        rect.x - window.x,
        window.x + window.width - rect.x - rect.width
    );
    assert_eq!(
        rect.y - window.y,
        window.y + window.height - rect.y - rect.height
    );
    assert_eq!(layout.lines.len(), GRAPHENE_ART.len());
    assert!(layout.text_width >= width(GRAPHENE_ART[0]));
    assert!(
        layout
            .lines
            .windows(2)
            .all(|pair| pair[1].y - pair[0].y == 20.0)
    );
    let last = layout.lines.last().unwrap();
    assert!(last.y + METRICS.line_height <= rect.y + rect.height);
}

#[test]
fn layout_stays_in_a_small_window() {
    let window = Rect::from_size(120, 100);
    let layout = ArtLayout::new(window, METRICS, width);
    assert!(inside(layout.rect, window));
    assert!(layout.lines.len() < GRAPHENE_ART.len());
    for line in &layout.lines {
        assert!(line.y + METRICS.line_height <= layout.rect.y + layout.rect.height);
    }
}
