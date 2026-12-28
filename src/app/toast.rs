//! The toast of a session: a short notice (about a paste or a program's copy), how long
//! it shows, where it is and what closes it.

use std::time::{Duration, Instant};

use crate::i18n::{self, Msg, TerminalMsg};
use crate::renderer::UiFont;
use crate::renderer::chrome::key_hints::KeyHintsLayout;
use crate::renderer::chrome::tip::TipLayout;
use crate::renderer::chrome::toast::ToastLayout;
use crate::terminal::layout::Rect;

use super::Session;

/// How long a toast shows.
const DURATION: Duration = Duration::from_secs(5);

/// What a toast says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ToastNotice {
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
}

impl ToastNotice {
    fn message(self) -> Msg {
        match self {
            Self::PasteCleaned => Msg::Terminal(TerminalMsg::PasteCleaned),
            Self::ProgramCopied => Msg::Terminal(TerminalMsg::ProgramCopied),
            Self::ProgramCopyRefused => Msg::Terminal(TerminalMsg::ProgramCopyRefused),
            Self::Copied => Msg::Terminal(TerminalMsg::Copied),
            Self::TabNotMoved => Msg::Terminal(TerminalMsg::TabNotMoved),
            Self::TabLeftDetached => Msg::Terminal(TerminalMsg::TabLeftDetached),
        }
    }
}

/// The toast shown, and until when.
#[derive(Debug, Default)]
pub(super) struct ToastTimer {
    shown: Option<(ToastNotice, Instant)>,
}

impl ToastTimer {
    /// Shows `notice` for [`DURATION`] from `now`, in place of the toast already shown.
    fn show(&mut self, notice: ToastNotice, now: Instant) {
        self.shown = Some((notice, now + DURATION));
    }

    fn notice(&self) -> Option<ToastNotice> {
        self.shown.map(|(notice, _)| notice)
    }

    fn close(&mut self) {
        self.shown = None;
    }

    /// Closes the toast once its time is up: returns whether it just did.
    fn expire(&mut self, now: Instant) -> bool {
        let expired = self.deadline().is_some_and(|until| until <= now);
        if expired {
            self.close();
        }
        expired
    }

    /// When the toast is due to close, `None` without toast.
    fn deadline(&self) -> Option<Instant> {
        self.shown.map(|(_, until)| until)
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

impl Session {
    /// Shows `notice` in the corner of the panes.
    pub(super) fn show_toast(&mut self, notice: ToastNotice) {
        self.toast.show(notice, Instant::now());
        self.window.request_redraw();
    }

    /// Closes the toast once its time is up. Returns when that is.
    pub(super) fn toast_tick(&mut self, now: Instant) -> Option<Instant> {
        if self.toast.expire(now) {
            self.forget_toast();
        }
        self.toast.deadline()
    }

    /// The toast laid out over the panes, above `tip` and `key_hints`, which are in the
    /// same corner, when there is room; `None` without toast.
    pub(super) fn toast_layout(
        &mut self,
        tip: Option<&TipLayout>,
        key_hints: Option<&KeyHintsLayout>,
    ) -> Option<ToastLayout> {
        let notice = self.toast.notice().filter(|_| !self.settings_shown())?;
        let floor = tip.map(|tip| tip.rect.y).or_else(|| {
            key_hints.map(|hints| {
                let badge = hints.badge.rect.y;
                hints
                    .help
                    .as_ref()
                    .map_or(badge, |help| help.rect.y.min(badge))
            })
        });
        let message = i18n::text(self.lang, &notice.message());
        let area = self.geometry().area;
        let metrics = self.ui_metrics(UiFont::Chrome);
        let renderer = &mut self.renderer;
        let mut measure = |text: &str| renderer.ui_text_width(UiFont::Chrome, text);
        let mut layout = ToastLayout::new(&message, above(area, floor), metrics, &mut measure)
            .or_else(|| ToastLayout::new(&message, area, metrics, &mut measure))?;
        layout.hovered = self.toast_hovered;
        Some(layout)
    }

    /// Whether the mouse is over the toast drawn last.
    pub(super) fn toast_under_mouse(&self) -> bool {
        let (x, y) = self.mouse_pixel();
        self.toast_drawn
            .as_ref()
            .is_some_and(|toast| toast.rect.contains(x, y))
    }

    /// A click on the toast.
    pub(super) fn close_toast(&mut self) {
        self.toast.close();
        self.forget_toast();
        self.update_pointer();
    }

    fn forget_toast(&mut self) {
        self.toast_drawn = None;
        self.toast_hovered = false;
        self.window.request_redraw();
    }
}

#[cfg(test)]
mod tests;
