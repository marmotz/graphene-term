//! The contextual tips of a session (see [`help::tips`]): what triggers them, when the
//! bubble shows, how it is laid out and what its clicks do.

use std::collections::BTreeSet;
use std::time::Instant;

use winit::event_loop::ActiveEventLoop;

use crate::help::shortcuts::key_caps;
use crate::help::tips::Tip;
use crate::i18n::{self, Lang, Msg};
use crate::input::Action;
use crate::input::keybindings::Keybindings;
use crate::renderer::UiFont;
use crate::renderer::chrome::tip::{TipContent, TipHit, TipLayout, TipRow};
use crate::state::help::{self as help_state, HelpState};

use super::Session;

/// What a tip shows in `lang`, its shortcuts read from `keys`: an action without a
/// shortcut of its own shows those of the command palette, which finds it.
pub(super) fn tip_content(tip: Tip, lang: Lang, keys: &Keybindings) -> TipContent {
    let text = |msg: &Msg| i18n::text(lang, msg).to_string();
    let caps = |label: Option<String>| -> Vec<String> {
        label
            .map(|label| key_caps(&label).into_iter().map(str::to_owned).collect())
            .unwrap_or_default()
    };
    let rows = tip
        .actions()
        .iter()
        .map(|&action| {
            let label = text(&action.label());
            match keys.label(action) {
                Some(shortcut) => TipRow {
                    label,
                    note: None,
                    keys: caps(Some(shortcut)),
                },
                None => TipRow {
                    label,
                    note: Some(text(&Msg::TipViaPalette)),
                    keys: caps(keys.label(Action::CommandPalette)),
                },
            }
        })
        .collect();
    TipContent {
        badge: text(&Msg::TipBadge),
        title: text(&Msg::TipTitle(tip)),
        text: text(&Msg::TipText(tip)),
        rows,
        learn_more: format!("{} ›", text(&Msg::HelpLearnMore)),
    }
}

impl Session {
    /// Asks for the tip on splits when it is due, then shows the tip waiting, if any
    /// and nothing is in the way. Returns when the tip on splits is due.
    pub(super) fn tips_tick(&mut self, now: Instant) -> Option<Instant> {
        let single = self.workspace.tabs().iter().all(|tab| tab.is_single());
        let deadline = self.tips.tick(now, single);
        self.show_waiting_tip();
        deadline
    }

    /// Shows the tip waiting, unless the palette, a dialog, the settings tab or the
    /// welcome page is open, or the window is hidden.
    fn show_waiting_tip(&mut self) {
        if !self.tips.waiting() {
            return;
        }
        let blocked = self.overlay.is_some()
            || self.settings_shown()
            || self.help.showing_welcome()
            || self.window.is_visible() == Some(false);
        let file = help_state::path();
        let seen_elsewhere = || {
            file.as_deref()
                .map_or_else(BTreeSet::new, |file| HelpState::load(file).tips_seen)
        };
        if let Some(tip) = self.tips.next(blocked, seen_elsewhere) {
            self.note_tips_seen(&[tip]);
            self.window.request_redraw();
        }
    }

    /// Notes `tips` seen in `help.json`, for the other windows and the next launches.
    pub(super) fn note_tips_seen(&self, tips: &[Tip]) {
        if tips.is_empty() {
            return;
        }
        let Some(file) = help_state::path() else {
            return;
        };
        let state = HelpState {
            tips_seen: tips.iter().map(|tip| tip.id().to_owned()).collect(),
            ..HelpState::default()
        };
        if let Err(error) = state.save(&file) {
            log::warn!("cannot note tips seen in {}: {error}", file.display());
        }
    }

    /// A pane was split: the tip on panes, and no more the one on splits.
    pub(super) fn tips_split(&mut self) {
        let seen = self.tips.split();
        self.note_tips_seen(&seen);
    }

    /// The bubble of the tip shown, laid out over the panes; `None` without tip or
    /// room for it.
    pub(super) fn tip_layout(&mut self) -> Option<TipLayout> {
        let tip = self.tips.shown()?;
        let content = tip_content(tip, self.lang, &self.keybindings);
        let area = self.geometry().area;
        let chrome = self.ui_metrics(UiFont::Chrome);
        let title = self.ui_metrics(UiFont::Palette);
        let renderer = &mut self.renderer;
        let mut layout = TipLayout::new(&content, area, chrome, title, |font, text| {
            renderer.ui_text_width(font, text)
        })?;
        layout.hovered = self.tip_hovered;
        Some(layout)
    }

    /// What of the bubble drawn last is under the mouse.
    pub(super) fn tip_under_mouse(&self) -> Option<TipHit> {
        let (x, y) = self.mouse_pixel();
        self.tip_drawn.as_ref()?.hit(x, y)
    }

    /// A press on the bubble: its × closes it, "Learn more" closes it and opens the
    /// help on its topic, the rest of the card takes the press and does nothing.
    /// Returns whether the bubble took the press.
    pub(super) fn tip_press(&mut self, event_loop: &ActiveEventLoop) -> bool {
        let Some(hit) = self.tip_under_mouse() else {
            return false;
        };
        let Some(tip) = self.tips.shown() else {
            return false;
        };
        match hit {
            TipHit::Close => self.close_tip(),
            TipHit::LearnMore => {
                self.close_tip();
                self.open_help(event_loop);
                self.help.show_topic(&tip.topic());
            }
            TipHit::Body => {}
        }
        true
    }

    /// Takes the bubble away.
    fn close_tip(&mut self) {
        self.tips.close();
        self.tip_drawn = None;
        self.tip_hovered = None;
        self.window.request_redraw();
        self.update_pointer();
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::i18n::LANGS;

    fn keys(config: &[(&str, &str)]) -> Keybindings {
        let config: BTreeMap<String, String> = config
            .iter()
            .map(|&(key, action)| (key.to_owned(), action.to_owned()))
            .collect();
        Keybindings::new(&config)
    }

    #[test]
    fn every_tip_has_its_texts_and_its_shortcuts_in_every_language() {
        let keys = keys(&[]);
        for lang in LANGS {
            for tip in Tip::ALL {
                let content = tip_content(tip, lang, &keys);
                for text in [&content.badge, &content.title, &content.text] {
                    assert!(
                        !text.is_empty() && !text.contains("tip-"),
                        "{lang:?} {tip:?}"
                    );
                }
                assert_eq!(content.rows.len(), tip.actions().len());
                for row in &content.rows {
                    assert!(!row.keys.is_empty(), "{lang:?} {tip:?} {row:?}");
                }
            }
        }
    }

    #[test]
    fn the_tip_shows_the_shortcuts_set_now() {
        let default = tip_content(Tip::CreateSplit, Lang::EnUs, &keys(&[]));
        assert_eq!(default.rows[0].keys, ["Ctrl", "Shift", "E"]);
        let remapped = tip_content(
            Tip::CreateSplit,
            Lang::EnUs,
            &keys(&[("Ctrl+Shift+E", "none"), ("Alt+R", "split_right")]),
        );
        assert_eq!(remapped.rows[0].keys, ["Alt", "R"]);
        assert_eq!(remapped.rows[0].note, None);
    }

    #[test]
    fn an_action_without_shortcut_points_to_the_palette() {
        let content = tip_content(Tip::Search, Lang::Fr, &keys(&[("Ctrl+Shift+F", "none")]));
        assert_eq!(content.rows[0].note.as_deref(), Some("Palette"));
        assert_eq!(content.rows[0].keys, ["Ctrl", "Shift", "P"]);
    }
}
