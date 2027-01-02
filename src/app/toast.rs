//! The toasts of a session: short notices (about a paste, a program's copy or a failure)
//! stacked, how long each shows, where they are and what closes them.

use std::borrow::Cow;
use std::time::{Duration, Instant};

use crate::assistant::answer::Refusal as CommandRefusal;
use crate::i18n::{self, AssistantMsg, Lang, Msg, SettingsMsg, TerminalMsg, UiText};
use crate::renderer::UiFont;
use crate::renderer::chrome::key_hints::KeyHintsLayout;
use crate::renderer::chrome::shown_keys::ShownKeysLayout;
use crate::renderer::chrome::tab_bar::UiMetrics;
use crate::renderer::chrome::tip::TipLayout;
use crate::renderer::chrome::toast::{self, ToastEntry, ToastLayout, ToastLevel};
use crate::state::history::writer::Problem;
use crate::terminal::layout::Rect;
use crate::terminal::links::Refusal as LinkRefusal;
use crate::terminal::watch::End;
use crate::timeline::rerun::Unavailable;

use super::Session;

/// How long an information toast shows.
const INFO_DURATION: Duration = Duration::from_secs(5);
/// How long an error toast shows.
const ERROR_DURATION: Duration = Duration::from_secs(10);
/// Most toasts shown at once.
const CAPACITY: usize = 3;

/// What a toast says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ToastNotice {
    /// The presentation mode of the window was turned on, with the secrets `masked`.
    PresentationStarted { masked: bool },
    /// Control characters were removed from the pasted text.
    PasteCleaned,
    /// A program wrote the clipboard.
    ProgramCopied,
    /// A program was not let write the clipboard.
    ProgramCopyRefused,
    /// The user allowed a program's write, and it is done.
    Copied,
    /// A tab could not be moved to another window.
    TabNotMoved,
    /// A tab being moved stayed in a detached window.
    TabLeftDetached,
    /// A snippet or a hint holding hidden characters was not inserted; `excerpt` shows
    /// where they are.
    HiddenCharactersRefused { excerpt: String },
    /// `host` (`user@host`) has no command blocks, for the `reason` sent by the
    /// bootstrap script (`shell <name>`, `base64`, `write` or `package`).
    SshUnsupported { host: String, reason: String },
    /// The control mode of this version of tmux (`None` when it is unreadable) is not
    /// supported.
    TmuxTooOld(Option<String>),
    /// The clipboard did not take a text.
    CopyFailed { error: String },
    /// The clipboard did not take an image.
    ImageNotCopied { error: String },
    /// A paste to confirm found a box already open.
    PasteRefused,
    /// `address`, shown escaped, may not be opened.
    AddressRefused {
        address: String,
        reason: LinkRefusal,
    },
    /// Addresses to confirm found a box already open.
    AddressNotOpened,
    /// The path of the dropped file `name` may not be typed.
    PathRefused { name: String },
    /// The shell of a new pane did not start.
    ShellNotStarted { error: String },
    /// The editor `name` did not start.
    EditorNotStarted { name: String, error: String },
    /// `file` could not be written.
    FileNotWritten { file: String, error: String },
    /// A command of the assistant was not inserted.
    CommandNotInserted(CommandRefusal),
    /// A command of the assistant was not run.
    CommandNotRun(CommandRefusal),
    /// The command of a block was not run again.
    BlockNotRerun(Unavailable),
    /// The shell could not go to the directory a block ran in.
    RerunDirectoryFailed { path: String },
    /// A watch stopped by itself.
    WatchEnded(End),
    /// A block to compare with its previous run has none.
    NoPreviousRun,
    /// Neither the pane nor the history has a previous run of the block.
    NoRecordedRun,
    /// The history could not be searched for a previous run.
    HistoryNotRead(Problem),
    /// A block was marked to be compared with another one.
    MarkedForComparison,
}

impl ToastNotice {
    fn level(&self) -> ToastLevel {
        match self {
            Self::PresentationStarted { .. }
            | Self::PasteCleaned
            | Self::ProgramCopied
            | Self::Copied
            | Self::NoPreviousRun
            | Self::NoRecordedRun
            | Self::MarkedForComparison
            | Self::WatchEnded(End::Cleared | End::HostChanged) => ToastLevel::Info,
            Self::ProgramCopyRefused
            | Self::TabNotMoved
            | Self::TabLeftDetached
            | Self::HiddenCharactersRefused { .. }
            | Self::SshUnsupported { .. }
            | Self::TmuxTooOld(_)
            | Self::CopyFailed { .. }
            | Self::ImageNotCopied { .. }
            | Self::PasteRefused
            | Self::AddressRefused { .. }
            | Self::AddressNotOpened
            | Self::PathRefused { .. }
            | Self::ShellNotStarted { .. }
            | Self::EditorNotStarted { .. }
            | Self::FileNotWritten { .. }
            | Self::CommandNotInserted(_)
            | Self::CommandNotRun(_)
            | Self::BlockNotRerun(_)
            | Self::RerunDirectoryFailed { .. }
            | Self::HistoryNotRead(_)
            | Self::WatchEnded(End::DirectoryGone | End::Limit | End::Failed(_)) => {
                ToastLevel::Error
            }
        }
    }

    fn message(&self, lang: Lang) -> Msg {
        // Why the assistant panel disables the button of such a command.
        let why = |refusal: &CommandRefusal| {
            i18n::text(lang, &Msg::Assistant(AssistantMsg::Refusal(*refusal))).to_string()
        };
        match self {
            Self::PresentationStarted { masked } => Msg::Terminal(if *masked {
                TerminalMsg::PresentationStartedMasked
            } else {
                TerminalMsg::PresentationStarted
            }),
            Self::PasteCleaned => Msg::Terminal(TerminalMsg::PasteCleaned),
            Self::ProgramCopied => Msg::Terminal(TerminalMsg::ProgramCopied),
            Self::ProgramCopyRefused => Msg::Terminal(TerminalMsg::ProgramCopyRefused),
            Self::Copied => Msg::Terminal(TerminalMsg::Copied),
            Self::NoPreviousRun => Msg::Terminal(TerminalMsg::CompareNoPreviousRun),
            Self::NoRecordedRun => Msg::Terminal(TerminalMsg::CompareNoRecordedRun),
            Self::HistoryNotRead(problem) => Msg::Settings(match problem {
                Problem::NoKeychain => SettingsMsg::HistoryNoKeychain,
                Problem::Locked => SettingsMsg::HistoryLocked,
                Problem::KeyMissing => SettingsMsg::HistoryKeyMissing,
                Problem::Failed(detail) => SettingsMsg::HistoryFailed {
                    detail: detail.clone(),
                },
            }),
            Self::MarkedForComparison => Msg::Terminal(TerminalMsg::CompareMarked),
            Self::TabNotMoved => Msg::Terminal(TerminalMsg::TabNotMoved),
            Self::TabLeftDetached => Msg::Terminal(TerminalMsg::TabLeftDetached),
            Self::HiddenCharactersRefused { excerpt } => {
                Msg::Terminal(TerminalMsg::HiddenCharactersRefused {
                    text: excerpt.clone(),
                })
            }
            Self::SshUnsupported { host, reason } => {
                let (reason, detail) = reason.split_once(' ').unwrap_or((reason, ""));
                Msg::Terminal(TerminalMsg::SshUnsupported {
                    host: host.clone(),
                    reason: reason.to_owned(),
                    detail: detail.to_owned(),
                })
            }
            Self::TmuxTooOld(version) => Msg::Terminal(TerminalMsg::TmuxTooOld(version.clone())),
            Self::CopyFailed { error } => Msg::Terminal(TerminalMsg::CopyFailed {
                error: error.clone(),
            }),
            Self::ImageNotCopied { error } => Msg::Terminal(TerminalMsg::ImageNotCopied {
                error: error.clone(),
            }),
            Self::PasteRefused => Msg::Terminal(TerminalMsg::PasteRefused),
            Self::AddressRefused { address, reason } => {
                let reason = match reason {
                    LinkRefusal::RemoteFile => "remote-file",
                    LinkRefusal::NoScheme => "no-scheme",
                    LinkRefusal::Scheme => "scheme",
                };
                Msg::Terminal(TerminalMsg::AddressRefused {
                    address: address.clone(),
                    reason: reason.to_owned(),
                })
            }
            Self::AddressNotOpened => Msg::Terminal(TerminalMsg::AddressNotOpened),
            Self::PathRefused { name } => {
                Msg::Terminal(TerminalMsg::PathRefused { name: name.clone() })
            }
            Self::ShellNotStarted { error } => Msg::Terminal(TerminalMsg::ShellNotStarted {
                error: error.clone(),
            }),
            Self::EditorNotStarted { name, error } => {
                Msg::Terminal(TerminalMsg::EditorNotStarted {
                    name: name.clone(),
                    error: error.clone(),
                })
            }
            Self::FileNotWritten { file, error } => Msg::Terminal(TerminalMsg::FileNotWritten {
                file: file.clone(),
                error: error.clone(),
            }),
            Self::CommandNotInserted(refusal) => Msg::Terminal(TerminalMsg::CommandNotInserted {
                reason: why(refusal),
            }),
            Self::CommandNotRun(refusal) => Msg::Terminal(TerminalMsg::CommandNotRun {
                reason: why(refusal),
            }),
            Self::BlockNotRerun(unavailable) => Msg::Terminal(TerminalMsg::CommandNotRun {
                reason: i18n::text(lang, &unavailable.reason()).to_string(),
            }),
            Self::RerunDirectoryFailed { path } => {
                Msg::Terminal(TerminalMsg::RerunDirectoryFailed { path: path.clone() })
            }
            Self::WatchEnded(end) => Msg::Terminal(match end {
                End::DirectoryGone => TerminalMsg::WatchDirectoryGone,
                End::Limit => TerminalMsg::WatchLimit,
                End::Failed(error) => TerminalMsg::WatchFailed {
                    error: error.clone(),
                },
                End::Cleared => TerminalMsg::WatchStoppedCleared,
                End::HostChanged => TerminalMsg::WatchStoppedHost,
            }),
        }
    }
}

/// A toast of the stack.
#[derive(Debug)]
struct Toast {
    id: u64,
    notice: ToastNotice,
    /// When it closes by itself, unless the mouse is over it.
    until: Instant,
}

/// The toast the mouse is over, whose time does not run.
#[derive(Debug, Clone, Copy)]
struct Held {
    id: u64,
    since: Instant,
}

/// The toasts shown, oldest first: [`CAPACITY`] at most, each one a different notice.
#[derive(Debug, Default)]
pub(super) struct ToastStack {
    shown: Vec<Toast>,
    held: Option<Held>,
    next_id: u64,
}

impl ToastStack {
    /// Puts `notice` on top of the stack at `now`, in place of the same notice already
    /// shown, or of the oldest one when the stack is full.
    fn show(&mut self, notice: ToastNotice, now: Instant) {
        self.shown.retain(|toast| toast.notice != notice);
        if self.shown.len() == CAPACITY {
            self.shown.remove(0);
        }
        let until = now
            + match notice.level() {
                ToastLevel::Info => INFO_DURATION,
                ToastLevel::Error => ERROR_DURATION,
            };
        self.shown.push(Toast {
            id: self.next_id,
            notice,
            until,
        });
        self.next_id += 1;
    }

    fn contains(&self, id: u64) -> bool {
        self.shown.iter().any(|toast| toast.id == id)
    }

    fn close(&mut self, id: u64) {
        self.shown.retain(|toast| toast.id != id);
    }

    /// Closes the toasts about a text refused for its hidden characters: returns whether
    /// it closed any.
    fn close_refused_texts(&mut self) -> bool {
        let count = self.shown.len();
        self.shown
            .retain(|toast| !matches!(toast.notice, ToastNotice::HiddenCharactersRefused { .. }));
        self.shown.len() != count
    }

    /// Stops the time of the toast under the mouse, `id`, and gives the one it left
    /// back the time spent there.
    fn hold(&mut self, id: Option<u64>, now: Instant) {
        if self.held.map(|held| held.id) == id {
            return;
        }
        if let Some(held) = self.held.take()
            && let Some(toast) = self.shown.iter_mut().find(|toast| toast.id == held.id)
        {
            toast.until += now.saturating_duration_since(held.since);
        }
        self.held = id.map(|id| Held { id, since: now });
    }

    fn is_held(&self, id: u64) -> bool {
        self.held.is_some_and(|held| held.id == id)
    }

    /// Closes the toasts whose time is up: returns whether it closed any.
    fn expire(&mut self, now: Instant) -> bool {
        let count = self.shown.len();
        let held = self.held.map(|held| held.id);
        self.shown
            .retain(|toast| held == Some(toast.id) || toast.until > now);
        self.shown.len() != count
    }

    /// When the next toast is due to close, `None` when there is none, or only the one
    /// under the mouse.
    fn deadline(&self) -> Option<Instant> {
        self.shown
            .iter()
            .filter(|toast| !self.is_held(toast.id))
            .map(|toast| toast.until)
            .min()
    }
}

/// The part of the panes `area` above the other card of the bottom right corner, the
/// bubble of a tip or the hints of the keys, whose top is `floor`.
fn above(area: Rect, floor: Option<f32>) -> Rect {
    match floor {
        Some(floor) => Rect {
            height: (floor - area.y).max(0.0),
            ..area
        },
        None => area,
    }
}

/// The height the toasts of `area` stay above so as not to be covered by the card of the
/// keys, `None` when the card is not under their corner.
fn clear_of_keys(card: &ShownKeysLayout, area: Rect, metrics: UiMetrics) -> Option<f32> {
    let reach = card.rect.x + card.rect.width;
    (reach > area.x + area.width - toast::column_width(metrics)).then_some(card.rect.y)
}

/// Stacks `entries` above `floor` (see [`above`]), or over the whole `area` when more
/// of them find room there.
fn place(
    entries: &[ToastEntry<'_>],
    area: Rect,
    floor: Option<f32>,
    metrics: UiMetrics,
    mut measure: impl FnMut(&str) -> f32,
) -> Vec<ToastLayout> {
    let cards = toast::stack(entries, above(area, floor), metrics, &mut measure);
    if cards.len() == entries.len() {
        return cards;
    }
    let over = toast::stack(entries, area, metrics, &mut measure);
    if over.len() > cards.len() {
        over
    } else {
        cards
    }
}

impl Session {
    /// Shows `notice` in the corner of the panes.
    pub(super) fn show_toast(&mut self, notice: ToastNotice) {
        self.toasts.show(notice, Instant::now());
        self.window.request_redraw();
    }

    /// Closes what says a text was refused, once another one is let through.
    pub(super) fn close_refused_texts(&mut self) {
        if self.toasts.close_refused_texts() {
            self.forget_closed_toasts();
            self.update_pointer();
        }
    }

    /// Closes the toasts whose time is up. Returns when the next one is.
    pub(super) fn toast_tick(&mut self, now: Instant) -> Option<Instant> {
        if self.toasts.expire(now) {
            self.forget_closed_toasts();
        }
        self.toasts.deadline()
    }

    /// Whether the mouse is over the toast `id`, which then stays, or over none.
    pub(super) fn hover_toast(&mut self, id: Option<u64>) {
        self.toasts.hold(id, Instant::now());
        if id != self.toast_hovered {
            self.toast_hovered = id;
            self.window.request_redraw();
        }
    }

    /// The toasts laid out over the panes, above `tip` and `key_hints`, which are in the
    /// same corner, and above `shown_keys` when it reaches it, when there is room.
    pub(super) fn toast_layouts(
        &mut self,
        tip: Option<&TipLayout>,
        key_hints: Option<&KeyHintsLayout>,
        shown_keys: Option<&ShownKeysLayout>,
    ) -> Vec<ToastLayout> {
        if self.toasts.shown.is_empty() {
            return Vec::new();
        }
        let floor = tip.map(|tip| tip.rect.y).or_else(|| {
            key_hints.map(|hints| {
                let badge = hints.badge.rect.y;
                hints
                    .help
                    .as_ref()
                    .map_or(badge, |help| help.rect.y.min(badge))
            })
        });
        let messages: Vec<_> = self
            .toasts
            .shown
            .iter()
            .map(|toast| {
                let message = i18n::text(self.lang, &toast.notice.message(self.lang));
                // A file name, an address or an error may hold a secret.
                match self.masked(&message) {
                    Cow::Owned(masked) => UiText::user(masked),
                    Cow::Borrowed(_) => message,
                }
            })
            .collect();
        let entries: Vec<ToastEntry<'_>> = self
            .toasts
            .shown
            .iter()
            .zip(&messages)
            .map(|(toast, message)| ToastEntry {
                id: toast.id,
                level: toast.notice.level(),
                message,
            })
            .collect();
        let area = self.geometry().area;
        let metrics = self.ui_metrics(UiFont::Chrome);
        let keys_floor = shown_keys.and_then(|card| clear_of_keys(card, area, metrics));
        let floor = floor.into_iter().chain(keys_floor).reduce(f32::min);
        let renderer = &mut self.renderer;
        let mut cards = place(&entries, area, floor, metrics, |text: &str| {
            renderer.ui_text_width(UiFont::Chrome, text)
        });
        for card in &mut cards {
            card.hovered = self.toast_hovered == Some(card.id);
        }
        cards
    }

    /// The toast drawn last that the mouse is over.
    pub(super) fn toast_under_mouse(&self) -> Option<u64> {
        let (x, y) = self.mouse_pixel();
        self.toasts_drawn
            .iter()
            .find(|toast| toast.rect.contains(x, y))
            .map(|toast| toast.id)
    }

    /// Keeps the toasts just drawn for the mouse. When they moved, what is under the
    /// mouse may have changed.
    pub(super) fn toasts_painted(&mut self, cards: Vec<ToastLayout>) {
        let moved = !cards
            .iter()
            .map(|card| (card.id, card.rect))
            .eq(self.toasts_drawn.iter().map(|card| (card.id, card.rect)));
        self.toasts_drawn = cards;
        if moved {
            self.update_pointer();
        }
    }

    /// A click on the toast `id`.
    pub(super) fn close_toast(&mut self, id: u64) {
        self.toasts.close(id);
        self.forget_closed_toasts();
        self.update_pointer();
    }

    /// Takes the closed toasts from the mouse; the others stay where they are drawn
    /// until the next frame.
    fn forget_closed_toasts(&mut self) {
        self.toasts_drawn
            .retain(|card| self.toasts.contains(card.id));
        if self
            .toast_hovered
            .is_some_and(|id| !self.toasts.contains(id))
        {
            self.toast_hovered = None;
        }
        self.window.request_redraw();
    }
}

#[cfg(test)]
mod tests;
