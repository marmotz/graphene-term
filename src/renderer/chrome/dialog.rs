//! Dialogs (pure, no GPU access): what a close request targets, the programs it would
//! kill, the text of each dialog and where its box, preview and buttons sit. The actions
//! held until the user allows them are in [`guard`].
//!
//! A close asks for confirmation only while a targeted pane runs a program other than
//! its shell in the foreground; otherwise it happens at once. A shell exit never asks.
//! Closing a window whose programs can go on in the background follows
//! `window.on_close`: the dialog then offers to keep them, and to remember the answer.

use std::sync::Arc;

use winit::keyboard::{Key, NamedKey};

use super::tab_bar::UiMetrics;
use crate::config::{OnClose, SshMode};
use crate::i18n::{self, CloseTarget, Lang, Msg, TerminalMsg, UiText};
use crate::renderer::UiFont;
use crate::renderer::ui_text::ELLIPSIS;
use crate::terminal::PaneId;
use crate::terminal::layout::Rect;
use crate::workspace::Workspace;

pub mod guard;

use guard::GuardAction;
pub use guard::{GuardRequest, Preview};

/// Space between the box edges and its content, in logical pixels.
pub(crate) const PADDING: f32 = 16.0;
/// Space between the lines of the box, in logical pixels.
const GAP: f32 = 8.0;
/// Space around a button label, in logical pixels.
const BUTTON_PADDING: f32 = 12.0;
/// Space above and below a button label, in logical pixels.
const BUTTON_VERTICAL_PADDING: f32 = 6.0;
/// Narrowest box, in logical pixels.
const MIN_WIDTH: f32 = 320.0;
/// Space kept between the box and the window edges, in logical pixels.
pub(crate) const MARGIN: f32 = 16.0;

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
            Answer::Cancel | Answer::Ssh(_) | Answer::Replace | Answer::Accept => None,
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

/// `host` as the dialog names it: a long one loses its middle, as both the user and the
/// end of the host name tell where it is.
fn shown_host(host: &str) -> String {
    let count = host.chars().count();
    if count <= MAX_SHOWN_HOST_LEN {
        return host.to_owned();
    }
    let head = MAX_SHOWN_HOST_LEN / 2;
    let tail = MAX_SHOWN_HOST_LEN - head - 1;
    let start = host.chars().take(head);
    let end = host.chars().skip(count - tail);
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
}

/// A button of the dialog.
#[derive(Debug, Clone, PartialEq)]
pub struct Button {
    pub rect: Rect,
    pub label: UiText,
    /// Left edge of the label, centered in the button.
    pub label_x: f32,
    pub answer: Answer,
    /// The answer `Enter` gives, drawn highlighted: the focused button where the focus
    /// moves.
    pub default: bool,
}

/// The "Don't ask again" box of the dialog: a square, then its label.
#[derive(Debug, Clone, PartialEq)]
pub struct CheckBox {
    /// The square.
    pub square: Rect,
    pub checked: bool,
    pub label: UiText,
    pub label_x: f32,
    /// Top of the label.
    pub label_y: f32,
    /// Where a click toggles it: the square and its label.
    pub area: Rect,
}

/// The framed preview of a dialog, between its message and its buttons.
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewBox {
    pub rect: Rect,
    /// Left edge of the lines.
    pub text_x: f32,
    /// Width the lines are truncated to.
    pub text_width: f32,
    /// The lines and their top, drawn with the fixed-width interface font.
    pub lines: Vec<(String, f32)>,
    /// How many lines are left out, and the top of that notice.
    pub more: Option<(UiText, f32)>,
}

/// The dialog placed in a window, in physical pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct DialogLayout {
    pub rect: Rect,
    pub title: UiText,
    /// Who asks, on its own line under the title, when it is not the local shell.
    pub origin: Option<UiText>,
    /// Top of `origin`.
    pub origin_y: f32,
    pub message: UiText,
    /// The message only explains the title: drawn dimmed.
    pub secondary_message: bool,
    /// Left edge of the title and message lines.
    pub text_x: f32,
    pub title_y: f32,
    pub message_y: f32,
    /// Width the title and message are truncated to.
    pub text_width: f32,
    /// Top of the button labels.
    pub label_y: f32,
    /// Cancel, then the answers that close, the default one at the right edge.
    pub buttons: Vec<Button>,
    /// What the action would do, between the message and the buttons.
    pub preview: Option<PreviewBox>,
    /// "Don't ask again", between the message and the buttons, when offered.
    pub check: Option<CheckBox>,
}

/// What a dialog says, before it is placed.
struct Content {
    title: UiText,
    origin: Option<UiText>,
    message: UiText,
    secondary_message: bool,
    /// The buttons, left to right.
    answers: Vec<(Answer, UiText)>,
    default: Answer,
    /// The box to check: its label, and whether it is checked.
    check: Option<(UiText, bool)>,
    preview: Option<PreviewContent>,
}

/// The preview of a dialog, before it is placed.
struct PreviewContent {
    text: PreviewText,
    lang: Lang,
    /// Height of a line in the font of the preview.
    line_height: f32,
}

/// The text of a preview, before it is placed.
enum PreviewText {
    /// Lines cut in width, and the width of the widest one.
    Lines { preview: Preview, width: f32 },
    /// Addresses, folded at `columns` characters of `char_width` pixels, on as many
    /// lines as the window has room for.
    Addresses {
        addresses: Vec<String>,
        columns: usize,
        char_width: f32,
    },
}

/// What the mouse is over in the dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogHit {
    Button(Answer),
    /// The "Don't ask again" box or its label.
    DontAsk,
    Box,
}

impl DialogLayout {
    /// Lays `dialog` out in the center of a `window`, wide enough for its text (up to
    /// the window width), its texts measured by `measure` in pixels.
    pub fn new(
        dialog: &ConfirmClose,
        lang: Lang,
        window: Rect,
        metrics: UiMetrics,
        measure: impl FnMut(&str) -> f32,
    ) -> Self {
        let content = Content {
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
        };
        Self::place(content, window, metrics, measure)
    }

    /// Lays the dialog of `request` out like [`Self::new`]: "Disable" then "Leave no
    /// trace", the default "Keep cached" at the right edge.
    pub fn ssh(
        request: &SshModeRequest,
        lang: Lang,
        window: Rect,
        metrics: UiMetrics,
        measure: impl FnMut(&str) -> f32,
    ) -> Self {
        let answers = [
            (SshMode::Off, Msg::Terminal(TerminalMsg::SshDisable)),
            (SshMode::Ephemeral, Msg::Terminal(TerminalMsg::SshNoTrace)),
            (SshMode::Cache, Msg::Terminal(TerminalMsg::SshKeepCache)),
        ];
        let content = Content {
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
        };
        Self::place(content, window, metrics, measure)
    }

    /// Lays out the question before the layout `name` is replaced, like [`Self::new`].
    pub fn replace_layout(
        name: &str,
        lang: Lang,
        window: Rect,
        metrics: UiMetrics,
        measure: impl FnMut(&str) -> f32,
    ) -> Self {
        let answers = [
            (Answer::Cancel, Msg::Terminal(TerminalMsg::Cancel)),
            (Answer::Replace, Msg::Terminal(TerminalMsg::Replace)),
        ];
        let content = Content {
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
        };
        Self::place(content, window, metrics, measure)
    }

    /// Lays the dialog of `request` out like [`Self::new`], with its preview: "Cancel",
    /// then the action, the focused one highlighted. The preview lines are measured with
    /// the fixed-width font, whose lines are `mono.line_height` high.
    pub fn guard(
        request: &GuardRequest,
        lang: Lang,
        window: Rect,
        metrics: UiMetrics,
        mono: UiMetrics,
        mut measure: impl FnMut(UiFont, &str) -> f32,
    ) -> Self {
        let preview = request.preview.clone();
        let text = if matches!(request.action, GuardAction::OpenLinks { .. }) {
            // The width the margins and paddings of the widest dialog of this window
            // leave to the lines, one pixel less as it is placed on whole pixels.
            let room = window.width - (2.0 * (MARGIN + PADDING) + 2.0 * GAP) * metrics.scale - 1.0;
            let char_width = measure(UiFont::Mono, "0000000000") / 10.0;
            PreviewText::Addresses {
                addresses: preview.lines,
                columns: ((room / char_width) as usize).clamp(1, guard::ADDRESS_COLUMNS),
                char_width,
            }
        } else {
            let width = preview
                .lines
                .iter()
                .map(|line| measure(UiFont::Mono, line))
                .fold(0.0, f32::max);
            PreviewText::Lines { preview, width }
        };
        let content = Content {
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
            preview: Some(PreviewContent {
                text,
                lang,
                line_height: mono.line_height,
            }),
        };
        Self::place(content, window, metrics, |text| {
            measure(UiFont::Chrome, text)
        })
    }

    #[expect(
        clippy::too_many_lines,
        reason = "geometry of every part of the dialog"
    )]
    fn place(
        content: Content,
        window: Rect,
        metrics: UiMetrics,
        mut measure: impl FnMut(&str) -> f32,
    ) -> Self {
        let Content {
            title,
            origin,
            message,
            secondary_message,
            answers: labels,
            default,
            check,
            preview,
        } = content;
        let scale = metrics.scale;
        let line = metrics.line_height;
        let (padding, gap) = (PADDING * scale, GAP * scale);
        let button_width = labels
            .iter()
            .map(|(_, label)| measure(label))
            .fold(0.0, f32::max)
            + 2.0 * BUTTON_PADDING * scale;
        let button_height = (line + 2.0 * BUTTON_VERTICAL_PADDING * scale).round();
        let count = labels.len() as f32;
        let buttons_width = count * button_width + (count - 1.0) * gap;
        let (check_label, checked) = match check {
            Some((label, checked)) => (Some(label), checked),
            None => (None, false),
        };
        // The square is as tall as a line of text, then a gap before its label.
        let square = line.round();
        let check_width = check_label
            .as_ref()
            .map_or(0.0, |label| square + gap + measure(label));
        // The box takes a row of its own, then as much space as the message leaves
        // above the buttons.
        let check_row = if check_label.is_some() {
            line + 2.0 * gap
        } else {
            0.0
        };

        // The line of the origin, with the gap below it.
        let origin_row = if origin.is_some() { line + gap } else { 0.0 };

        // Height of everything but the preview.
        let fixed = 2.0 * padding + 2.0 * line + 3.0 * gap + origin_row + check_row + button_height;
        // The preview shows the lines the window has room for, and counts the others.
        let preview = preview.and_then(|content| {
            let PreviewContent {
                text,
                lang,
                line_height,
            } = content;
            let room = window.height - 2.0 * MARGIN * scale - fixed - 2.0 * gap;
            let (mut lines, more, width) = match text {
                PreviewText::Lines { preview, width } => (preview.lines, preview.more, width),
                PreviewText::Addresses {
                    addresses,
                    columns,
                    char_width,
                } => {
                    // Fewer lines per address until they all fit, so that a short window
                    // cuts their middle rather than their end.
                    let mut limit = guard::ADDRESS_LINES;
                    let lines = loop {
                        let lines = guard::fold_addresses(&addresses, columns, limit);
                        let fits = (lines.len() as f32 * line_height + 2.0 * gap).round() <= room;
                        if fits || limit == 1 {
                            break lines;
                        }
                        limit -= 1;
                    };
                    let longest = lines.iter().map(String::len).max().unwrap_or(0);
                    // Rounded up: a line cut in width would hide the end of an address.
                    (lines, 0, (longest as f32 * char_width).ceil() + 1.0)
                }
            };
            let count = lines.len() + more;
            let notice = |shown: usize| {
                (count > shown).then(|| {
                    i18n::text(
                        lang,
                        &Msg::Terminal(TerminalMsg::PreviewMoreLines {
                            count: count - shown,
                        }),
                    )
                })
            };
            let height = |shown: usize| {
                let notice_height = if count > shown { line } else { 0.0 };
                (shown as f32 * line_height + notice_height + 2.0 * gap).round()
            };
            let mut shown = lines.len();
            while shown > 0 && height(shown) > room {
                shown -= 1;
            }
            lines.truncate(shown);
            (shown > 0).then(|| (lines, notice(shown), line_height, width, height(shown)))
        });
        let preview_width = preview.as_ref().map_or(0.0, |(_, more, _, width, _)| {
            let notice = more.as_ref().map_or(0.0, |notice| measure(notice));
            width.max(notice) + 2.0 * gap
        });
        let preview_row = preview
            .as_ref()
            .map_or(0.0, |&(.., height)| height + 2.0 * gap);

        let content = measure(&title)
            .max(origin.as_ref().map_or(0.0, |origin| measure(origin)))
            .max(measure(&message))
            .max(buttons_width)
            .max(check_width)
            .max(preview_width);
        let widest = (window.width - 2.0 * MARGIN * scale).max(0.0);
        let width = (content + 2.0 * padding)
            .max(MIN_WIDTH * scale)
            .min(widest)
            // Never rounded down: the widest line would be cut.
            .ceil();
        let height = (fixed + preview_row).round();
        let rect = Rect {
            x: (window.x + (window.width - width) / 2.0).round(),
            y: (window.y + (window.height - height) / 2.0).round(),
            width,
            height,
        };

        let title_y = rect.y + padding;
        let origin_y = (title_y + line + gap).round();
        let message_y = (origin_y + origin_row).round();
        let button_y = rect.y + rect.height - padding - button_height;
        let mut right = rect.x + rect.width - padding;
        let mut buttons: Vec<Button> = labels
            .into_iter()
            .rev()
            .map(|(answer, label)| {
                let x = (right - button_width).round();
                right = x - gap;
                let label_x = (x + (button_width - measure(&label)) / 2.0).round();
                Button {
                    rect: Rect {
                        x,
                        y: button_y,
                        width: button_width.round(),
                        height: button_height,
                    },
                    label,
                    label_x,
                    answer,
                    default: answer == default,
                }
            })
            .collect();
        buttons.reverse();
        let text_x = rect.x + padding;
        let preview = preview.map(|(lines, more, line_height, _, height)| {
            let area = Rect {
                x: text_x,
                y: (message_y + line + 2.0 * gap).round(),
                width: (rect.width - 2.0 * padding).max(0.0),
                height,
            };
            let top = area.y + gap;
            let more_y = (top + lines.len() as f32 * line_height).round();
            PreviewBox {
                rect: area,
                text_x: area.x + gap,
                text_width: (area.width - 2.0 * gap).max(0.0),
                lines: lines
                    .into_iter()
                    .enumerate()
                    .map(|(index, text)| (text, (top + index as f32 * line_height).round()))
                    .collect(),
                more: more.map(|notice| (notice, more_y)),
            }
        });
        let check = check_label.map(|label| {
            let y = (message_y + line + 2.0 * gap + preview_row).round();
            let label_x = text_x + square + gap;
            let label_width = measure(&label);
            CheckBox {
                square: Rect {
                    x: text_x,
                    y,
                    width: square,
                    height: square,
                },
                checked,
                label,
                label_x,
                label_y: y,
                area: Rect {
                    x: text_x,
                    y,
                    width: (label_x + label_width - text_x).min(rect.width - 2.0 * padding),
                    height: square,
                },
            }
        });
        Self {
            rect,
            title,
            origin,
            origin_y,
            message,
            secondary_message,
            text_x,
            title_y,
            message_y,
            text_width: (rect.width - 2.0 * padding).max(0.0),
            label_y: (button_y + (button_height - line) / 2.0).round(),
            buttons,
            preview,
            check,
        }
    }

    /// What is under `(x, y)`; `None` outside the box.
    pub fn hit(&self, x: f32, y: f32) -> Option<DialogHit> {
        if !self.rect.contains(x, y) {
            return None;
        }
        if let Some(button) = self.buttons.iter().find(|b| b.rect.contains(x, y)) {
            return Some(DialogHit::Button(button.answer));
        }
        if self
            .check
            .as_ref()
            .is_some_and(|check| check.area.contains(x, y))
        {
            return Some(DialogHit::DontAsk);
        }
        Some(DialogHit::Box)
    }
}

#[cfg(test)]
mod tests;
