//! Close confirmation dialog (pure, no GPU access): what a close request targets, the
//! programs it would kill, the text shown and where the box and its buttons sit.
//!
//! A close asks for confirmation only while a targeted pane runs a program other than
//! its shell in the foreground; otherwise it happens at once. A shell exit never asks.
//! Closing a window whose programs can go on in the background follows
//! `window.on_close`: the dialog then offers to keep them, and to remember the answer.

use winit::keyboard::{Key, NamedKey};

use super::tab_bar::UiMetrics;
use crate::config::{OnClose, SshMode};
use crate::i18n::{self, CloseTarget, Lang, Msg, UiText};
use crate::terminal::PaneId;
use crate::terminal::layout::Rect;
use crate::workspace::Workspace;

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
            Answer::Cancel | Answer::Ssh(_) | Answer::Replace => None,
        }
    }

    /// The buttons, left to right: Cancel, then the answers that close, the default
    /// one last at the right edge.
    fn answers(&self) -> Vec<(Answer, Msg)> {
        if self.background {
            vec![
                (Answer::Cancel, Msg::Cancel),
                (Answer::Stop, Msg::StopAll),
                (Answer::Keep, Msg::KeepInBackground),
            ]
        } else {
            let confirm = match self.target {
                Target::Restart => Msg::Restart,
                _ => Msg::Close,
            };
            vec![(Answer::Cancel, Msg::Cancel), (Answer::Stop, confirm)]
        }
    }

    /// The question, naming what closes.
    pub fn title(&self, lang: Lang) -> UiText {
        i18n::text(lang, &Msg::ConfirmCloseTitle(self.target.kind()))
    }

    /// The programs still running.
    pub fn message(&self, lang: Lang) -> UiText {
        i18n::text(lang, &Msg::ProgramsRunning(self.programs.clone()))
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
}

/// A button of the dialog.
#[derive(Debug, Clone, PartialEq)]
pub struct Button {
    pub rect: Rect,
    pub label: UiText,
    /// Left edge of the label, centered in the button.
    pub label_x: f32,
    pub answer: Answer,
    /// The answer `Enter` gives, drawn highlighted.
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

/// The dialog placed in a window, in physical pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct DialogLayout {
    pub rect: Rect,
    pub title: UiText,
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
    /// "Don't ask again", between the message and the buttons, when offered.
    pub check: Option<CheckBox>,
}

/// What a dialog says, before it is placed.
struct Content {
    title: UiText,
    message: UiText,
    secondary_message: bool,
    /// The buttons, left to right.
    answers: Vec<(Answer, UiText)>,
    default: Answer,
    /// The box to check: its label, and whether it is checked.
    check: Option<(UiText, bool)>,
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
            message: dialog.message(lang),
            secondary_message: false,
            answers: dialog
                .answers()
                .into_iter()
                .map(|(answer, msg)| (answer, i18n::text(lang, &msg)))
                .collect(),
            default: dialog.default_answer(),
            check: dialog
                .background
                .then(|| (i18n::text(lang, &Msg::DontAskAgain), dialog.dont_ask)),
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
            (SshMode::Off, Msg::SshDisable),
            (SshMode::Ephemeral, Msg::SshNoTrace),
            (SshMode::Cache, Msg::SshKeepCache),
        ];
        let content = Content {
            title: i18n::text(lang, &Msg::SshDialogTitle(request.host.clone())),
            message: i18n::text(lang, &Msg::SshDialogMessage),
            secondary_message: true,
            answers: answers
                .map(|(mode, msg)| (Answer::Ssh(mode), i18n::text(lang, &msg)))
                .into(),
            default: SshModeRequest::DEFAULT,
            check: None,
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
            (Answer::Cancel, Msg::Cancel),
            (Answer::Replace, Msg::Replace),
        ];
        let content = Content {
            title: i18n::text(lang, &Msg::ReplaceLayoutTitle(name.to_owned())),
            message: i18n::text(lang, &Msg::ReplaceLayoutMessage),
            secondary_message: true,
            answers: answers
                .map(|(answer, msg)| (answer, i18n::text(lang, &msg)))
                .into(),
            default: Answer::Replace,
            check: None,
        };
        Self::place(content, window, metrics, measure)
    }

    fn place(
        content: Content,
        window: Rect,
        metrics: UiMetrics,
        mut measure: impl FnMut(&str) -> f32,
    ) -> Self {
        let Content {
            title,
            message,
            secondary_message,
            answers: labels,
            default,
            check,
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

        let content = measure(&title)
            .max(measure(&message))
            .max(buttons_width)
            .max(check_width);
        let widest = (window.width - 2.0 * MARGIN * scale).max(0.0);
        let width = (content + 2.0 * padding)
            .max(MIN_WIDTH * scale)
            .min(widest)
            .round();
        let height = (2.0 * padding + 2.0 * line + 3.0 * gap + check_row + button_height).round();
        let rect = Rect {
            x: (window.x + (window.width - width) / 2.0).round(),
            y: (window.y + (window.height - height) / 2.0).round(),
            width,
            height,
        };

        let title_y = rect.y + padding;
        let message_y = (title_y + line + gap).round();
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
        let check = check_label.map(|label| {
            let y = (message_y + line + 2.0 * gap).round();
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
            message,
            secondary_message,
            text_x,
            title_y,
            message_y,
            text_width: (rect.width - 2.0 * padding).max(0.0),
            label_y: (button_y + (button_height - line) / 2.0).round(),
            buttons,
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
mod tests {
    use super::*;

    /// Every character 10 px wide.
    fn width(text: &str) -> f32 {
        text.chars().count() as f32 * 10.0
    }

    const METRICS: UiMetrics = UiMetrics {
        line_height: 20.0,
        scale: 1.0,
    };

    fn window(width: f32, height: f32) -> Rect {
        Rect {
            x: 0.0,
            y: 0.0,
            width,
            height,
        }
    }

    fn confirm(target: Target, programs: &[&str]) -> ConfirmClose {
        ConfirmClose {
            target,
            programs: programs.iter().map(|&p| p.to_owned()).collect(),
            background: false,
            dont_ask: false,
        }
    }

    /// The dialog that offers to keep the window's programs in the background.
    fn keep_dialog(programs: &[&str]) -> ConfirmClose {
        ConfirmClose {
            background: true,
            ..confirm(Target::Window, programs)
        }
    }

    #[test]
    fn messages_for_one_program() {
        let dialog = confirm(Target::Pane(PaneId(1)), &["vim"]);
        assert_eq!(dialog.title(Lang::EnUs), "Close this pane?");
        assert_eq!(dialog.message(Lang::EnUs), "vim is still running");
        assert_eq!(dialog.title(Lang::Fr), "Fermer ce panneau ?");
        assert_eq!(
            dialog.message(Lang::Fr),
            "vim est toujours en cours d'exécution"
        );
    }

    #[test]
    fn messages_for_several_programs() {
        let dialog = confirm(Target::Window, &["vim", "cargo"]);
        assert_eq!(dialog.title(Lang::EnUs), "Close the window?");
        assert_eq!(
            dialog.message(Lang::EnUs),
            "2 programs are still running: vim, cargo"
        );
        assert_eq!(dialog.title(Lang::Fr), "Fermer la fenêtre ?");
        assert_eq!(
            dialog.message(Lang::Fr),
            "2 programmes sont toujours en cours d'exécution : vim, cargo"
        );
        let tab = confirm(Target::Tab(vec![PaneId(1)]), &["vim", "cargo"]);
        assert_eq!(tab.title(Lang::EnUs), "Close this tab?");
        assert_eq!(tab.title(Lang::Fr), "Fermer cet onglet ?");
    }

    #[test]
    fn quitting_the_quick_terminal_asks_for_the_programs_of_every_tab() {
        let mut workspace = Workspace::<()>::new();
        for _ in 0..2 {
            let id = workspace.allocate_id();
            workspace.new_tab(id, ());
        }
        assert_eq!(Target::QuickTerminal.panes(&workspace).len(), 2);
        let request = |programs: [Option<String>; 2], on_close| {
            CloseRequest::new(Target::QuickTerminal, programs, on_close, false)
        };
        let running = || [None, Some("vim".to_owned())];
        let dialog = confirm(Target::QuickTerminal, &["vim"]);
        assert_eq!(dialog.title(Lang::EnUs), "Quit the quick terminal?");
        assert_eq!(
            request([None, None], OnClose::Ask),
            CloseRequest::Now(Answer::Stop)
        );
        // Its programs never go on in the background.
        for on_close in [OnClose::Ask, OnClose::Keep] {
            assert_eq!(
                request(running(), on_close),
                CloseRequest::Ask(dialog.clone())
            );
        }
        assert_eq!(
            request(running(), OnClose::Stop),
            CloseRequest::Now(Answer::Stop)
        );
    }

    #[test]
    fn restarting_with_local_programs_asks_without_offering_to_keep_them() {
        let dialog = confirm(Target::Restart, &["vim"]);
        assert_eq!(dialog.title(Lang::EnUs), "Restart Graphene?");
        assert_eq!(dialog.title(Lang::Fr), "Redémarrer Graphene ?");
        let request = |program: Option<&str>, on_close| {
            CloseRequest::new(
                Target::Restart,
                [program.map(str::to_owned)],
                on_close,
                false,
            )
        };
        assert_eq!(request(None, OnClose::Ask), CloseRequest::Now(Answer::Stop));
        assert_eq!(
            request(Some("vim"), OnClose::Stop),
            CloseRequest::Now(Answer::Stop)
        );
        for on_close in [OnClose::Ask, OnClose::Keep] {
            assert_eq!(
                request(Some("vim"), on_close),
                CloseRequest::Ask(dialog.clone())
            );
        }
        let layout = DialogLayout::new(&dialog, Lang::EnUs, window(1000.0, 600.0), METRICS, width);
        let labels: Vec<_> = layout
            .buttons
            .iter()
            .map(|button| (button.label.to_string(), button.answer))
            .collect();
        assert_eq!(
            labels,
            [
                ("Cancel".to_owned(), Answer::Cancel),
                ("Restart".to_owned(), Answer::Stop)
            ]
        );
        assert!(layout.check.is_none());
    }

    #[test]
    fn a_close_without_program_does_not_ask() {
        assert_eq!(ConfirmClose::request(Target::Window, [None, None]), None);
        assert_eq!(ConfirmClose::request(Target::Pane(PaneId(0)), []), None);
    }

    #[test]
    fn a_close_asks_with_the_running_programs_in_order() {
        let request = ConfirmClose::request(
            Target::Window,
            [Some("vim".into()), None, Some("cargo".into())],
        );
        assert_eq!(request, Some(confirm(Target::Window, &["vim", "cargo"])));
    }

    /// Two tabs: panes 0 and 2 (split) in the first, pane 1 in the second.
    fn workspace() -> Workspace<()> {
        use crate::terminal::layout::{CellSize, Rect};
        use crate::workspace::tree::{Axis, Geometry};
        let mut workspace = Workspace::new();
        let first = workspace.allocate_id();
        workspace.new_tab(first, ());
        let second = workspace.allocate_id();
        workspace.new_tab(second, ());
        workspace.select(0);
        let geometry = Geometry {
            area: Rect::from_size(1000, 1000),
            cell: CellSize {
                width: 10.0,
                height: 20.0,
            },
            divider: 1.0,
            title_bar: 0.0,
        };
        workspace
            .split(Axis::Horizontal, geometry, |_| Some(()))
            .expect("split accepted");
        workspace
    }

    #[test]
    fn a_pane_target_is_that_pane_while_it_is_open() {
        let mut workspace = workspace();
        let target = Target::Pane(PaneId(2));
        assert_eq!(target.panes(&workspace), [PaneId(2)]);
        workspace.close_pane(PaneId(2)).unwrap();
        assert!(target.panes(&workspace).is_empty());
    }

    #[test]
    fn a_tab_target_is_its_panes_at_request_time() {
        let mut workspace = workspace();
        let target = Target::tab(&workspace, 0).unwrap();
        assert_eq!(target, Target::Tab(vec![PaneId(0), PaneId(2)]));
        assert_eq!(Target::tab(&workspace, 2), None);
        workspace.close_pane(PaneId(0)).unwrap();
        assert_eq!(target.panes(&workspace), [PaneId(2)]);
    }

    #[test]
    fn the_window_target_is_every_pane() {
        let workspace = workspace();
        assert_eq!(
            Target::Window.panes(&workspace),
            [PaneId(0), PaneId(2), PaneId(1)]
        );
    }

    #[test]
    fn enter_closes_and_escape_cancels() {
        let mut dialog = confirm(Target::Pane(PaneId(0)), &["vim"]);
        assert_eq!(dialog.key(&Key::Named(NamedKey::Enter)), Some(Answer::Stop));
        assert_eq!(
            dialog.key(&Key::Named(NamedKey::Escape)),
            Some(Answer::Cancel)
        );
        assert_eq!(dialog.key(&Key::Named(NamedKey::Tab)), None);
        assert_eq!(dialog.key(&Key::Character("y".into())), None);
        // Without the box, Space changes nothing.
        assert_eq!(dialog.key(&Key::Named(NamedKey::Space)), None);
        assert!(!dialog.dont_ask);
    }

    #[test]
    fn the_keep_dialog_keeps_on_enter_and_toggles_its_box_on_space() {
        let mut dialog = keep_dialog(&["vim"]);
        assert_eq!(dialog.key(&Key::Named(NamedKey::Enter)), Some(Answer::Keep));
        assert_eq!(dialog.key(&Key::Named(NamedKey::Space)), None);
        assert!(dialog.dont_ask);
        dialog.toggle_dont_ask();
        assert!(!dialog.dont_ask);
    }

    #[test]
    fn a_window_without_program_closes_and_stops_whatever_the_setting() {
        for on_close in [OnClose::Ask, OnClose::Keep, OnClose::Stop] {
            for background in [true, false] {
                assert_eq!(
                    CloseRequest::new(Target::Window, [None, None], on_close, background),
                    CloseRequest::Now(Answer::Stop),
                    "{on_close:?} {background}"
                );
            }
        }
    }

    #[test]
    fn a_window_with_programs_follows_on_close() {
        let programs = || [Some("vim".to_owned()), None];
        assert_eq!(
            CloseRequest::new(Target::Window, programs(), OnClose::Ask, true),
            CloseRequest::Ask(keep_dialog(&["vim"]))
        );
        assert_eq!(
            CloseRequest::new(Target::Window, programs(), OnClose::Keep, true),
            CloseRequest::Now(Answer::Keep)
        );
        assert_eq!(
            CloseRequest::new(Target::Window, programs(), OnClose::Stop, true),
            CloseRequest::Now(Answer::Stop)
        );
    }

    #[test]
    fn a_window_whose_programs_cannot_go_on_never_offers_to_keep_them() {
        let programs = || [Some("vim".to_owned())];
        let plain = CloseRequest::Ask(confirm(Target::Window, &["vim"]));
        assert_eq!(
            CloseRequest::new(Target::Window, programs(), OnClose::Ask, false),
            plain
        );
        assert_eq!(
            CloseRequest::new(Target::Window, programs(), OnClose::Keep, false),
            plain
        );
        assert_eq!(
            CloseRequest::new(Target::Window, programs(), OnClose::Stop, false),
            CloseRequest::Now(Answer::Stop)
        );
    }

    #[test]
    fn closing_a_pane_or_a_tab_ignores_on_close() {
        for target in [Target::Pane(PaneId(0)), Target::Tab(vec![PaneId(0)])] {
            for on_close in [OnClose::Ask, OnClose::Keep, OnClose::Stop] {
                assert_eq!(
                    CloseRequest::new(target.clone(), [Some("vim".into())], on_close, true),
                    CloseRequest::Ask(confirm(target.clone(), &["vim"]))
                );
            }
            assert_eq!(
                CloseRequest::new(target.clone(), [None], OnClose::Ask, true),
                CloseRequest::Now(Answer::Stop)
            );
        }
    }

    #[test]
    fn a_checked_box_remembers_the_answer_that_closes() {
        let mut dialog = keep_dialog(&["vim"]);
        assert_eq!(dialog.remembered(Answer::Keep), None);
        dialog.dont_ask = true;
        assert_eq!(dialog.remembered(Answer::Keep), Some(OnClose::Keep));
        assert_eq!(dialog.remembered(Answer::Stop), Some(OnClose::Stop));
        assert_eq!(dialog.remembered(Answer::Cancel), None);
        let plain = ConfirmClose {
            dont_ask: true,
            ..confirm(Target::Window, &["vim"])
        };
        assert_eq!(plain.remembered(Answer::Stop), None);
    }

    #[test]
    fn the_keep_dialog_has_its_box_above_cancel_stop_and_keep() {
        let dialog = keep_dialog(&["vim"]);
        let layout = DialogLayout::new(&dialog, Lang::EnUs, window(1000.0, 600.0), METRICS, width);
        let answers: Vec<(Answer, &str, bool)> = layout
            .buttons
            .iter()
            .map(|b| (b.answer, b.label.as_str(), b.default))
            .collect();
        assert_eq!(
            answers,
            [
                (Answer::Cancel, "Cancel", false),
                (Answer::Stop, "Stop all", false),
                (Answer::Keep, "Keep in background", true),
            ]
        );
        // All three as wide as the widest label, a gap apart, the last at the edge.
        let widest = width("Keep in background") + 2.0 * BUTTON_PADDING;
        assert!(layout.buttons.iter().all(|b| b.rect.width == widest));
        let right = layout.rect.x + layout.rect.width - PADDING;
        assert_eq!(layout.buttons[2].rect.x + widest, right);
        assert_eq!(
            layout.buttons[1].rect.x + widest + GAP,
            layout.buttons[2].rect.x
        );
        // The box is wide enough for the three buttons.
        assert_eq!(layout.rect.width, 3.0 * widest + 2.0 * GAP + 2.0 * PADDING);

        let check = layout.check.as_ref().expect("the box is offered");
        assert_eq!(check.label, "Don't ask again");
        assert!(!check.checked);
        // Aligned with the text, below the message, above the buttons.
        assert_eq!(check.square.x, layout.text_x);
        assert_eq!(check.square.width, METRICS.line_height);
        assert_eq!(
            check.square.y,
            layout.message_y + METRICS.line_height + 2.0 * GAP
        );
        assert_eq!(check.label_y, check.square.y);
        assert_eq!(check.label_x, check.square.x + check.square.width + GAP);
        let buttons_top = layout.buttons[0].rect.y;
        assert_eq!(
            check.square.y + check.square.height + 2.0 * GAP,
            buttons_top
        );
        assert_eq!(
            layout.rect.y + layout.rect.height - PADDING,
            buttons_top + layout.buttons[0].rect.height
        );
        // Without the box, the dialog has no such row.
        let plain = DialogLayout::new(
            &confirm(Target::Window, &["vim"]),
            Lang::EnUs,
            window(1000.0, 600.0),
            METRICS,
            width,
        );
        assert_eq!(plain.check, None);
        assert_eq!(
            layout.rect.height - plain.rect.height,
            METRICS.line_height + 2.0 * GAP
        );
    }

    #[test]
    fn the_keep_dialog_box_is_hit_by_its_square_and_its_label() {
        let mut dialog = keep_dialog(&["vim"]);
        dialog.dont_ask = true;
        let layout = DialogLayout::new(&dialog, Lang::EnUs, window(1000.0, 600.0), METRICS, width);
        let check = layout.check.as_ref().unwrap();
        assert!(check.checked);
        let middle = check.square.y + check.square.height / 2.0;
        assert_eq!(
            layout.hit(check.square.x + 1.0, middle),
            Some(DialogHit::DontAsk)
        );
        assert_eq!(
            layout.hit(check.label_x + width(&check.label) - 1.0, middle),
            Some(DialogHit::DontAsk)
        );
        assert_eq!(
            layout.hit(check.label_x + width(&check.label) + 1.0, middle),
            Some(DialogHit::Box)
        );
        let keep = &layout.buttons[2].rect;
        assert_eq!(
            layout.hit(keep.x + 1.0, keep.y + 1.0),
            Some(DialogHit::Button(Answer::Keep))
        );
    }

    #[test]
    fn the_box_is_centered_with_cancel_then_close_on_the_right() {
        let dialog = confirm(Target::Pane(PaneId(0)), &["vim"]);
        let layout = DialogLayout::new(&dialog, Lang::EnUs, window(1000.0, 600.0), METRICS, width);
        assert_eq!(layout.rect.width, MIN_WIDTH);
        assert_eq!(layout.rect.x, 340.0);
        assert_eq!(
            layout.rect.y,
            ((600.0 - layout.rect.height) / 2.0_f32).round()
        );
        let [cancel, close] = layout.buttons.as_slice() else {
            panic!("two buttons");
        };
        assert_eq!(
            (cancel.answer, cancel.label.as_str()),
            (Answer::Cancel, "Cancel")
        );
        assert_eq!(
            (close.answer, close.label.as_str()),
            (Answer::Stop, "Close")
        );
        assert!(close.default && !cancel.default);
        assert_eq!(close.rect.x + close.rect.width, 340.0 + MIN_WIDTH - PADDING);
        assert!(cancel.rect.x + cancel.rect.width < close.rect.x);
        // Labels are centered: "Cancel" is the widest, "Close" sits 5 px in.
        assert_eq!(cancel.label_x, cancel.rect.x + BUTTON_PADDING);
        assert_eq!(close.label_x, close.rect.x + BUTTON_PADDING + 5.0);
        assert!(
            layout
                .rect
                .contains(close.rect.x, close.rect.y + close.rect.height - 1.0)
        );
    }

    #[test]
    fn the_box_grows_with_its_text_up_to_the_window() {
        let programs: Vec<String> = (0..10).map(|i| format!("program{i}")).collect();
        let names: Vec<&str> = programs.iter().map(String::as_str).collect();
        let dialog = confirm(Target::Window, &names);
        let wide = DialogLayout::new(&dialog, Lang::EnUs, window(2000.0, 600.0), METRICS, width);
        let message = width(&dialog.message(Lang::EnUs));
        assert_eq!(wide.rect.width, message + 2.0 * PADDING);
        assert_eq!(wide.text_width, message);
        let narrow = DialogLayout::new(&dialog, Lang::EnUs, window(500.0, 600.0), METRICS, width);
        assert_eq!(narrow.rect.width, 500.0 - 2.0 * MARGIN);
        assert_eq!(narrow.rect.x, MARGIN);
    }

    #[test]
    fn hits_find_the_buttons_and_the_box() {
        let dialog = confirm(Target::Pane(PaneId(0)), &["vim"]);
        let layout = DialogLayout::new(&dialog, Lang::EnUs, window(1000.0, 600.0), METRICS, width);
        let center = |r: Rect| (r.x + r.width / 2.0, r.y + r.height / 2.0);
        let (x, y) = center(layout.buttons[0].rect);
        assert_eq!(layout.hit(x, y), Some(DialogHit::Button(Answer::Cancel)));
        let (x, y) = center(layout.buttons[1].rect);
        assert_eq!(layout.hit(x, y), Some(DialogHit::Button(Answer::Stop)));
        assert_eq!(
            layout.hit(layout.text_x, layout.title_y),
            Some(DialogHit::Box)
        );
        assert_eq!(layout.hit(0.0, 0.0), None);
    }

    #[test]
    fn the_ssh_dialog_keeps_cached_on_enter_and_cancels_on_escape() {
        let key = |named| SshModeRequest::key(&Key::Named(named));
        assert_eq!(key(NamedKey::Enter), Some(Answer::Ssh(SshMode::Cache)));
        assert_eq!(key(NamedKey::Escape), Some(Answer::Cancel));
        assert_eq!(key(NamedKey::Space), None);
    }

    #[test]
    fn the_ssh_dialog_names_the_host_and_offers_three_modes() {
        let request = SshModeRequest {
            pane: PaneId(0),
            id: 7,
            host: "deploy@prod".to_owned(),
        };
        let layout = DialogLayout::ssh(&request, Lang::EnUs, window(1400.0, 600.0), METRICS, width);
        assert_eq!(layout.title, "Shell integration on deploy@prod");
        assert!(layout.secondary_message);
        assert!(layout.check.is_none());
        let buttons: Vec<(Answer, &str, bool)> = layout
            .buttons
            .iter()
            .map(|b| (b.answer, b.label.as_str(), b.default))
            .collect();
        assert_eq!(
            buttons,
            [
                (Answer::Ssh(SshMode::Off), "Disable", false),
                (Answer::Ssh(SshMode::Ephemeral), "Leave no trace", false),
                (Answer::Ssh(SshMode::Cache), "Keep cached", true),
            ]
        );
    }

    #[test]
    fn replacing_a_layout_offers_cancel_and_replace() {
        let key = |named| ReplaceLayout::key(&Key::Named(named));
        assert_eq!(key(NamedKey::Enter), Some(Answer::Replace));
        assert_eq!(key(NamedKey::Escape), Some(Answer::Cancel));
        assert_eq!(key(NamedKey::Space), None);

        let metrics = UiMetrics {
            line_height: 18.0,
            scale: 1.0,
        };
        let layout = DialogLayout::replace_layout(
            "dev",
            Lang::EnUs,
            Rect::from_size(1000, 600),
            metrics,
            |text| text.chars().count() as f32 * 8.0,
        );
        let buttons: Vec<_> = layout
            .buttons
            .iter()
            .map(|button| (button.answer, button.default))
            .collect();
        assert_eq!(buttons, [(Answer::Cancel, false), (Answer::Replace, true)]);
        assert!(layout.title.to_string().contains("dev"));
    }
}
