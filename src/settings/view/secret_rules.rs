//! The rules of the secrets section: `secrets.rules`. The list of the rules is on the
//! left, the selected one on the right. A built-in rule can be turned off, changed and
//! reset; the ones of the user are added and removed.

use egui::{
    Align, Button, ComboBox, Frame, Layout, Margin, ScrollArea, TextEdit, TextStyle, TextWrapMode,
    Ui, Vec2,
};

use super::marks::Marks;
use super::rows::{Row, Rows, TableRow};
use super::{BOX_MARGIN, GROUP_GAP, HINT_GAP, ROW_GAP, View, error_label};
use crate::config::{SecretCheck, SecretRule, builtin_secret_rule};
use crate::i18n::{self, ChoiceMsg, Lang, Msg, SettingsGroup, SettingsMsg, UiText};
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::settings::model::{Change, SettingsModel, parse_secret_rule};

/// Width of the list of the rules, in points: this share of the box, within the bounds.
const LIST_SHARE: f32 = 0.3;
const MIN_LIST_WIDTH: f32 = 190.0;
const MAX_LIST_WIDTH: f32 = 300.0;
/// Smallest height of the list and of the selected rule, in points: a shorter window
/// scrolls the page.
const MIN_HEIGHT: f32 = 340.0;
/// Width of the check list, in points.
const CHECK_WIDTH: f32 = 260.0;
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
        let text = |msg: SettingsMsg| i18n::text(lang, &Msg::Settings(msg));
        let table = &mut self.secret_rules;
        table.sync(model.secret_rules());
        self.marks.title(ui, lang, SettingsGroup::SecretRules);
        let hint = self.marks.text(text(SettingsMsg::SecretRulesHint));
        self.marks.label(ui, hint.weak().small());
        ui.add_space(HINT_GAP);
        // The rows are rebuilt when the file changes elsewhere: the first one of the
        // list then takes the place of the selected one.
        let selected = self
            .secret_selected
            .filter(|id| table.rows.iter().any(|row| row.id == *id))
            .or_else(|| listed(&table.rows).next().map(|(_, row)| row.id));
        let mut picked = selected;
        let mut commit = false;
        let mut removed = None;
        // What is left of the window, so that both sides scroll on their own.
        let style = ui.visuals().widgets.noninteractive;
        // Without the spacing around the box and its stroke, the page would scroll.
        let around = 2.0 * (f32::from(BOX_MARGIN) + style.bg_stroke.width)
            + 2.0 * ui.spacing().item_spacing.y
            + GROUP_GAP;
        let height = (ui.available_height() - around).max(MIN_HEIGHT);
        Frame::new()
            .stroke(style.bg_stroke)
            .corner_radius(style.corner_radius)
            .inner_margin(Margin::same(BOX_MARGIN))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let list_width =
                    (ui.available_width() * LIST_SHARE).clamp(MIN_LIST_WIDTH, MAX_LIST_WIDTH);
                // The separator between the sides takes all the height left otherwise.
                ui.set_max_height(height);
                ui.horizontal_top(|ui| {
                    let size = Vec2::new(list_width, height);
                    ui.allocate_ui_with_layout(size, Layout::bottom_up(Align::Min), |ui| {
                        ui.set_min_size(size);
                        // Drawn first, at the bottom, the list takes the rest.
                        ui.horizontal(|ui| {
                            if ui.show_button(text(SettingsMsg::SecretRuleAdd)).clicked() {
                                table.add();
                                picked = table.rows.last().map(|row| row.id);
                            }
                            let own = table
                                .rows
                                .iter()
                                .position(|row| Some(row.id) == selected && !row.builtin);
                            let remove = Button::new(text(SettingsMsg::SecretRuleRemove));
                            if ui.add_enabled(own.is_some(), remove).clicked() {
                                removed = own;
                            }
                        });
                        ui.add_space(ROW_GAP);
                        ui.with_layout(Layout::top_down(Align::Min), |ui| {
                            let (marks, table) = (&self.marks, &mut table.rows);
                            commit |= rule_list(ui, lang, marks, table, selected, &mut picked);
                        });
                    });
                    ui.separator();
                    let size = Vec2::new(ui.available_width(), height);
                    ui.allocate_ui_with_layout(size, Layout::top_down(Align::Min), |ui| {
                        ui.set_min_size(size);
                        let index = table.rows.iter().position(|row| Some(row.id) == selected);
                        if let Some(index) = index {
                            let taken = table.rows[..index]
                                .iter()
                                .any(|row| row.name.trim() == table.rows[index].name.trim());
                            commit |= rule_form(ui, lang, &mut table.rows[index], taken);
                        }
                    });
                });
            });
        ui.add_space(GROUP_GAP);
        // Leaving a rule writes what was typed: its fields are gone before they could
        // say they lost the keyboard.
        commit |= picked != selected;
        self.secret_selected = picked;
        if let Some(index) = removed {
            table.rows.remove(index);
            self.secret_selected = None;
            commit = true;
        }
        if commit {
            changes.extend(table.commit(model));
        }
    }
}

/// The list of the rules, each with its box; returns whether one was turned on or off.
fn rule_list(
    ui: &mut Ui,
    lang: Lang,
    marks: &Marks,
    rows: &mut [Row<SecretRow>],
    selected: Option<u64>,
    picked: &mut Option<u64>,
) -> bool {
    let text = |msg: SettingsMsg| i18n::text(lang, &Msg::Settings(msg));
    let mut commit = false;
    ScrollArea::vertical()
        .id_salt("secret_rule_list")
        .auto_shrink(false)
        .show(ui, |ui| {
            let mut own = None;
            for (index, row) in listed_mut(rows) {
                if own != Some(!row.builtin) {
                    own = Some(!row.builtin);
                    let title = if row.builtin {
                        SettingsMsg::SecretRulesBuiltIn
                    } else {
                        SettingsMsg::SecretRulesOwn
                    };
                    ui.show_label(text(title).weak().small());
                }
                ui.push_id(("secret_rule", index), |ui| {
                    ui.horizontal(|ui| {
                        // As tall as the name, to centre the box
                        // on it.
                        ui.spacing_mut().interact_size.y = ui.text_style_height(&TextStyle::Button)
                            + 2.0 * ui.spacing().button_padding.y;
                        commit |= ui.checkbox(&mut row.enabled, "").changed();
                        ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
                        let name = if row.name.trim().is_empty() {
                            text(SettingsMsg::SecretRuleNew)
                        } else {
                            UiText::user(row.name.clone())
                        };
                        let shown = marks.text(name);
                        let chosen = Some(row.id) == selected;
                        if marks.selectable(ui, chosen, shown).clicked() {
                            *picked = Some(row.id);
                        }
                    });
                });
            }
        });
    commit
}

/// The rows as listed: the ones of the user, then the built-in ones, with their index.
fn listed(rows: &[Row<SecretRow>]) -> impl Iterator<Item = (usize, &Row<SecretRow>)> {
    let own = rows.iter().enumerate().filter(|(_, row)| !row.builtin);
    own.chain(rows.iter().enumerate().filter(|(_, row)| row.builtin))
}

/// Like [`listed`], to change the rows.
fn listed_mut(rows: &mut [Row<SecretRow>]) -> Vec<(usize, &mut Row<SecretRow>)> {
    let mut listed: Vec<_> = rows.iter_mut().enumerate().collect();
    // Stable: each group keeps the order of the file.
    listed.sort_by_key(|(_, row)| row.builtin);
    listed
}

/// The fields of the selected rule, filling what is left; returns whether it is to be
/// written.
fn rule_form(ui: &mut Ui, lang: Lang, row: &mut Row<SecretRow>, taken: bool) -> bool {
    let text = |msg: SettingsMsg| i18n::text(lang, &Msg::Settings(msg));
    let id = row.id;
    let mut commit = false;
    ui.show_label(text(SettingsMsg::SecretRuleName).small());
    if row.builtin {
        ui.show_label(UiText::user(row.name.clone()).strong());
    } else {
        let name = ui.add(
            TextEdit::singleline(&mut row.name)
                .desired_width(f32::INFINITY)
                .id_salt(("secret_rule_name", id))
                .hint_text(UiText::user(NAME_EXAMPLE.to_owned())),
        );
        commit |= name.lost_focus();
    }
    ui.add_space(HINT_GAP);
    ui.show_label(text(SettingsMsg::SecretRuleCheck).small());
    if let Some(check) = check_list(ui, lang, id, row.check) {
        row.check = check;
        commit = true;
    }
    ui.show_label(text(check_hint(row.check)).weak().small());
    ui.add_space(HINT_GAP);
    ui.show_label(text(SettingsMsg::SecretRuleRegex).small());

    let original = builtin_secret_rule(&row.name)
        .filter(|_| row.builtin)
        .map(SecretRow::from_item)
        .filter(|original| original.differs(row));
    let reason = if row.is_blank() {
        None
    } else if taken {
        Some(Msg::Settings(SettingsMsg::SecretRuleNameTaken))
    } else {
        row.parse().err()
    };
    // The error and the reset button stay under the expression, in view.
    let line = ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
    let below = line * (f32::from(reason.is_some()) + f32::from(original.is_some()));
    let height = (ui.available_height() - below).max(3.0 * line);
    let rows = (height / ui.text_style_height(&TextStyle::Monospace)).floor() as usize;
    ScrollArea::vertical()
        .id_salt(("secret_rule_regex_area", id))
        .max_height(height)
        .auto_shrink(false)
        .show(ui, |ui| {
            let regex = ui.add(
                TextEdit::multiline(&mut row.regex)
                    .desired_width(f32::INFINITY)
                    .desired_rows(rows.max(1))
                    // An expression holds no line break: it only wraps.
                    .return_key(None)
                    .font(TextStyle::Monospace)
                    .id_salt(("secret_rule_regex", id))
                    .hint_text(UiText::user(REGEX_EXAMPLE.to_owned())),
            );
            if regex.changed() {
                row.regex.retain(|c| c != '\n' && c != '\r');
            }
            commit |= regex.lost_focus();
        });
    if let Some(reason) = reason {
        error_label(ui, i18n::text(lang, &reason));
    }
    if let Some(original) = original
        && ui.show_button(text(SettingsMsg::SecretRuleReset)).clicked()
    {
        row.regex = original.regex;
        row.check = original.check;
        row.enabled = original.enabled;
        commit = true;
    }
    commit
}

impl SecretRow {
    /// Whether a value of `other` is not the one of this row.
    fn differs(&self, other: &Self) -> bool {
        (&self.regex, self.check, self.enabled) != (&other.regex, other.check, other.enabled)
    }
}

/// What `check` masks, shown under the list.
fn check_hint(check: SecretCheck) -> SettingsMsg {
    match check {
        SecretCheck::Any => SettingsMsg::SecretCheckHintAny,
        SecretCheck::Digit => SettingsMsg::SecretCheckHintDigit,
        SecretCheck::Literal => SettingsMsg::SecretCheckHintLiteral,
        SecretCheck::LongLiteral => SettingsMsg::SecretCheckHintLongLiteral,
        SecretCheck::Assigned => SettingsMsg::SecretCheckHintAssigned,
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
