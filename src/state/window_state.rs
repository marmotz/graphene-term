//! The last window closed: `window.json` in the state directory, read when
//! `window.startup_mode` is `remember`. Errors are only logged: a missing or unreadable
//! file means "nothing remembered".

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use winit::dpi::LogicalSize;

use crate::config;
use crate::platform::atomic_file;

/// Name of the file inside the state directory.
pub const WINDOW_FILE: &str = "window.json";

/// Size and state of a window, in logical pixels. The size is the last one seen while
/// the window was not maximized, so that unmaximizing a restored window gives it back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowState {
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
}

/// `window.json` in the state directory ([`config::state_dir`]).
pub fn path() -> Option<PathBuf> {
    config::state_dir().map(|dir| dir.join(WINDOW_FILE))
}

impl WindowState {
    /// Follows a resize of the window to `size`. Full screen is never remembered, and a
    /// maximized window keeps the size it had before.
    pub fn follow_resize(&mut self, size: LogicalSize<u32>, maximized: bool, fullscreen: bool) {
        if fullscreen {
            return;
        }
        self.maximized = maximized;
        if !maximized {
            (self.width, self.height) = (size.width, size.height);
        }
    }

    /// The state to save of a window which is now `maximized` or not: in full screen,
    /// the one it had before.
    pub fn outside_fullscreen(self, maximized: bool, fullscreen: bool) -> WindowState {
        WindowState {
            maximized: if fullscreen {
                self.maximized
            } else {
                maximized
            },
            ..self
        }
    }

    /// Reads `file`. A missing, unreadable, corrupt or zero-size file gives `None`; only
    /// the last three are logged.
    pub fn load(file: &Path) -> Option<WindowState> {
        let state: WindowState = atomic_file::read_json(file)?;
        if state.width == 0 || state.height == 0 {
            log::warn!("ignoring {}: zero window size", file.display());
            return None;
        }
        Some(state)
    }

    /// Writes `file` through a temporary file renamed over it, so that two instances
    /// closing together never leave a partial file: the last one wins.
    pub fn save(&self, file: &Path) -> io::Result<()> {
        atomic_file::write_json(file, self)
    }
}

#[cfg(test)]
mod tests;
