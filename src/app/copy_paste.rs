//! Copy and paste of a session: the clipboard and the primary selection.

#[cfg(target_os = "linux")]
use arboard::{GetExtLinux, LinuxClipboardKind, SetExtLinux};

use crate::input::hidden;
use crate::platform::clipboard::{self, Content};
use crate::renderer::chrome::dialog::{GuardRequest, RerunDirectory};
use crate::terminal::PaneId;
use crate::terminal::pane::Pane;
use crate::timeline::BlockId;
use crate::timeline::block_actions::Part;
use crate::timeline::rerun::{RunIn, Unavailable};
use alacritty_terminal::term::TermMode;

use super::clipboard_policy::{self, Decision};
use super::toast::ToastNotice;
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
            self.show_toast(ToastNotice::PasteRefused);
            return;
        }
        self.overlay = Some(Overlay::Guard(GuardRequest::paste(text, targets)));
        self.window.request_redraw();
        self.update_pointer();
    }

    /// A program of `pane` asks to put `text` in the clipboard (OSC 52).
    pub(super) fn program_copies(&mut self, pane: PaneId, text: String) {
        let active = self.workspace.active_pane_id() == Some(pane);
        match clipboard_policy::decide(self.program_write, self.focused, active) {
            Decision::Write => {
                if self.set_clipboard(Some(text)) {
                    self.show_toast(ToastNotice::ProgramCopied);
                }
            }
            // The content of an open box never changes under the user's click.
            Decision::Ask if self.overlay.is_some() => {
                self.refuse_program_copy("a box is open over the window");
            }
            Decision::Ask => {
                self.overlay = Some(Overlay::Guard(GuardRequest::clipboard_write(text, pane)));
                self.window.request_redraw();
                self.update_pointer();
            }
            Decision::RefuseUnfocused => {
                self.refuse_program_copy("it is not in the active pane of a focused window");
            }
            Decision::Deny => log::debug!("a program's clipboard write was denied"),
        }
    }

    fn refuse_program_copy(&mut self, reason: &str) {
        log::warn!("a program's clipboard write was refused: {reason}");
        self.show_toast(ToastNotice::ProgramCopyRefused);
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
            self.show_toast(ToastNotice::PasteCleaned);
        }
    }

    /// Pastes `text`, a snippet, into `targets`, unless it holds hidden characters.
    pub(super) fn insert_untyped(&mut self, text: &str, targets: &[PaneId]) {
        // What is inserted is shown.
        self.leave_comparison();
        if self.accept_untyped(text) {
            self.send_paste_to(text, targets);
        }
    }

    /// Runs `command`, suggested under a failed block, at the prompt of `target`. What
    /// is typed there is put aside and comes back at the next prompt.
    pub(super) fn run_suggestion(&mut self, command: &str, target: PaneId) {
        let Some(pane) = self.workspace.pane_mut(target) else {
            return;
        };
        match pane.execute_command(command) {
            Ok(()) => self.reset_blink(),
            Err(refusal) => {
                log::warn!("the command was not run: {refusal:?}");
                self.show_toast(ToastNotice::CommandNotRun(refusal));
            }
        }
        self.window.request_redraw();
    }

    /// Runs the command of block `block` of `target` again, of its last target block
    /// without one; a toast tells why it cannot be. When the prompt is no longer in the
    /// directory of the block, a dialog asks where to run it first.
    pub(super) fn rerun_block(&mut self, target: PaneId, block: Option<BlockId>) {
        let Some(pane) = self.workspace.pane_mut(target) else {
            return;
        };
        let Some(block) = block.or_else(|| pane.rerun_target()) else {
            self.block_not_rerun(Unavailable::NoCommand);
            return;
        };
        if let Some(unavailable) = pane.rerun_unavailable(block) {
            self.block_not_rerun(unavailable);
        } else if let Some(directories) = pane.rerun_directories(block) {
            self.overlay = Some(Overlay::RerunDirectory(RerunDirectory {
                pane: target,
                block,
                directories,
            }));
            self.update_pointer();
            self.window.request_redraw();
        } else {
            self.run_block(target, block, RunIn::Here);
        }
    }

    /// Runs the command of block `block` of `target` again in `place`, checked again:
    /// the pane may have changed since a dialog opened.
    pub(super) fn run_block(&mut self, target: PaneId, block: BlockId, place: RunIn) {
        let Some(pane) = self.workspace.pane_mut(target) else {
            return;
        };
        match pane.rerun_block(block, place) {
            Ok(()) => self.reset_blink(),
            Err(unavailable) => self.block_not_rerun(unavailable),
        }
        self.window.request_redraw();
    }

    /// Reconnects the dropped connection of `target`, or says why it cannot.
    pub(super) fn reconnect(&mut self, target: PaneId) {
        let Some(pane) = self.workspace.pane_mut(target) else {
            return;
        };
        match pane.reconnect() {
            Ok(()) => self.reset_blink(),
            Err(unavailable) => self.block_not_rerun(unavailable),
        }
        self.window.request_redraw();
    }

    fn block_not_rerun(&mut self, unavailable: Unavailable) {
        log::warn!("the command was not run again: {unavailable:?}");
        self.show_toast(ToastNotice::BlockNotRerun(unavailable));
        self.window.request_redraw();
    }

    /// Whether `text`, which the user did not type (a snippet, a hint), may be pasted:
    /// one holding hidden characters reaches no pane, and a toast shows it.
    pub(super) fn accept_untyped(&mut self, text: &str) -> bool {
        match check_untyped(text) {
            Ok(()) => {
                self.close_refused_texts();
                true
            }
            Err(excerpt) => {
                log::warn!("text not inserted: it holds hidden characters");
                self.show_toast(ToastNotice::HiddenCharactersRefused { excerpt });
                false
            }
        }
    }

    /// Writes the cleaned selection to the clipboard. Without selection, the shortcut is
    /// still swallowed so it never sends `^C`.
    pub(super) fn copy(&mut self) {
        match self.workspace.active_pane().and_then(Pane::copy_content) {
            Some(Content::Text(text)) => {
                self.set_clipboard(Some(text));
            }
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
                    self.show_toast(ToastNotice::ImageNotCopied {
                        error: format!("{error:#}"),
                    });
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

    /// Writes `text`, if any, to the clipboard; whether it got there.
    pub(super) fn set_clipboard(&mut self, text: Option<String>) -> bool {
        let Some(text) = text else {
            return false;
        };
        let result = match self.clipboard.as_mut() {
            Some(clipboard) => clipboard.set_text(text).map_err(|error| error.to_string()),
            None => Err("clipboard unavailable".to_owned()),
        };
        match result {
            Ok(()) => true,
            Err(error) => {
                log::warn!("copy failed: {error}");
                self.show_toast(ToastNotice::CopyFailed { error });
                false
            }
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
