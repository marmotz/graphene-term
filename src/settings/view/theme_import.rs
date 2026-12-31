//! The theme import of the theme editor: the button choosing a file, then the name,
//! the warnings and the confirmation of the imported theme, which nothing writes before
//! `Save`.

use egui::{Button, TextEdit, Ui};

use super::{Edits, FIELD_WIDTH, GROUP_GAP, View, error_label, group, warn_label};
use crate::i18n::{self, Lang, Msg, SettingsMsg, TerminalMsg, UiText};
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::settings::model::SettingsModel;
use crate::theme::NameError;
use crate::theme::edit::Conflict;
use crate::theme::import::{ImportError, Warning};

/// Warnings listed one by one; the others are only counted.
const LISTED_WARNINGS: usize = 4;

/// Characters of a file content quoted in a warning.
const QUOTED_CHARS: usize = 40;

/// What the theme editor asks about an imported theme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportRequest {
    /// Opens the file dialog.
    Choose,
    /// Writes the imported theme under `name`, over the user theme of this name with
    /// `replace`.
    Save { name: String, replace: bool },
    /// Drops the imported theme.
    Cancel,
}

/// Why the imported theme was not saved under the typed name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    Name(NameError),
    Taken(Conflict),
}

/// The state of the import in the theme editor.
#[derive(Debug, Default)]
pub struct ImportUi {
    /// Whether the file dialog is open.
    pub(super) choosing: bool,
    /// The name the imported theme is to be saved under.
    pub(super) name: String,
    pub(super) refusal: Option<Refusal>,
    /// Why the chosen file could not be imported.
    pub(super) failure: Option<SettingsMsg>,
}

impl ImportUi {
    /// Drops the question whether to replace a theme; returns whether it was asked.
    pub(super) fn escape(&mut self) -> bool {
        let asked = self.refusal == Some(Refusal::Taken(Conflict::User));
        if asked {
            self.refusal = None;
        }
        asked
    }
}

impl View {
    /// The file dialog answered.
    pub fn file_dialog_closed(&mut self) {
        self.import.choosing = false;
    }

    /// Shows the theme just imported, named `name` by its file.
    pub fn start_import(&mut self, name: String) {
        self.end_import();
        self.naming = None;
        self.confirm_delete = false;
        self.import.name = name;
    }

    /// Forgets the imported theme, saved or dropped, and what was being typed or picked
    /// on it.
    pub fn end_import(&mut self) {
        self.hex = None;
        self.picking = None;
        self.import = ImportUi::default();
    }

    pub fn import_failed(&mut self, error: &ImportError) {
        self.import.failure = Some(match error {
            ImportError::Read(error) => SettingsMsg::ThemeImportReadError {
                error: error.to_string(),
            },
            ImportError::TooLarge => SettingsMsg::ThemeImportTooLarge,
            ImportError::Syntax(error) => SettingsMsg::ThemeImportSyntaxError {
                error: error.clone(),
            },
            ImportError::NoColors => SettingsMsg::ThemeImportNoColors,
        });
    }

    pub fn import_refused(&mut self, refusal: Refusal) {
        self.import.refusal = Some(refusal);
    }

    /// The section importing a theme, between the theme fields and the editor: its
    /// heading, what it is for, and a box with the button and why a file was refused.
    pub(super) fn theme_import_section(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        edits: &mut Edits,
    ) {
        let label = |msg: SettingsMsg| i18n::text(lang, &Msg::Settings(msg));
        ui.add_space(24.0 - GROUP_GAP);
        self.marks
            .heading(ui, self.marks.text(label(SettingsMsg::ThemeImport)));
        ui.separator();
        self.marks
            .label(ui, self.marks.text(label(SettingsMsg::ThemeImportIntro)));
        ui.add_space(8.0);
        group(ui, None, |ui| {
            self.import_button(ui, lang, model, edits);
            self.import_failure_row(ui, lang);
        });
    }

    /// The button importing a theme file, disabled while its dialog is open and while
    /// an imported theme is not saved yet.
    fn import_button(&mut self, ui: &mut Ui, lang: Lang, model: &SettingsModel, edits: &mut Edits) {
        let text = i18n::text(lang, &Msg::Settings(SettingsMsg::ImportTheme));
        if ui
            .add_enabled(
                !self.import.choosing && model.draft().is_none(),
                Button::new(text),
            )
            .clicked()
        {
            self.import.choosing = true;
            self.import.failure = None;
            edits.theme_import = Some(ImportRequest::Choose);
        }
    }

    /// Why the last chosen file could not be imported.
    fn import_failure_row(&self, ui: &mut Ui, lang: Lang) {
        if let Some(failure) = &self.import.failure {
            ui.add_space(6.0);
            error_label(ui, i18n::text(lang, &Msg::Settings(failure.clone())));
        }
    }

    /// The rows of an imported theme not saved yet: what it is, its name with `Save` and
    /// `Cancel`, why the name is refused, and what the file held that was left out.
    pub(super) fn draft_rows(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        edits: &mut Edits,
    ) {
        let Some(draft) = model.draft() else {
            return;
        };
        let label = |msg: SettingsMsg| i18n::text(lang, &Msg::Settings(msg));
        ui.add_space(6.0);
        ui.show_label(label(SettingsMsg::ThemeImportPreview).weak());
        ui.add_space(4.0);
        let (mut save, mut replace, mut cancel) = (false, false, false);
        ui.horizontal(|ui| {
            ui.show_label(label(SettingsMsg::ThemeImportName));
            let response =
                ui.add(TextEdit::singleline(&mut self.import.name).desired_width(FIELD_WIDTH));
            if response.changed() {
                self.import.refusal = None;
            }
            save = response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            let button = Button::new(label(SettingsMsg::ThemeImportSave))
                .fill(ui.visuals().selection.bg_fill);
            save |= ui.add(button).clicked();
            cancel = ui
                .show_button(i18n::text(lang, &Msg::Terminal(TerminalMsg::Cancel)))
                .clicked();
        });
        let name = self.import.name.trim().to_owned();
        match self.import.refusal {
            Some(Refusal::Name(error)) => {
                error_label(ui, label(SettingsMsg::ThemeNameError(error)));
            }
            Some(Refusal::Taken(Conflict::BuiltIn)) => {
                error_label(
                    ui,
                    label(SettingsMsg::ThemeImportBuiltIn { name: name.clone() }),
                );
            }
            Some(Refusal::Taken(Conflict::User)) => {
                warn_label(
                    ui,
                    label(SettingsMsg::ThemeImportTaken { name: name.clone() }),
                );
                replace = ui
                    .show_button(label(SettingsMsg::ThemeImportReplace))
                    .clicked();
            }
            None => {}
        }
        warnings(ui, lang, &draft.warnings);
        if cancel {
            edits.theme_import = Some(ImportRequest::Cancel);
        } else if save || replace {
            edits.theme_import = Some(ImportRequest::Save { name, replace });
        }
    }
}

/// What the imported file held that was left out.
fn warnings(ui: &mut Ui, lang: Lang, warnings: &[Warning]) {
    if warnings.is_empty() {
        return;
    }
    ui.add_space(6.0);
    for warning in warnings.iter().take(LISTED_WARNINGS) {
        let message = match warning {
            Warning::UnsupportedColor { key, value } => SettingsMsg::ThemeImportUnsupportedColor {
                key: quoted(key),
                value: quoted(value),
            },
            Warning::IncludeIgnored(file) => SettingsMsg::ThemeImportInclude { file: quoted(file) },
        };
        warn_label(ui, i18n::text(lang, &Msg::Settings(message)));
    }
    let count = warnings.len().saturating_sub(LISTED_WARNINGS);
    if count > 0 {
        let more = SettingsMsg::ThemeImportMoreWarnings { count };
        let text: UiText = i18n::text(lang, &Msg::Settings(more));
        warn_label(ui, text);
    }
}

/// `text` cut to a length a warning can hold.
fn quoted(text: &str) -> String {
    match text.char_indices().nth(QUOTED_CHARS) {
        Some((end, _)) => format!("{}\u{2026}", text.get(..end).unwrap_or(text)),
        None => text.to_owned(),
    }
}

#[cfg(test)]
mod tests;
