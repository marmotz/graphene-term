use super::*;

fn detached(layout: &str, panes: &[u64]) -> DetachedWindow {
    DetachedWindow {
        id: ServerWindowId(3),
        detached_at_ms: 0,
        layout: layout.to_owned(),
        panes: panes.iter().map(|&pane| ServerPaneId(pane)).collect(),
    }
}

fn state() -> WindowState {
    WindowState {
        width: 640,
        height: 480,
        maximized: false,
    }
}

#[test]
fn a_pane_that_ended_is_left_out_of_the_window_taken_back() {
    let attaching = Attaching::new(detached("", &[4, 7]), state(), false);
    let mut ended = attaching;
    ended.running = vec![ServerPaneId(7)];
    assert!(ended.pane(0).is_none());
    assert_eq!(ended.pane(1).map(|pane| pane.pane), Some(ServerPaneId(7)));
    assert!(ended.pane(2).is_none());
}

#[test]
fn the_layout_is_sent_when_it_changed_at_most_every_interval() {
    let mut sync = LayoutSync::default();
    let start = Instant::now();
    assert!(sync.due(start));
    assert_eq!(sync.changed("a".into()).as_deref(), Some("a"));
    assert!(!sync.due(start + LAYOUT_SYNC_INTERVAL / 2));
    assert!(sync.due(start + LAYOUT_SYNC_INTERVAL));
    assert_eq!(sync.changed("a".into()), None);
    assert_eq!(sync.changed("b".into()).as_deref(), Some("b"));
}

#[test]
fn the_window_of_a_dragged_tab_is_told_its_size_and_to_follow_the_cursor() {
    let args = |follow| attached_window_args(crate::mux::protocol::WindowId(4), follow);
    assert_eq!(args(None), ["--attach", "4"]);
    assert_eq!(
        args(Some((800, 600))),
        ["--attach", "4", "--follow-pointer", "800x600"]
    );
}
