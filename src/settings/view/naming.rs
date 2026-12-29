//! The fields the sections listing named items share: the row naming one of them, and the
//! single line field remembering what is typed until it is validated.

use std::collections::BTreeMap;

use egui::{AsIdSalt, TextEdit, Ui};

use super::{HINT_GAP, error_label};
use crate::i18n::{self, Lang, Msg, ProfileMsg, SettingsMsg, TerminalMsg, UiText};
use crate::renderer::egui_layer::text::Texts;

/// What the user asks of a naming row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Choice {
    Confirm,
    Cancel,
}

/// The name field of an item, with "Confirm" and "Cancel", then `error` under it; `Enter`
/// confirms. The caller validates the name and applies the choice.
pub(super) fn naming_row(
    ui: &mut Ui,
    lang: Lang,
    name: &mut String,
    width: f32,
    error: Option<Msg>,
) -> Option<Choice> {
    let label = |msg: Msg| i18n::text(lang, &msg);
    let (mut confirm, mut cancel) = (false, false);
    ui.horizontal(|ui| {
        ui.show_label(label(Msg::Settings(SettingsMsg::ProfileEditor(
            ProfileMsg::NewName,
        ))));
        let response = ui.add(TextEdit::singleline(name).desired_width(width));
        confirm = response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        confirm |= ui
            .show_button(label(Msg::Settings(SettingsMsg::Confirm)))
            .clicked();
        cancel = ui
            .show_button(label(Msg::Terminal(TerminalMsg::Cancel)))
            .clicked();
    });
    if let Some(error) = error {
        error_label(ui, label(error));
    }
    ui.add_space(HINT_GAP);
    if cancel {
        Some(Choice::Cancel)
    } else {
        confirm.then_some(Choice::Confirm)
    }
}

/// A single line field holding `current`; returns the typed text once the field loses
/// focus (`Enter` included), when it differs. `texts` keeps what is typed under `key`,
/// until the caller clears it.
pub(super) fn remembered_field(
    ui: &mut Ui,
    texts: &mut BTreeMap<String, String>,
    key: &str,
    id_salt: impl AsIdSalt,
    current: &str,
    example: UiText,
    width: f32,
) -> Option<String> {
    let mut text = texts
        .get(key)
        .cloned()
        .unwrap_or_else(|| current.to_owned());
    let response = ui.add(
        TextEdit::singleline(&mut text)
            .id_salt(id_salt)
            .hint_text(example)
            .desired_width(width),
    );
    if response.has_focus() || response.changed() {
        texts.insert(key.to_owned(), text.clone());
    }
    (response.lost_focus() && text != current).then_some(text)
}

#[cfg(test)]
mod tests;
