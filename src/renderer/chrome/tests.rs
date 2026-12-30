use super::*;
use crate::terminal::layout::Rect;
use crate::workspace::TabBarPosition;
use pane_bar::PaneBarLayout;

const METRICS: UiMetrics = UiMetrics {
    line_height: 18.0,
    scale: 1.0,
};

fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

fn tab_bar() -> TabBarLayout {
    let titles = ["one".to_owned(), "two".to_owned()];
    let window = rect(0.0, 0.0, 1000.0, 600.0);
    TabBarLayout::new(window, TabBarPosition::Top, &titles, 0, METRICS)
}

fn panes(bar: &TabBarLayout) -> Layout {
    let top = bar.rect.height;
    Layout {
        panes: vec![
            (PaneId(1), rect(0.0, top, 500.0, 300.0)),
            (PaneId(2), rect(501.0, top, 499.0, 300.0)),
        ],
        ..Layout::default()
    }
}

#[test]
fn finds_the_close_buttons_and_the_new_tab_button() {
    let bar = tab_bar();
    let panes = panes(&bar);
    let pane_close = PaneBarLayout::new(
        PaneId(2),
        panes.panes[1].1,
        String::new(),
        false,
        pane_bar::height(METRICS),
        METRICS,
    )
    .close;
    for (button, expected) in [
        (bar.tabs[1].close, ChromeButton::TabClose(1)),
        (pane_close, ChromeButton::PaneClose(PaneId(2))),
        (bar.new_tab, ChromeButton::NewTab),
    ] {
        let (x, y) = (button.x + 1.0, button.y + 1.0);
        assert_eq!(button_at(Some(&bar), &panes, x, y, METRICS), Some(expected));
    }
    // The pane bars have their button without a tab bar.
    assert_eq!(
        button_at(
            None,
            &panes,
            pane_close.x + 1.0,
            pane_close.y + 1.0,
            METRICS
        ),
        Some(ChromeButton::PaneClose(PaneId(2)))
    );
}

#[test]
fn nothing_off_the_buttons() {
    let bar = tab_bar();
    let panes = panes(&bar);
    let tab = bar.tabs[0].rect;
    let title = PaneBarLayout::new(
        PaneId(1),
        panes.panes[0].1,
        String::new(),
        false,
        pane_bar::height(METRICS),
        METRICS,
    );
    for (x, y) in [
        (tab.x + 1.0, tab.y + 1.0),
        (title.title_x, title.rect.y + 1.0),
        (250.0, 400.0),
    ] {
        assert_eq!(button_at(Some(&bar), &panes, x, y, METRICS), None);
    }
}
