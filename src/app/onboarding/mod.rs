//! The first steps window of a session (`show_onboarding`): a box over the whole window
//! walking through the steps, opened by itself once (see
//! [`help::onboarding`](crate::help::onboarding)) or from the command palette. Drawn by
//! [`view`] in the egui layer. The theme, font and help steps show settings, written
//! by a [`SettingsWindow`] of its own.

pub mod view;

use crate::config;
use crate::i18n::{SettingsField, SettingsSection};
use crate::input::Action;
use crate::input::keybindings::Keybindings;
use crate::settings::{Reply, Requests, SettingsWindow};
use crate::state::help::{self as help_state, HelpState};

use self::view::Request;
use super::{Overlay, Session};

/// The actions whose keys the shortcuts step shows.
pub const SHORTCUTS: [Action; 6] = [
    Action::CommandPalette,
    Action::SplitRight,
    Action::SplitDown,
    Action::NewTab,
    Action::OpenSearch,
    Action::ToggleHelp,
];

/// A step of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// The color theme.
    Theme,
    /// The font and its size.
    Font,
    /// The tips and explanations, and the providers of the assistant, which is optional.
    Assistant,
    /// The keys worth knowing: last, its link leaving for the help.
    Shortcuts,
}

impl Step {
    /// Every step, in the order shown.
    pub const ALL: [Step; 4] = [Step::Theme, Step::Font, Step::Assistant, Step::Shortcuts];

    /// The settings the step shows, with their section; `None` for a step holding none.
    pub fn settings(self) -> Option<(SettingsSection, &'static [SettingsField])> {
        match self {
            Step::Theme => Some((
                SettingsSection::Theme,
                &[
                    SettingsField::ThemeFollow,
                    SettingsField::ThemeName,
                    SettingsField::ThemeLight,
                    SettingsField::ThemeDark,
                ],
            )),
            Step::Font => Some((
                SettingsSection::Font,
                &[SettingsField::FontFamily, SettingsField::FontSize],
            )),
            // With the list and the form of the providers, which are no fields.
            Step::Assistant => Some((SettingsSection::Assistant, &[SettingsField::HelpTips])),
            Step::Shortcuts => None,
        }
    }
}

/// What a request of the window leads to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The window stays open.
    Stay,
    Close,
    /// Closes the window and opens the welcome page of the help.
    Welcome,
}

/// The open first steps window.
pub struct Onboarding {
    /// Never empty.
    steps: &'static [Step],
    /// Index in `steps` of the step shown.
    current: usize,
    /// The actions of the shortcuts step with their keys, as they were at opening.
    shortcuts: Vec<(Action, Option<String>)>,
    /// Draws and writes the settings of the steps, given by
    /// [`App`](super::application::App) right after the opening.
    settings: Option<SettingsWindow>,
}

impl Onboarding {
    pub(super) fn new(steps: &'static [Step], keybindings: &Keybindings) -> Self {
        Onboarding {
            steps,
            current: 0,
            shortcuts: SHORTCUTS
                .into_iter()
                .map(|action| (action, keybindings.label(action)))
                .collect(),
            settings: None,
        }
    }

    /// Whether a step shows settings and none was given to draw them yet.
    pub(super) fn wants_settings(&self) -> bool {
        self.settings.is_none() && self.steps.iter().any(|step| step.settings().is_some())
    }

    pub(super) fn set_settings(&mut self, settings: SettingsWindow) {
        self.settings = Some(settings);
    }

    pub(super) fn settings_mut(&mut self) -> Option<&mut SettingsWindow> {
        self.settings.as_mut()
    }

    /// Writes what was changed in the last egui frame.
    pub(super) fn write_shown(&mut self) {
        if let Some(settings) = self.settings.as_mut() {
            settings.write_shown();
        }
    }

    fn step(&self) -> Step {
        self.steps
            .get(self.current)
            .copied()
            .unwrap_or(Step::Shortcuts)
    }

    fn is_last(&self) -> bool {
        self.current + 1 >= self.steps.len()
    }

    /// Carries out `request`: `Next` on the last step closes the window.
    fn apply(&mut self, request: Request) -> Outcome {
        match request {
            Request::Previous => self.current = self.current.saturating_sub(1),
            Request::Next if self.is_last() => return Outcome::Close,
            Request::Next => self.current += 1,
            Request::Skip => return Outcome::Close,
            Request::Welcome => return Outcome::Welcome,
        }
        Outcome::Stay
    }
}

impl Session {
    /// Notes that the window appeared, `visible` or still hidden: the tips count from
    /// then, and the first steps window may open (see [`Session::offer_onboarding`]).
    pub(super) fn appear(&mut self, visible: bool) {
        if visible {
            self.tips.appear(std::time::Instant::now());
        }
        self.onboarding.appear(visible);
        self.offer_onboarding();
    }

    /// Opens the first steps window when it is due, once for every window; it waits while another box is open over the window.
    pub(super) fn offer_onboarding(&mut self) {
        let covered = self.overlay.is_some();
        let seen = || help_state::path().is_some_and(|file| HelpState::load(&file).onboarding_seen);
        if self.onboarding.due(covered, seen) {
            self.open_onboarding();
        }
    }

    /// Opens the first steps window and notes it seen in `help.json` at once, so that
    /// closing the terminal does not bring it back.
    pub(super) fn open_onboarding(&mut self) {
        // Without a config directory, the settings cannot be written.
        let steps: &'static [Step] = if config::config_dir().is_some() {
            &Step::ALL
        } else {
            log::warn!("neither XDG_CONFIG_HOME nor HOME is set: no settings in the first steps");
            &[Step::Shortcuts]
        };
        let window = Onboarding::new(steps, &self.keybindings);
        self.overlay = Some(Overlay::Onboarding(Box::new(window)));
        self.clear_composition();
        self.window.set_ime_allowed(false);
        self.update_hover(false);
        self.update_pointer();
        self.window.request_redraw();
        let Some(file) = help_state::path() else {
            return;
        };
        let state = HelpState {
            onboarding_seen: true,
            ..HelpState::default()
        };
        if let Err(error) = state.save(&file) {
            log::warn!(
                "cannot note the first steps window seen in {}: {error}",
                file.display()
            );
        }
    }

    /// Carries out what the window asked in the last egui frame.
    pub(super) fn onboarding_request(&mut self, request: Request) {
        let Some(Overlay::Onboarding(window)) = &mut self.overlay else {
            return;
        };
        match window.apply(request) {
            Outcome::Stay => self.window.request_redraw(),
            Outcome::Close => self.close_onboarding(),
            Outcome::Welcome => {
                self.close_onboarding();
                self.show_welcome();
            }
        }
    }

    /// The settings of the first steps window, when open: they take the reloads and the
    /// replies of the assistant.
    pub(super) fn onboarding_settings_mut(&mut self) -> Option<&mut SettingsWindow> {
        match &mut self.overlay {
            Some(Overlay::Onboarding(window)) => window.settings_mut(),
            _ => None,
        }
    }

    /// Hands a reply of the assistant section to the settings which asked: they keep it
    /// when they hold its identifier.
    pub(super) fn settings_reply(&mut self, reply: &Reply) {
        if let Some(settings) = self.onboarding_settings_mut() {
            settings.assistant_reply(reply.clone());
        }
    }

    /// Does in the window what the settings of the first steps asked.
    pub(super) fn apply_settings_requests(&mut self, requests: Requests) {
        // The first steps hold no layout nor trigger: nothing else is asked.
        let Requests {
            colors,
            theme_picked,
            help,
            ..
        } = requests;
        if let Some(palette) = colors {
            self.preview_palette(&palette);
        }
        // Taken after the event (see `App::take_theme_pick`).
        self.theme_picked |= theme_picked;
        self.show_requested_help(&help);
    }

    pub(super) fn close_onboarding(&mut self) {
        if !matches!(self.overlay, Some(Overlay::Onboarding(_))) {
            return;
        }
        self.overlay = None;
        self.window.set_ime_allowed(self.ime_allowed);
        self.ime_area = None;
        self.release_egui_views();
        self.update_hover(false);
        self.update_pointer();
        self.window.request_redraw();
    }
}

#[cfg(test)]
mod tests;
