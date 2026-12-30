//! The terminal side of the settings process: tells it where the window stands, and
//! applies what it sends (see `settings::link`).

use std::time::SystemTime;

use crate::config;
use crate::settings::{LinkIncoming, TerminalListener, TerminalState, ToTerminal};
use crate::terminal::UserEvent;
use crate::theme::palette::Palette;

use super::application::App;
use super::quick::WindowMode;

/// The link of a terminal process to the settings.
#[derive(Default)]
pub(super) struct SettingsLink {
    listener: Option<TerminalListener>,
    /// When the window last got the focus, see [`TerminalState::focused_at`].
    focused_at: u64,
    /// Whether the window shows colors the settings sent.
    previewing: bool,
}

/// What the window does of what the settings sent.
#[derive(Debug, PartialEq)]
enum LinkAction {
    Nothing,
    /// Shows these colors until the next reload.
    Show(Box<Palette>),
    /// Shows the theme again: the settings left while their colors were shown.
    Restore,
    /// Takes a picked theme.
    PickTheme,
}

impl SettingsLink {
    pub(super) fn focused(&mut self, now: SystemTime) {
        self.focused_at = now
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |since| {
                u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
            });
    }

    fn take(&mut self, incoming: LinkIncoming) -> LinkAction {
        match incoming {
            LinkIncoming::Message(ToTerminal::Colors { palette }) => {
                self.previewing = true;
                LinkAction::Show(palette)
            }
            LinkIncoming::Message(ToTerminal::ThemePicked) => LinkAction::PickTheme,
            LinkIncoming::Closed if std::mem::take(&mut self.previewing) => LinkAction::Restore,
            LinkIncoming::Closed => LinkAction::Nothing,
        }
    }

    /// Where the window of `mode` stands: a hidden quick terminal is not visible, a
    /// minimized window is.
    fn state(&self, mode: &WindowMode) -> TerminalState {
        let visible = match mode {
            WindowMode::Normal => true,
            WindowMode::Quick(state) => state.shown,
        };
        TerminalState {
            visible,
            focused_at: self.focused_at,
        }
    }
}

impl App {
    /// Listens for the settings process. A failure only leaves this window out of the
    /// settings window.
    pub(super) fn listen_settings(&mut self) {
        let proxy = self.proxy.clone();
        let listener = config::runtime_dir().and_then(|dir| {
            TerminalListener::bind(&dir, std::process::id(), move |incoming| {
                #[expect(
                    clippy::let_underscore_must_use,
                    reason = "the event loop may already be closed during shutdown"
                )]
                let _ = proxy.send_event(UserEvent::SettingsLink(incoming));
            })
        });
        match listener {
            Ok(listener) => self.settings_link.listener = Some(listener),
            Err(error) => log::warn!("cannot listen for the settings: {error}"),
        }
    }

    /// Tells the settings where the window stands, once there is one.
    pub(super) fn publish_state(&mut self) {
        if self.session.is_none() {
            return;
        }
        let state = self.settings_link.state(&self.mode);
        if let Some(listener) = &self.settings_link.listener {
            listener.publish(state);
        }
    }

    pub(super) fn follow_settings_link(&mut self, incoming: LinkIncoming) {
        let action = self.settings_link.take(incoming);
        let Some(session) = self.session.as_mut() else {
            return;
        };
        match action {
            LinkAction::Nothing => {}
            LinkAction::Show(palette) => session.preview_palette(&palette),
            LinkAction::Restore => session.preview_palette(&self.palette),
            // Taken before the loop waits again (see `App::take_theme_pick`).
            LinkAction::PickTheme => session.theme_picked = true,
        }
    }
}

#[cfg(test)]
mod tests;
