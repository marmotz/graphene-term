//! Copy and paste of a session: the clipboard and the primary selection.

#[cfg(target_os = "linux")]
use arboard::{GetExtLinux, LinuxClipboardKind, SetExtLinux};

use crate::input::hidden;
use crate::platform::clipboard::{self, Content};
use crate::terminal::PaneId;
use crate::terminal::pane::Pane;
use crate::timeline::block_actions::Part;

use super::Session;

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
        self.paste_text(&text);
    }

    /// Pastes `text` into every pane typed input goes to, each bracketing it with its
    /// own mode.
    pub(super) fn paste_text(&mut self, text: &str) {
        let mut removed = false;
        for id in self.workspace.input_targets() {
            if let Some(pane) = self.workspace.pane_mut(id) {
                // Not `||`: every pane gets the text.
                removed |= pane.send_paste(text);
            }
        }
        if removed {
            self.show_paste_toast();
        }
    }

    /// Pastes `text`, which the user did not type (a snippet, a hint), into `targets`,
    /// unless it holds hidden characters: it then reaches no pane, and a banner shows it.
    pub(super) fn insert_untyped(&mut self, text: &str, targets: &[PaneId]) {
        let workspace = &mut self.workspace;
        let sent = send_untyped(text, targets, |id| {
            workspace
                .pane_mut(id)
                .is_some_and(|pane| pane.send_paste(text))
        });
        match sent {
            Ok(removed) => {
                if self.refused_text.take().is_some() {
                    self.relayout();
                }
                if removed {
                    self.show_paste_toast();
                }
            }
            Err(excerpt) => {
                log::warn!("text not inserted: it holds hidden characters");
                self.refused_text = Some(excerpt);
                self.relayout();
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
            self.paste_text(&text);
        }
    }
}

/// Runs `send`, which pastes `text`, on each of `targets`, unless `text` holds hidden
/// characters: the error is then what to show of it. Otherwise, whether a `send`
/// removed control characters.
fn send_untyped(
    text: &str,
    targets: &[PaneId],
    mut send: impl FnMut(PaneId) -> bool,
) -> Result<bool, String> {
    if !hidden::find(text).is_empty() {
        return Err(hidden::excerpt(text));
    }
    // Not `any`: every pane gets the text.
    Ok(targets
        .iter()
        .fold(false, |removed, &id| send(id) | removed))
}

#[cfg(test)]
mod tests;
