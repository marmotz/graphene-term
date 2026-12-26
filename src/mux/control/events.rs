//! What `graphene ctl watch` tells: the [`Event`]s of the windows, and how the tabs, the
//! panes and the focus of a window that changed make some ([`changes`]).
//!
//! Each window, tab or pane opens once and closes once, whatever made it: the state is
//! compared rather than every way to change it reported. A window stands for what it
//! opens and closes with: its first tabs, and the last ones, are not told one by one.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::TabInfo;

/// Something that happened in a window. The names of the fields are those of `--json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    #[serde(flatten)]
    pub change: Change,
    /// Added by the server: a window does not know its own id.
    #[serde(default)]
    pub window: Uuid,
}

/// What happened. One that the receiver, of an older version, does not know reads as
/// [`Change::Unknown`], told to nobody.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Change {
    /// A new window, or a detached one opened again.
    WindowOpened,
    /// The window closed, its programs kept in the background.
    WindowDetached,
    WindowClosed,
    TabOpened {
        tab: Uuid,
    },
    TabClosed {
        tab: Uuid,
    },
    PaneOpened {
        tab: Uuid,
        pane: Uuid,
    },
    PaneClosed {
        tab: Uuid,
        pane: Uuid,
    },
    /// The program of the pane ended by itself. The pane closes next, unless it stays to
    /// show how it ended (`-E`).
    PaneExited {
        pane: Uuid,
        /// `None` when a signal ended it.
        exit_code: Option<i32>,
    },
    /// A command run through the shell integration ended.
    CommandFinished {
        tab: Uuid,
        pane: Uuid,
        /// Empty when the shell did not tell.
        command: String,
        /// `None` when the shell did not tell.
        exit_code: Option<i32>,
        duration_ms: u64,
    },
    /// The keyboard focus came to this pane, from another one or from another window.
    FocusChanged {
        tab: Uuid,
        pane: Uuid,
    },
    #[serde(other)]
    Unknown,
}

impl Change {
    /// `None` for one of a newer version.
    pub fn kind(&self) -> Option<EventKind> {
        Some(match self {
            Self::WindowOpened => EventKind::WindowOpened,
            Self::WindowDetached => EventKind::WindowDetached,
            Self::WindowClosed => EventKind::WindowClosed,
            Self::TabOpened { .. } => EventKind::TabOpened,
            Self::TabClosed { .. } => EventKind::TabClosed,
            Self::PaneOpened { .. } => EventKind::PaneOpened,
            Self::PaneClosed { .. } => EventKind::PaneClosed,
            Self::PaneExited { .. } => EventKind::PaneExited,
            Self::CommandFinished { .. } => EventKind::CommandFinished,
            Self::FocusChanged { .. } => EventKind::FocusChanged,
            Self::Unknown => return None,
        })
    }

    /// Whether it is for the window to tell: the server sees the others itself.
    pub fn is_of_window(&self) -> bool {
        match self {
            Self::TabOpened { .. }
            | Self::TabClosed { .. }
            | Self::PaneOpened { .. }
            | Self::PaneClosed { .. }
            | Self::CommandFinished { .. }
            | Self::FocusChanged { .. } => true,
            Self::WindowOpened
            | Self::WindowDetached
            | Self::WindowClosed
            | Self::PaneExited { .. }
            | Self::Unknown => false,
        }
    }
}

/// The type of an [`Event`], as `--event` takes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EventKind {
    WindowOpened,
    WindowDetached,
    WindowClosed,
    TabOpened,
    TabClosed,
    PaneOpened,
    PaneClosed,
    PaneExited,
    CommandFinished,
    FocusChanged,
}

impl EventKind {
    pub const ALL: [Self; 10] = [
        Self::WindowOpened,
        Self::WindowDetached,
        Self::WindowClosed,
        Self::TabOpened,
        Self::TabClosed,
        Self::PaneOpened,
        Self::PaneClosed,
        Self::PaneExited,
        Self::CommandFinished,
        Self::FocusChanged,
    ];

    /// Its name on the command line, the one of its events in JSON.
    pub fn name(self) -> &'static str {
        match self {
            Self::WindowOpened => "window-opened",
            Self::WindowDetached => "window-detached",
            Self::WindowClosed => "window-closed",
            Self::TabOpened => "tab-opened",
            Self::TabClosed => "tab-closed",
            Self::PaneOpened => "pane-opened",
            Self::PaneClosed => "pane-closed",
            Self::PaneExited => "pane-exited",
            Self::CommandFinished => "command-finished",
            Self::FocusChanged => "focus-changed",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

/// What the events of a window are drawn from: the ids of its tabs, each with its panes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Shape {
    pub tabs: Vec<(Uuid, Vec<Uuid>)>,
    /// The tab and the pane that have the keyboard focus, `None` while the window does
    /// not have it.
    pub focus: Option<(Uuid, Uuid)>,
}

impl Shape {
    /// The shape of a detached window, described as `tabs`.
    pub fn detached(tabs: &[TabInfo]) -> Self {
        let panes = |tab: &TabInfo| tab.panes.iter().map(|pane| pane.id).collect();
        Self {
            tabs: tabs.iter().map(|tab| (tab.id, panes(tab))).collect(),
            focus: None,
        }
    }

    fn has_tab(&self, tab: Uuid) -> bool {
        self.tabs.iter().any(|(id, _)| *id == tab)
    }

    /// Every pane, after its tab.
    fn panes(&self) -> impl Iterator<Item = (Uuid, Uuid)> {
        self.tabs
            .iter()
            .flat_map(|(tab, panes)| panes.iter().map(move |pane| (*tab, *pane)))
    }

    fn has_pane(&self, pane: Uuid) -> bool {
        self.panes().any(|(_, id)| id == pane)
    }
}

/// What happened in a window that went from `before` to `after`. A pane moved to another
/// tab neither opened nor closed.
pub fn changes(before: &Shape, after: &Shape) -> Vec<Change> {
    if before == after {
        return Vec::new();
    }
    let mut changes = Vec::new();
    changes.extend(
        before
            .panes()
            .filter(|(_, pane)| !after.has_pane(*pane))
            .map(|(tab, pane)| Change::PaneClosed { tab, pane }),
    );
    let tabs = |from: &Shape, to: &Shape| -> Vec<Uuid> {
        from.tabs
            .iter()
            .map(|(tab, _)| *tab)
            .filter(|tab| !to.has_tab(*tab))
            .collect()
    };
    changes.extend(
        tabs(before, after)
            .into_iter()
            .map(|tab| Change::TabClosed { tab }),
    );
    changes.extend(
        tabs(after, before)
            .into_iter()
            .map(|tab| Change::TabOpened { tab }),
    );
    changes.extend(
        after
            .panes()
            .filter(|(_, pane)| !before.has_pane(*pane))
            .map(|(tab, pane)| Change::PaneOpened { tab, pane }),
    );
    // The same pane moved to another tab keeps the focus.
    if let Some((tab, pane)) = after.focus
        && before.focus.map(|(_, pane)| pane) != Some(pane)
    {
        changes.push(Change::FocusChanged { tab, pane });
    }
    changes
}

#[cfg(test)]
mod tests;
