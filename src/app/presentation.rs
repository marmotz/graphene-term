//! The presentation mode of a window, to show it in a video or a shared screen: a layer
//! over the session which changes none of its values, so that leaving it restores all.

use crate::config::PresentationConfig;

use super::Session;
use super::toast::ToastNotice;

/// What the mode holds while it is on, dropped when it is left.
#[derive(Debug, Default)]
pub(super) struct Presentation {}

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
