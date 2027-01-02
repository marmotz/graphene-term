//! The presentation mode of a window, to show it in a video or a shared screen: a layer
//! over the session which changes none of its values, so that leaving it restores all.

use std::time::Instant;

use winit::event::KeyEvent;

use crate::config::PresentationConfig;
use crate::input::platform::{Platform, event_shortcut_key};
use crate::input::shown_keys::{self, KeyStroke, ShownKeys};
use crate::renderer::UiFont;
use crate::renderer::chrome::shown_keys::ShownKeysLayout;

use super::Session;
use super::toast::ToastNotice;

/// What the mode holds while it is on, dropped when it is left.
#[derive(Debug, Default)]
pub(super) struct Presentation {
    /// The shortcuts and special keys just pressed.
    keys: ShownKeys,
}

/// How many times larger than its size the text of the panes is drawn.
pub(super) fn text_enlargement(
    presentation: Option<&Presentation>,
    config: PresentationConfig,
) -> f32 {
    presentation.map_or(1.0, |_| config.text_size as f32 / 100.0)
}

/// Whether the mode holds the desktop notifications and the badge back.
fn mutes_notifications(presentation: Option<&Presentation>, config: PresentationConfig) -> bool {
    presentation.is_some() && config.mute_notifications
}

/// The keys to record and show: those of the mode, unless switched off.
fn shown_keys(
    presentation: Option<&mut Presentation>,
    config: PresentationConfig,
) -> Option<&mut ShownKeys> {
    presentation
        .filter(|_| config.show_keys)
        .map(|presentation| &mut presentation.keys)
}

/// Enters the mode, or leaves it: returns whether it is on.
fn toggle(presentation: &mut Option<Presentation>) -> bool {
    *presentation = match presentation {
        Some(_) => None,
        None => Some(Presentation::default()),
    };
    presentation.is_some()
}

impl Session {
    pub(super) fn text_enlargement(&self) -> f32 {
        text_enlargement(self.presentation.as_ref(), self.presentation_config)
    }

    pub(super) fn notifications_muted(&self) -> bool {
        mutes_notifications(self.presentation.as_ref(), self.presentation_config)
    }

    /// Shows the key of `event` when it is a shortcut or a special key, `consumed` by a
    /// shortcut, a sequence or a mode. Typed text is never kept.
    pub(super) fn record_key(&mut self, event: &KeyEvent, consumed: bool) {
        let Some(keys) = shown_keys(self.presentation.as_mut(), self.presentation_config) else {
            return;
        };
        let key = event_shortcut_key(event, self.modifiers);
        let stroke = KeyStroke {
            key: &key,
            typed: &event.logical_key,
            physical: event.physical_key,
            mods: self.modifiers,
            consumed,
        };
        if let Some(label) = shown_keys::label(stroke, Platform::current()) {
            keys.press(label, Instant::now());
            self.window.request_redraw();
        }
    }

    /// Removes the keys whose time is up. Returns when the next one is.
    pub(super) fn shown_keys_tick(&mut self, now: Instant) -> Option<Instant> {
        let keys = shown_keys(self.presentation.as_mut(), self.presentation_config)?;
        if keys.expire(now) {
            self.window.request_redraw();
        }
        keys.deadline()
    }

    /// The card of the keys shown, over the bottom of the panes.
    pub(super) fn shown_keys_layout(&mut self) -> Option<ShownKeysLayout> {
        let labels = shown_keys(self.presentation.as_mut(), self.presentation_config)?.labels();
        if labels.is_empty() {
            return None;
        }
        let area = self.geometry().area;
        let metrics = self.ui_metrics(UiFont::Palette);
        let renderer = &mut self.renderer;
        ShownKeysLayout::new(&labels, area, metrics, |text: &str| {
            renderer.ui_text_width(UiFont::Palette, text)
        })
    }

    /// Turns the presentation mode of the window on or off, and lays the panes out for
    /// the size of their text.
    pub(super) fn toggle_presentation_mode(&mut self) {
        if toggle(&mut self.presentation) {
            self.show_toast(ToastNotice::PresentationStarted);
        }
        self.apply_notification_mute();
        self.relayout();
    }
}

#[cfg(test)]
mod tests;
