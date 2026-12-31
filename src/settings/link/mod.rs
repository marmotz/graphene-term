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
    /// picked, then the theme as loaded once the picker closes. With `held`, those of an
    /// imported theme, which stay over the reloads until the next call.
    fn colors(&mut self, palette: Palette, held: bool);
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

/// A section of the guide the settings link to: its page and its anchor.
pub type GuideSection = (&'static str, &'static str);

pub const EFFECTS_GUIDE: GuideSection = ("effects.md", "visual-effects");
pub const SNIPPET_EDITOR_GUIDE: GuideSection = ("snippet-editor.md", "snippet-editor");
pub const SNIPPET_FORM_GUIDE: GuideSection = ("snippet-editor.md", "the-snippet-form");
pub const TRIGGERS_GUIDE: GuideSection = ("triggers.md", "the-triggers-file");

/// Every section of the guide the settings link to: those a terminal shows when the
/// settings process asks.
pub const GUIDE_SECTIONS: [GuideSection; 4] = [
    EFFECTS_GUIDE,
    SNIPPET_EDITOR_GUIDE,
    SNIPPET_FORM_GUIDE,
    TRIGGERS_GUIDE,
];

/// What a frame of the settings asks of the help panel.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct HelpRequest {
    /// The setting whose help to show.
    pub setting: Option<Field>,
    /// Whether to show the version log, the whole history.
    pub changelog: bool,
    /// The section of the guide to show, one of [`GUIDE_SECTIONS`].
    pub section: Option<GuideSection>,
}

/// What the settings asked, kept until a host living in the terminal can do it.
#[derive(Debug, Default)]
pub struct Requests {
    pub colors: Option<Palette>,
    /// Whether `colors` stay over the reloads.
    pub hold_colors: bool,
    pub theme_picked: bool,
    pub save_layout: Option<String>,
    pub help: HelpRequest,
    pub trigger_query: Option<TriggerQuery>,
}

impl TerminalLink for Requests {
    fn colors(&mut self, palette: Palette, held: bool) {
        self.colors = Some(palette);
        self.hold_colors = held;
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
    /// Whether the colors to show are those of an imported theme.
    pub hold_colors: bool,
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
            link.colors(palette, self.hold_colors);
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
