//! The settings tab of a session: shown first in the tab bar, drawn in the egui layer
//! over the content area, and given the events of the window while it is shown (see
//! [`egui_route`](super::egui::egui_route)).

use winit::event::{ElementState, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{ModifiersState, NamedKey};

use crate::input::Action;
use crate::input::keybindings::{KeyId, Shortcut};
use crate::input::platform::event_shortcut_key;
use crate::renderer::chrome::command_palette::Command;
use crate::renderer::egui_layer::EguiLayer;
use crate::settings::SettingsTab;
use crate::terminal::layout::Rect;

use super::Session;

/// The action of a shortcut pressed in the settings tab that the window runs rather
/// than the tab: the tab shortcuts, the command palette, quitting and the help, unless
/// the tab is `capturing` a shortcut, which takes every key press. With `field_edit` (a
/// text field has the focus and the keys edit it, see [`edits_text`]), the tab shortcuts
/// and the palette stay with the field.
pub(super) fn window_shortcut(
    action: Option<Action>,
    capturing: bool,
    field_edit: bool,
) -> Option<Action> {
    let action = action.filter(|_| !capturing)?;
    match action {
        Action::Quit
        | Action::QuitQuickTerminal
        | Action::ToggleFullscreen
        | Action::ToggleHelp
        | Action::ShowShortcuts
        | Action::ShowWelcome
        | Action::Changelog => Some(action),
        // The moves do nothing from the settings tab: they are taken so that the key
        // types nothing in a field.
        Action::NewWindow
        | Action::NewTab
        | Action::ReopenClosed
        | Action::CloseTab
        | Action::NextTab
        | Action::PreviousTab
        | Action::GoToTab(_)
        | Action::MoveTabLeft
        | Action::MoveTabRight
        | Action::CommandPalette => (!field_edit).then_some(action),
        _ => None,
    }
}

/// Whether `key` pressed with `mods` types or edits the text of a focused field.
pub(super) fn edits_text(key: KeyId, mods: ModifiersState) -> bool {
    let control = mods.control_key() || mods.super_key();
    if !control && !mods.alt_key() {
        return !matches!(key, KeyId::Named(named) if is_function_key(named));
    }
    match key {
        // Select all, copy, cut, paste, undo and redo.
        KeyId::Char('a' | 'c' | 'x' | 'v' | 'z' | 'y') => control && !mods.alt_key(),
        // Moving and deleting by word or line.
        KeyId::Named(named) => matches!(
            named,
            NamedKey::ArrowLeft
                | NamedKey::ArrowRight
                | NamedKey::ArrowUp
                | NamedKey::ArrowDown
                | NamedKey::Home
                | NamedKey::End
                | NamedKey::Backspace
                | NamedKey::Delete
        ),
        _ => false,
    }
}

fn is_function_key(key: NamedKey) -> bool {
    use NamedKey::*;
    matches!(
        key,
        F1 | F2
            | F3
            | F4
            | F5
            | F6
            | F7
            | F8
            | F9
            | F10
            | F11
            | F12
            | F13
            | F14
            | F15
            | F16
            | F17
            | F18
            | F19
            | F20
            | F21
            | F22
            | F23
            | F24
    )
}

/// What an action run from the settings tab does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SettingsEffect {
    /// Nothing: the settings tab stays.
    Nothing,
    /// Leaves the settings tab for the active terminal tab.
    Leave,
    /// Shows the terminal tab of this index, counted from 0.
    Select(usize),
    /// Runs the action as from a terminal.
    Run,
    /// Leaves the settings tab, then runs the action.
    LeaveAndRun,
}

/// What `action` does when run from the settings tab, with `tab_count` terminal tabs:
/// the settings tab is before the first and after the last of them, and is not counted.
pub(super) fn settings_effect(action: Action, tab_count: usize) -> SettingsEffect {
    match action {
        Action::CloseTab => SettingsEffect::Leave,
        Action::NextTab => SettingsEffect::Select(0),
        Action::PreviousTab => SettingsEffect::Select(tab_count.saturating_sub(1)),
        Action::GoToTab(number) if usize::from(number) > tab_count => SettingsEffect::Nothing,
        Action::MoveTabLeft
        | Action::MoveTabRight
        | Action::MoveTabToNewWindow
        | Action::MoveTabToWindow => SettingsEffect::Nothing,
        Action::GoToTab(_)
        | Action::NewTab
        | Action::NewWindow
        | Action::ToggleFullscreen
        | Action::CommandPalette
        | Action::Quit
        | Action::QuitQuickTerminal
        | Action::ToggleHelp
        | Action::ShowShortcuts
        | Action::ShowWelcome
        | Action::Changelog
        | Action::OpenSettings => SettingsEffect::Run,
        _ => SettingsEffect::LeaveAndRun,
    }
}

/// Whether the settings tab is left before running `command`, chosen in the command
/// palette opened over it: what it opens or changes is in the terminal. An action has its
/// own rule (see [`settings_effect`]), showing a tab leaves already, and a hidden entry
/// opens its page from anywhere.
pub(super) fn leaves_settings(command: &Command) -> bool {
    match command {
        Command::Launch(_)
        | Command::Mode(_)
        | Command::Pane(_)
        | Command::Snippet(_)
        | Command::Bookmark(..)
        | Command::MoveTab(_)
        | Command::Startup(_) => true,
        Command::Action(_) | Command::Tab(_) | Command::Secret(_) => false,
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
        self.hover.forget_link();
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
        let shortcut_key = event_shortcut_key(key, self.modifiers);
        let action = self
            .keybindings
            .action(&shortcut_key, key.physical_key, self.modifiers);
        let capturing = self.settings.as_ref().is_some_and(SettingsTab::capturing);
        let field_edit = self.egui.as_ref().is_some_and(EguiLayer::text_edit_focused)
            && Shortcut::from_event(&shortcut_key, key.physical_key, self.modifiers)
                .is_some_and(|shortcut| edits_text(shortcut.key(), shortcut.mods()));
        window_shortcut(action, capturing, field_edit)
    }

    /// Runs `action` while the settings tab is shown (see [`settings_effect`]).
    pub(super) fn run_from_settings(&mut self, action: Action, event_loop: &ActiveEventLoop) {
        match settings_effect(action, self.workspace.tabs().len()) {
            SettingsEffect::Nothing => {}
            SettingsEffect::Leave => self.leave_settings(),
            SettingsEffect::Select(index) => {
                self.change_tab(|workspace| workspace.select(index));
            }
            SettingsEffect::Run => self.run_action(action, event_loop),
            SettingsEffect::LeaveAndRun => {
                self.leave_settings();
                self.run_action(action, event_loop);
            }
        }
    }

    /// Where the settings tab is laid out: the area the panes take otherwise.
    pub(super) fn settings_area(&self) -> Rect {
        self.geometry().area
    }
}

#[cfg(test)]
mod tests;
