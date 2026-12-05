//! The egui layer of a session (`renderer::egui_layer`): created while one of its views
//! is shown (the settings tab), drawn over the window's frame, and given the events of
//! the window that fall on it.

use winit::event::{ElementState, WindowEvent};
use winit::event_loop::ActiveEventLoop;

use crate::settings;

use super::Session;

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
    /// The pointer is over an area egui draws (the settings tab's content area).
    pub over_egui: bool,
    /// egui has the keyboard: the settings tab is shown, or one of its widgets has the
    /// focus.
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

impl Session {
    /// Hands `event` to the egui layer when it exists and takes it (see
    /// [`egui_route`]). Returns whether the window handles the event too.
    pub(super) fn egui_window_event(
        &mut self,
        event: &WindowEvent,
        event_loop: &ActiveEventLoop,
    ) -> bool {
        let Some(layer) = self.egui.as_ref() else {
            return true;
        };
        if let Some(action) = self.settings_shortcut(event) {
            self.run_action(action, event_loop);
            return false;
        }
        let (x, y) = self.mouse_pixel();
        let state = EguiState {
            overlay: self.overlay.is_some(),
            over_egui: self.settings_shown() && self.settings_area().contains(x, y),
            keyboard: self.settings_shown() || layer.has_focus(),
        };
        let route = egui_route(EventKind::of(event), state);
        if route.egui {
            self.egui_event(event);
        }
        route.window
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
