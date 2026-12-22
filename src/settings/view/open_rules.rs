//! The open rules of the links section: `links.open`, one row per rule with its
//! extensions, command and mode, then the button adding one.

use egui::{ComboBox, Grid, TextEdit, Ui, Vec2};

use super::{HINT_GAP, ROW_GAP, View, error_label, group, square_button};
use crate::config::{OpenMode, OpenRule};
use crate::i18n::{self, ChoiceMsg, Lang, Msg, SettingsGroup, UiText};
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

/// The rows of the table, which hold a rule being typed until it can be written.
#[derive(Debug, Default)]
pub(super) struct OpenRulesUi {
    rows: Vec<Row>,
    /// The rules of the file the rows were last matched with.
    seen: Option<Vec<OpenRule>>,
    /// The rules last asked to be written: their reload keeps the rows as typed.
    pending: Option<Vec<OpenRule>>,
    next_id: u64,
}

#[derive(Debug)]
struct Row {
    id: u64,
    extensions: String,
    command: String,
    mode: OpenMode,
    /// The last valid rule of the row, the one in the file; `None` for a row never
    /// written.
    saved: Option<OpenRule>,
}

impl Row {
    fn parse(&self) -> Result<OpenRule, Msg> {
        parse_open_rule(&self.extensions, &self.command, self.mode)
    }

    fn is_blank(&self) -> bool {
        self.extensions.trim().is_empty() && self.command.trim().is_empty()
    }
}

impl OpenRulesUi {
    /// Matches the rows with `rules`, the ones of the file: an outside change rebuilds
    /// them, keeping those never written.
    fn sync(&mut self, rules: &[OpenRule]) {
        if self.seen.as_deref() == Some(rules) {
            return;
        }
        if self.pending.take().as_deref() != Some(rules) {
            let unsaved: Vec<Row> = self
                .rows
                .drain(..)
                .filter(|row| row.saved.is_none())
                .collect();
            for rule in rules {
                let row = Row {
                    id: self.next_id,
                    extensions: rule.extensions.join(", "),
                    command: rule.command.clone(),
                    mode: rule.mode,
                    saved: Some(rule.clone()),
                };
                self.next_id += 1;
                self.rows.push(row);
            }
            self.rows.extend(unsaved);
        }
        self.seen = Some(rules.to_vec());
    }

    fn add(&mut self) {
        self.rows.push(Row {
            id: self.next_id,
            extensions: String::new(),
            command: String::new(),
            mode: OpenMode::default(),
            saved: None,
        });
        self.next_id += 1;
    }

    /// The change writing the rows: a row that cannot be written keeps its rule of the
    /// file, or is left out when it has none.
    fn commit(&mut self, model: &SettingsModel) -> Option<Change> {
        for row in &mut self.rows {
            if let Ok(rule) = row.parse() {
                row.saved = Some(rule);
            }
        }
        let rules: Vec<OpenRule> = self.rows.iter().filter_map(|r| r.saved.clone()).collect();
        let change = model.set_open_rules(&rules)?;
        self.pending = Some(rules);
        Some(change)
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
        let title = label(Msg::SettingsGroup(SettingsGroup::OpenRules));
        group(ui, Some(title), |ui| {
            ui.show_label(label(Msg::OpenRulesHint).weak().small());
            ui.add_space(HINT_GAP);
            let mut commit = false;
            let mut removed = None;
            if table.rows.is_empty() {
                ui.show_label(label(Msg::OpenRulesEmpty).weak());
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
                        ui.show_label(label(Msg::OpenRuleExtensions).small());
                        ui.show_label(label(Msg::OpenRuleCommand).small());
                        ui.show_label(label(Msg::OpenRuleMode).small());
                        ui.end_row();
                        for (index, row) in table.rows.iter_mut().enumerate() {
                            let size = Vec2::new(EXTENSIONS_WIDTH, height);
                            let extensions = ui.add_sized(
                                size,
                                TextEdit::singleline(&mut row.extensions)
                                    .id_salt(("open_rule_extensions", row.id))
                                    .hint_text(UiText::user(EXTENSIONS_EXAMPLE.to_owned())),
                            );
                            let command = ui.add_sized(
                                Vec2::new(command_width, height),
                                TextEdit::singleline(&mut row.command)
                                    .id_salt(("open_rule_command", row.id))
                                    .hint_text(UiText::user(COMMAND_EXAMPLE.to_owned())),
                            );
                            commit |= extensions.lost_focus() || command.lost_focus();
                            if let Some(mode) = mode_list(ui, lang, row.id, row.mode) {
                                row.mode = mode;
                                commit = true;
                            }
                            if square_button(ui, REMOVE)
                                .on_hover_text(label(Msg::OpenRuleRemove))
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
            if ui.show_button(label(Msg::OpenRuleAdd)).clicked() {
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
    let label = |mode: OpenMode| i18n::text(lang, &Msg::Choice(ChoiceMsg::OpenMode(mode)));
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
mod tests {
    use std::path::Path;

    use super::*;
    use crate::config::Config;
    use crate::settings::model::{LoadErrors, Value};
    use crate::theme::appearance::Appearance;

    fn model(text: &str) -> SettingsModel {
        let (config, errors) = Config::parse(text, &Config::default(), Path::new("config.toml"));
        let errors = LoadErrors {
            config: errors,
            ..LoadErrors::default()
        };
        SettingsModel::new(&config, &errors, None, Appearance::Dark)
    }

    const ONE: &str = "[links]\nopen = [{ extensions = [\"md\"], command = \"nvim {file}\" }]\n";

    fn rule(extension: &str, command: &str) -> OpenRule {
        OpenRule {
            extensions: vec![extension.to_owned()],
            command: command.to_owned(),
            mode: OpenMode::Auto,
        }
    }

    fn written(change: Option<Change>) -> Vec<OpenRule> {
        match change {
            Some(Change::Set(path, Value::Rules(rules))) => {
                assert_eq!(path, ["links", "open"]);
                rules
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_new_row_is_written_once_complete() {
        let model = model(ONE);
        let mut table = OpenRulesUi::default();
        table.sync(model.open_rules());
        table.add();
        assert_eq!(table.commit(&model), None);
        table.rows[1].extensions = ".png, jpg".to_owned();
        assert_eq!(table.commit(&model), None);
        table.rows[1].command = "gimp {file}".to_owned();
        let rules = written(table.commit(&model));
        assert_eq!(rules[0], rule("md", "nvim {file}"));
        assert_eq!(rules[1].extensions, ["png", "jpg"]);
    }

    #[test]
    fn a_rule_edited_into_an_incomplete_one_stays_in_the_file() {
        let model = model(ONE);
        let mut table = OpenRulesUi::default();
        table.sync(model.open_rules());
        table.rows[0].command.clear();
        assert_eq!(table.commit(&model), None);
        table.rows[0].command = "vim 'x".to_owned();
        assert_eq!(table.commit(&model), None);
        assert_eq!(table.rows[0].parse(), Err(Msg::OpenRuleOpenQuote));
        table.rows[0].command = "vim {file}".to_owned();
        assert_eq!(written(table.commit(&model)), [rule("md", "vim {file}")]);
    }

    #[test]
    fn changing_the_mode_and_removing_a_row_write_the_list() {
        let model = model(ONE);
        let mut table = OpenRulesUi::default();
        table.sync(model.open_rules());
        table.rows[0].mode = OpenMode::Pane;
        assert_eq!(written(table.commit(&model))[0].mode, OpenMode::Pane);
        table.rows.remove(0);
        assert_eq!(
            table.commit(&model),
            Some(Change::Remove(vec!["links".to_owned(), "open".to_owned()]))
        );
    }

    #[test]
    fn its_own_write_keeps_the_rows_and_an_outside_change_rebuilds_them() {
        let before = model(ONE);
        let mut table = OpenRulesUi::default();
        table.sync(before.open_rules());
        table.add();
        table.rows[0].extensions = "md , ".to_owned();
        table.rows[0].command = "vim {file}".to_owned();
        let rules = written(table.commit(&before));
        table.sync(&rules);
        assert_eq!(table.rows[0].extensions, "md , ");
        assert_eq!(table.rows.len(), 2);

        table.sync(&[rule("rs", "hx {file}")]);
        let shown: Vec<&str> = table.rows.iter().map(|r| r.extensions.as_str()).collect();
        assert_eq!(shown, ["rs", ""]);
    }
}
