//! The rules of the secrets section: `secrets.rules`. A built-in rule can be turned off,
//! changed and reset; the ones of the user are added and removed.

use egui::{Align, ComboBox, Layout, TextEdit, Ui, Vec2};

use super::rows::{Rows, TableRow};
use super::{HINT_GAP, View, error_label, group, square_button};
use crate::config::{SecretCheck, SecretRule, builtin_secret_rule};
use crate::i18n::{self, ChoiceMsg, Lang, Msg, SettingsGroup, SettingsMsg, UiText};
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::settings::model::{Change, SettingsModel, parse_secret_rule};

/// Mark of the button removing a rule.
const REMOVE: &str = "\u{00d7}";
/// Width of the name fields, in points.
const NAME_WIDTH: f32 = 240.0;
/// Width of the check lists, in points.
const CHECK_WIDTH: f32 = 220.0;
/// Examples shown in the empty fields.
const NAME_EXAMPLE: &str = "my-token";
const REGEX_EXAMPLE: &str = "MYT-[0-9a-f]{32}";

pub(super) type SecretRulesUi = Rows<SecretRow>;

#[derive(Debug)]
pub(super) struct SecretRow {
    pub(super) name: String,
    pub(super) regex: String,
    pub(super) check: SecretCheck,
    pub(super) enabled: bool,
    /// A built-in rule keeps its name and cannot be removed.
    pub(super) builtin: bool,
}

impl Default for SecretRow {
    fn default() -> Self {
        Self {
            name: String::new(),
            regex: String::new(),
            check: SecretCheck::Any,
            enabled: true,
            builtin: false,
        }
    }
}

impl TableRow for SecretRow {
    type Item = SecretRule;

    fn from_item(rule: &SecretRule) -> Self {
        Self {
            name: rule.name.clone(),
            regex: rule.regex.clone(),
            check: rule.check,
            enabled: rule.enabled,
            builtin: builtin_secret_rule(&rule.name).is_some(),
        }
    }

    fn parse(&self) -> Result<SecretRule, Msg> {
        // A new row cannot take the name of a built-in rule: it would replace it.
        if !self.builtin && builtin_secret_rule(self.name.trim()).is_some() {
            return Err(Msg::Settings(SettingsMsg::SecretRuleNameTaken));
        }
        parse_secret_rule(&self.name, &self.regex, self.check, self.enabled)
    }

    fn is_blank(&self) -> bool {
        self.name.trim().is_empty() && self.regex.is_empty()
    }

    fn write(model: &SettingsModel, rules: &[SecretRule]) -> Option<Change> {
        model.set_secret_rules(rules)
    }
}

impl View {
    pub(super) fn secret_rules(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        changes: &mut Vec<Change>,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        let text = |msg: SettingsMsg| label(Msg::Settings(msg));
        let table = &mut self.secret_rules;
        table.sync(model.secret_rules());
        self.marks.title(ui, lang, SettingsGroup::SecretRules);
        group(ui, None, |ui| {
            let hint = self.marks.text(text(SettingsMsg::SecretRulesHint));
            self.marks.label(ui, hint.weak().small());
            ui.add_space(HINT_GAP);
            let mut commit = false;
            let mut removed = None;
            let names: Vec<String> = table
                .rows
                .iter()
                .map(|r| r.name.trim().to_owned())
                .collect();
            for (index, row) in table.rows.iter_mut().enumerate() {
                let id = row.id;
                // Keeps each name with its regex, apart from the rule above.
                if index > 0 {
                    ui.separator();
                }
                ui.horizontal(|ui| {
                    commit |= ui.checkbox(&mut row.enabled, "").changed();
                    if row.builtin {
                        let size = Vec2::new(NAME_WIDTH, ui.spacing().interact_size.y);
                        let name = UiText::user(row.name.clone());
                        ui.allocate_ui_with_layout(
                            size,
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.set_min_size(size);
                                ui.show_label(name);
                            },
                        );
                    } else {
                        let name = ui.add(
                            TextEdit::singleline(&mut row.name)
                                .desired_width(NAME_WIDTH)
                                .id_salt(("secret_rule_name", id))
                                .hint_text(UiText::user(NAME_EXAMPLE.to_owned())),
                        );
                        commit |= name.lost_focus();
                    }
                    if let Some(check) = check_list(ui, lang, id, row.check) {
                        row.check = check;
                        commit = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let changed = builtin_secret_rule(&row.name)
                            .filter(|rule| row.builtin && SecretRow::from_item(rule).differs(row));
                        if let Some(rule) = changed {
                            if ui.show_button(text(SettingsMsg::SecretRuleReset)).clicked() {
                                let original = SecretRow::from_item(rule);
                                row.regex = original.regex;
                                row.check = original.check;
                                row.enabled = original.enabled;
                                commit = true;
                            }
                        } else if !row.builtin
                            && square_button(ui, REMOVE)
                                .on_hover_text(text(SettingsMsg::SecretRuleRemove))
                                .clicked()
                        {
                            removed = Some(index);
                        }
                    });
                });
                let regex = ui.add(
                    TextEdit::singleline(&mut row.regex)
                        .desired_width(f32::INFINITY)
                        .font(egui::TextStyle::Monospace)
                        .id_salt(("secret_rule_regex", id))
                        .hint_text(UiText::user(REGEX_EXAMPLE.to_owned())),
                );
                commit |= regex.lost_focus();
                if !row.is_blank() {
                    let taken = names[..index].iter().any(|name| name == row.name.trim());
                    let reason = if taken {
                        Some(Msg::Settings(SettingsMsg::SecretRuleNameTaken))
                    } else {
                        row.parse().err()
                    };
                    if let Some(reason) = reason {
                        error_label(ui, label(reason));
                    }
                }
            }
            ui.add_space(HINT_GAP);
            if ui.show_button(text(SettingsMsg::SecretRuleAdd)).clicked() {
                table.add();
            }
            if let Some(index) = removed {
                table.rows.remove(index);
                commit = true;
            }
            if commit {
                changes.extend(table.commit(model));
            }
        });
    }
}

impl SecretRow {
    /// Whether a value of `other` is not the one of this row.
    fn differs(&self, other: &Self) -> bool {
        (&self.regex, self.check, self.enabled) != (&other.regex, other.check, other.enabled)
    }
}

/// A combo box of the checks; returns the one picked when it changed.
fn check_list(ui: &mut Ui, lang: Lang, id: u64, current: SecretCheck) -> Option<SecretCheck> {
    let label = |check: SecretCheck| {
        i18n::text(
            lang,
            &Msg::Settings(SettingsMsg::Choice(ChoiceMsg::SecretCheck(check))),
        )
    };
    let mut picked = current;
    ComboBox::from_id_salt(("secret_rule_check", id))
        .width(CHECK_WIDTH)
        .selected_text(label(current))
        .show_ui(ui, |ui| {
            for (_, check) in SecretCheck::VALUES {
                if ui.show_selectable(check == picked, label(check)).clicked() {
                    picked = check;
                }
            }
        });
    (picked != current).then_some(picked)
}

#[cfg(test)]
mod tests;
