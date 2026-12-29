use super::*;
use crate::renderer::RectInstance;
use crate::renderer::chrome::ChromeButton;
use crate::renderer::chrome::pane_bar;
use crate::renderer::chrome::tab_bar::UiMetrics;
use crate::workspace::TabBarPosition;

const METRICS: UiMetrics = UiMetrics {
    line_height: 18.0,
    scale: 1.0,
};

fn bars() -> (TabBarLayout, Vec<PaneBarLayout>) {
    let window = Rect::from_size(1000, 600);
    let titles = ["one".to_owned(), "two".to_owned()];
    let bar = TabBarLayout::new(window, TabBarPosition::Top, &titles, 0, METRICS);
    let height = pane_bar::height(METRICS);
    let panes = [PaneId(1), PaneId(2)]
        .into_iter()
        .map(|id| PaneBarLayout::new(id, window, String::new(), false, height, METRICS))
        .collect();
    (bar, panes)
}

/// The bars once `button` is under the pointer, to compare with the ones expected.
fn hovered(button: Option<ChromeButton>) -> (TabBarLayout, Vec<PaneBarLayout>) {
    let (mut bar, mut panes) = bars();
    hover_tab_button(button, &mut bar);
    hover_pane_button(button, &mut panes);
    (bar, panes)
}

#[test]
fn hovers_the_buttons_of_the_tab_bar() {
    let (mut bar, panes) = bars();
    bar.settings_hovered = true;
    assert_eq!(hovered(Some(ChromeButton::Settings)), (bar, panes));
    let (mut bar, panes) = bars();
    bar.tabs[1].close_hovered = true;
    assert_eq!(hovered(Some(ChromeButton::TabClose(1))), (bar, panes));
    let (mut bar, panes) = bars();
    bar.new_tab_hovered = true;
    assert_eq!(hovered(Some(ChromeButton::NewTab)), (bar, panes));
    let (mut bar, panes) = bars();
    bar.new_tab_menu_hovered = true;
    assert_eq!(hovered(Some(ChromeButton::NewTabMenu)), (bar, panes));
}

#[test]
fn hovers_the_close_button_of_one_pane() {
    let (bar, mut panes) = bars();
    panes[1].close_hovered = true;
    assert_eq!(
        hovered(Some(ChromeButton::PaneClose(PaneId(2)))),
        (bar, panes)
    );
}

#[test]
fn hovers_nothing_without_a_button_of_the_bars() {
    assert_eq!(hovered(None), bars());
    assert_eq!(hovered(Some(ChromeButton::TabClose(9))), bars());
    assert_eq!(hovered(Some(ChromeButton::PaneClose(PaneId(9)))), bars());
}

fn card() -> UiLayer {
    let mut card = UiLayer::default();
    card.rects
        .push(RectInstance::new([0.0; 2], [1.0; 2], [1.0; 4]));
    card
}

#[test]
fn adds_a_card_under_the_overlay() {
    let mut ui = UiLayer::default();
    add_card(&mut ui, card(), false);
    assert_eq!((ui.rects.len(), ui.overlay_rects.len()), (1, 0));
}

#[test]
fn adds_a_card_on_the_top_layer() {
    let mut ui = UiLayer::default();
    add_card(&mut ui, card(), true);
    assert_eq!((ui.rects.len(), ui.overlay_rects.len()), (0, 1));
}
