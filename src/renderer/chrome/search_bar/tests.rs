use super::*;

const METRICS: UiMetrics = UiMetrics {
    line_height: 18.0,
    scale: 1.0,
};

/// Ten pixels per character.
fn measure(text: &str) -> f32 {
    10.0 * text.chars().count() as f32
}

fn content(width: f32) -> Rect {
    Rect {
        x: 100.0,
        y: 80.0,
        width,
        height: 300.0,
    }
}

#[test]
fn a_click_in_the_field_gives_the_offset_of_the_scrolled_query() {
    let layout_of = |text: &str| {
        let view = SearchBarView {
            field: LineEdit::new(text),
            ..view()
        };
        SearchBarLayout::new(PaneId(0), content(800.0), &view, METRICS, measure)
    };
    let short = layout_of("error");
    let left = |layout: &SearchBarLayout| layout.field.x + layout.text_padding;
    assert_eq!(short.caret_at(left(&short) + 21.0, measure), 2);

    let long = layout_of(&"x".repeat(200));
    let fits = ((long.field.width - 2.0 * long.text_padding) / 10.0) as usize;
    assert_eq!(long.caret_at(left(&long) + 20.0, measure), 200 - fits + 2);

    assert_eq!(layout_of("").caret_at(500.0, measure), 0);
}

fn view() -> SearchBarView {
    SearchBarView {
        field: LineEdit::new("error"),
        focused: true,
        placeholder: UiText::user("Search"),
        counter: UiText::user("2/7"),
        invalid: false,
        case_sensitive: true,
        regex: false,
        whole_word: false,
        zone: UiText::user("All"),
        status: UiText::user("Any"),
        filters: true,
        zone_active: false,
        status_active: false,
    }
}

fn hits(layout: &SearchBarLayout) -> Vec<SearchBarHit> {
    layout.buttons.iter().map(|button| button.hit).collect()
}

fn bar(width: f32, view: &SearchBarView) -> SearchBarLayout {
    SearchBarLayout::new(PaneId(1), content(width), view, METRICS, measure)
}

#[test]
fn a_wide_bar_sits_at_the_top_right_of_the_content_with_every_control() {
    let layout = bar(1000.0, &view());
    assert_eq!(
        layout.rect,
        Rect {
            x: 100.0 + 1000.0 - 6.0 - 420.0,
            y: 86.0,
            width: 420.0,
            height: 24.0,
        }
    );
    assert_eq!(
        hits(&layout),
        [
            SearchBarHit::CaseSensitive,
            SearchBarHit::Regex,
            SearchBarHit::WholeWord,
            SearchBarHit::Zone,
            SearchBarHit::Status,
            SearchBarHit::Older,
            SearchBarHit::Newer,
            SearchBarHit::Close,
        ]
    );
    // The controls fill the bar after the field and the counter, without overlap.
    let last = layout.buttons.last().expect("buttons");
    assert_eq!(
        last.rect.x + last.rect.width,
        layout.rect.x + layout.rect.width
    );
    for pair in layout.buttons.windows(2) {
        assert_eq!(pair[0].rect.x + pair[0].rect.width, pair[1].rect.x);
    }
    assert_eq!(layout.field.x, layout.rect.x);
    assert!(layout.counter_x > layout.field.x + layout.field.width);
    assert!(layout.buttons[0].active, "case toggle is on");
    assert!(!layout.buttons[1].active);
    assert_eq!(layout.query.text(), "error");
    assert_eq!(layout.placeholder, "Search");
}

#[test]
fn a_narrow_bar_drops_the_selectors_then_the_toggles() {
    // Buttons are 20 (one character), 30 or 40 wide, the counter 40.
    let fixed = 3.0 * 20.0 + 40.0;
    let toggles = 3.0 * 30.0;
    let selectors = 2.0 * 40.0;
    let width = |bar: f32| bar + 2.0 * MARGIN;

    let all = bar(width(fixed + toggles + selectors + MIN_FIELD), &view());
    assert_eq!(hits(&all).len(), 8);

    let no_selectors = bar(width(fixed + toggles + MIN_FIELD), &view());
    assert_eq!(
        hits(&no_selectors),
        [
            SearchBarHit::CaseSensitive,
            SearchBarHit::Regex,
            SearchBarHit::WholeWord,
            SearchBarHit::Older,
            SearchBarHit::Newer,
            SearchBarHit::Close,
        ]
    );
    let narrow = bar(width(fixed + MIN_FIELD), &view());
    assert_eq!(
        hits(&narrow),
        [
            SearchBarHit::Older,
            SearchBarHit::Newer,
            SearchBarHit::Close
        ]
    );
    assert_eq!(narrow.field.width, MIN_FIELD);
    // Narrower still, the field shrinks.
    let tiny = bar(width(fixed + 10.0), &view());
    assert_eq!(tiny.field.width, 10.0);
}

#[test]
fn hit_finds_the_field_the_buttons_and_the_rest_of_the_bar() {
    let layout = bar(1000.0, &view());
    let center = |rect: Rect| (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
    let (x, y) = center(layout.field);
    assert_eq!(layout.hit(x, y), Some(SearchBarHit::Field));
    for button in &layout.buttons {
        let (x, y) = center(button.rect);
        assert_eq!(layout.hit(x, y), Some(button.hit));
    }
    // The counter is part of the bar.
    assert_eq!(
        layout.hit(layout.counter_x + 1.0, layout.text_y),
        Some(SearchBarHit::Bar)
    );
    assert_eq!(layout.hit(layout.rect.x - 1.0, layout.rect.y), None);
    assert_eq!(
        layout.hit(layout.rect.x, layout.rect.y + layout.rect.height),
        None
    );
}

#[test]
fn selectors_are_greyed_out_without_blocks() {
    let view = SearchBarView {
        filters: false,
        zone_active: true,
        ..view()
    };
    let layout = bar(1000.0, &view);
    let zone = layout
        .buttons
        .iter()
        .find(|button| button.hit == SearchBarHit::Zone)
        .expect("zone selector");
    assert!(!zone.enabled);
    assert!(!zone.active);
    let (x, y) = (zone.rect.x + 1.0, zone.rect.y + 1.0);
    assert_eq!(layout.hit(x, y), Some(SearchBarHit::Bar));
}
