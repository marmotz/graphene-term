//! The terminal side of the settings process: tells it where the window stands, and
//! applies what it sends (see `settings::link`).

use std::time::SystemTime;

use crate::config;
use crate::help::HelpTopic;
use crate::settings::{
    HelpRequest, LinkIncoming, Preview, TerminalListener, TerminalState, ToSettings, ToTerminal,
    TriggerQuery,
};
use crate::terminal::UserEvent;
use crate::theme::palette::Palette;

use super::Session;
use super::application::App;
use super::quick::WindowMode;
use super::redraw::pane_dirs;

/// The link of a terminal process to the settings.
#[derive(Default)]
pub(super) struct SettingsLink {
    listener: Option<TerminalListener>,
    /// When the window last got the focus, see [`TerminalState::focused_at`].
    focused_at: u64,
    /// Whether the window shows colors the settings sent.
    previewing: bool,
    /// Whether the settings window has the focus, this window being the last focused.
    settings_focused: bool,
}

/// What the window does of what the settings sent.
#[derive(Debug, PartialEq)]
enum LinkAction {
    Nothing,
    /// Shows these colors until the next reload.
    Show(Box<Palette>),
    /// Takes a picked theme.
    PickTheme,
    /// Answers what the pattern finds in the active pane.
    Search(TriggerQuery),
    SaveLayout(String),
    Help(HelpRequest),
    SettingsFocus(bool),
    /// The settings left: shows the theme again when their colors were shown, and
    /// takes their focus back when they had it.
    Left {
        restore: bool,
        unfocused: bool,
    },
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
            LinkIncoming::Message(ToTerminal::PreviewTriggers { query }) => {
                LinkAction::Search(query)
            }
            LinkIncoming::Message(ToTerminal::SaveLayout { name }) => LinkAction::SaveLayout(name),
            LinkIncoming::Message(ToTerminal::OpenHelp(help)) => LinkAction::Help(help.request()),
            LinkIncoming::Message(ToTerminal::SettingsFocus { focused }) => {
                self.settings_focused = focused;
                LinkAction::SettingsFocus(focused)
            }
            // The state holds more once the settings are there to read it.
            LinkIncoming::Connected => LinkAction::Nothing,
            LinkIncoming::Closed => LinkAction::Left {
                restore: std::mem::take(&mut self.previewing),
                unfocused: std::mem::take(&mut self.settings_focused),
            },
        }
    }

    pub(super) fn settings_focused(&self) -> bool {
        self.settings_focused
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
            ..TerminalState::default()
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
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let mut state = self.settings_link.state(&self.mode);
        if let Some(listener) = &self.settings_link.listener {
            // The folders are only read while the settings are there.
            if listener.connected() {
                let (mut dirs, active) = pane_dirs(&session.workspace);
                // Paths which are not UTF-8 cannot be sent.
                dirs.retain(|dir| dir.to_str().is_some());
                state.pane_dirs = dirs;
                state.active_dir = active.filter(|dir| dir.to_str().is_some());
            }
            listener.publish(state);
        }
    }

    pub(super) fn follow_settings_link(&mut self, incoming: LinkIncoming) {
        let action = self.settings_link.take(incoming);
        match action {
            LinkAction::SettingsFocus(focused) => self.quick_settings_focus_changed(focused),
            LinkAction::Left {
                unfocused: true, ..
            } => self.quick_settings_focus_changed(false),
            _ => {}
        }
        let Some(session) = self.session.as_mut() else {
            return;
        };
        let reply = match action {
            LinkAction::Nothing | LinkAction::SettingsFocus(_) => None,
            LinkAction::Left { restore, .. } => {
                if restore {
                    session.preview_palette(&self.palette);
                }
                None
            }
            LinkAction::Show(palette) => {
                session.preview_palette(&palette);
                None
            }
            // Taken before the loop waits again (see `App::take_theme_pick`).
            LinkAction::PickTheme => {
                session.theme_picked = true;
                None
            }
            LinkAction::Search(query) => Some(ToSettings::TriggerPreview {
                preview: session.search_triggers(&query),
            }),
            LinkAction::SaveLayout(name) => {
                session.save_layout(&name);
                Some(ToSettings::LayoutsSaved)
            }
            LinkAction::Help(help) => {
                session.show_requested_help(&help);
                None
            }
        };
        if let Some((reply, listener)) = reply.zip(self.settings_link.listener.as_ref()) {
            listener.send(&reply);
        }
    }
}

impl Session {
    /// What `query` finds in the output of the active pane.
    pub(super) fn search_triggers(&self, query: &TriggerQuery) -> Preview {
        self.workspace
            .active_pane()
            .map_or_else(Preview::default, |pane| {
                query.search(&pane.terminal.term, &pane.terminal.timeline)
            })
    }

    /// Shows in the help panel what the settings asked.
    pub(super) fn show_requested_help(&mut self, help: &HelpRequest) {
        if let Some(field) = help.setting {
            self.show_help_topic(&HelpTopic::Setting(field));
        }
        if let Some((page, anchor)) = help.section {
            self.show_help_topic(&HelpTopic::Section { page, anchor });
        }
        if help.changelog {
            self.show_help_topic(&HelpTopic::WhatsNew(None));
        }
    }
}

#[cfg(test)]
mod tests;
