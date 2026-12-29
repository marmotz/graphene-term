use super::*;

#[test]
fn a_drag_starts_past_the_threshold_only() {
    assert!(!drag_started((10.0, 10.0), (10.0, 10.0), 1.0));
    assert!(!drag_started((10.0, 10.0), (12.0, 13.0), 1.0));
    assert!(drag_started((10.0, 10.0), (14.0, 10.0), 1.0));
    assert!(drag_started((10.0, 10.0), (10.0, 6.0), 1.0));
    // At twice the scale, the threshold is twice as many physical pixels.
    assert!(!drag_started((10.0, 10.0), (17.0, 10.0), 2.0));
    assert!(drag_started((10.0, 10.0), (18.0, 10.0), 2.0));
}

const METRICS: UiMetrics = UiMetrics {
    line_height: 18.0,
    scale: 1.0,
};

fn pane() -> Rect {
    Rect {
        x: 100.0,
        y: 50.0,
        width: 400.0,
        height: 300.0,
    }
}

#[test]
fn bar_is_lower_than_a_horizontal_tab() {
    assert!(height(METRICS) < METRICS.bar_height());
    assert_eq!(height(METRICS), 24.0);
    let hidpi = UiMetrics {
        line_height: 36.0,
        scale: 2.0,
    };
    assert_eq!(height(hidpi), 48.0);
}

#[test]
fn split_puts_the_bar_on_top_and_the_content_under_it() {
    let (bar, content) = split(pane(), height(METRICS));
    assert_eq!(
        bar,
        Rect {
            x: 100.0,
            y: 50.0,
            width: 400.0,
            height: 24.0
        }
    );
    assert_eq!(
        content,
        Rect {
            x: 100.0,
            y: 74.0,
            width: 400.0,
            height: 276.0
        }
    );
}

#[test]
fn a_pane_lower_than_the_bar_is_all_bar() {
    let low = Rect {
        height: 10.0,
        ..pane()
    };
    let (bar, content) = split(low, height(METRICS));
    assert_eq!(bar, low);
    assert_eq!(content.height, 0.0);
    assert_eq!(content.y, low.y + low.height);
}

#[test]
fn title_and_close_button_sit_in_the_bar() {
    let bar = PaneBarLayout::new(
        PaneId(3),
        pane(),
        "vim".to_owned(),
        true,
        height(METRICS),
        METRICS,
    );
    assert_eq!(bar.pane, PaneId(3));
    assert!(bar.active);
    assert_eq!(bar.rect.height, 24.0);
    // Square button, 18 px, half a padding from the right end, centered vertically.
    assert_eq!(
        bar.close,
        Rect {
            x: 100.0 + 400.0 - 5.0 - 18.0,
            y: 53.0,
            width: 18.0,
            height: 18.0
        }
    );
    assert_eq!(bar.title_x, 110.0);
    assert_eq!(bar.title_y, 53.0);
    // The title stops half a padding before the button.
    assert_eq!(bar.title_width, bar.close.x - 5.0 - 110.0);
}

#[test]
fn a_badge_takes_its_room_from_the_title() {
    let plain = PaneBarLayout::new(
        PaneId(3),
        pane(),
        "vim".to_owned(),
        false,
        height(METRICS),
        METRICS,
    );
    // At 0, the bar is unchanged.
    assert_eq!(plain.clone().with_badge(0, METRICS), plain);
    let bar = plain.clone().with_badge(12, METRICS);
    let pill = bar.pill.as_ref().unwrap();
    assert_eq!(bar.badge, 12);
    assert_eq!(pill.label, "12");
    assert_eq!(bar.title_width, plain.title_width - pill.room(METRICS));
    assert!(bar.title_x + bar.title_width < pill.rect.x);
    assert_eq!(pill.rect.x + pill.rect.width, bar.close.x - 5.0);
    assert_eq!(pill.rect.y, bar.title_y);
    assert_eq!(
        plain.clone().with_badge(100, METRICS).pill.unwrap().label,
        "99+"
    );
    // Counting again replaces the badge: back to 0, back to the plain bar.
    assert_eq!(bar.with_badge(0, METRICS), plain);
    // A narrow bar never leaves a negative width to its title.
    let narrow = Rect {
        width: 40.0,
        ..pane()
    };
    let bar = PaneBarLayout::new(
        PaneId(1),
        narrow,
        "t".to_owned(),
        false,
        height(METRICS),
        METRICS,
    )
    .with_badge(5, METRICS);
    assert_eq!(bar.title_width, 0.0);
}

#[test]
fn narrow_pane_truncates_the_title_to_nothing() {
    let narrow = Rect {
        width: 20.0,
        ..pane()
    };
    let bar = PaneBarLayout::new(
        PaneId(1),
        narrow,
        "title".to_owned(),
        false,
        height(METRICS),
        METRICS,
    );
    assert_eq!(bar.title_width, 0.0);
    assert!(bar.close.width <= narrow.width);
}

#[test]
fn hit_finds_the_close_button_before_the_title() {
    let bar = PaneBarLayout::new(
        PaneId(1),
        pane(),
        "t".to_owned(),
        false,
        height(METRICS),
        METRICS,
    );
    let (cx, cy) = (bar.close.x + 1.0, bar.close.y + 1.0);
    assert_eq!(bar.hit(cx, cy), Some(PaneBarHit::Close));
    assert_eq!(bar.hit(bar.title_x, cy), Some(PaneBarHit::Title));
    // The padding on both sides of the button is still the title.
    assert_eq!(
        bar.hit(bar.rect.x + 1.0, bar.rect.y + 1.0),
        Some(PaneBarHit::Title)
    );
    assert_eq!(
        bar.hit(bar.rect.x + bar.rect.width - 1.0, bar.rect.y + 1.0),
        Some(PaneBarHit::Title)
    );
    // Under the bar is the content, outside of it nothing.
    assert_eq!(bar.hit(cx, bar.rect.y + bar.rect.height + 1.0), None);
    assert_eq!(bar.hit(bar.rect.x - 1.0, cy), None);
}

#[test]
fn hit_at_finds_the_bar_of_the_pane_under_the_pixel() {
    let right = Rect { x: 500.0, ..pane() };
    let panes = Layout {
        panes: vec![(PaneId(1), pane()), (PaneId(2), right)],
        ..Layout::default()
    };
    assert_eq!(
        hit_at(&panes, 120.0, 60.0, METRICS),
        Some((PaneId(1), PaneBarHit::Title))
    );
    let close = PaneBarLayout::new(
        PaneId(2),
        right,
        String::new(),
        false,
        height(METRICS),
        METRICS,
    )
    .close;
    assert_eq!(
        hit_at(&panes, close.x + 1.0, close.y + 1.0, METRICS),
        Some((PaneId(2), PaneBarHit::Close))
    );
    // The content under the bars and the space outside the panes have no bar.
    assert_eq!(hit_at(&panes, 120.0, 200.0, METRICS), None);
    assert_eq!(hit_at(&panes, 50.0, 60.0, METRICS), None);
    assert_eq!(hit_at(&Layout::default(), 120.0, 60.0, METRICS), None);
}

#[test]
fn the_bars_of_a_tmux_window_are_one_line_high() {
    let layout = Layout {
        panes: vec![(PaneId(1), pane())],
        title_bar: Some(17.0),
        ..Layout::default()
    };
    assert_eq!(height_in(&layout, METRICS), 17.0);
    assert_eq!(height_in(&Layout::default(), METRICS), height(METRICS));
    let bar = PaneBarLayout::new(PaneId(1), pane(), "t".into(), true, 17.0, METRICS);
    assert_eq!(bar.rect.height, 17.0);
    // The button shrinks to the bar, centered with the title.
    assert_eq!((bar.close.y, bar.close.height), (50.0, 17.0));
    assert!((bar.title_y + METRICS.line_height / 2.0 - 58.5).abs() <= 1.0);
    assert_eq!(
        hit_at(&layout, 120.0, 66.0, METRICS),
        Some((PaneId(1), PaneBarHit::Title))
    );
    assert_eq!(hit_at(&layout, 120.0, 68.0, METRICS), None);
}

#[test]
fn left_press_closes_on_the_button_and_focuses_on_the_title() {
    assert_eq!(
        press_action(Button::Left, PaneBarHit::Close, 1, false),
        Some(PaneBarAction::Close)
    );
    assert_eq!(
        press_action(Button::Left, PaneBarHit::Title, 1, false),
        Some(PaneBarAction::Focus { zoom: false })
    );
}

#[test]
fn double_click_on_the_title_toggles_the_zoom_only_on_the_second_click() {
    assert_eq!(
        press_action(Button::Left, PaneBarHit::Title, 2, false),
        Some(PaneBarAction::Focus { zoom: true })
    );
    assert_eq!(
        press_action(Button::Left, PaneBarHit::Title, 3, false),
        Some(PaneBarAction::Focus { zoom: false })
    );
}

#[test]
fn right_press_opens_the_menu_and_middle_press_does_nothing() {
    for hit in [PaneBarHit::Title, PaneBarHit::Close] {
        assert_eq!(
            press_action(Button::Right, hit, 1, false),
            Some(PaneBarAction::Menu)
        );
        assert_eq!(press_action(Button::Middle, hit, 1, false), None);
    }
}

#[test]
fn ctrl_press_on_the_title_toggles_the_broadcast_and_on_the_button_still_closes() {
    assert_eq!(
        press_action(Button::Left, PaneBarHit::Title, 1, true),
        Some(PaneBarAction::Broadcast)
    );
    assert_eq!(
        press_action(Button::Left, PaneBarHit::Close, 1, true),
        Some(PaneBarAction::Close)
    );
    // Only the left button: the menu stays reachable.
    assert_eq!(
        press_action(Button::Right, PaneBarHit::Title, 1, true),
        Some(PaneBarAction::Menu)
    );
}

#[test]
fn a_private_pane_has_a_lock_before_its_title() {
    let metrics = UiMetrics {
        line_height: 18.0,
        scale: 1.0,
    };
    let rect = Rect {
        x: 0.0,
        y: 0.0,
        width: 200.0,
        height: 100.0,
    };
    let plain = PaneBarLayout::new(PaneId(1), rect, "zsh".into(), true, 24.0, metrics)
        .with_badge(3, metrics);
    assert_eq!(plain.clone().with_private(false, metrics), plain);
    let bar = plain.clone().with_private(true, metrics);
    let lock = bar.private.expect("a lock");
    assert_eq!((lock.width, lock.height), (16.0, 16.0));
    assert_eq!(lock.x, plain.title_x);
    assert!(lock.x + lock.width < bar.title_x);
    assert!((lock.y + lock.height / 2.0 - bar.rect.height / 2.0).abs() <= 1.0);
    assert_eq!(
        bar.title_x + bar.title_width,
        plain.title_x + plain.title_width
    );
    assert_eq!(bar.pill, plain.pill);
}

#[test]
fn a_bar_too_narrow_has_no_room_for_the_lock() {
    let metrics = UiMetrics {
        line_height: 18.0,
        scale: 1.0,
    };
    let rect = Rect {
        x: 0.0,
        y: 0.0,
        width: 40.0,
        height: 100.0,
    };
    let bar = PaneBarLayout::new(PaneId(1), rect, "zsh".into(), true, 24.0, metrics)
        .with_private(true, metrics);
    assert_eq!(bar.private.expect("a lock").width, 0.0);
    assert!(bar.title_width >= 0.0);
}
