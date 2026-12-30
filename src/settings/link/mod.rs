//! What goes back from the settings to the terminal: one interface, implemented by what
//! hosts a [`SettingsWindow`](super::SettingsWindow) or listens to it.

pub mod listener;
pub mod open;
pub mod protocol;
pub mod terminals;

use crate::i18n::SettingsField as Field;
use crate::theme::palette::Palette;

use super::trigger_editor::TriggerQuery;

/// What the settings ask of a terminal.
pub trait TerminalLink {
    /// Shows these colors until the next reload: the active theme with the color being
    /// picked, then the theme as loaded once the picker closes.
    fn colors(&mut self, palette: Palette);
    /// A theme was picked for the current appearance.
    fn theme_picked(&mut self);
    /// Saves the window as a layout under this name.
    fn save_layout(&mut self, name: String);
    /// Shows a page of the help panel.
    fn open_help(&mut self, request: HelpRequest);
    /// Looks for a trigger pattern in the output of the active pane, answered with
    /// [`SettingsWindow::show_trigger_preview`](super::SettingsWindow::show_trigger_preview).
    fn preview_triggers(&mut self, query: TriggerQuery);
}

/// What a frame of the settings asks of the help panel.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct HelpRequest {
    /// The setting whose help to show.
    pub setting: Option<Field>,
    /// Whether to show the version log, the whole history.
    pub changelog: bool,
    /// The section of the guide to show: its page and its anchor.
    pub section: Option<(&'static str, &'static str)>,
}

/// What the settings asked, kept until a host living in the terminal can do it.
#[derive(Debug, Default)]
pub struct Requests {
    pub colors: Option<Palette>,
    pub theme_picked: bool,
    pub save_layout: Option<String>,
    pub help: HelpRequest,
    pub trigger_query: Option<TriggerQuery>,
}

impl TerminalLink for Requests {
    fn colors(&mut self, palette: Palette) {
        self.colors = Some(palette);
    }

    fn theme_picked(&mut self) {
        self.theme_picked = true;
    }

    fn save_layout(&mut self, name: String) {
        self.save_layout = Some(name);
    }

    fn open_help(&mut self, request: HelpRequest) {
        self.help = request;
    }

    fn preview_triggers(&mut self, query: TriggerQuery) {
        self.trigger_query = Some(query);
    }
}

/// What the settings have yet to send to the terminal.
#[derive(Debug, Default)]
pub(super) struct Outbound {
    /// A theme was picked for the current appearance.
    pub theme_picked: bool,
    /// The layout name the window has to be saved under.
    pub save_layout: Option<String>,
    /// What the last frame asked of the help panel.
    pub help: HelpRequest,
}

impl Outbound {
    /// Sends what is pending, once, with the `colors` to show and the trigger `query` of
    /// this time, if any.
    pub fn send(
        &mut self,
        colors: Option<Palette>,
        query: Option<TriggerQuery>,
        link: &mut dyn TerminalLink,
    ) {
        if let Some(palette) = colors {
            link.colors(palette);
        }
        if std::mem::take(&mut self.theme_picked) {
            link.theme_picked();
        }
        if let Some(name) = self.save_layout.take() {
            link.save_layout(name);
        }
        let help = std::mem::take(&mut self.help);
        if help != HelpRequest::default() {
            link.open_help(help);
        }
        if let Some(query) = query {
            link.preview_triggers(query);
        }
    }
}

#[cfg(test)]
mod tests;
