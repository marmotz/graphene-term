//! Which provider it is: its name, its type, where it is found, and how what would be
//! sent to it is previewed.

use egui::Ui;

use super::{Sheet, combo, field};
use crate::config::{AiPreview, AiProviderType};
use crate::i18n::{AiText, ChoiceMsg, UiText};
use crate::renderer::egui_layer::text::Texts;
use crate::settings::assistant::{Form, Problem};

/// The rows of the name, of the type, and of the command or the address.
pub(super) fn rows(ui: &mut Ui, sheet: &Sheet<'_>, form: &mut Form) {
    sheet.row(ui, AiText::Name, AiText::NameHint, |ui| {
        if sheet.new {
            ui.add(field(&mut form.name));
            sheet.show_problems(ui, &form.name, |problem| {
                matches!(problem, Problem::Name(_) | Problem::NameTaken)
            });
        } else {
            ui.show_label(UiText::user(form.name.as_str()));
        }
    });
    sheet.row(ui, AiText::Type, AiText::TypeHint, |ui| {
        combo(
            ui,
            sheet.lang,
            "settings_ai_type",
            &mut form.kind,
            &AiProviderType::VALUES,
            ChoiceMsg::AiProviderType,
        );
    });
    if form.kind.is_cli() {
        sheet.row(ui, AiText::Command, AiText::CommandHint, |ui| {
            ui.add(field(&mut form.command));
        });
    } else {
        sheet.row(ui, AiText::Address, AiText::AddressHint, |ui| {
            ui.add(field(&mut form.base_url));
            sheet.show_problems(ui, &form.base_url, |problem| {
                matches!(problem, Problem::Address(_))
            });
        });
    }
}

/// The row of the preview, which ends the form.
pub(super) fn preview_row(ui: &mut Ui, sheet: &Sheet<'_>, form: &mut Form) {
    sheet.row(ui, AiText::Preview, AiText::PreviewHint, |ui| {
        combo(
            ui,
            sheet.lang,
            "settings_ai_preview",
            &mut form.preview,
            &AiPreview::VALUES,
            ChoiceMsg::AiPreview,
        );
    });
}
