//! The presentation mode of a window, to show it in a video or a shared screen: a layer
//! over the session which changes none of its values, so that leaving it restores all.

use std::borrow::Cow;
use std::cell::RefCell;
use std::fmt;
use std::time::Instant;

use winit::event::KeyEvent;

use crate::config::PresentationConfig;
use crate::input::platform::{Platform, event_shortcut_key};
use crate::input::shown_keys::{self, KeyStroke, ShownKeys};
use crate::renderer::UiFont;
use crate::renderer::chrome::shown_keys::ShownKeysLayout;
use crate::renderer::frame::Frame;
use crate::renderer::frame::redact::{FrameText, Redactor, ScreenMask};

use super::Session;
use super::toast::ToastNotice;

/// What the mode holds while it is on, dropped when it is left.
#[derive(Default)]
pub(super) struct Presentation {
    /// The shortcuts and special keys just pressed.
    keys: ShownKeys,
    /// Masks the secrets shown, `None` while the masking is switched off.
    redactor: Option<RefCell<Redactor>>,
}

impl fmt::Debug for Presentation {
    /// Without the redactor, which holds the secrets.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Presentation")
            .field("keys", &self.keys)
            .field("masking", &self.redactor.is_some())
            .finish()
    }
}

/// The masking of the screen by the mode.
pub(super) fn screen_mask(presentation: Option<&Presentation>) -> ScreenMask<'_> {
    ScreenMask::new(presentation.and_then(|presentation| presentation.redactor.as_ref()))
}

/// Gives the mode the redactor the configuration asks for, or takes it away. It is
/// created again when the rules it keeps are no longer those in use (`rules_changed`).
/// Returns whether it changed, so that what was masked by the former one is drawn again.
fn sync_masking(
    presentation: &mut Option<Presentation>,
    config: PresentationConfig,
    rules_changed: bool,
) -> bool {
    let Some(presentation) = presentation else {
        return false;
    };
    let kept = presentation.redactor.is_some();
    if kept == config.mask_secrets && !(kept && rules_changed) {
        return false;
    }
    presentation.redactor = config.mask_secrets.then(RefCell::default);
    true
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
    /// The masking of what the window shows.
    pub(super) fn screen_mask(&self) -> ScreenMask<'_> {
        screen_mask(self.presentation.as_ref())
    }

    /// `text` as the window may show it: a title, a tooltip, a message.
    pub(super) fn masked<'a>(&self, text: &'a str) -> Cow<'a, str> {
        self.screen_mask().text(text)
    }

    /// Masks the secrets of `frame`, whose grids `read` was read from.
    pub(super) fn mask_frame(
        presentation: Option<&Presentation>,
        frame: &mut Frame,
        read: &FrameText,
    ) {
        if let Some(redactor) = presentation.and_then(|presentation| presentation.redactor.as_ref())
        {
            redactor.borrow_mut().frame(frame, read);
        }
    }

    /// Applies the masking the configuration asks for, after the mode or its
    /// configuration changed.
    pub(super) fn apply_masking(&mut self, rules_changed: bool) {
        if !sync_masking(
            &mut self.presentation,
            self.presentation_config,
            rules_changed,
        ) {
            return;
        }
        // A new redactor counts from zero again: no cached frame may be kept.
        self.frames.retain(|_| false);
        self.compares.forget_masked();
        self.refresh_title();
        self.window.request_redraw();
    }

    /// To call once a frame is drawn, `known` being what [`ScreenMask::known`] gave
    /// before it: a secret recognised since may show where it was already drawn.
    pub(super) fn follow_masking(&mut self, known: Option<usize>) {
        if self.screen_mask().known() > known {
            self.refresh_title();
            self.window.request_redraw();
        }
    }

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
        if let Some(legends) = shown_keys::legends(stroke, Platform::current()) {
            keys.press(legends, Instant::now());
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
        let groups = shown_keys(self.presentation.as_mut(), self.presentation_config)?.groups();
        if groups.is_empty() {
            return None;
        }
        let area = self.geometry().area;
        let metrics = self.ui_metrics(UiFont::Palette);
        let renderer = &mut self.renderer;
        ShownKeysLayout::new(&groups, area, metrics, |text: &str| {
            renderer.ui_text_width(UiFont::Palette, text)
        })
    }

    /// Turns the presentation mode of the window on or off, and lays the panes out for
    /// the size of their text.
    pub(super) fn toggle_presentation_mode(&mut self) {
        let on = toggle(&mut self.presentation);
        self.apply_masking(false);
        if on {
            self.show_toast(ToastNotice::PresentationStarted {
                masked: self.presentation_config.mask_secrets,
            });
        } else {
            self.compares.forget_masked();
            self.refresh_title();
        }
        self.apply_notification_mute();
        self.relayout();
    }
}

#[cfg(test)]
mod tests;
