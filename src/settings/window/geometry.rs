//! The size and place of the settings window: `settings-window.json` in the state
//! directory, read at opening and written when the window closes.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use winit::dpi::LogicalSize;

use crate::config;
use crate::platform::atomic_file;
use crate::state::session::{Placement, restored_position};
use crate::state::window_state::WindowState;

/// Name of the file inside the state directory.
pub const GEOMETRY_FILE: &str = "settings-window.json";

/// The size of the window of a first opening.
const DEFAULT_SIZE: (u32, u32) = (1000, 720);
/// The smallest size the window is given: the sidebar and a section fit.
pub const MIN_SIZE: LogicalSize<u32> = LogicalSize::new(640, 420);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Geometry {
    /// The size, in logical pixels, and whether the window is maximized.
    #[serde(flatten)]
    pub state: WindowState,
    /// Where the window was, unknown under Wayland.
    pub placement: Option<Placement>,
}

impl Default for Geometry {
    fn default() -> Self {
        let (width, height) = DEFAULT_SIZE;
        Self {
            state: WindowState {
                width,
                height,
                maximized: false,
            },
            placement: None,
        }
    }
}

/// `settings-window.json` in the state directory ([`config::state_dir`]).
pub fn path() -> Option<PathBuf> {
    config::state_dir().map(|dir| dir.join(GEOMETRY_FILE))
}

impl Geometry {
    /// Reads `file`; the default without one, or when it cannot be used.
    pub fn load(file: &Path) -> Self {
        atomic_file::read_json::<Self>(file)
            .filter(|geometry| geometry.state.width > 0 && geometry.state.height > 0)
            .unwrap_or_default()
    }

    /// Writes `file`, creating its folder.
    pub fn save(&self, file: &Path) -> std::io::Result<()> {
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        atomic_file::write_json(file, self)
    }

    /// Where to put the window: its saved place when its screen is among `monitors`.
    pub fn position<'a>(&self, monitors: impl Iterator<Item = &'a str>) -> Option<(i32, i32)> {
        restored_position(self.placement.as_ref(), monitors)
    }

    /// Follows the window, resized or moved to `size` and `placement`. A maximized
    /// window keeps the size and place it had before; a platform which gives no place
    /// keeps the one saved.
    pub fn follow(
        &mut self,
        size: LogicalSize<u32>,
        placement: Option<Placement>,
        maximized: bool,
        fullscreen: bool,
    ) {
        // A minimized window may report an empty size.
        if size.width == 0 || size.height == 0 {
            return;
        }
        self.state.follow_resize(size, maximized, fullscreen);
        if !maximized && !fullscreen && placement.is_some() {
            self.placement = placement;
        }
    }
}

#[cfg(test)]
mod tests;
