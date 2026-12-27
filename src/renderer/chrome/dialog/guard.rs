//! An action held until the user allows it (pure): what is asked, the text shown, a
//! preview of what would happen, and the keys of its dialog.
//!
//! Its two buttons are "Cancel" and the action. "Cancel" has the focus when the dialog
//! opens: `Enter` allows nothing unless the user moved the focus first.

use crate::i18n::ActionMsg;
use winit::keyboard::{Key, NamedKey};

use super::Answer;
use crate::i18n::{self, Lang, Msg, TerminalMsg, UiText};
use crate::input::hidden;
use crate::terminal::PaneId;

/// Most lines a preview shows.
const PREVIEW_LINES: usize = 8;
/// Most characters of a line of a preview: more than any window shows.
const PREVIEW_COLUMNS: usize = 512;
/// What a tab of a previewed line shows as.
const TAB: &str = "    ";
/// Most lines one address takes.
pub(super) const ADDRESS_LINES: usize = 12;
/// Most characters of a line of an address, whatever the width of the window.
pub(super) const ADDRESS_COLUMNS: usize = 80;
/// Stands for the middle of an address cut out; addresses are written in ASCII, so it
/// cannot be one of their characters.
const CUT: char = '…';

/// The lines framed in the dialog of a [`GuardRequest`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Preview {
    pub lines: Vec<String>,
    /// The lines left out after [`Self::lines`].
    pub more: usize,
}

impl Preview {
    /// The first lines of the pasted `text`, control characters left out as the paste
    /// leaves them out, hidden characters written as `<U+XXXX>`.
    fn of_text(text: &str) -> Self {
        Self::of_lines(text, false)
    }

    /// The first lines of a `text` a program copies: it reaches the clipboard as it
    /// is, so control characters are written as `<U+XXXX>` too.
    fn of_copy(text: &str) -> Self {
        Self::of_lines(text, true)
    }

    fn of_lines(text: &str, show_controls: bool) -> Self {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let mut all = text.lines();
        let lines = all
            .by_ref()
            .take(PREVIEW_LINES)
            .map(|line| shown_line(line, show_controls))
            .collect();
        Self {
            lines,
            more: all.count(),
        }
    }

    /// One line per address of `addresses`, whole, everything but printable ASCII
    /// written `%XX` so that no character passes for another. The layout folds them
    /// (see [`fold_addresses`]).
    fn of_addresses(addresses: &[String]) -> Self {
        Self {
            lines: addresses.iter().map(|a| escaped_address(a)).collect(),
            more: 0,
        }
    }

    /// Every line, shown or left out.
    fn count(&self) -> usize {
        self.lines.len() + self.more
    }
}

/// One line of a text as the preview shows it, control characters but tabs written
/// out with `show_controls`, left out without.
fn shown_line(line: &str, show_controls: bool) -> String {
    let mut chars = line
        .chars()
        .filter(|&c| show_controls || !c.is_control() || c == '\t');
    let kept: String = chars.by_ref().take(PREVIEW_COLUMNS).collect();
    let mut shown = String::new();
    for c in hidden::reveal(&kept).chars() {
        match c {
            '\t' => shown.push_str(TAB),
            c if c.is_control() => shown.push_str(&format!("<U+{:04X}>", u32::from(c))),
            c => shown.push(c),
        }
    }
    if chars.next().is_some() {
        shown.push('…');
    }
    shown
}

/// `address` with every byte but printable ASCII written `%XX`, blanks included.
fn escaped_address(address: &str) -> String {
    let mut escaped = String::with_capacity(address.len());
    for byte in address.bytes() {
        if byte.is_ascii_graphic() {
            escaped.push(char::from(byte));
        } else {
            escaped.push_str(&format!("%{byte:02X}"));
        }
    }
    escaped
}

/// The lines of the escaped `addresses`, each folded at `columns` characters on at most
/// `limit` lines, its middle cut out beyond, a blank line between two addresses.
pub(super) fn fold_addresses(addresses: &[String], columns: usize, limit: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for address in addresses {
        if !lines.is_empty() {
            lines.push(String::new());
        }
        lines.extend(fold_address(address, columns.max(3), limit.max(1)));
    }
    lines
}

/// One escaped, hence ASCII, `address` folded: its start and end are always shown.
fn fold_address(address: &str, columns: usize, limit: usize) -> Vec<String> {
    let chunks = |text: &str| -> Vec<String> {
        text.as_bytes()
            .chunks(columns)
            .map(|chunk| String::from_utf8_lossy(chunk).into_owned())
            .collect()
    };
    if address.len() <= columns.saturating_mul(limit) {
        return chunks(address);
    }
    // Too few lines to give the cut its own: it goes in the middle of one.
    if limit < 3 {
        let kept = columns - 1;
        let (head, tail) = (kept - kept / 2, kept / 2);
        let end = &address[address.len() - tail..];
        return vec![format!("{}{CUT}{end}", &address[..head])];
    }
    let kept = limit - 1;
    let (head, tail) = (kept - kept / 2, kept / 2);
    let mut lines = chunks(&address[..head * columns]);
    lines.push(CUT.to_string());
    lines.extend(chunks(&address[address.len() - tail * columns..]));
    lines
}

/// What the dialog allows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuardAction {
    /// Pasting `text` into `targets`, the panes input went to when the paste was asked.
    Paste { text: String, targets: Vec<PaneId> },
    /// Writing `text`, copied by a program of `pane`, to the clipboard.
    ClipboardWrite { text: String, pane: PaneId },
    /// Opening `addresses`, set by a program of `pane` with a scheme which asks first.
    OpenLinks {
        addresses: Vec<String>,
        pane: PaneId,
    },
}

/// An action waiting for the user's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuardRequest {
    pub action: GuardAction,
    /// Shown under the message; worked out once, when the request is made.
    pub preview: Preview,
    /// The focused button: [`Answer::Cancel`] or [`Answer::Accept`].
    pub focus: Answer,
    /// "Don't ask again" is checked, for the actions which offer it.
    pub dont_ask: bool,
}

impl GuardRequest {
    fn new(action: GuardAction, preview: Preview) -> Self {
        Self {
            action,
            preview,
            focus: Answer::Cancel,
            dont_ask: false,
        }
    }

    /// The confirmation before `text` is pasted into `targets`.
    pub fn paste(text: String, targets: Vec<PaneId>) -> Self {
        let preview = Preview::of_text(&text);
        Self::new(GuardAction::Paste { text, targets }, preview)
    }

    /// The confirmation before `text`, copied by a program of `pane`, reaches the
    /// clipboard.
    pub fn clipboard_write(text: String, pane: PaneId) -> Self {
        let preview = Preview::of_copy(&text);
        Self::new(GuardAction::ClipboardWrite { text, pane }, preview)
    }

    /// The confirmation before `addresses`, links of a program of `pane`, are opened.
    pub fn open_links(addresses: Vec<String>, pane: PaneId) -> Self {
        let preview = Preview::of_addresses(&addresses);
        Self::new(GuardAction::OpenLinks { addresses, pane }, preview)
    }

    /// Handles `key`: `Tab` and the arrows move the focus, `Enter` gives the answer of
    /// the focused button, `Escape` cancels, `Space` toggles "Don't ask again". `None`
    /// for a key that answers nothing.
    pub fn key(&mut self, key: &Key) -> Option<Answer> {
        match key {
            Key::Named(NamedKey::Enter) => return Some(self.focus),
            Key::Named(NamedKey::Escape) => return Some(Answer::Cancel),
            Key::Named(NamedKey::Space) => self.toggle_dont_ask(),
            Key::Named(NamedKey::Tab) => {
                self.focus = match self.focus {
                    Answer::Cancel => Answer::Accept,
                    _ => Answer::Cancel,
                };
            }
            Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowUp) => self.focus = Answer::Cancel,
            Key::Named(NamedKey::ArrowRight | NamedKey::ArrowDown) => self.focus = Answer::Accept,
            _ => {}
        }
        None
    }

    /// Checks or unchecks "Don't ask again", when the action offers it.
    pub fn toggle_dont_ask(&mut self) {
        if self.offers_dont_ask() {
            self.dont_ask = !self.dont_ask;
        }
    }

    /// Whether the dialog has a "Don't ask again" box.
    pub fn offers_dont_ask(&self) -> bool {
        match self.action {
            GuardAction::Paste { .. } => true,
            GuardAction::ClipboardWrite { .. } | GuardAction::OpenLinks { .. } => false,
        }
    }

    /// Whether `answer` stops the questions before the next pastes: only an allowed
    /// paste with the box checked.
    pub fn stops_paste_questions(&self, answer: Answer) -> bool {
        matches!(self.action, GuardAction::Paste { .. })
            && self.dont_ask
            && answer == Answer::Accept
    }

    /// Whether what the request acts on is gone, `open` telling whether a pane still
    /// exists: the dialog then has nothing left to ask.
    pub fn abandoned(&self, open: impl Fn(PaneId) -> bool) -> bool {
        match &self.action {
            GuardAction::Paste { targets, .. } => !targets.iter().any(|&id| open(id)),
            GuardAction::ClipboardWrite { pane, .. } | GuardAction::OpenLinks { pane, .. } => {
                !open(*pane)
            }
        }
    }

    pub fn title(&self, lang: Lang) -> UiText {
        match self.action {
            GuardAction::Paste { .. } => i18n::text(
                lang,
                &Msg::Terminal(TerminalMsg::PasteDialogTitle {
                    count: self.preview.count(),
                }),
            ),
            GuardAction::ClipboardWrite { .. } => {
                i18n::text(lang, &Msg::Terminal(TerminalMsg::ClipboardDialogTitle))
            }
            GuardAction::OpenLinks { .. } => i18n::text(
                lang,
                &Msg::Terminal(TerminalMsg::OpenLinksDialogTitle {
                    count: self.preview.count(),
                }),
            ),
        }
    }

    pub fn message(&self, lang: Lang) -> UiText {
        match self.action {
            GuardAction::Paste { .. } => {
                i18n::text(lang, &Msg::Terminal(TerminalMsg::PasteDialogMessage))
            }
            GuardAction::ClipboardWrite { .. } => {
                i18n::text(lang, &Msg::Terminal(TerminalMsg::ClipboardDialogMessage))
            }
            GuardAction::OpenLinks { .. } => {
                i18n::text(lang, &Msg::Terminal(TerminalMsg::OpenLinksDialogMessage))
            }
        }
    }

    /// The label of the button which allows the action.
    pub fn accept_label(&self, lang: Lang) -> UiText {
        match self.action {
            GuardAction::Paste { .. } => i18n::text(lang, &Msg::Action(ActionMsg::Paste)),
            GuardAction::ClipboardWrite { .. } => i18n::text(lang, &Msg::Action(ActionMsg::Copy)),
            GuardAction::OpenLinks { .. } => i18n::text(lang, &Msg::Action(ActionMsg::HintOpen)),
        }
    }
}

#[cfg(test)]
mod tests;
