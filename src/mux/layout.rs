//! The layout blob of a window, kept by the server with the window and given back
//! when a later window takes it back: the saved window of the session (tabs, split
//! trees and ratios, active tab and panes, custom titles, zoom, window size and place)
//! and, for each pane, what is needed to show it again (its server pane, the token of
//! its block signals, its folded blocks, its `ssh` connections). The server only reads it
//! to describe a detached window to `graphene ctl`.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::mux::protocol::ServerPaneId;
use crate::state::history::Fingerprint;
use crate::state::session::{
    NodeSnapshot, SESSION_VERSION, TabSnapshot, WindowKind, WindowSnapshot,
};
use crate::state::window_state::WindowState;
use crate::timeline::private::PrivateSpan;
use crate::timeline::ssh::Link;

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
    /// The `ssh` connections announced in the pane.
    pub links: Vec<Link>,
    /// The stretches of the output run in private mode, the last one open while the
    /// mode is on: their commands are never recorded, replayed or not.
    pub private: Vec<PrivateSpan>,
    /// The history fingerprints of the output a reopened pane got back: it is not in
    /// the journal of the pane, so the window taking it back reads it again.
    pub restored: Vec<Fingerprint>,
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
                color: None,
                icon: None,
                group: None,
                tree: NodeSnapshot::Pane {
                    cwd: None,
                    font_offset: 0.0,
                    profile: None,
                    private: false,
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
            groups: Vec::new(),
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
mod tests;
