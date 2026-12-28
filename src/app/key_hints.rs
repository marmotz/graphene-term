//! What the sequence being typed or the active mode shows over the panes.

use crate::i18n::ActionMsg;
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
            i18n::text(lang, &Msg::Action(ActionMsg::SwitchToMode { name })).into_string()
        }
        Command::ExitMode => i18n::text(lang, &Msg::Action(ActionMsg::ExitMode)).into_string(),
    };
    let (badge, lines): (String, Vec<(String, &Command)>) = match keys.view()? {
        View::Pending(typed) => {
            let typed_keys: Vec<String> = typed
                .iter()
                .map(|key| key.display_on(keybindings.platform()))
                .collect();
            let badge = format!("{} …", typed_keys.join(" "));
            (badge, keybindings.continuations(typed))
        }
        View::Mode(id) => {
            let mode = keybindings.mode(id)?;
            let lines = mode
                .bindings()
                .map(|(key, binding)| (key.display_on(keybindings.platform()), &binding.command))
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
mod tests;
