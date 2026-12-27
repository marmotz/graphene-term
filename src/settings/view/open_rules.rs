//! The open rules of the links section: `links.open`, one row per rule with its
//! extensions, command and mode, then the button adding one.

use egui::{ComboBox, Grid, TextEdit, Ui, Vec2};

use super::rows::{Rows, TableRow};
use super::{HINT_GAP, ROW_GAP, View, error_label, group, square_button};
use crate::config::{OpenMode, OpenRule};
use crate::i18n::{self, ChoiceMsg, Lang, Msg, SettingsGroup, SettingsMsg, UiText};
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::settings::model::{Change, SettingsModel, parse_open_rule};

/// Mark of the button removing a rule.
const REMOVE: &str = "\u{00d7}";
/// Space between the columns of the rules, in points.
const COLUMN_GAP: f32 = 12.0;
/// Width of the extensions fields, in points.
const EXTENSIONS_WIDTH: f32 = 130.0;
/// Width of the mode lists, in points.
const MODE_WIDTH: f32 = 180.0;
/// Smallest width of the command fields, in points.
const COMMAND_WIDTH: f32 = 160.0;
/// Examples shown in the empty fields.
const EXTENSIONS_EXAMPLE: &str = "png, jpg";
const COMMAND_EXAMPLE: &str = "gimp {file}";

pub(super) type OpenRulesUi = Rows<RuleRow>;

#[derive(Debug, Default)]
pub(super) struct RuleRow {
    extensions: String,
    command: String,
    mode: OpenMode,
}

impl TableRow for RuleRow {
    type Item = OpenRule;

    fn from_item(rule: &OpenRule) -> Self {
        Self {
            extensions: rule.extensions.join(", "),
            command: rule.command.clone(),
            mode: rule.mode,
        }
    }

    fn parse(&self) -> Result<OpenRule, Msg> {
        parse_open_rule(&self.extensions, &self.command, self.mode)
    }

    fn is_blank(&self) -> bool {
        self.extensions.trim().is_empty() && self.command.trim().is_empty()
    }

    fn write(model: &SettingsModel, rules: &[OpenRule]) -> Option<Change> {
        model.set_open_rules(rules)
    }
}

impl View {
    pub(super) fn open_rules(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        changes: &mut Vec<Change>,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        let table = &mut self.open_rules;
        table.sync(model.open_rules());
        self.marks.title(ui, lang, SettingsGroup::OpenRules);
        group(ui, None, |ui| {
            let hint = self
                .marks
                .text(label(Msg::Settings(SettingsMsg::OpenRulesHint)));
            self.marks.label(ui, hint.weak().small());
            ui.add_space(HINT_GAP);
            let mut commit = false;
            let mut removed = None;
            if table.rows.is_empty() {
                ui.show_label(label(Msg::Settings(SettingsMsg::OpenRulesEmpty)).weak());
                ui.add_space(ROW_GAP);
            } else {
                let height = ui.spacing().interact_size.y;
                // What the other columns, the remove button and the gaps leave.
                let command_width = (ui.available_width()
                    - EXTENSIONS_WIDTH
                    - MODE_WIDTH
                    - height
                    - 4.0 * COLUMN_GAP)
                    .max(COMMAND_WIDTH);
                Grid::new("settings_open_rules")
                    .num_columns(4)
                    .spacing([COLUMN_GAP, ROW_GAP])
                    .show(ui, |ui| {
                        for column in [
                            Msg::Settings(SettingsMsg::OpenRuleExtensions),
                            Msg::Settings(SettingsMsg::OpenRuleCommand),
                            Msg::Settings(SettingsMsg::OpenRuleMode),
                        ] {
                            let column = self.marks.text(label(column));
                            self.marks.label(ui, column.small());
                        }
                        ui.end_row();
                        for (index, row) in table.rows.iter_mut().enumerate() {
                            let id = row.id;
                            let size = Vec2::new(EXTENSIONS_WIDTH, height);
                            let extensions = ui.add_sized(
                                size,
                                TextEdit::singleline(&mut row.extensions)
                                    .id_salt(("open_rule_extensions", id))
                                    .hint_text(UiText::user(EXTENSIONS_EXAMPLE.to_owned())),
                            );
                            let command = ui.add_sized(
                                Vec2::new(command_width, height),
                                TextEdit::singleline(&mut row.command)
                                    .id_salt(("open_rule_command", id))
                                    .hint_text(UiText::user(COMMAND_EXAMPLE.to_owned())),
                            );
                            commit |= extensions.lost_focus() || command.lost_focus();
                            if let Some(mode) = mode_list(ui, lang, id, row.mode) {
                                row.mode = mode;
                                commit = true;
                            }
                            if square_button(ui, REMOVE)
                                .on_hover_text(label(Msg::Settings(SettingsMsg::OpenRuleRemove)))
                                .clicked()
                            {
                                removed = Some(index);
                            }
                            ui.end_row();
                            if !row.is_blank()
                                && let Err(reason) = row.parse()
                            {
                                ui.allocate_space(Vec2::ZERO);
                                error_label(ui, label(reason));
                                ui.end_row();
                            }
                        }
                    });
            }
            ui.add_space(HINT_GAP);
            if ui
                .show_button(label(Msg::Settings(SettingsMsg::OpenRuleAdd)))
                .clicked()
            {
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

/// A combo box of the modes; returns the one picked when it changed.
fn mode_list(ui: &mut Ui, lang: Lang, id: u64, current: OpenMode) -> Option<OpenMode> {
    let label = |mode: OpenMode| {
        i18n::text(
            lang,
            &Msg::Settings(SettingsMsg::Choice(ChoiceMsg::OpenMode(mode))),
        )
    };
    let mut picked = current;
    ComboBox::from_id_salt(("open_rule_mode", id))
        .width(MODE_WIDTH)
        .selected_text(label(current))
        .show_ui(ui, |ui| {
            for (_, mode) in OpenMode::VALUES {
                if ui.show_selectable(mode == picked, label(mode)).clicked() {
                    picked = mode;
                }
            }
        });
    (picked != current).then_some(picked)
}

#[cfg(test)]
mod tests;
