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
mod tests {
    use super::*;

    fn id(id: u128) -> Uuid {
        Uuid::from_u128(id)
    }

    fn shape(tabs: &[(u128, &[u128])], focus: Option<(u128, u128)>) -> Shape {
        Shape {
            tabs: tabs
                .iter()
                .map(|(tab, panes)| (id(*tab), panes.iter().map(|pane| id(*pane)).collect()))
                .collect(),
            focus: focus.map(|(tab, pane)| (id(tab), id(pane))),
        }
    }

    #[test]
    fn a_new_tab_opens_with_its_pane_and_closes_after_it() {
        let one = shape(&[(1, &[11])], Some((1, 11)));
        let two = shape(&[(1, &[11]), (2, &[21])], Some((2, 21)));
        assert_eq!(
            changes(&one, &two),
            [
                Change::TabOpened { tab: id(2) },
                Change::PaneOpened {
                    tab: id(2),
                    pane: id(21)
                },
                Change::FocusChanged {
                    tab: id(2),
                    pane: id(21)
                },
            ]
        );
        assert_eq!(
            changes(&two, &one),
            [
                Change::PaneClosed {
                    tab: id(2),
                    pane: id(21)
                },
                Change::TabClosed { tab: id(2) },
                Change::FocusChanged {
                    tab: id(1),
                    pane: id(11)
                },
            ]
        );
        assert_eq!(changes(&two, &two), []);
    }

    #[test]
    fn a_pane_moved_to_a_new_tab_only_opens_the_tab() {
        let split = shape(&[(1, &[11, 12])], Some((1, 12)));
        let moved = shape(&[(1, &[11]), (2, &[12])], Some((2, 12)));
        assert_eq!(
            changes(&split, &moved),
            [Change::TabOpened { tab: id(2) }],
            "neither the pane nor the focus changed"
        );
        assert_eq!(changes(&moved, &split), [Change::TabClosed { tab: id(2) }]);
    }

    #[test]
    fn the_focus_is_told_when_it_comes_not_when_it_leaves() {
        let away = shape(&[(1, &[11])], None);
        let here = shape(&[(1, &[11])], Some((1, 11)));
        assert_eq!(changes(&here, &away), []);
        assert_eq!(
            changes(&away, &here),
            [Change::FocusChanged {
                tab: id(1),
                pane: id(11)
            }]
        );
        // The active pane of a window without the focus has not got it either.
        assert_eq!(changes(&away, &shape(&[(1, &[11])], None)), []);
    }

    #[test]
    fn the_events_have_the_names_of_the_command_line_in_json() {
        for kind in EventKind::ALL {
            assert_eq!(EventKind::parse(kind.name()), Some(kind));
            assert_eq!(serde_json::to_value(kind).unwrap(), kind.name());
        }
        assert_eq!(EventKind::parse("tab"), None);
        let changes = [
            Change::WindowOpened,
            Change::WindowDetached,
            Change::WindowClosed,
            Change::TabOpened { tab: id(1) },
            Change::TabClosed { tab: id(1) },
            Change::PaneOpened {
                tab: id(1),
                pane: id(2),
            },
            Change::PaneClosed {
                tab: id(1),
                pane: id(2),
            },
            Change::PaneExited {
                pane: id(2),
                exit_code: Some(3),
            },
            Change::CommandFinished {
                tab: id(1),
                pane: id(2),
                command: "make".into(),
                exit_code: None,
                duration_ms: 1500,
            },
            Change::FocusChanged {
                tab: id(1),
                pane: id(2),
            },
        ];
        assert_eq!(changes.len(), EventKind::ALL.len());
        for (change, kind) in changes.into_iter().zip(EventKind::ALL) {
            assert_eq!(change.kind(), Some(kind));
            let event = Event {
                change,
                window: id(9),
            };
            let json = serde_json::to_value(&event).unwrap();
            assert_eq!(json["type"], kind.name());
            assert_eq!(json["window"], id(9).to_string());
            assert_eq!(serde_json::from_value::<Event>(json).unwrap(), event);
        }
    }

    #[test]
    fn an_event_of_a_newer_version_is_read_and_told_to_nobody() {
        let event: Event =
            serde_json::from_str(r#"{ "type": "pane-moved", "pane": "x" }"#).unwrap();
        assert_eq!(event.change, Change::Unknown);
        assert_eq!(event.change.kind(), None);
        assert!(!event.change.is_of_window());
    }
}
