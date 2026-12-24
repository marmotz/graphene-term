//! What the sequence being typed or the active mode shows over the panes.

use crate::i18n::{self, Lang, Msg};
use crate::input::keybindings::{Command, Keybindings};
use crate::renderer::UiFont;
use crate::renderer::chrome::key_hints::KeyHintsLayout;
use crate::terminal::layout::Rect;

use super::Session;
use super::key_state::{KeyState, View};

/// The text of the badge and the lines of the list of the next keys, `None` in the
/// usual state.
fn content(
    keys: &KeyState,
    keybindings: &Keybindings,
    lang: Lang,
) -> Option<(String, Vec<(String, String)>)> {
    let label = |command: &Command| match command {
        Command::Binding(binding) => i18n::text(lang, &binding.label()).into_string(),
        Command::SwitchMode(id) => {
            let name = keybindings.mode(*id).map(|mode| mode.title(lang));
            let name = name.unwrap_or_default().into_string();
            i18n::text(lang, &Msg::SwitchToMode(name)).into_string()
        }
        Command::ExitMode => i18n::text(lang, &Msg::ExitMode).into_string(),
    };
    let (badge, lines): (String, Vec<(String, &Command)>) = match keys.view()? {
        View::Pending(typed) => {
            let typed_keys: Vec<String> = typed.iter().map(|key| key.label()).collect();
            let badge = format!("{} …", typed_keys.join(" "));
            (badge, keybindings.continuations(typed))
        }
        View::Mode(id) => {
            let mode = keybindings.mode(id)?;
            let lines = mode
                .bindings()
                .map(|(key, binding)| (key.label(), &binding.command))
                .collect();
            (mode.title(lang).into_string(), lines)
        }
    };
    let lines = if keys.hints_shown() {
        lines
            .into_iter()
            .map(|(key, command)| (key, label(command)))
            .collect()
    } else {
        Vec::new()
    };
    Some((badge, lines))
}

/// The smallest rectangle holding every pane.
fn bounds(panes: impl Iterator<Item = Rect>) -> Option<Rect> {
    panes.reduce(|a, b| {
        let (x, y) = (a.x.min(b.x), a.y.min(b.y));
        Rect {
            x,
            y,
            width: (a.x + a.width).max(b.x + b.width) - x,
            height: (a.y + a.height).max(b.y + b.height) - y,
        }
    })
}

impl Session {
    /// The badge and the list of the next keys laid out, `None` in the usual state.
    pub(super) fn key_hints_layout(&mut self) -> Option<KeyHintsLayout> {
        let (badge, lines) = content(&self.keys, &self.keybindings, self.lang)?;
        let layout = self.shown_layout();
        let area = bounds(layout.panes.iter().map(|&(_, area)| area))?;
        let metrics = self.ui_metrics(UiFont::Chrome);
        let renderer = &mut self.renderer;
        KeyHintsLayout::new(&badge, &lines, area, metrics, |text| {
            renderer.ui_text_width(UiFont::Chrome, text)
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::time::Instant;

    use winit::keyboard::{Key, KeyCode, ModifiersState, PhysicalKey, SmolStr};

    use super::*;
    use crate::input::keybindings::ModeTables;

    fn table() -> Keybindings {
        let shortcuts: BTreeMap<String, String> = [
            ("Ctrl+A V", "split_right"),
            ("Ctrl+A G C", "new_tab"),
            ("Ctrl+A R", "switch_mode:resize"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
        let mut modes = ModeTables::new();
        modes
            .entry("git".to_owned())
            .or_default()
            .insert("S".to_owned(), "new_tab, exit".to_owned());
        Keybindings::with_modes(&shortcuts, &modes)
    }

    fn pairs(lines: &[(String, String)]) -> Vec<(&str, &str)> {
        lines
            .iter()
            .map(|(key, label)| (key.as_str(), label.as_str()))
            .collect()
    }

    #[test]
    fn a_sequence_shows_the_typed_keys_then_what_may_follow() {
        let table = table();
        let now = Instant::now();
        let mut keys = KeyState::default();
        assert_eq!(content(&keys, &table, Lang::EnUs), None);
        let a = Key::Character(SmolStr::new("a"));
        let code = PhysicalKey::Code(KeyCode::KeyA);
        keys.route(&table, &a, code, ModifiersState::CONTROL, false, now);
        let (badge, lines) = content(&keys, &table, Lang::EnUs).expect("pending");
        assert_eq!((badge.as_str(), lines.len()), ("Ctrl+A …", 0));
        keys.show_hints(now, 0);
        let (_, lines) = content(&keys, &table, Lang::EnUs).expect("pending");
        let mut lines = pairs(&lines);
        lines.sort_unstable();
        assert_eq!(
            lines,
            [
                ("G C", "New tab"),
                ("R", "Mode: Resize"),
                ("V", "Split right"),
            ]
        );
    }

    #[test]
    fn a_mode_shows_its_name_then_its_keys() {
        let table = table();
        let now = Instant::now();
        let mut keys = KeyState::default();
        keys.enter(table.mode_id("git").expect("mode"), now);
        keys.show_hints(now, 0);
        let (badge, lines) = content(&keys, &table, Lang::EnUs).expect("mode");
        assert_eq!(badge, "git");
        assert_eq!(pairs(&lines), [("S", "New tab")]);
        keys.enter(table.mode_id("resize").expect("mode"), now);
        keys.show_hints(now, 0);
        let (badge, lines) = content(&keys, &table, Lang::Fr).expect("mode");
        assert_eq!(badge, "Redimensionner");
        assert_eq!(lines.last().map(|l| l.1.as_str()), Some("Quitter le mode"));
    }
}
