//! Copy and paste of a session: the clipboard and the primary selection.

#[cfg(target_os = "linux")]
use arboard::{GetExtLinux, LinuxClipboardKind, SetExtLinux};

use crate::input::hidden;
use crate::platform::clipboard::{self, Content};
use crate::renderer::chrome::dialog::GuardRequest;
use crate::terminal::PaneId;
use crate::terminal::pane::Pane;
use crate::timeline::block_actions::Part;
use alacritty_terminal::term::TermMode;

use super::{Overlay, Session};

impl Session {
    pub(super) fn paste(&mut self) {
        self.reset_blink();
        let Some(text) = self
            .clipboard
            .as_mut()
            .and_then(|c| clipboard::text_or_log(c.get_text(), log::Level::Warn))
        else {
            return;
        };
        let targets = self.workspace.input_targets();
        self.paste_external(text, targets);
    }

    /// Pastes `text`, which comes from outside (clipboard, primary selection, hint),
    /// into `targets`. A text with a line break which one of them would run at once
    /// waits for the user's answer first, unless `clipboard.confirm_paste` is off.
    pub(super) fn paste_external(&mut self, text: String, targets: Vec<PaneId>) {
        let bracketed = targets.iter().filter_map(|&id| {
            let pane = self.workspace.pane(id)?;
            Some(pane.mode().contains(TermMode::BRACKETED_PASTE))
        });
        if !needs_confirmation(self.confirm_paste, &text, bracketed) {
            self.send_paste_to(&text, &targets);
            return;
        }
        // The content of an open box never changes under the user's click.
        if self.overlay.is_some() {
            log::warn!("text not pasted: a box is open over the window");
            return;
        }
        self.overlay = Some(Overlay::Guard(GuardRequest::paste(text, targets)));
        self.window.request_redraw();
        self.update_pointer();
    }

    /// Pastes `text`, made by Graphene itself (a dropped path), at once into every pane
    /// typed input goes to.
    pub(super) fn paste_text(&mut self, text: &str) {
        let targets = self.workspace.input_targets();
        self.send_paste_to(text, &targets);
    }

    /// Pastes `text` into each of `targets` still open, each bracketing it with its own
    /// mode.
    pub(super) fn send_paste_to(&mut self, text: &str, targets: &[PaneId]) {
        let workspace = &mut self.workspace;
        let removed = send_each(targets, |id| {
            workspace
                .pane_mut(id)
                .is_some_and(|pane| pane.send_paste(text))
        });
        if removed {
            self.show_paste_toast();
        }
    }

    /// Pastes `text`, a snippet, into `targets`, unless it holds hidden characters.
    pub(super) fn insert_untyped(&mut self, text: &str, targets: &[PaneId]) {
        if self.accept_untyped(text) {
            self.send_paste_to(text, targets);
        }
    }

    /// Whether `text`, which the user did not type (a snippet, a hint), may be pasted:
    /// one holding hidden characters reaches no pane, and a banner shows it.
    pub(super) fn accept_untyped(&mut self, text: &str) -> bool {
        match check_untyped(text) {
            Ok(()) => {
                if self.refused_text.take().is_some() {
                    self.relayout();
                }
                true
            }
            Err(excerpt) => {
                log::warn!("text not inserted: it holds hidden characters");
                self.refused_text = Some(excerpt);
                self.relayout();
                false
            }
        }
    }

    /// Writes the cleaned selection to the clipboard. Without selection, the shortcut is
    /// still swallowed so it never sends `^C`.
    pub(super) fn copy(&mut self) {
        match self.workspace.active_pane().and_then(Pane::copy_content) {
            Some(Content::Text(text)) => self.set_clipboard(Some(text)),
            Some(Content::Image { text, png }) => {
                #[cfg(target_os = "linux")]
                let result = clipboard::set_text_and_image(text.clone(), png);
                #[cfg(target_os = "macos")]
                let result = self
                    .clipboard
                    .as_mut()
                    .ok_or_else(|| anyhow::anyhow!("clipboard unavailable"))
                    .and_then(|clipboard| clipboard::set_image(clipboard, &png));

                if let Err(error) = result {
                    log::warn!("image copy failed, copying the text only: {error:#}");
                    self.set_clipboard(text);
                }
            }
            None => {}
        }
    }

    /// Copies one part of the target block to the clipboard. An empty part leaves the
    /// clipboard untouched.
    pub(super) fn copy_block_part(&mut self, part: Part) {
        let text = self
            .workspace
            .active_pane()
            .and_then(|pane| pane.block_part_text(part));
        self.set_clipboard(text);
    }

    pub(super) fn set_clipboard(&mut self, text: Option<String>) {
        let Some(text) = text else {
            return;
        };
        if let Some(Err(error)) = self.clipboard.as_mut().map(|c| c.set_text(text)) {
            log::warn!("copy failed: {error}");
        }
    }

    pub(super) fn set_primary(&mut self, text: String) {
        #[cfg(target_os = "linux")]
        {
            let Some(clipboard) = self.clipboard.as_mut() else {
                return;
            };
            // Some Wayland compositors do not support the primary selection.
            if let Err(error) = clipboard
                .set()
                .clipboard(LinuxClipboardKind::Primary)
                .text(text)
            {
                log::debug!("primary selection unavailable: {error}");
            }
        }
        #[cfg(not(target_os = "linux"))]
        let _ = text;
    }

    pub(super) fn paste_primary(&mut self) {
        self.reset_blink();
        #[cfg(target_os = "linux")]
        {
            let Some(clipboard) = self.clipboard.as_mut() else {
                return;
            };
            let text = match clipboard
                .get()
                .clipboard(LinuxClipboardKind::Primary)
                .text()
            {
                Ok(text) => text,
                Err(error) => {
                    log::debug!("primary selection unavailable: {error}");
                    return;
                }
            };
            let targets = self.workspace.input_targets();
            self.paste_external(text, targets);
        }
    }
}

/// Whether pasting `text` waits for the user's answer: `confirm` is
/// `clipboard.confirm_paste`, `bracketed` says for each target pane whether it protects
/// pastes.
fn needs_confirmation(
    confirm: bool,
    text: &str,
    mut bracketed: impl Iterator<Item = bool>,
) -> bool {
    confirm && text.contains(['\n', '\r']) && bracketed.any(|protected| !protected)
}

/// The error is what to show of `text` when it holds hidden characters.
fn check_untyped(text: &str) -> Result<(), String> {
    if hidden::find(text).is_empty() {
        Ok(())
    } else {
        Err(hidden::excerpt(text))
    }
}

/// Runs `send` on each of `targets`; whether one of them removed control characters.
fn send_each(targets: &[PaneId], mut send: impl FnMut(PaneId) -> bool) -> bool {
    // Not `any`: every pane gets the text.
    targets
        .iter()
        .fold(false, |removed, &id| send(id) | removed)
}

#[cfg(test)]
mod tests;
