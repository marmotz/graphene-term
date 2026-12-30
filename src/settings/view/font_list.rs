//! The ordered list of fallback fonts: one row per family with its move and remove
//! buttons, then the list adding an installed one.

use egui::{Ui, vec2};

use super::profiles::arrow_button;
use super::{FIELD_WIDTH, HINT_GAP, ROW_GAP, View, group, search_combo, square_button};
use crate::i18n::{self, Lang, Msg, ProfileMsg, SettingsGroup, SettingsMsg, UiText};
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::settings::model::{Change, SettingsModel};

/// Mark of the button removing a family.
const REMOVE: &str = "\u{00d7}";
/// Width of the position of a family in the list.
const NUMBER_WIDTH: f32 = 24.0;

/// The rows of `families` and the list adding one of `installed`; returns the edited
/// list when the user changes it.
pub(super) fn font_list(
    ui: &mut Ui,
    lang: Lang,
    families: &[String],
    installed: &[String],
) -> Option<Vec<String>> {
    let label = |msg: Msg| i18n::text(lang, &msg);
    let settings = |msg: SettingsMsg| label(Msg::Settings(msg));
    let editor = |msg: ProfileMsg| settings(SettingsMsg::ProfileEditor(msg));
    let mut edited = None;
    if families.is_empty() {
        ui.show_label(settings(SettingsMsg::FontFallbackEmpty).weak().small());
        ui.add_space(HINT_GAP);
    }
    let height = ui.spacing().interact_size.y;
    for (index, family) in families.iter().enumerate() {
        ui.push_id(("fallback", family), |ui| {
            ui.horizontal(|ui| {
                ui.allocate_ui(vec2(NUMBER_WIDTH, height), |ui| {
                    ui.set_width(NUMBER_WIDTH);
                    ui.show_label(UiText::user(format!("{}.", index + 1)).weak());
                });
                // The buttons of every row are in a column, at the end of the field width.
                let buttons = 3.0 * (height + ui.spacing().item_spacing.x);
                let width = FIELD_WIDTH - NUMBER_WIDTH - buttons;
                ui.allocate_ui(vec2(width, height), |ui| {
                    ui.set_width(width);
                    ui.show_label(UiText::user(family.clone()));
                });
                for (up, enabled, hint) in [
                    (true, index > 0, ProfileMsg::MoveUp),
                    (false, index + 1 < families.len(), ProfileMsg::MoveDown),
                ] {
                    let clicked = ui
                        .add_enabled_ui(enabled, |ui| {
                            arrow_button(ui, up).on_hover_text(editor(hint)).clicked()
                        })
                        .inner;
                    if clicked {
                        let other = if up { index - 1 } else { index + 1 };
                        let mut list = families.to_vec();
                        list.swap(index, other);
                        edited = Some(list);
                    }
                }
                if square_button(ui, REMOVE)
                    .on_hover_text(settings(SettingsMsg::FontFallbackRemove))
                    .clicked()
                {
                    let mut list = families.to_vec();
                    list.remove(index);
                    edited = Some(list);
                }
            });
        });
    }
    ui.add_space(ROW_GAP);
    let offered: Vec<&String> = installed
        .iter()
        .filter(|name| !families.contains(name))
        .collect();
    let labels: Vec<UiText> = offered
        .iter()
        .map(|name| UiText::user((*name).clone()))
        .collect();
    let add = settings(SettingsMsg::FontFallbackAdd);
    if let Some(index) = search_combo(ui, "fallback_add", add, &labels, None) {
        let mut list = families.to_vec();
        list.push(offered[index].clone());
        edited = Some(list);
    }
    edited
}

impl View {
    /// The box of `font.fallback`, under the fields of the font section.
    pub(super) fn font_fallback(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        changes: &mut Vec<Change>,
    ) {
        let label = |msg: SettingsMsg| i18n::text(lang, &Msg::Settings(msg));
        self.marks.title(ui, lang, SettingsGroup::FontFallback);
        group(ui, None, |ui| {
            let hint = self.marks.text(label(SettingsMsg::FontFallbackHint));
            self.marks.label(ui, hint.weak().small());
            ui.add_space(HINT_GAP);
            let families = &model.config().font.fallback;
            if let Some(edited) = font_list(ui, lang, families, model.installed_families()) {
                changes.extend(model.set_fallback(&edited));
            }
        });
    }
}

#[cfg(test)]
mod tests;
