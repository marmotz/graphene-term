use super::*;
use crate::timeline::private::PrivateSpan;
use crate::workspace::tree::Axis;

fn state() -> WindowState {
    WindowState {
        width: 800,
        height: 600,
        maximized: false,
    }
}

fn layout() -> Layout {
    let pane = |cwd: &str| NodeSnapshot::Pane {
        cwd: Some(cwd.into()),
        font_offset: 0.0,
        profile: None,
        private: false,
    };
    let window = WindowSnapshot {
        version: SESSION_VERSION,
        kind: WindowKind::Normal,
        window: state(),
        placement: None,
        tabs: vec![TabSnapshot {
            id: Uuid::from_u128(1),
            title: Some("build".into()),
            color: None,
            icon: None,
            group: None,
            tree: NodeSnapshot::Split {
                axis: Axis::Horizontal,
                ratio: 0.3,
                first: Box::new(pane("/a")),
                second: Box::new(pane("/b")),
            },
            active: 1,
            zoomed: false,
        }],
        groups: Vec::new(),
        active_tab: 0,
        closed_at: None,
    };
    Layout::new(
        window,
        vec![
            Some(PaneLayout {
                pane: ServerPaneId(3),
                token: "0123456789abcdef0123456789abcdef".into(),
                shell_name: Some("zsh".into()),
                folded: vec![120, 4096],
                bookmarks: vec![BookmarkLayout {
                    opened: 120,
                    name: Some("build".to_owned()),
                }],
                editor: Some("vim".into()),
                tmux_control: true,
                links: Vec::new(),
                private: vec![PrivateSpan { from: 40, to: None }],
                restored: Vec::new(),
                tmux_font_offset: 1.5,
            }),
            None,
        ],
    )
}

#[test]
fn a_layout_comes_back_from_its_blob() {
    // With its restored output and its ssh connections.
    let link: Link = serde_json::from_str(
        r#"{"id":1,"token":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","parent":null,
            "host":"me@prod","home":"/home/me","closed":false}"#,
    )
    .unwrap();
    let mut layout = layout();
    let pane = layout.panes[0].as_mut().unwrap();
    pane.restored = vec![Fingerprint([1; 32]), Fingerprint([255; 32])];
    pane.links = vec![link];
    // The token of a connection stays out of the logs.
    assert!(!format!("{:?}", pane.links).contains("aaaa"));
    assert_eq!(Layout::from_blob(&layout.to_blob()), Some(layout));
}

#[test]
fn a_pane_layout_of_an_older_version_is_still_read() {
    let pane: PaneLayout = serde_json::from_str(r#"{"token":"t","folded":[1]}"#).unwrap();
    assert!(pane.bookmarks.is_empty());
    assert_eq!(pane.editor, None);
    assert!(!pane.tmux_control && pane.tmux_font_offset == 0.0);
    assert_eq!(pane.folded, [1]);
    assert!(pane.links.is_empty());
    assert!(pane.private.is_empty());
    assert!(pane.restored.is_empty());
}

#[test]
fn an_empty_corrupt_or_other_version_blob_is_not_used() {
    assert_eq!(Layout::from_blob(""), None);
    assert_eq!(Layout::from_blob("{\"tabs\":1}"), None);
    let mut other = layout();
    other.version = LAYOUT_VERSION + 1;
    assert_eq!(Layout::from_blob(&other.to_blob()), None);
}

#[test]
fn a_window_without_layout_shows_each_pane_in_a_tab() {
    let panes = [ServerPaneId(4), ServerPaneId(9)];
    let layout = Layout::of_detached("", &panes, state());
    assert_eq!(layout.window.tabs.len(), 2);
    assert_eq!(layout.window.window, state());
    let kept: Vec<_> = layout
        .panes
        .iter()
        .map(|pane| pane.as_ref().map(|pane| pane.pane))
        .collect();
    assert_eq!(kept, [Some(ServerPaneId(4)), Some(ServerPaneId(9))]);
    assert_eq!(
        Layout::of_detached(&self::layout().to_blob(), &panes, state()),
        self::layout()
    );
}
