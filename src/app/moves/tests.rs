use std::path::PathBuf;

use super::*;
use crate::mux::protocol::ServerPaneId;
use crate::state::session::{NodeSnapshot, Placement, SESSION_VERSION, TabSnapshot};
use crate::state::window_state::WindowState;
use crate::theme::tab_color::{NamedTabColor, TabColor};
use crate::workspace::groups::TabGroup;
use uuid::Uuid;

fn facts() -> TabFacts {
    TabFacts {
        quick: false,
        server_moves: true,
        tmux: false,
        on_server: true,
    }
}

#[test]
fn only_a_tab_of_the_server_can_leave_its_window() {
    assert!(facts().can_leave());
    for stays in [
        TabFacts {
            quick: true,
            ..facts()
        },
        TabFacts {
            server_moves: false,
            ..facts()
        },
        TabFacts {
            tmux: true,
            ..facts()
        },
        TabFacts {
            on_server: false,
            ..facts()
        },
    ] {
        assert!(!stays.can_leave(), "{stays:?}");
    }
}

fn tab(title: &str) -> TabSnapshot {
    TabSnapshot {
        id: Default::default(),
        tree: NodeSnapshot::Pane {
            cwd: Some(PathBuf::from("/")),
            font_offset: 0.0,
            profile: None,
            private: false,
        },
        active: 0,
        zoomed: false,
        title: Some(title.into()),
        color: None,
        icon: None,
        group: None,
    }
}

fn window() -> WindowSnapshot {
    WindowSnapshot {
        version: SESSION_VERSION,
        kind: WindowKind::Normal,
        window: WindowState {
            width: 640,
            height: 480,
            maximized: false,
        },
        placement: Some(Placement {
            x: 1,
            y: 2,
            monitor: None,
        }),
        tabs: vec![tab("a"), tab("b"), tab("c")],
        groups: Vec::new(),
        active_tab: 2,
        closed_at: None,
    }
}

#[test]
fn the_moved_layout_holds_the_tab_alone_and_no_position() {
    let layout = one_tab_layout(window(), 1, vec![None]).unwrap();
    assert_eq!(layout.window.tabs, [tab("b")]);
    assert_eq!(layout.window.active_tab, 0);
    assert_eq!(layout.window.placement, None);
    assert_eq!(layout.panes, [None]);
    assert!(one_tab_layout(window(), 3, Vec::new()).is_none());
}

#[test]
fn the_moved_tab_takes_its_group_and_no_other() {
    let group = |id, name: &str| TabGroup {
        id: Uuid::from_u128(id),
        name: name.to_owned(),
        color: TabColor::Named(NamedTabColor::Red),
        collapsed: false,
    };
    let mut window = window();
    window.groups = vec![group(1, "a"), group(2, "b")];
    window.tabs[1].group = Some(Uuid::from_u128(2));
    let layout = one_tab_layout(window, 1, vec![None]).unwrap();
    assert_eq!(layout.window.groups, [group(2, "b")]);
}

#[test]
fn the_moved_panes_are_let_go_and_leave_the_others() {
    let mut workspace = Workspace::<ServerPaneId>::new();
    let kept = workspace.allocate_id();
    workspace.new_tab(kept, ServerPaneId(1));
    let moved = workspace.allocate_id();
    workspace.new_tab(moved, ServerPaneId(2));
    let mut let_go = Vec::new();
    assert!(remove_moved(&mut workspace, &[moved], |pane| {
        let_go.push(*pane);
    }));
    assert_eq!(let_go, [ServerPaneId(2)]);
    assert_eq!(workspace.tabs().len(), 1);
    assert_eq!(workspace.active_pane_id(), Some(kept));
    // Without the last tab, the window has nothing left.
    assert!(!remove_moved(&mut workspace, &[kept], |_| {}));
}
