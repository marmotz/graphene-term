//! Dialogs (pure, no GPU access): what a close request targets, the programs it would
//! kill and what each dialog says. The actions held until the user allows them are in
//! [`guard`].
//!
//! A close asks for confirmation only while a targeted pane runs a program other than
//! its shell in the foreground; otherwise it happens at once. A shell exit never asks.
//! Closing a window whose programs can go on in the background follows
//! `window.on_close`: the dialog then offers to keep them, and to remember the answer.

use std::path::Path;
use std::sync::Arc;

use winit::keyboard::{Key, NamedKey};

use crate::config::{OnClose, SshMode};
use crate::i18n::{self, CloseTarget, Lang, Msg, TerminalMsg, UiText};
use crate::input::hidden;
use crate::renderer::ui_text::ELLIPSIS;
use crate::terminal::PaneId;
use crate::timeline::BlockId;
use crate::timeline::rerun::Directories;
use crate::workspace::Workspace;

pub mod guard;

use guard::GuardAction;
pub use guard::{GuardRequest, Preview};

/// What a close request closes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Pane(PaneId),
    /// A tab, by its panes when the request was made: a pane closing meanwhile does
    /// not make the request close another tab.
    Tab(Vec<PaneId>),
    Window,
    /// The quick terminal process: it ends, while [`Target::Window`] makes it start over.
    QuickTerminal,
    /// The window, reopened by the installed version of Graphene: its programs stop.
    Restart,
}

impl Target {
    /// The tab `index` of `workspace`, `None` when there is no such tab.
    pub fn tab<P>(workspace: &Workspace<P>, index: usize) -> Option<Self> {
        let tab = workspace.tabs().get(index)?;
        Some(Self::Tab(tab.tree.leaves()))
    }

    /// The panes of `workspace` closed by this target, in tab then tree order; panes
    /// already closed are left out.
    pub fn panes<P>(&self, workspace: &Workspace<P>) -> Vec<PaneId> {
        match self {
            Self::Pane(id) => workspace.tab_of(*id).map(|_| *id).into_iter().collect(),
            Self::Tab(ids) => ids
                .iter()
                .copied()
                .filter(|&id| workspace.tab_of(id).is_some())
                .collect(),
            Self::Window | Self::QuickTerminal | Self::Restart => workspace
                .tabs()
                .iter()
                .flat_map(|tab| tab.tree.leaves())
                .collect(),
        }
    }

    fn kind(&self) -> CloseTarget {
        match self {
            Self::Pane(_) => CloseTarget::Pane,
            Self::Tab(_) => CloseTarget::Tab,
            Self::Window => CloseTarget::Window,
            Self::QuickTerminal => CloseTarget::QuickTerminal,
            Self::Restart => CloseTarget::Restart,
        }
    }

    /// Whether everything in the window closes, not some of its panes.
    pub fn whole_window(&self) -> bool {
        matches!(self, Self::Window | Self::QuickTerminal | Self::Restart)
    }
}

/// A close waiting for the user's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmClose {
    pub target: Target,
    /// Foreground programs of the targeted panes, at least one.
    pub programs: Vec<String>,
    /// The window's programs can go on in the background: the dialog offers
    /// [`Answer::Keep`] and the "Don't ask again" box.
    pub background: bool,
    /// "Don't ask again" is checked: the answer becomes `window.on_close`.
    pub dont_ask: bool,
}

/// What a close request does: at once, or after the user's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloseRequest {
    /// Closes with this answer, [`Answer::Keep`] or [`Answer::Stop`], without asking.
    Now(Answer),
    Ask(ConfirmClose),
}

impl CloseRequest {
    /// What closing `target` does, given the foreground program of each of its panes
    /// (`None` for a pane whose shell is in the foreground), the `on_close` setting, and
    /// whether the window's programs can go on in the background (`background`: they
    /// run on the multiplexing server, and the window is not the quick terminal).
    ///
    /// Without a program running, everything stops at once. A pane or a tab always
    /// asks to close; so does a window whose programs cannot go on, unless `on_close`
    /// is `stop`. A window whose programs can go on follows `on_close`.
    pub fn new(
        target: Target,
        programs: impl IntoIterator<Item = Option<String>>,
        on_close: OnClose,
        background: bool,
    ) -> Self {
        let Some(mut confirm) = ConfirmClose::request(target, programs) else {
            return Self::Now(Answer::Stop);
        };
        if !confirm.target.whole_window() {
            return Self::Ask(confirm);
        }
        match (on_close, background) {
            (OnClose::Stop, _) => Self::Now(Answer::Stop),
            (OnClose::Keep, true) => Self::Now(Answer::Keep),
            (OnClose::Ask, true) => {
                confirm.background = true;
                Self::Ask(confirm)
            }
            (OnClose::Ask | OnClose::Keep, false) => Self::Ask(confirm),
        }
    }
}

impl ConfirmClose {
    /// The confirmation for closing `target`, given the foreground program of each of
    /// its panes (`None` for a pane whose shell is in the foreground). `None` when no
    /// pane runs a program: the close happens at once.
    pub fn request(
        target: Target,
        programs: impl IntoIterator<Item = Option<String>>,
    ) -> Option<Self> {
        let programs: Vec<String> = programs.into_iter().flatten().collect();
        (!programs.is_empty()).then_some(Self {
            target,
            programs,
            background: false,
            dont_ask: false,
        })
    }

    /// The answer `Enter` gives: keeping the programs when it is offered, the safer
    /// choice, else closing.
    pub fn default_answer(&self) -> Answer {
        if self.background {
            Answer::Keep
        } else {
            Answer::Stop
        }
    }

    /// Handles `key`: `Enter` gives the default answer, `Escape` cancels, `Space`
    /// toggles "Don't ask again" when it is shown. `None` for a key that answers
    /// nothing.
    pub fn key(&mut self, key: &Key) -> Option<Answer> {
        match key {
            Key::Named(NamedKey::Enter) => Some(self.default_answer()),
            Key::Named(NamedKey::Escape) => Some(Answer::Cancel),
            Key::Named(NamedKey::Space) => {
                self.toggle_dont_ask();
                None
            }
            _ => None,
        }
    }

    /// Checks or unchecks "Don't ask again", when it is shown.
    pub fn toggle_dont_ask(&mut self) {
        if self.background {
            self.dont_ask = !self.dont_ask;
        }
    }

    /// The `window.on_close` value to write after `answer`: `None` unless "Don't ask
    /// again" is checked and the answer closes.
    pub fn remembered(&self, answer: Answer) -> Option<OnClose> {
        if !self.background || !self.dont_ask {
            return None;
        }
        match answer {
            Answer::Keep => Some(OnClose::Keep),
            Answer::Stop => Some(OnClose::Stop),
            Answer::Cancel
            | Answer::Ssh(_)
            | Answer::Replace
            | Answer::Accept
            | Answer::RunHere
            | Answer::RunOriginal => None,
        }
    }

    /// The buttons, left to right: Cancel, then the answers that close, the default
    /// one last at the right edge.
    fn answers(&self) -> Vec<(Answer, Msg)> {
        if self.background {
            vec![
                (Answer::Cancel, Msg::Terminal(TerminalMsg::Cancel)),
                (Answer::Stop, Msg::Terminal(TerminalMsg::StopAll)),
                (Answer::Keep, Msg::Terminal(TerminalMsg::KeepInBackground)),
            ]
        } else {
            let confirm = match self.target {
                Target::Restart => Msg::Terminal(TerminalMsg::Restart),
                _ => Msg::Terminal(TerminalMsg::Close),
            };
            vec![
                (Answer::Cancel, Msg::Terminal(TerminalMsg::Cancel)),
                (Answer::Stop, confirm),
            ]
        }
    }

    /// The question, naming what closes.
    pub fn title(&self, lang: Lang) -> UiText {
        i18n::text(
            lang,
            &Msg::Terminal(TerminalMsg::ConfirmCloseTitle(self.target.kind())),
        )
    }

    /// The programs still running.
    pub fn message(&self, lang: Lang) -> UiText {
        i18n::text(
            lang,
            &Msg::Terminal(TerminalMsg::ProgramsRunning(self.programs.clone())),
        )
    }
}

/// An `ssh` waiting for the integration mode of its host, asked to the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SshModeRequest {
    /// The pane `ssh` runs in.
    pub pane: PaneId,
    /// The number of the connection, repeated in the answer.
    pub id: u64,
    /// `user@hostname`.
    pub host: String,
    /// The `user@host` of the connection `ssh` runs on, `None` from the local shell.
    pub from: Option<Arc<str>>,
}

/// Longest `user@host` shown, in characters.
const MAX_SHOWN_HOST_LEN: usize = 64;
/// Longest directory shown, in characters.
const MAX_SHOWN_PATH_LEN: usize = 64;

/// `host` as the dialog names it: a long one loses its middle, as both the user and the
/// end of the host name tell where it is.
fn shown_host(host: &str) -> String {
    without_middle(host, MAX_SHOWN_HOST_LEN)
}

/// `directory` as the dialog writes it: hidden and control characters spelled out, the
/// middle of a long path cut out.
fn shown_directory(directory: &Path) -> String {
    let text: String = hidden::reveal(&directory.to_string_lossy())
        .chars()
        .map(|c| if c.is_control() { ELLIPSIS } else { c })
        .collect();
    without_middle(&text, MAX_SHOWN_PATH_LEN)
}

/// `text` in at most `max` characters, its middle cut out.
fn without_middle(text: &str, max: usize) -> String {
    let count = text.chars().count();
    if count <= max {
        return text.to_owned();
    }
    let head = max / 2;
    let tail = max - head - 1;
    let start = text.chars().take(head);
    let end = text.chars().skip(count - tail);
    start.chain([ELLIPSIS]).chain(end).collect()
}

impl SshModeRequest {
    /// The answer `Enter` gives.
    pub const DEFAULT: Answer = Answer::Ssh(SshMode::Cache);

    /// Handles `key`: `Enter` gives the default answer, `Escape` cancels, which leaves
    /// this connection plain. `None` for a key that answers nothing.
    pub fn key(key: &Key) -> Option<Answer> {
        match key {
            Key::Named(NamedKey::Enter) => Some(Self::DEFAULT),
            Key::Named(NamedKey::Escape) => Some(Answer::Cancel),
            _ => None,
        }
    }
}

/// The question before a saved layout replaces one of the same name.
pub struct ReplaceLayout;

impl ReplaceLayout {
    /// Handles `key`: `Enter` replaces, `Escape` cancels. `None` for a key that
    /// answers nothing.
    pub fn key(key: &Key) -> Option<Answer> {
        match key {
            Key::Named(NamedKey::Enter) => Some(Answer::Replace),
            Key::Named(NamedKey::Escape) => Some(Answer::Cancel),
            _ => None,
        }
    }
}

/// A block waiting for the directory it is to run in: its own is not the one of the
/// prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RerunDirectory {
    pub pane: PaneId,
    pub block: BlockId,
    pub directories: Directories,
}

impl RerunDirectory {
    /// The answer `Enter` gives: the directory of the block when the shell can go
    /// there.
    pub fn default_answer(&self) -> Answer {
        if self.directories.enterable {
            Answer::RunOriginal
        } else {
            Answer::RunHere
        }
    }

    /// Handles `key`: `Enter` gives the default answer, `Escape` cancels. `None` for a
    /// key that answers nothing.
    pub fn key(&self, key: &Key) -> Option<Answer> {
        match key {
            Key::Named(NamedKey::Enter) => Some(self.default_answer()),
            Key::Named(NamedKey::Escape) => Some(Answer::Cancel),
            _ => None,
        }
    }
}

/// The user's answer to a dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Closes the window, its programs left running in the background.
    Keep,
    /// Closes, stopping the programs.
    Stop,
    Cancel,
    /// The integration mode chosen for an `ssh` host.
    Ssh(SshMode),
    /// Replaces the layout file of the same name.
    Replace,
    /// Allows the action of a [`GuardRequest`].
    Accept,
    /// Runs the block where the prompt is.
    RunHere,
    /// Runs the block in its own directory.
    RunOriginal,
}

/// What a dialog says: its texts and buttons, drawn by `egui_layer::dialog_box`.
#[derive(Debug, Clone, PartialEq)]
pub struct DialogContent {
    pub title: UiText,
    /// Who asks, on its own line under the title, when it is not the local shell.
    pub origin: Option<UiText>,
    pub message: UiText,
    /// The message only explains the title: drawn dimmed.
    pub secondary_message: bool,
    /// The buttons, left to right.
    pub answers: Vec<(Answer, UiText)>,
    /// The answer `Enter` gives, drawn highlighted: the focused button where the focus
    /// moves.
    pub default: Answer,
    /// The box to check: its label, and whether it is checked.
    pub check: Option<(UiText, bool)>,
    /// What the action would do, between the message and the buttons.
    pub preview: Option<PreviewText>,
}

/// The text of a preview, before it is placed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreviewText {
    /// Lines cut in width.
    Lines(Preview),
    /// Addresses, folded on as many lines as the window has room for.
    Addresses(Vec<String>),
}

impl DialogContent {
    /// The confirmation of a close: Cancel, then the answers that close.
    pub fn confirm(dialog: &ConfirmClose, lang: Lang) -> Self {
        Self {
            title: dialog.title(lang),
            origin: None,
            message: dialog.message(lang),
            secondary_message: false,
            answers: dialog
                .answers()
                .into_iter()
                .map(|(answer, msg)| (answer, i18n::text(lang, &msg)))
                .collect(),
            default: dialog.default_answer(),
            check: dialog.background.then(|| {
                (
                    i18n::text(lang, &Msg::Terminal(TerminalMsg::DontAskAgain)),
                    dialog.dont_ask,
                )
            }),
            preview: None,
        }
    }

    /// The question of the integration mode: "Disable" then "Leave no trace", the
    /// default "Keep cached" at the right edge.
    pub fn ssh(request: &SshModeRequest, lang: Lang) -> Self {
        let answers = [
            (SshMode::Off, Msg::Terminal(TerminalMsg::SshDisable)),
            (SshMode::Ephemeral, Msg::Terminal(TerminalMsg::SshNoTrace)),
            (SshMode::Cache, Msg::Terminal(TerminalMsg::SshKeepCache)),
        ];
        Self {
            title: i18n::text(
                lang,
                &Msg::Terminal(TerminalMsg::SshDialogTitle {
                    host: shown_host(&request.host),
                }),
            ),
            origin: request.from.as_deref().map(|from| {
                i18n::text(
                    lang,
                    &Msg::Terminal(TerminalMsg::SshDialogOrigin {
                        host: shown_host(from),
                    }),
                )
            }),
            message: i18n::text(lang, &Msg::Terminal(TerminalMsg::SshDialogMessage)),
            secondary_message: true,
            answers: answers
                .map(|(mode, msg)| (Answer::Ssh(mode), i18n::text(lang, &msg)))
                .into(),
            default: SshModeRequest::DEFAULT,
            check: None,
            preview: None,
        }
    }

    /// The question before the layout `name` is replaced.
    pub fn replace_layout(name: &str, lang: Lang) -> Self {
        let answers = [
            (Answer::Cancel, Msg::Terminal(TerminalMsg::Cancel)),
            (Answer::Replace, Msg::Terminal(TerminalMsg::Replace)),
        ];
        Self {
            title: i18n::text(
                lang,
                &Msg::Terminal(TerminalMsg::ReplaceLayoutTitle {
                    name: name.to_owned(),
                }),
            ),
            origin: None,
            message: i18n::text(lang, &Msg::Terminal(TerminalMsg::ReplaceLayoutMessage)),
            secondary_message: true,
            answers: answers
                .map(|(answer, msg)| (answer, i18n::text(lang, &msg)))
                .into(),
            default: Answer::Replace,
            check: None,
            preview: None,
        }
    }

    /// The question of the directory a block runs in: the two directories, then
    /// "Cancel", "Run here" and, when the shell can go there, "Original directory".
    pub fn rerun_directory(request: &RerunDirectory, lang: Lang) -> Self {
        let text = |msg: TerminalMsg| i18n::text(lang, &Msg::Terminal(msg));
        let Directories {
            original,
            current,
            enterable,
        } = &request.directories;
        let lines = [
            TerminalMsg::RerunDirectoryOriginal {
                path: shown_directory(original),
            },
            TerminalMsg::RerunDirectoryCurrent {
                path: shown_directory(current),
            },
        ]
        .map(|msg| text(msg).to_string());
        let mut answers = vec![
            (Answer::Cancel, text(TerminalMsg::Cancel)),
            (Answer::RunHere, text(TerminalMsg::RerunHere)),
        ];
        if *enterable {
            answers.push((Answer::RunOriginal, text(TerminalMsg::RerunOriginal)));
        }
        Self {
            title: text(TerminalMsg::RerunDirectoryTitle),
            origin: None,
            message: text(if *enterable {
                TerminalMsg::RerunDirectoryMessage
            } else {
                TerminalMsg::RerunDirectoryUnavailable
            }),
            secondary_message: true,
            answers,
            default: request.default_answer(),
            check: None,
            preview: Some(PreviewText::Lines(Preview {
                lines: lines.into(),
                more: 0,
            })),
        }
    }

    /// The dialog of `request`, with its preview: "Cancel", then the action, the
    /// focused one highlighted.
    pub fn guard(request: &GuardRequest, lang: Lang) -> Self {
        let preview = request.preview.clone();
        let preview = if matches!(request.action, GuardAction::OpenLinks { .. }) {
            PreviewText::Addresses(preview.lines)
        } else {
            PreviewText::Lines(preview)
        };
        Self {
            title: request.title(lang),
            origin: None,
            message: request.message(lang),
            secondary_message: true,
            answers: vec![
                (
                    Answer::Cancel,
                    i18n::text(lang, &Msg::Terminal(TerminalMsg::Cancel)),
                ),
                (Answer::Accept, request.accept_label(lang)),
            ],
            default: request.focus,
            check: request.offers_dont_ask().then(|| {
                (
                    i18n::text(lang, &Msg::Terminal(TerminalMsg::DontAskAgain)),
                    request.dont_ask,
                )
            }),
            preview: Some(preview),
        }
    }
}

#[cfg(test)]
mod tests;
