use super::*;

#[test]
fn hovering_another_tab_keeps_its_start_until_it_is_left() {
    let start = Instant::now();
    let later = start + Duration::from_millis(400);
    let hover = tab_hover(None, Some(2), 0, start);
    assert_eq!(hover, Some((2, start)));
    assert_eq!(tab_hover(hover, Some(2), 0, later), Some((2, start)));
    assert_eq!(tab_hover(hover, Some(1), 0, later), Some((1, later)));
    assert_eq!(tab_hover(hover, None, 0, later), None);
    // The shown tab is never hovered.
    assert_eq!(tab_hover(hover, Some(0), 0, later), None);
}

#[test]
fn the_hovered_tab_is_due_one_second_after_it_was_entered() {
    let start = Instant::now();
    assert_eq!(
        tab_hover_deadline(Some((1, start))),
        Some(start + Duration::from_secs(1))
    );
    assert_eq!(tab_hover_deadline(None), None);
}
use crate::renderer::chrome::tab_bar::UiMetrics;
use crate::workspace::TabBarPosition;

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

/// Panes 0 and 1 side by side under a 40 px tab bar, each 400 x 360.
fn panes() -> Layout {
    Layout {
        panes: vec![
            (PaneId(0), rect(0.0, 40.0, 400.0, 360.0)),
            (PaneId(1), rect(401.0, 40.0, 400.0, 360.0)),
        ],
        ..Layout::default()
    }
}

fn bar(count: usize) -> TabBarLayout {
    let titles: Vec<String> = (0..count).map(|i| format!("tab {i}")).collect();
    TabBarLayout::new(
        Rect::from_size(801, 400),
        TabBarPosition::Top,
        &titles,
        0,
        METRICS,
    )
}

fn center(rect: Rect) -> (f32, f32) {
    (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0)
}

fn any(_: PaneId, _: Direction) -> bool {
    true
}

#[test]
fn zone_center_is_the_inner_quarter_margins() {
    let r = rect(100.0, 100.0, 200.0, 100.0);
    assert_eq!(zone(r, 200.0, 150.0), Zone::Center);
    assert_eq!(zone(r, 150.0, 125.0), Zone::Center);
    assert_eq!(zone(r, 249.0, 174.0), Zone::Center);
    assert_ne!(zone(r, 149.0, 150.0), Zone::Center);
    assert_ne!(zone(r, 200.0, 124.0), Zone::Center);
}

#[test]
fn zone_outside_the_center_is_the_nearest_edge() {
    let r = rect(0.0, 0.0, 200.0, 100.0);
    assert_eq!(zone(r, 10.0, 50.0), Zone::Edge(Direction::Left));
    assert_eq!(zone(r, 190.0, 50.0), Zone::Edge(Direction::Right));
    assert_eq!(zone(r, 100.0, 5.0), Zone::Edge(Direction::Up));
    assert_eq!(zone(r, 100.0, 95.0), Zone::Edge(Direction::Down));
}

#[test]
fn zone_distances_are_normalised_by_the_pane_size() {
    // 20 px from the left (10 % of the width) beats 15 px from the top (15 % of
    // the height): in pixels the top is nearer.
    let r = rect(0.0, 0.0, 200.0, 100.0);
    assert_eq!(zone(r, 20.0, 15.0), Zone::Edge(Direction::Left));
    assert_eq!(zone(r, 40.0, 5.0), Zone::Edge(Direction::Up));
}

#[test]
fn target_over_another_pane_is_its_edge_or_center() {
    let layout = panes();
    assert_eq!(
        target(&layout, None, PaneId(0), 600.0, 220.0, any),
        Some(DropTarget::Center { pane: PaneId(1) })
    );
    assert_eq!(
        target(&layout, None, PaneId(0), 790.0, 220.0, any),
        Some(DropTarget::Edge {
            pane: PaneId(1),
            side: Direction::Right
        })
    );
    assert_eq!(
        target(&layout, None, PaneId(0), 600.0, 45.0, any),
        Some(DropTarget::Edge {
            pane: PaneId(1),
            side: Direction::Up
        })
    );
}

#[test]
fn no_target_over_the_dragged_pane_nor_outside_the_panes() {
    let layout = panes();
    assert_eq!(target(&layout, None, PaneId(0), 200.0, 220.0, any), None);
    assert_eq!(target(&layout, None, PaneId(0), 900.0, 220.0, any), None);
    // The divider between the panes.
    assert_eq!(target(&layout, None, PaneId(0), 400.5, 220.0, any), None);
}

#[test]
fn a_refused_edge_is_no_target_but_the_center_stays() {
    let layout = panes();
    let refuse = |pane: PaneId, side: Direction| !(pane == PaneId(1) && side == Direction::Right);
    assert_eq!(target(&layout, None, PaneId(0), 790.0, 220.0, refuse), None);
    assert_eq!(
        target(&layout, None, PaneId(0), 410.0, 220.0, refuse),
        Some(DropTarget::Edge {
            pane: PaneId(1),
            side: Direction::Left
        })
    );
    assert_eq!(
        target(&layout, None, PaneId(0), 600.0, 220.0, |_, _| false),
        Some(DropTarget::Center { pane: PaneId(1) })
    );
}

#[test]
fn target_over_the_tab_bar_is_a_tab_or_a_new_tab() {
    let layout = panes();
    let bar = bar(3);
    let (x, y) = center(bar.tabs[1].rect);
    assert_eq!(
        target(&layout, Some(&bar), PaneId(0), x, y, any),
        Some(DropTarget::Tab(1))
    );
    let (x, y) = center(bar.tabs[2].close);
    assert_eq!(
        target(&layout, Some(&bar), PaneId(0), x, y, any),
        Some(DropTarget::Tab(2))
    );
    let (x, y) = center(bar.new_tab);
    assert_eq!(
        target(&layout, Some(&bar), PaneId(0), x, y, any),
        Some(DropTarget::NewTab)
    );
    let empty = bar.new_tab.x + bar.new_tab.width + 10.0;
    assert!(bar.rect.contains(empty, y));
    assert_eq!(
        target(&layout, Some(&bar), PaneId(0), empty, y, any),
        Some(DropTarget::NewTab)
    );
}

#[test]
fn no_target_over_the_settings_tab() {
    let bar = bar(2);
    let (x, y) = center(bar.settings);
    assert_eq!(target(&panes(), Some(&bar), PaneId(0), x, y, any), None);
}

#[test]
fn highlight_covers_the_side_half_the_pane_the_slot_or_the_button() {
    let layout = panes();
    let bar = bar(2);
    let pane = rect(401.0, 40.0, 400.0, 360.0);
    let edge = |side| {
        highlight(
            DropTarget::Edge {
                pane: PaneId(1),
                side,
            },
            &layout,
            None,
        )
    };
    assert_eq!(edge(Direction::Left), Some(rect(401.0, 40.0, 200.0, 360.0)));
    assert_eq!(
        edge(Direction::Right),
        Some(rect(601.0, 40.0, 200.0, 360.0))
    );
    assert_eq!(edge(Direction::Up), Some(rect(401.0, 40.0, 400.0, 180.0)));
    assert_eq!(
        edge(Direction::Down),
        Some(rect(401.0, 220.0, 400.0, 180.0))
    );
    assert_eq!(
        highlight(DropTarget::Center { pane: PaneId(1) }, &layout, None),
        Some(pane)
    );
    assert_eq!(
        highlight(DropTarget::Tab(1), &layout, Some(&bar)),
        Some(bar.tabs[1].rect)
    );
    assert_eq!(
        highlight(DropTarget::NewTab, &layout, Some(&bar)),
        Some(bar.new_tab)
    );
}

#[test]
fn highlight_of_an_unknown_pane_or_tab_is_none() {
    let layout = panes();
    assert_eq!(
        highlight(DropTarget::Center { pane: PaneId(9) }, &layout, None),
        None
    );
    assert_eq!(highlight(DropTarget::Tab(5), &layout, Some(&bar(2))), None);
    assert_eq!(highlight(DropTarget::NewTab, &layout, None), None);
}
