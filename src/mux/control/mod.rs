//! Remote control: `graphene ctl` drives the windows of the user from a shell or a
//! script, through the multiplexing [`server`](super::server), the only process that
//! knows every window.
//!
//! - This module: what travels between the command, the server and the windows
//!   ([`Request`], [`Reply`]), and the state shown to the user ([`Snapshot`]).
//! - [`cli`]: the arguments of `graphene ctl`, and what it prints.
//! - [`client`]: the connection of the command to the server.
//! - [`target`]: which windows, tabs and panes a [`Target`] designates.
//! - [`text`]: what [`Action::GetText`] reads in a pane.
//! - [`named`]: the profiles and layouts an action names, checked before it opens anything.
//! - [`typing`]: what is written to a pane to type a text or press keys.
//! - [`events`]: what [`Action::Watch`] tells.
//! - [`headless`]: a detached pane replayed without a window, to read it or type in it.
//!
//! The server side is `mux::server::control`, the window side `app::control`. These
//! messages are internal: only the command line is documented for the users.

pub mod cli;
pub mod client;
pub mod events;
pub mod headless;
pub mod named;
pub mod target;
pub mod text;
pub mod typing;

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
    /// Opens a window, answered by [`Reply::Open`] then [`Reply::Created`].
    NewWindow {
        /// The title given to its tab, as if the user renamed it.
        #[serde(default)]
        title: Option<String>,
        /// The layout it opens, instead of a single pane.
        #[serde(default)]
        layout: Option<String>,
        #[serde(default)]
        launch: PaneLaunch,
    },
    /// Opens a tab in a window, answered by [`Reply::Created`]; by
    /// [`Reply::Open`] first when there is no window to open it in.
    NewTab {
        /// The title given to the tab, as if the user renamed it.
        #[serde(default)]
        title: Option<String>,
        #[serde(default)]
        launch: PaneLaunch,
    },
    /// Opens the tabs of the layout `name` in a window, answered as [`Action::NewTab`].
    OpenLayout {
        #[serde(default)]
        name: String,
    },
    /// Splits a pane, answered by [`Reply::Created`].
    Split {
        #[serde(default)]
        side: SplitSide,
        #[serde(default)]
        share: Share,
        #[serde(default)]
        launch: PaneLaunch,
    },
    /// Closes a pane, a tab or a window without asking, answered by [`Reply::Done`].
    Close,
    /// Gives the focus to a pane, a tab or a window, answered by [`Reply::Focused`].
    Focus,
    /// Types `text` in a pane, answered by [`Reply::Done`].
    SendText {
        #[serde(default)]
        text: String,
    },
    /// Presses `keys`, written as in the shortcuts of the configuration, in a pane;
    /// answered by [`Reply::Done`].
    SendKey {
        #[serde(default)]
        keys: Vec<String>,
    },
    /// Reads the text of a pane, answered by [`Reply::Text`], or by [`Reply::Block`] for
    /// a block.
    GetText {
        #[serde(default)]
        range: TextRange,
        /// Keeps the colors and attributes, as ANSI sequences.
        #[serde(default)]
        ansi: bool,
    },
    /// Opens a detached window again, answered by [`Reply::Attach`] then
    /// [`Reply::Done`]; at once by the latter for a window already open. Shows the quick
    /// terminal, answered by [`Reply::StartQuick`] when it does not run.
    Show,
    /// Hides the quick terminal, answered by [`Reply::Done`].
    Hide,
    /// Tells what happens in the windows, answered by [`Reply::Done`] then by one
    /// [`ControlEvent`](crate::mux::protocol::ServerMessage::ControlEvent) for each event
    /// until the connection closes, or an error.
    Watch {
        /// The types of the events to tell, all of them when empty.
        #[serde(default)]
        events: Vec<events::EventKind>,
    },
    #[default]
    #[serde(other)]
    Unknown,
}

/// The part of a pane [`Action::GetText`] reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum TextRange {
    /// As many rows as the screen has.
    #[default]
    Screen,
    History,
    /// A finished command block, 1 being the last one.
    Block {
        number: usize,
    },
}

/// What a new pane runs, and where; by default, as one opened from the window.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PaneLaunch {
    /// Its profile, else the default one.
    pub profile: Option<String>,
    /// An absolute directory.
    pub cwd: Option<String>,
    /// The program then its arguments, instead of the shell or of the one of the profile.
    pub command: Option<Vec<String>>,
}

/// What the window started by `graphene ctl` is told on its command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlLaunch {
    /// The token of [`Reply::Open`], which the window gives back when it is created.
    pub token: Uuid,
    pub start: WindowStart,
}

/// What a window started by `graphene ctl` opens with.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowStart {
    /// The title given to its tab.
    pub title: Option<String>,
    /// The layout that takes the place of its pane.
    pub layout: Option<String>,
    pub launch: PaneLaunch,
}

impl ControlLaunch {
    /// Internal option of `graphene` holding the token.
    pub const TOKEN_OPTION: &str = "--control-token";
    /// Internal option of `graphene` holding the [`WindowStart`], in JSON: a value that
    /// is never taken for another option, whatever the user wrote.
    pub const START_OPTION: &str = "--control-start";

    /// The arguments [`ControlLaunch::parse`] reads back.
    pub fn args(&self) -> Vec<std::ffi::OsString> {
        #[expect(
            clippy::expect_used,
            reason = "the start only holds types that serialize to JSON"
        )]
        let start = serde_json::to_string(&self.start).expect("the start serializes");
        vec![
            Self::TOKEN_OPTION.into(),
            self.token.to_string().into(),
            Self::START_OPTION.into(),
            start.into(),
        ]
    }

    /// Reads the values of [`Self::TOKEN_OPTION`] and [`Self::START_OPTION`].
    pub fn parse(token: &str, start: Option<&str>) -> Result<Self, String> {
        Ok(Self {
            token: Uuid::parse_str(token)
                .map_err(|_| format!("{} requires an id", Self::TOKEN_OPTION))?,
            start: start
                .map(serde_json::from_str)
                .transpose()
                .map_err(|error| format!("{}: {error}", Self::START_OPTION))?
                .unwrap_or_default(),
        })
    }
}

/// Where the new pane of a split goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SplitSide {
    #[default]
    Right,
    Down,
}

/// The part of the split pane its new pane takes, in thousandths.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Share(u16);

impl Default for Share {
    fn default() -> Self {
        Self(500)
    }
}

impl Share {
    /// Reads a number between 0 and 1, both excluded.
    pub fn parse(text: &str) -> Option<Self> {
        let thousandths = (text.parse::<f32>().ok()? * 1000.0).round();
        (1.0..=999.0)
            .contains(&thousandths)
            .then_some(Self(thousandths as u16))
    }

    pub fn ratio(self) -> f32 {
        f32::from(self.0) / 1000.0
    }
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

    /// Whether it designates the quick terminal, whichever it is, by its kind alone.
    pub fn is_quick_terminal(&self) -> bool {
        let by_kind = |filter: &Filter| *filter == Filter::Kind(Kind::Quick);
        self.window.is_none()
            && self.tab.is_none()
            && self.pane.is_none()
            && !self.filters.is_empty()
            && self.filters.iter().all(by_kind)
    }

    /// What the conditions designate, for an action that takes a pane, a tab or a
    /// window: the smallest of them. The filters read the panes, except the kind, which
    /// is the one of a window. A pane without any condition.
    pub fn level(&self) -> Level {
        let by_pane = self
            .filters
            .iter()
            .any(|filter| !matches!(filter, Filter::Kind(_)));
        if self.pane.is_some() || by_pane || !self.is_explicit() {
            Level::Pane
        } else if self.tab.is_some() {
            Level::Tab
        } else {
            Level::Window
        }
    }
}

/// What an action applies to, from the largest to the smallest: two matches in the same
/// window are one target for an action on a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Window,
    Tab,
    Pane,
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
    /// The command is to start a window with this token (see [`ControlLaunch`]); the
    /// final answer follows once that window opened.
    Open {
        token: Uuid,
    },
    /// The command is to start a window that takes back the detached window `window`;
    /// [`Reply::Done`] follows once it did.
    Attach {
        /// The internal id of the window, for `--attach`.
        window: u64,
        kind: Kind,
    },
    /// The command is to start the quick terminal, which does not run. Nothing follows:
    /// the command sees by itself when it listens.
    StartQuick,
    Created(Created),
    Focused(Focused),
    /// The text of the screen or of the history. The name of the field is the one of
    /// `--json`.
    Text {
        text: String,
    },
    Block(BlockText),
    /// The action was done, with nothing to tell.
    Done,
}

/// The ids of a new pane, of its tab and of its window. For a layout, those of the pane
/// and the tab it shows, then of all it opened. The names of the fields are those of
/// `--json`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Created {
    /// Added by the server: a window does not know its own id.
    pub window: Uuid,
    pub tab: Uuid,
    pub pane: Uuid,
    /// Every tab of the layout, in order; empty for anything else.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tabs: Vec<CreatedTab>,
}

/// The ids of a tab opened by a layout, and of its panes. The names of the fields are
/// those of `--json`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CreatedTab {
    pub tab: Uuid,
    pub panes: Vec<Uuid>,
}

/// How far a focus went. The name of the field is the one of `--json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Focused {
    /// `false` when the desktop may have left the window behind the others.
    pub raised: bool,
}

/// A finished command block. The names of the fields are those of `--json`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BlockText {
    /// `None` for an empty command line.
    pub command: Option<String>,
    pub output: String,
    pub status: BlockStatus,
    /// `None` when no command ran, or when the shell did not tell.
    pub exit_code: Option<i32>,
}

/// How the command of a block ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BlockStatus {
    Success,
    Failure,
    /// The shell did not tell.
    #[default]
    Unknown,
    /// The command line was given up before it ran.
    Cancelled,
    /// The command line was empty.
    Empty,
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
    /// The window did not answer in time. It may still do the action later.
    Timeout,
    /// The new window did not open in time. It may still open later.
    NotOpened,
    /// The window closed before it answered.
    WindowGone,
    /// The window is of a version older than the remote control.
    WindowTooOld,
    /// The window is kept in the background, where the action cannot be done.
    Detached,
    /// The window to hide is not the quick terminal.
    NotQuick,
    /// The quick terminal to hide does not run.
    NoQuick,
    /// Another quick terminal than the detached one to open again is running.
    QuickRunning,
    /// The pane is too small for the split.
    NoRoom,
    /// The program of the new pane could not be started.
    SpawnFailed,
    /// The directory of the new pane does not exist.
    NoDirectory { path: String },
    /// No profile has this name.
    UnknownProfile { name: String },
    /// No layout has this name.
    UnknownLayout { name: String },
    /// The file of the layout gives nothing to open.
    InvalidLayout { name: String, reason: String },
    /// The key is not one, or types nothing in the program of the pane.
    InvalidKey { key: String },
    /// The pane has only `count` finished command blocks.
    NoBlock { count: usize },
    /// The pane controls a tmux session, which would run what is typed as commands.
    TmuxControl,
    /// The text does not fit in a message.
    TextTooLong,
    /// The output of a detached pane could not be replayed.
    ReplayFailed,
    /// The output of a detached pane was not replayed in time.
    ReplayTimeout,
    /// The events were not read fast enough to be all told.
    EventsLost,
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
            Self::Timeout => {
                f.write_str("the window did not answer in time; it may still do the action")
            }
            Self::NotOpened => {
                f.write_str("the new window did not open in time; it may still open")
            }
            Self::WindowGone => f.write_str("the window closed before it answered"),
            Self::WindowTooOld => f.write_str(
                "the window runs a version of Graphene too old to be controlled; \
                 close it and open it again",
            ),
            Self::Detached => f.write_str(
                "the window is detached: open it again with 'show' to do this action in it",
            ),
            Self::NotQuick => f.write_str(
                "only the quick terminal can be hidden; choose it with --match kind:quick",
            ),
            Self::NoQuick => f.write_str("the quick terminal is not running"),
            Self::QuickRunning => {
                f.write_str("another quick terminal is running, and there is only one at a time")
            }
            Self::NoRoom => f.write_str("the pane is too small to be split this way"),
            Self::SpawnFailed => f.write_str("the program of the new pane cannot be started"),
            Self::NoDirectory { path } => {
                write!(f, "no such directory: {}", cli::printable(path))
            }
            Self::UnknownProfile { name } => {
                write!(f, "no profile is named '{}'", cli::printable(name))
            }
            Self::UnknownLayout { name } => {
                write!(f, "no layout is named '{}'", cli::printable(name))
            }
            Self::InvalidLayout { name, reason } => write!(
                f,
                "the layout '{}' cannot be opened: {}",
                cli::printable(name),
                cli::printable(reason)
            ),
            Self::InvalidKey { key } => {
                write!(f, "the key '{}' cannot be sent", cli::printable(key))
            }
            Self::NoBlock { count: 0 } => f.write_str(
                "the pane has no finished command block; they need the shell integration",
            ),
            Self::NoBlock { count: 1 } => {
                f.write_str("the pane has only one finished command block")
            }
            Self::NoBlock { count } => {
                write!(f, "the pane has only {count} finished command blocks")
            }
            Self::TmuxControl => f.write_str(
                "the pane controls a tmux session (tmux -CC), which would run what is typed as \
                 its commands; use 'tmux send-keys' instead",
            ),
            Self::TextTooLong => {
                f.write_str("the text is too long to be sent; read the screen or a block instead")
            }
            Self::ReplayFailed => f.write_str("the output of the detached pane cannot be read"),
            Self::ReplayTimeout => {
                f.write_str("the output of the detached pane took too long to read")
            }
            Self::EventsLost => f.write_str("the events were not read fast enough: some are lost"),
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
    /// `true` for a quick terminal that is running but not on the screen.
    pub hidden: bool,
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
    fn a_window_reads_back_what_it_is_started_with() {
        let launch = ControlLaunch {
            token: Uuid::from_u128(7),
            start: WindowStart {
                title: Some("-e".into()),
                layout: Some("my dev".into()),
                launch: PaneLaunch {
                    profile: Some("work".into()),
                    cwd: Some("/a b".into()),
                    command: Some(vec!["vim".into(), "--help".into()]),
                },
            },
        };
        let args: Vec<_> = launch
            .args()
            .into_iter()
            .map(|arg| arg.into_string().unwrap())
            .collect();
        assert_eq!(args[0], ControlLaunch::TOKEN_OPTION);
        assert_eq!(args[2], ControlLaunch::START_OPTION);
        assert_eq!(ControlLaunch::parse(&args[1], Some(&args[3])), Ok(launch));

        let bare = ControlLaunch::parse(&args[1], None).unwrap();
        assert_eq!(bare.start, WindowStart::default());
        assert!(ControlLaunch::parse("7", None).is_err());
        assert!(ControlLaunch::parse(&args[1], Some("vim")).is_err());
    }

    #[test]
    fn a_share_is_a_number_between_0_and_1() {
        assert_eq!(Share::parse("0.3").map(Share::ratio), Some(0.3));
        assert_eq!(Share::default().ratio(), 0.5);
        for text in ["0", "1", "1.5", "-0.2", "30%", "NaN", "inf", ""] {
            assert_eq!(Share::parse(text), None, "{text}");
        }
    }

    #[test]
    fn the_smallest_condition_tells_what_is_designated() {
        let id = Some(Uuid::from_u128(1));
        let target = |window, tab, pane, filters: &[Filter]| Target {
            window,
            tab,
            pane,
            filters: filters.to_vec(),
            current: id,
        };
        let quick = Filter::Kind(Kind::Quick);
        let title = Filter::Title("a".into());
        assert_eq!(target(None, None, None, &[]).level(), Level::Pane);
        assert_eq!(target(id, None, None, &[]).level(), Level::Window);
        assert_eq!(target(id, id, None, &[]).level(), Level::Tab);
        assert_eq!(target(id, id, id, &[]).level(), Level::Pane);
        let by_kind = target(None, None, None, std::slice::from_ref(&quick));
        assert_eq!(by_kind.level(), Level::Window);
        assert!(by_kind.is_quick_terminal());
        assert!(!target(None, None, None, &[]).is_quick_terminal());
        assert!(!target(id, None, None, std::slice::from_ref(&quick)).is_quick_terminal());
        let both = [quick.clone(), title.clone()];
        assert!(!target(None, None, None, &both).is_quick_terminal());
        assert_eq!(target(id, None, None, &[quick, title]).level(), Level::Pane);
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
