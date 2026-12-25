//! The layout blob of a window, kept by the server with the window and given back
//! when a later window takes it back: the saved window of the session (tabs, split
//! trees and ratios, active tab and panes, custom titles, zoom, window size and place)
//! and, for each pane, what is needed to show it again (its server pane, the token of
//! its block signals, its folded blocks). The server only reads it to describe a detached
//! window to `graphene ctl`.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::mux::protocol::ServerPaneId;
use crate::state::session::{
    NodeSnapshot, SESSION_VERSION, TabSnapshot, WindowKind, WindowSnapshot,
};
use crate::state::window_state::WindowState;

/// Version of the blob written; a blob of another version is not used.
pub const LAYOUT_VERSION: u32 = 1;

/// What a window keeps of one of its panes to take it back.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PaneLayout {
    pub pane: ServerPaneId,
    /// Session token of the block signals of its shell.
    pub token: String,
    /// Name of the program the pane started, for the title.
    pub shell_name: Option<String>,
    /// Offsets of the blocks folded (see [`crate::timeline::Block::opened`]).
    pub folded: Vec<u64>,
    /// The blocks with a bookmark.
    pub bookmarks: Vec<BookmarkLayout>,
    /// Name of the editor the pane was started on, closing it then asking first.
    pub editor: Option<String>,
    /// `tmux -CC` runs in the pane, which controls its session.
    pub tmux_control: bool,
    /// Font size of the panes of that session, in points from the configured one.
    pub tmux_font_offset: f32,
}

/// A bookmarked block of a pane.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct BookmarkLayout {
    /// Offset the block opened at (see [`crate::timeline::Block::opened`]).
    pub opened: u64,
    pub name: Option<String>,
}

/// The layout blob.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    /// [`LAYOUT_VERSION`].
    pub version: u32,
    pub window: WindowSnapshot,
    /// One entry per leaf of the tabs of `window`, tab after tab, each tree depth
    /// first; `None` for a pane running in the window itself.
    pub panes: Vec<Option<PaneLayout>>,
}

impl Layout {
    pub fn new(window: WindowSnapshot, panes: Vec<Option<PaneLayout>>) -> Self {
        Self {
            version: LAYOUT_VERSION,
            window,
            panes,
        }
    }

    #[expect(
        clippy::expect_used,
        reason = "a layout only holds types that serialize to JSON"
    )]
    pub fn to_blob(&self) -> String {
        serde_json::to_string(self).expect("the layout serializes")
    }

    /// The layout of the blob `blob`, `None` when it is empty (the window detached
    /// before it wrote one), of another version, or corrupt.
    pub fn from_blob(blob: &str) -> Option<Self> {
        if blob.is_empty() {
            return None;
        }
        match serde_json::from_str::<Self>(blob) {
            Ok(layout) if layout.version == LAYOUT_VERSION => Some(layout),
            Ok(layout) => {
                log::warn!("ignoring a window layout of version {}", layout.version);
                None
            }
            Err(error) => {
                log::warn!("ignoring a corrupt window layout: {error}");
                None
            }
        }
    }

    /// The layout of a window known only by its `panes`: a tab for each, in a window
    /// of `state`. Their blocks are not found again, the token being lost.
    pub fn fallback(panes: &[ServerPaneId], state: WindowState) -> Self {
        let tabs = panes
            .iter()
            .map(|_| TabSnapshot {
                id: Uuid::now_v7(),
                title: None,
                tree: NodeSnapshot::Pane {
                    cwd: None,
                    font_offset: 0.0,
                    profile: None,
                },
                active: 0,
                zoomed: false,
            })
            .collect();
        let window = WindowSnapshot {
            version: SESSION_VERSION,
            kind: WindowKind::Normal,
            window: state,
            placement: None,
            tabs,
            active_tab: 0,
            closed_at: None,
        };
        let panes = panes
            .iter()
            .map(|&pane| {
                Some(PaneLayout {
                    pane,
                    ..PaneLayout::default()
                })
            })
            .collect();
        Self::new(window, panes)
    }

    /// The layout of a detached window: its blob, else [`Layout::fallback`].
    pub fn of_detached(blob: &str, panes: &[ServerPaneId], state: WindowState) -> Self {
        Self::from_blob(blob).unwrap_or_else(|| Self::fallback(panes, state))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        };
        let window = WindowSnapshot {
            version: SESSION_VERSION,
            kind: WindowKind::Normal,
            window: state(),
            placement: None,
            tabs: vec![TabSnapshot {
                id: Uuid::from_u128(1),
                title: Some("build".into()),
                tree: NodeSnapshot::Split {
                    axis: Axis::Horizontal,
                    ratio: 0.3,
                    first: Box::new(pane("/a")),
                    second: Box::new(pane("/b")),
                },
                active: 1,
                zoomed: false,
            }],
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
                    tmux_font_offset: 1.5,
                }),
                None,
            ],
        )
    }

    #[test]
    fn a_layout_comes_back_from_its_blob() {
        let layout = layout();
        assert_eq!(Layout::from_blob(&layout.to_blob()), Some(layout));
    }

    #[test]
    fn a_pane_layout_of_an_older_version_is_still_read() {
        let pane: PaneLayout = serde_json::from_str(r#"{"token":"t","folded":[1]}"#).unwrap();
        assert!(pane.bookmarks.is_empty());
        assert_eq!(pane.editor, None);
        assert!(!pane.tmux_control && pane.tmux_font_offset == 0.0);
        assert_eq!(pane.folded, [1]);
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
}
