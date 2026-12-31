use uuid::Uuid;

use super::*;
use crate::mux::layout::PaneLayout;
use crate::state::session::{TabSnapshot, WindowSnapshot};
use crate::state::window_state::WindowState;
use crate::workspace::tree::Axis;

const STATE: WindowState = WindowState {
    width: 800,
    height: 600,
    maximized: false,
};

fn leaf(cwd: Option<&str>) -> NodeSnapshot {
    NodeSnapshot::Pane {
        cwd: cwd.map(PathBuf::from),
        font_offset: 0.0,
        profile: None,
        private: false,
    }
}

fn split(first: NodeSnapshot, second: NodeSnapshot) -> NodeSnapshot {
    NodeSnapshot::Split {
        axis: Axis::Horizontal,
        ratio: 0.5,
        first: Box::new(first),
        second: Box::new(second),
    }
}

/// A layout of two tabs, the second one shown, its second pane active.
fn layout(title: Option<&str>, cwd: Option<&str>) -> Layout {
    let tab = |title: Option<&str>, tree, active| TabSnapshot {
        id: Uuid::nil(),
        title: title.map(str::to_owned),
        color: None,
        icon: None,
        group: None,
        tree,
        active,
        zoomed: false,
    };
    let window = WindowSnapshot {
        tabs: vec![
            tab(None, split(leaf(Some("/first")), leaf(Some("/second"))), 0),
            tab(title, split(leaf(Some("/left")), leaf(cwd)), 1),
        ],
        active_tab: 1,
        ..Layout::fallback(&[], STATE).window
    };
    let shell = |name: &str| {
        Some(PaneLayout {
            shell_name: Some(name.to_owned()),
            ..PaneLayout::default()
        })
    };
    Layout::new(
        window,
        vec![shell("a"), shell("b"), shell("c"), shell("fish")],
    )
}

#[test]
fn a_window_is_labelled_by_its_active_tab() {
    let home = Some(Path::new("/home/me"));
    assert_eq!(label(&layout(Some("logs"), None), home), "logs");
    assert_eq!(label(&layout(None, Some("/home/me/src")), home), "~/src");
    assert_eq!(label(&layout(None, None), home), "fish");
    // A layout without tabs has no label.
    let empty = Layout::fallback(&[], STATE);
    assert_eq!(label(&empty, None), "");
}

#[test]
fn the_icon_counts_a_window_of_moved_panes_once_left_behind() {
    let mut registry = Registry::new();
    let source = ClientId(1);
    let window = registry.create(source, 0);
    registry.add_pane(window, ServerPaneId(1));
    let moved = registry
        .split_off(source, &[ServerPaneId(1)], String::new(), 0)
        .unwrap();
    let now = Instant::now();
    let mut moving = Moving::default();
    moving.0.insert(moved, now + TRANSIT_GRACE);
    assert_eq!(moving.shown(&registry, now), 0);
    assert_eq!(moving.timeout(now), Some(TRANSIT_GRACE));
    assert_eq!(moving.shown(&registry, now + TRANSIT_GRACE), 1);
    assert_eq!(moving.timeout(now), None);
}

#[test]
fn a_window_of_moved_panes_taken_back_is_no_longer_waited_for() {
    let mut registry = Registry::new();
    let source = ClientId(1);
    let window = registry.create(source, 0);
    registry.add_pane(window, ServerPaneId(1));
    let moved = registry
        .split_off(source, &[ServerPaneId(1)], String::new(), 0)
        .unwrap();
    let now = Instant::now();
    let mut moving = Moving::default();
    moving.0.insert(moved, now + TRANSIT_GRACE);
    registry.attach(moved, ClientId(2), 0).unwrap();
    assert_eq!(moving.shown(&registry, now), 0);
    assert_eq!(moving.timeout(now), None);
}
