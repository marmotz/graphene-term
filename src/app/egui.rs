//! The egui layer of a session (`renderer::egui_layer`): created with the window, it
//! draws the tab bar, and, while one of its views is shown (the settings tab, the help
//! panel, a modal box), is given the events of the window that fall on them.

use std::sync::Arc;

use winit::event::{ElementState, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, NamedKey};
use winit::raw_window_handle::HasDisplayHandle;
use winit::window::Window;

use crate::input::Action;
use crate::renderer::Renderer;
use crate::renderer::egui_layer::EguiLayer;
use crate::settings;
use crate::terminal::layout::Rect;
use crate::theme::palette::Palette;

use super::help_panel::HelpKey;
use super::{Overlay, Session};

/// Who gets an event of the window while an egui view is shown.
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
    /// A context menu is open: the window keeps the keyboard, the presses and the
    /// wheel.
    pub overlay: bool,
    /// A modal box of egui whose text the window edits is open: egui takes the clicks
    /// and the wheel of the whole window, the window keeps the keyboard and the input
    /// method.
    pub modal: bool,
    /// The pointer is over an area egui draws (the settings tab's content area, the
    /// help panel).
    pub over_egui: bool,
    /// egui has the keyboard: the settings tab is shown, the help panel was clicked, or
    /// one of its widgets has the focus.
    pub keyboard: bool,
}

/// Routes an event of `kind`: the keyboard goes to egui when it has it, presses and
/// the wheel when they fall on an area it draws, both unless an overlay is open; a modal
/// box of egui takes every press and wheel turn and leaves the keyboard. The window gets the rest of them.
pub(super) fn egui_route(kind: EventKind, state: EguiState) -> EguiRoute {
    let (egui, window) = match kind {
        EventKind::Keyboard => {
            let egui = !state.overlay && !state.modal && state.keyboard;
            (egui, !egui)
        }
        EventKind::Press | EventKind::Wheel => {
            let egui = state.modal || (!state.overlay && state.over_egui);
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
    /// Whether an overlay is open: egui draws it, over the whole window.
    pub(super) fn egui_overlay_open(&self) -> bool {
        self.overlay.is_some()
    }

    /// Whether the open overlay is a modal box (see [`Overlay::is_modal`]).
    pub(super) fn modal_open(&self) -> bool {
        self.overlay.as_ref().is_some_and(Overlay::is_modal)
    }

    /// Whether an egui view besides the tab bar is shown.
    pub(super) fn egui_view_shown(&self) -> bool {
        self.settings_shown()
            || self.help.is_open()
            || self.assistant.panel.is_open()
            || self.egui_overlay_open()
    }

    /// The egui layer of the window, which lives as long as the window: the tab bar is
    /// drawn by it.
    pub(super) fn new_egui_layer(
        display: &dyn HasDisplayHandle,
        renderer: &mut Renderer,
        window: Arc<Window>,
        palette: &Palette,
    ) -> EguiLayer {
        let egui_renderer = renderer.egui_renderer();
        EguiLayer::new(
            display,
            renderer.gpu(),
            egui_renderer,
            window,
            renderer.font_system(),
            renderer.grid_family(),
            palette,
        )
    }

    /// Hands the egui layer an event made by a shortcut of the window.
    pub(super) fn egui_push(&mut self, event: egui::Event) {
        if let Some(layer) = self.egui.as_mut() {
            layer.push_event(event);
        }
    }

    /// Gives the keyboard and the input method back to the window once the last egui
    /// view is gone: also an egui overlay closed or replaced by another box.
    pub(super) fn release_egui_views(&mut self) {
        let shown = self.egui_view_shown();
        let Some(layer) = self
            .egui
            .as_mut()
            .filter(|layer| !shown && layer.has_views())
        else {
            return;
        };
        layer.release_views();
        self.window.set_ime_allowed(self.ime_allowed);
        self.ime_area = None;
    }

    /// Hands `event` to the egui layer when a view takes it (see [`egui_route`]); with
    /// none shown, the layer only follows the pointer and the focus. Returns whether the window handles the event too.
    pub(super) fn egui_window_event(
        &mut self,
        event: &WindowEvent,
        event_loop: &ActiveEventLoop,
    ) -> bool {
        self.release_egui_views();
        if !self.egui_view_shown() {
            if EventKind::of(event) == EventKind::Other
                && let Some(layer) = self.egui.as_mut()
            {
                layer.observe(event);
            }
            return true;
        }
        // A box egui drives, such as the export window.
        let driven = self.overlay.as_ref().is_some_and(Overlay::takes_keyboard);
        // The other modal boxes leave the keyboard to the window.
        let modal = !driven && self.modal_open();
        let egui_uses_escape = self.egui.as_ref().is_some_and(EguiLayer::uses_escape);
        if is_escape_press(event)
            && self
                .overlay
                .as_ref()
                .is_some_and(|overlay| escape_closes(overlay, egui_uses_escape))
        {
            self.close_export();
            self.close_onboarding();
            return false;
        }
        if let Some(action) = self.settings_shortcut(event) {
            self.run_from_settings(action, event_loop);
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
                self.paste_in_assistant();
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
        // A box driven by egui is an overlay it draws: it takes what the others take
        // from the window, over the whole of it.
        let state = EguiState {
            overlay: self.egui_overlay_open() && !self.modal_open(),
            modal,
            over_egui: driven
                || (self.settings_shown() && self.settings_area().contains(x, y))
                || self.over_side(x, y),
            keyboard: driven
                || self.settings_shown()
                || self.help.focused
                || self.assistant.panel.focused
                || layer.has_focus(),
        };
        let route = egui_route(EventKind::of(event), state);
        if route.egui {
            self.egui_event(event);
        }
        // A key held when the box opened still owes the program its release.
        route.window || (driven && is_key_release(event))
    }

    /// Hands `event` to the settings tab when shown, which gives the egui layer what it
    /// does not take, or else to the layer.
    fn egui_event(&mut self, event: &WindowEvent) {
        // The settings tab is under the modal box: the presses and the wheel are the box's.
        let covered = self.modal_open()
            && matches!(EventKind::of(event), EventKind::Press | EventKind::Wheel);
        let Some(layer) = self.egui.as_mut() else {
            return;
        };
        let Some(settings) = self.settings.as_mut().filter(|_| !covered) else {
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

/// Whether `Escape` closes `overlay`: a box egui drives, unless one of the first steps
/// window's lists or fields takes the key, as `egui_uses_escape` tells.
fn escape_closes(overlay: &Overlay, egui_uses_escape: bool) -> bool {
    overlay.takes_keyboard() && !(egui_uses_escape && matches!(overlay, Overlay::Onboarding(_)))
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
mod tests;
