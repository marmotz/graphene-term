//! The egui layer of a session (`renderer::egui_layer`): created while one of its views
//! is shown (the settings tab, the help panel, the export window), drawn over the window's frame, and given
//! the events of the window that fall on it.

use winit::event::{ElementState, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, NamedKey};

use crate::input::Action;
use crate::platform::clipboard;
use crate::renderer::egui_layer::EguiLayer;
use crate::settings;
use crate::terminal::layout::Rect;

use super::Session;
use super::help_panel::HelpKey;

/// Who gets an event of the window while the egui layer exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct EguiRoute {
    pub egui: bool,
    pub window: bool,
}

/// What an event of the window is, as far as its route goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EventKind {
    /// A key or the input method: the keyboard.
    Keyboard,
    /// A mouse button pressed.
    Press,
    /// A mouse wheel turned.
    Wheel,
    /// Drawn by the window, which paints the egui layer in its frame.
    Redraw,
    /// Asked of the window alone: closing it.
    Close,
    /// Everything else (moves, releases, focus, size, modifiers): seen by both.
    Other,
}

impl EventKind {
    pub(super) fn of(event: &WindowEvent) -> Self {
        match event {
            WindowEvent::KeyboardInput { .. } | WindowEvent::Ime(_) => Self::Keyboard,
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                ..
            } => Self::Press,
            WindowEvent::MouseWheel { .. } => Self::Wheel,
            WindowEvent::RedrawRequested => Self::Redraw,
            WindowEvent::CloseRequested => Self::Close,
            _ => Self::Other,
        }
    }
}

/// Where the egui layer stands for the route of an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct EguiState {
    /// An overlay (dialog, menu) of the window is open: it keeps the keyboard and the
    /// presses.
    pub overlay: bool,
    /// The pointer is over an area egui draws (the settings tab's content area, the
    /// help panel).
    pub over_egui: bool,
    /// egui has the keyboard: the settings tab is shown, the help panel was clicked, or
    /// one of its widgets has the focus.
    pub keyboard: bool,
}

/// Routes an event of `kind`: the keyboard goes to egui when it has it, presses and
/// the wheel when they fall on an area it draws, both unless an overlay is open; the
/// window gets the rest of them.
pub(super) fn egui_route(kind: EventKind, state: EguiState) -> EguiRoute {
    let (egui, window) = match kind {
        EventKind::Keyboard => {
            let egui = !state.overlay && state.keyboard;
            (egui, !egui)
        }
        EventKind::Press | EventKind::Wheel => {
            let egui = !state.overlay && state.over_egui;
            (egui, !egui)
        }
        EventKind::Redraw | EventKind::Close => (false, true),
        EventKind::Other => (true, true),
    };
    EguiRoute { egui, window }
}

/// The area the egui frame is laid out in: the smallest rectangle holding the views
/// shown (the settings tab, the side panels and their tabs). Each view is laid out in its
/// own part of it.
pub(super) fn egui_area(views: &[Option<Rect>]) -> Rect {
    views
        .iter()
        .flatten()
        .copied()
        .reduce(|a, b| {
            let x = a.x.min(b.x);
            let y = a.y.min(b.y);
            Rect {
                x,
                y,
                width: (a.x + a.width).max(b.x + b.width) - x,
                height: (a.y + a.height).max(b.y + b.height) - y,
            }
        })
        .unwrap_or_default()
}

impl Session {
    /// Creates the egui layer of the window, for a view about to be shown.
    pub(super) fn ensure_egui(&mut self, event_loop: &ActiveEventLoop) {
        if self.egui.is_some() {
            return;
        }
        // The database cosmic-text builds: the egui text is in its sans-serif family.
        let system = cosmic_text::FontSystem::new();
        self.egui = Some(EguiLayer::new(
            event_loop,
            self.renderer.gpu(),
            self.renderer.format(),
            self.window.clone(),
            system.db(),
            &self.palette,
        ));
    }

    /// Hands the egui layer an event made by a shortcut of the window.
    fn egui_push(&mut self, event: egui::Event) {
        if let Some(layer) = self.egui.as_mut() {
            layer.push_event(event);
        }
    }

    /// Drops the egui layer, with its GPU resources, once none of its views is shown:
    /// also the export window replaced by another box.
    pub(super) fn drop_unused_egui(&mut self) {
        if self.egui.is_some()
            && !self.settings_shown()
            && !self.help.is_open()
            && !self.assistant.panel.is_open()
            && !self.export_open()
        {
            self.egui = None;
            self.window.set_ime_allowed(self.ime_allowed);
            self.ime_area = None;
        }
    }

    /// Hands `event` to the egui layer when it exists and takes it (see
    /// [`egui_route`]). Returns whether the window handles the event too.
    pub(super) fn egui_window_event(
        &mut self,
        event: &WindowEvent,
        event_loop: &ActiveEventLoop,
    ) -> bool {
        self.drop_unused_egui();
        if self.egui.is_none() {
            return true;
        }
        let export = self.export_open();
        if export && is_escape_press(event) {
            self.close_export();
            return false;
        }
        if let Some(action) = self.settings_shortcut(event) {
            self.run_action(action, event_loop);
            return false;
        }
        match self.assistant_key(event) {
            Some(HelpKey::Close) => {
                self.unfocus_assistant();
                return false;
            }
            // Copy and paste act on the question field, not on the terminal.
            Some(HelpKey::Shortcut(Action::Copy)) => {
                self.egui_push(egui::Event::Copy);
                return false;
            }
            Some(HelpKey::Shortcut(Action::Paste)) => {
                if let Some(text) = self
                    .clipboard
                    .as_mut()
                    .and_then(|c| clipboard::text_or_log(c.get_text(), log::Level::Warn))
                {
                    self.egui_push(egui::Event::Paste(text));
                }
                return false;
            }
            Some(HelpKey::Shortcut(action)) if !self.settings_shown() => {
                self.run_action(action, event_loop);
                return false;
            }
            _ => {}
        }
        match self.help_key(event) {
            Some(HelpKey::Close) => {
                self.close_help();
                return false;
            }
            // The settings tab keeps its keys while shown.
            Some(HelpKey::Shortcut(action)) if !self.settings_shown() => {
                self.run_action(action, event_loop);
                return false;
            }
            _ => {}
        }
        self.help_press(event);
        self.assistant_press(event);
        let Some(layer) = self.egui.as_ref() else {
            return true;
        };
        let (x, y) = self.mouse_pixel();
        // The export window is an overlay drawn by egui: it takes what the others take
        // from the window, over the whole of it.
        let state = EguiState {
            overlay: self.overlay.is_some() && !export,
            over_egui: export
                || (self.settings_shown() && self.settings_area().contains(x, y))
                || self.over_side(x, y),
            keyboard: export
                || self.settings_shown()
                || self.help.focused
                || self.assistant.panel.focused
                || layer.has_focus(),
        };
        let route = egui_route(EventKind::of(event), state);
        if route.egui {
            self.egui_event(event);
        }
        // A key held when the window opened still owes the program its release.
        route.window || (export && is_key_release(event))
    }

    /// Hands `event` to the settings tab when shown, which gives the egui layer what it
    /// does not take, or else to the layer.
    fn egui_event(&mut self, event: &WindowEvent) {
        let Some(layer) = self.egui.as_mut() else {
            return;
        };
        let Some(settings) = self.settings.as_mut() else {
            layer.on_window_event(event);
            return;
        };
        let outcome = settings.window_event(event, layer);
        if let Some(palette) = settings.take_preview() {
            self.preview_palette(&palette);
        }
        if outcome == settings::Outcome::Leave {
            self.leave_settings();
        }
    }
}

fn is_escape_press(event: &WindowEvent) -> bool {
    matches!(
        event,
        WindowEvent::KeyboardInput { event, is_synthetic: false, .. }
            if event.state == ElementState::Pressed
                && event.logical_key == Key::Named(NamedKey::Escape)
    )
}

fn is_key_release(event: &WindowEvent) -> bool {
    matches!(
        event,
        WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Released
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [EventKind; 6] = [
        EventKind::Keyboard,
        EventKind::Press,
        EventKind::Wheel,
        EventKind::Redraw,
        EventKind::Close,
        EventKind::Other,
    ];

    fn route(egui: bool, window: bool) -> EguiRoute {
        EguiRoute { egui, window }
    }

    fn state(overlay: bool, over_egui: bool, keyboard: bool) -> EguiState {
        EguiState {
            overlay,
            over_egui,
            keyboard,
        }
    }

    #[test]
    fn egui_takes_the_keyboard_when_it_has_it_and_no_overlay_is_open() {
        assert_eq!(
            egui_route(EventKind::Keyboard, state(false, false, true)),
            route(true, false)
        );
        // Over the tab bar too: the keyboard does not follow the mouse.
        assert_eq!(
            egui_route(EventKind::Keyboard, state(false, true, true)),
            route(true, false)
        );
        assert_eq!(
            egui_route(EventKind::Keyboard, state(true, true, true)),
            route(false, true)
        );
        // An unfocused egui view leaves the keyboard to the active pane.
        assert_eq!(
            egui_route(EventKind::Keyboard, state(false, true, false)),
            route(false, true)
        );
    }

    #[test]
    fn presses_and_the_wheel_go_to_egui_over_its_area_unless_an_overlay_is_open() {
        for kind in [EventKind::Press, EventKind::Wheel] {
            assert_eq!(
                egui_route(kind, state(false, true, true)),
                route(true, false)
            );
            // Over the tab bar or the banner.
            assert_eq!(
                egui_route(kind, state(false, false, true)),
                route(false, true)
            );
            assert_eq!(
                egui_route(kind, state(true, true, true)),
                route(false, true)
            );
            // The keyboard does not decide where the mouse goes.
            assert_eq!(
                egui_route(kind, state(false, true, false)),
                route(true, false)
            );
        }
    }

    #[test]
    fn the_window_draws_and_closes_alone() {
        for kind in [EventKind::Redraw, EventKind::Close] {
            assert_eq!(
                egui_route(kind, state(false, true, true)),
                route(false, true)
            );
        }
    }

    #[test]
    fn moves_releases_and_window_changes_go_to_both() {
        assert_eq!(
            egui_route(EventKind::Other, state(false, false, true)),
            route(true, true)
        );
        assert_eq!(
            egui_route(EventKind::Other, state(true, true, false)),
            route(true, true)
        );
    }

    #[test]
    fn every_event_reaches_someone() {
        for kind in ALL {
            for overlay in [false, true] {
                for over_egui in [false, true] {
                    for keyboard in [false, true] {
                        let route = egui_route(kind, state(overlay, over_egui, keyboard));
                        assert!(route.egui || route.window, "{kind:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_egui_frame_holds_the_settings_tab_and_the_help_panel() {
        let settings = Rect {
            x: 0.0,
            y: 70.0,
            width: 1200.0,
            height: 830.0,
        };
        let help = Rect {
            x: 1200.0,
            y: 30.0,
            width: 400.0,
            height: 870.0,
        };
        assert_eq!(egui_area(&[Some(settings), None]), settings);
        assert_eq!(egui_area(&[None, Some(help)]), help);
        assert_eq!(
            egui_area(&[Some(settings), Some(help)]),
            Rect {
                x: 0.0,
                y: 30.0,
                width: 1600.0,
                height: 870.0,
            }
        );
    }

    #[test]
    fn events_are_sorted_by_kind() {
        assert_eq!(
            EventKind::of(&WindowEvent::RedrawRequested),
            EventKind::Redraw
        );
        assert_eq!(
            EventKind::of(&WindowEvent::CloseRequested),
            EventKind::Close
        );
        assert_eq!(
            EventKind::of(&WindowEvent::Ime(winit::event::Ime::Enabled)),
            EventKind::Keyboard
        );
        assert_eq!(EventKind::of(&WindowEvent::Focused(true)), EventKind::Other);
    }
}
