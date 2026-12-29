//! A file or a folder dropped on the window: its path pasted in the terminal, or the
//! file attached to the assistant when the panel has the keyboard.

use std::path::{Path, PathBuf};

use super::Session;
use super::toast::ToastNotice;
use crate::input::hidden;

/// What has a say in where a dropped file goes.
#[derive(Debug, Clone, Copy, Default)]
struct DropContext {
    /// An overlay is open: a dialog, a menu, the palette, a name box, the export window.
    overlay: bool,
    /// The settings tab is shown.
    settings: bool,
    /// The search bar or the filter of a view of the active pane has the keyboard.
    pane_field: bool,
    /// The assistant panel is shown and has the keyboard.
    assistant: bool,
}

/// Where a dropped file goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DropRoute {
    Ignore,
    Attach,
    Paste,
}

/// A dropped file goes where a paste would reach: nowhere while something else than the
/// terminal or the assistant takes the text. The help panel does not count.
fn route(context: DropContext) -> DropRoute {
    if context.overlay || context.settings {
        DropRoute::Ignore
    } else if context.assistant {
        // Before the pane field, which keeps its focus behind the assistant.
        DropRoute::Attach
    } else if context.pane_field {
        DropRoute::Ignore
    } else {
        DropRoute::Paste
    }
}

/// The text pasted for `path`: quoted for the shell when needed, then a space. `None`
/// for a path that must not reach a terminal: not UTF-8, or with a control character,
/// which quoting does not make harmless (a line break would run a command).
fn insertion(path: &Path) -> Option<String> {
    let path = path.to_str()?;
    if path.chars().any(char::is_control) {
        return None;
    }
    // Only fails on a nul byte, a control character already refused.
    let quoted = shlex::try_quote(path).ok()?;
    Some(format!("{quoted} "))
}

/// The name of the file of `path` as a toast shows it: hidden characters escaped and
/// control characters made spaces.
fn shown_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    hidden::excerpt(&name.to_string_lossy())
}

impl Session {
    /// Takes the files dropped on a Wayland surface: nothing happens when it is not the one
    /// of the window, a border of the decorations for instance.
    pub(super) fn drop_on_surface(&mut self, surface: usize, paths: &[PathBuf]) {
        #[cfg(target_os = "linux")]
        let ours = self
            .wayland_drop
            .as_ref()
            .is_some_and(|listener| listener.is_window(surface));
        #[cfg(not(target_os = "linux"))]
        let ours = {
            let _ = surface;
            false
        };
        if !ours {
            log::debug!("files dropped outside the window: {paths:?}");
            return;
        }
        for path in paths {
            self.drop_file(path);
        }
        self.follow_ime_target();
    }

    /// Takes a file or a folder dropped on the window, one call per path.
    pub(super) fn drop_file(&mut self, path: &Path) {
        let context = DropContext {
            overlay: self.overlay.is_some(),
            settings: self.settings_shown(),
            pane_field: self
                .workspace
                .active_pane()
                .is_some_and(|pane| pane.search_focused() || pane.structured_focused().is_some()),
            assistant: self.assistant.panel.focused && self.side_layout().assistant.is_some(),
        };
        match route(context) {
            DropRoute::Ignore => {}
            DropRoute::Attach => self.drop_on_assistant(path),
            DropRoute::Paste => {
                let Some(text) = insertion(path) else {
                    log::warn!(
                        "dropped path not inserted, it is not UTF-8 or holds a control \
                         character: {path:?}"
                    );
                    self.show_toast(ToastNotice::PathRefused {
                        name: shown_name(path),
                    });
                    return;
                };
                self.reset_blink();
                self.paste_text(&text);
                self.window.request_redraw();
            }
        }
    }
}

#[cfg(test)]
mod tests;
