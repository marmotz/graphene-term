//! The patterns of the hints section: `hints.patterns`, one row per pattern with its
//! name and its regex, then the button adding one.

use egui::{Grid, TextEdit, Ui, Vec2};

use super::rows::{Rows, TableRow};
use super::{HINT_GAP, ROW_GAP, View, error_label, group, square_button};
use crate::config::HintPattern;
use crate::i18n::{self, Lang, Msg, SettingsGroup, SettingsMsg, UiText};
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::settings::model::{Change, SettingsModel, parse_hint_pattern};

/// Mark of the button removing a pattern.
const REMOVE: &str = "\u{00d7}";
/// Space between the columns of the patterns, in points.
const COLUMN_GAP: f32 = 12.0;
/// Width of the name fields, in points.
const NAME_WIDTH: f32 = 160.0;
/// Smallest width of the regex fields, in points.
const REGEX_WIDTH: f32 = 200.0;
/// Examples shown in the empty fields.
const NAME_EXAMPLE: &str = "ticket";
const REGEX_EXAMPLE: &str = "[A-Z]+-[0-9]+";

pub(super) type HintPatternsUi = Rows<PatternRow>;

#[derive(Debug, Default)]
pub(super) struct PatternRow {
    name: String,
    regex: String,
}

impl TableRow for PatternRow {
    type Item = HintPattern;

    fn from_item(pattern: &HintPattern) -> Self {
        Self {
            name: pattern.name.clone(),
            regex: pattern.regex.clone(),
        }
    }

    fn parse(&self) -> Result<HintPattern, Msg> {
        parse_hint_pattern(&self.name, &self.regex)
    }

    fn is_blank(&self) -> bool {
        self.name.trim().is_empty() && self.regex.is_empty()
    }

    fn write(model: &SettingsModel, patterns: &[HintPattern]) -> Option<Change> {
        model.set_hint_patterns(patterns)
    }
}

impl View {
    pub(super) fn hint_patterns(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        changes: &mut Vec<Change>,
    ) {
        let label = |msg: Msg| i18n::text(lang, &msg);
        let table = &mut self.hint_patterns;
        table.sync(model.hint_patterns());
        self.marks.title(ui, lang, SettingsGroup::HintPatterns);
        group(ui, None, |ui| {
            let hint = self
                .marks
                .text(label(Msg::Settings(SettingsMsg::HintPatternsHint)));
            self.marks.label(ui, hint.weak().small());
            ui.add_space(HINT_GAP);
            let mut commit = false;
            let mut removed = None;
            if table.rows.is_empty() {
                ui.show_label(label(Msg::Settings(SettingsMsg::HintPatternsEmpty)).weak());
                ui.add_space(ROW_GAP);
            } else {
                let height = ui.spacing().interact_size.y;
                // What the name column, the remove button and the gaps leave.
                let regex_width = (ui.available_width() - NAME_WIDTH - height - 3.0 * COLUMN_GAP)
                    .max(REGEX_WIDTH);
                Grid::new("settings_hint_patterns")
                    .num_columns(3)
                    .spacing([COLUMN_GAP, ROW_GAP])
                    .show(ui, |ui| {
                        for column in [
                            Msg::Settings(SettingsMsg::HintPatternName),
                            Msg::Settings(SettingsMsg::HintPatternRegex),
                        ] {
                            let column = self.marks.text(label(column));
                            self.marks.label(ui, column.small());
                        }
                        ui.end_row();
                        for (index, row) in table.rows.iter_mut().enumerate() {
                            let id = row.id;
                            let name = ui.add_sized(
                                Vec2::new(NAME_WIDTH, height),
                                TextEdit::singleline(&mut row.name)
                                    .id_salt(("hint_pattern_name", id))
                                    .hint_text(UiText::user(NAME_EXAMPLE.to_owned())),
                            );
                            let regex = ui.add_sized(
                                Vec2::new(regex_width, height),
                                TextEdit::singleline(&mut row.regex)
                                    .id_salt(("hint_pattern_regex", id))
                                    .hint_text(UiText::user(REGEX_EXAMPLE.to_owned())),
                            );
                            commit |= name.lost_focus() || regex.lost_focus();
                            if square_button(ui, REMOVE)
                                .on_hover_text(label(Msg::Settings(SettingsMsg::HintPatternRemove)))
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
                .show_button(label(Msg::Settings(SettingsMsg::HintPatternAdd)))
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

#[cfg(test)]
mod tests;
