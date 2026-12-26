//! The settings tab of a session: shown first in the tab bar, drawn in the egui layer
//! over the content area, and given the events of the window while it is shown (see
//! [`egui_route`](super::egui::egui_route)).

use winit::event::{ElementState, WindowEvent};

use crate::input::Action;
use crate::renderer::egui_layer::EguiLayer;
use crate::settings::SettingsTab;
use crate::terminal::layout::Rect;

use super::Session;

/// The action of a shortcut pressed in the settings tab that the window runs rather
/// than the tab: quitting and the help, unless the tab is `capturing` a shortcut, which
/// takes every key press.
pub(super) fn window_shortcut(action: Option<Action>, capturing: bool) -> Option<Action> {
    match action {
        Some(
            action @ (Action::Quit
            | Action::QuitQuickTerminal
            | Action::ToggleHelp
            | Action::ShowShortcuts
            | Action::ShowWelcome
            | Action::Changelog),
        ) if !capturing => Some(action),
        _ => None,
    }
}

impl Session {
    /// Whether the settings tab is the one shown.
    pub(super) fn settings_shown(&self) -> bool {
        self.settings.is_some()
    }

    /// Shows the settings tab `settings`, opened by [`App`](super::application::App),
    /// drawn in the egui `layer` (the session's own when it has one already).
    pub(super) fn show_settings(&mut self, settings: SettingsTab, layer: Option<EguiLayer>) {
        if self.egui.is_none() {
            self.egui = layer;
        }
        self.unfocus_assistant();
        self.settings = Some(settings);
        // egui allows the input method while one of its text fields has the keyboard.
        self.clear_composition();
        self.window.set_ime_allowed(false);
        // The panes are hidden: nothing of theirs stays hovered.
        self.hovered_cell = None;
        self.hovered_link = None;
        self.update_pointer();
        self.window.request_redraw();
    }

    /// Leaves the settings tab, when shown, for the active terminal tab: a color being
    /// picked is written and the terminal gets the theme's colors back.
    pub(super) fn leave_settings(&mut self) {
        let Some(mut settings) = self.settings.take() else {
            return;
        };
        settings.leave();
        self.settings_memory = settings.memory();
        // Unless the help panel is open, no other view of the layer is shown: it is
        // dropped with its GPU resources.
        if !self.help.is_open() && !self.assistant.panel.is_open() {
            self.egui = None;
        }
        // The terminal takes the input method back from egui.
        self.window.set_ime_allowed(self.ime_allowed);
        self.ime_area = None;
        if let Some(palette) = settings.take_preview() {
            self.preview_palette(&palette);
        }
        // The assistant panel is back: the panes leave it its place.
        if self.assistant.panel.is_open() {
            self.relayout();
        }
        self.update_hover(false);
        self.update_pointer();
        self.window.request_redraw();
    }

    /// The shortcut of the window (see [`window_shortcut`]) that `event` presses while
    /// the tab has the keyboard.
    pub(super) fn settings_shortcut(&self, event: &WindowEvent) -> Option<Action> {
        let WindowEvent::KeyboardInput {
            event: key,
            is_synthetic: false,
            ..
        } = event
        else {
            return None;
        };
        if key.state != ElementState::Pressed || self.overlay.is_some() || !self.settings_shown() {
            return None;
        }
        let action = self
            .keybindings
            .action(&key.logical_key, key.physical_key, self.modifiers);
        let capturing = self.settings.as_ref().is_some_and(SettingsTab::capturing);
        window_shortcut(action, capturing)
    }

    /// Where the settings tab is laid out: the area the panes take otherwise.
    pub(super) fn settings_area(&self) -> Rect {
        self.geometry().area
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quitting_shortcuts_reach_the_window_unless_a_shortcut_is_captured() {
        for action in [
            Action::Quit,
            Action::QuitQuickTerminal,
            Action::ToggleHelp,
            Action::ShowShortcuts,
            Action::ShowWelcome,
            Action::Changelog,
        ] {
            assert_eq!(window_shortcut(Some(action), false), Some(action));
            assert_eq!(window_shortcut(Some(action), true), None);
        }
        assert_eq!(window_shortcut(Some(Action::NewTab), false), None);
        assert_eq!(window_shortcut(Some(Action::OpenSettings), false), None);
        assert_eq!(window_shortcut(None, false), None);
    }
}
