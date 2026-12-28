//! X11 window hints of the XApp library, read by the Cinnamon window lists (through
//! Muffin) instead of the Unity launcher entry: `_NET_WM_XAPP_PROGRESS`, 0 to 100, and
//! `_NET_WM_XAPP_PROGRESS_PULSE`, 1 for an indeterminate progress. Both are written on
//! the terminal window itself; other window managers ignore them.

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, PropMode};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use super::Shown;
use crate::terminal::progress::ProgressState;

/// Progress hint, a CARDINAL from 0 to 100; 0 removes the progress.
const PROGRESS: &[u8] = b"_NET_WM_XAPP_PROGRESS";
/// Indeterminate progress hint, a CARDINAL: 1 on, 0 off.
const PULSE: &[u8] = b"_NET_WM_XAPP_PROGRESS_PULSE";

/// The `PROGRESS` and `PULSE` values showing `shown`. As with XApp, an indeterminate
/// progress has no value, and no progress writes both to 0.
fn hint_values(shown: Option<Shown>) -> (u32, u32) {
    match shown {
        None => (0, 0),
        Some(Shown {
            state: ProgressState::Indeterminate,
            ..
        }) => (0, 1),
        Some(Shown { value, .. }) => (u32::from(value.min(100)), 0),
    }
}

/// The progress hints of one X11 window, through a connection of their own.
pub struct XAppHints {
    connection: RustConnection,
    window: u32,
    progress: u32,
    pulse: u32,
}

impl XAppHints {
    /// Connects to the display to write the hints of `window`.
    pub fn connect(window: u32) -> anyhow::Result<Self> {
        let (connection, _) = x11rb::connect(None)?;
        Self::on(connection, window)
    }

    fn on(connection: RustConnection, window: u32) -> anyhow::Result<Self> {
        let progress = connection.intern_atom(false, PROGRESS)?.reply()?.atom;
        let pulse = connection.intern_atom(false, PULSE)?.reply()?.atom;
        Ok(Self {
            connection,
            window,
            progress,
            pulse,
        })
    }

    /// Writes the hints showing `shown`.
    pub fn show(&self, shown: Option<Shown>) -> anyhow::Result<()> {
        let (progress, pulse) = hint_values(shown);
        for (atom, value) in [(self.progress, progress), (self.pulse, pulse)] {
            self.connection.change_property32(
                PropMode::REPLACE,
                self.window,
                atom,
                AtomEnum::CARDINAL,
                &[value],
            )?;
        }
        self.connection.flush()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
