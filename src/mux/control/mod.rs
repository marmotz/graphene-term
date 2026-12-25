//! Remote control: `graphene ctl` drives the windows of the user from a shell or a
//! script, through the multiplexing [`server`](super::server), the only process that
//! knows every window.
//!
//! - This module: what travels between the command, the server and the windows
//!   ([`Request`], [`Reply`]), and the state shown to the user ([`Snapshot`]).
//! - [`cli`]: the arguments of `graphene ctl`, and what it prints.
//! - [`client`]: the connection of the command to the server.
//! - [`target`]: which windows, tabs and panes a [`Target`] designates.
//!
//! The server side is `mux::server::control`, the window side `app::control`. These
//! messages are internal: only the command line is documented for the users.

pub mod cli;
pub mod client;
pub mod target;

use std::fmt;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::state::session::WindowKind;

/// Variable that tells the programs of a pane its UUID, set by the server. Empty in a
/// pane the window runs itself, which the server does not know: the window may have
/// inherited the variable of the pane it was started from.
pub const PANE_ID_VAR: &str = "GRAPHENE_PANE_ID";

/// What `graphene ctl` asks the server.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Request {
    /// Number echoed back with the answer.
    pub request: u64,
    pub action: Action,
    pub target: Target,
}

/// What to do. One that the receiver, of an older version, does not know reads as
/// [`Action::Unknown`], refused with [`ControlError::Unsupported`].
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Action {
    /// The state of the windows, answered by [`Reply::Windows`].
    List,
    /// Asked by the server to a window: its tabs and panes, answered by
    /// [`Reply::Described`].
    Describe,
    #[default]
    #[serde(other)]
    Unknown,
}

/// What an action applies to. The conditions add up; without any, the pane the command
/// was started from, else the active pane of the window that had the focus last.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Target {
    pub window: Option<Uuid>,
    pub tab: Option<Uuid>,
    pub pane: Option<Uuid>,
    pub filters: Vec<Filter>,
    /// The pane the command was started from ([`PANE_ID_VAR`]).
    pub current: Option<Uuid>,
}

impl Target {
    /// Whether the user designated something, rather than leaving the choice.
    pub fn is_explicit(&self) -> bool {
        self.window.is_some()
            || self.tab.is_some()
            || self.pane.is_some()
            || !self.filters.is_empty()
    }
}

/// One `--match` condition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "by", content = "value", rename_all = "kebab-case")]
pub enum Filter {
    /// Part of the title of the pane or of its tab.
    Title(String),
    /// Part of the directory of the pane.
    Cwd(String),
    /// Part of the command running in the pane.
    Cmd(String),
    Kind(Kind),
}

/// Kind of window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    #[default]
    Normal,
    /// The quick terminal.
    Quick,
}

impl From<WindowKind> for Kind {
    fn from(kind: WindowKind) -> Self {
        match kind {
            WindowKind::Normal => Self::Normal,
            WindowKind::Quick => Self::Quick,
        }
    }
}

/// The answer to an [`Action`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Reply {
    Windows(Snapshot),
    Described(WindowInfo),
}

/// Why an action was refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum ControlError {
    /// `window.remote_control` is `false`.
    Disabled,
    /// The receiver does not know the action, or does not take it from this sender.
    Unsupported,
    /// Nothing matches the target.
    NotFound,
    /// The pane the command was started from is not one of the server's any more.
    CurrentPaneGone,
    /// The action wants one target, and several match.
    Ambiguous { candidates: Vec<Candidate> },
}

/// One of the matches of an ambiguous target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Candidate {
    pub id: Uuid,
    pub title: String,
}

impl fmt::Display for ControlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Disabled => f.write_str(
                "remote control is disabled (window.remote_control = false in config.toml)",
            ),
            Self::Unsupported => f.write_str("the running Graphene does not support this action"),
            Self::NotFound => f.write_str("no window, tab or pane matches"),
            Self::CurrentPaneGone => write!(
                f,
                "the pane of this shell ({PANE_ID_VAR}) is gone; choose one with --pane or --match"
            ),
            Self::Ambiguous { candidates } => {
                f.write_str("several targets match, choose one of them:")?;
                for candidate in candidates {
                    write!(
                        f,
                        "\n  {}  {}",
                        candidate.id,
                        cli::printable(&candidate.title)
                    )?;
                }
                Ok(())
            }
        }
    }
}

/// The windows of the server, attached or not.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Snapshot {
    pub windows: Vec<WindowInfo>,
}

/// The state of one window. The names of the fields are those of `--json`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowInfo {
    pub id: Uuid,
    pub kind: Kind,
    /// The title of its active tab.
    pub title: String,
    /// `false` for a window kept in the background without being shown.
    pub attached: bool,
    pub focused: bool,
    /// When it last had the focus, in milliseconds since the Unix epoch.
    pub focused_at_ms: Option<u64>,
    /// `false` for a window of a version older than the remote control: its tabs are
    /// not known.
    pub controllable: bool,
    /// `false` for a window that did not answer in time: its tabs are not known.
    pub responding: bool,
    pub tabs: Vec<TabInfo>,
}

impl WindowInfo {
    /// Titles the window after its active tab.
    pub fn title_from_tabs(&mut self) {
        self.title = self
            .tabs
            .iter()
            .find(|tab| tab.active)
            .map(|tab| tab.title.clone())
            .unwrap_or_default();
    }
}

/// The state of one tab.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TabInfo {
    pub id: Uuid,
    pub title: String,
    /// The tab shown by its window.
    pub active: bool,
    pub panes: Vec<PaneInfo>,
}

/// The state of one pane.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PaneInfo {
    pub id: Uuid,
    pub title: String,
    pub cwd: Option<String>,
    /// The command line running in the shell when its integration tells, else the name
    /// of the program in the foreground; `None` at the prompt.
    pub command: Option<String>,
    /// The pane of its tab with the focus.
    pub active: bool,
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn pane(id: u128, title: &str, cwd: &str, command: Option<&str>) -> PaneInfo {
        PaneInfo {
            id: Uuid::from_u128(id),
            title: title.to_owned(),
            cwd: Some(cwd.to_owned()),
            command: command.map(str::to_owned),
            active: false,
        }
    }

    /// A tab whose pane of rank `active` has the focus.
    pub fn tab(id: u128, title: &str, active: usize, mut panes: Vec<PaneInfo>) -> TabInfo {
        panes[active].active = true;
        TabInfo {
            id: Uuid::from_u128(id),
            title: title.to_owned(),
            active: false,
            panes,
        }
    }

    /// An attached window whose first tab is shown.
    pub fn window(id: u128, focused_at_ms: Option<u64>, mut tabs: Vec<TabInfo>) -> WindowInfo {
        tabs[0].active = true;
        let mut window = WindowInfo {
            id: Uuid::from_u128(id),
            attached: true,
            focused_at_ms,
            controllable: true,
            responding: true,
            tabs,
            ..WindowInfo::default()
        };
        window.title_from_tabs();
        window
    }

    #[test]
    fn an_action_of_a_newer_version_reads_as_unknown() {
        let request: Request =
            serde_json::from_str(r#"{"request":3,"action":{"type":"fly","speed":2}}"#).unwrap();
        assert_eq!(request.request, 3);
        assert_eq!(request.action, Action::Unknown);
        assert!(!request.target.is_explicit());
    }

    #[test]
    fn an_ambiguous_target_lists_its_candidates() {
        let error = ControlError::Ambiguous {
            candidates: vec![Candidate {
                id: Uuid::from_u128(1),
                title: "vim\x1b[31m".into(),
            }],
        };
        let text = error.to_string();
        assert!(text.contains("00000000-0000-0000-0000-000000000001  vim"));
        assert!(!text.contains('\x1b'));
    }
}
