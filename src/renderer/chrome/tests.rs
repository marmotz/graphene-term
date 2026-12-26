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
fn finds_the_close_button_of_a_tab() {
    let bar = tab_bar();
    let close = bar.tabs[1].close;
    assert_eq!(
        button_at(
            Some(&bar),
            &panes(&bar),
            close.x + 1.0,
            close.y + 1.0,
            METRICS
        ),
        Some(ChromeButton::TabClose(1))
    );
}

#[test]
fn finds_the_close_button_of_a_pane_bar() {
    let bar = tab_bar();
    let panes = panes(&bar);
    let close = PaneBarLayout::new(
        PaneId(2),
        panes.panes[1].1,
        String::new(),
        false,
        pane_bar::height(METRICS),
        METRICS,
    )
    .close;
    let (x, y) = (close.x + 1.0, close.y + 1.0);
    assert_eq!(
        button_at(Some(&bar), &panes, x, y, METRICS),
        Some(ChromeButton::PaneClose(PaneId(2)))
    );
    assert_eq!(
        button_at(None, &panes, x, y, METRICS),
        Some(ChromeButton::PaneClose(PaneId(2)))
    );
}

#[test]
fn finds_the_new_tab_button() {
    let bar = tab_bar();
    let plus = bar.new_tab;
    assert_eq!(
        button_at(
            Some(&bar),
            &panes(&bar),
            plus.x + 1.0,
            plus.y + 1.0,
            METRICS
        ),
        Some(ChromeButton::NewTab)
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
