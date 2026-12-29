//! The model used and the models offered in the panel, and the list the server gives to
//! choose them from.

use egui::{ScrollArea, TextEdit, Ui};

use super::{FIELD_WIDTH, Sheet, error_label, field, label, problem_text};
use crate::assistant::provider::{Cancel, Failure};
use crate::config::{AiModel, AiProviderType};
use crate::i18n::{self, AiText, AssistantMsg, Lang, Msg, UiText};
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::settings::assistant::{Form, Problem};
use crate::settings::view::marks::Marks;

/// Height of the list of models before it scrolls, in points.
const MODELS_HEIGHT: f32 = 160.0;

/// Where the list of the models of the provider shown stands.
#[derive(Debug, Default)]
pub(super) enum Models {
    #[default]
    Idle,
    Running(u64, Cancel),
    Done(Result<Vec<String>, Failure>),
}

/// What the rows need of the list of models.
pub(super) struct Listing<'a> {
    pub(super) models: &'a mut Models,
    pub(super) filter: &'a mut String,
    /// Whether the list was asked from the offered models, and not from the model.
    pub(super) offering: bool,
    /// Whether the form says enough to ask the server.
    pub(super) loadable: bool,
}

/// The rows of the model and of the offered models. Returns, when the list was asked
/// for, whether it is for the offered models.
pub(super) fn rows(
    ui: &mut Ui,
    sheet: &Sheet<'_>,
    form: &mut Form,
    listing: &mut Listing<'_>,
) -> Option<bool> {
    let mut load = None;
    model_row(ui, sheet, form, listing, &mut load);
    offered_row(ui, sheet, form, listing, &mut load);
    load
}

fn model_row(
    ui: &mut Ui,
    sheet: &Sheet<'_>,
    form: &mut Form,
    listing: &mut Listing<'_>,
    load: &mut Option<bool>,
) {
    let lang = sheet.lang;
    let hint = match form.kind {
        AiProviderType::ClaudeCode => AiText::ModelHintClaude,
        AiProviderType::Codex => AiText::ModelHintCodex,
        AiProviderType::OpenAi | AiProviderType::Anthropic => AiText::ModelHint,
    };
    sheet.row(ui, AiText::Model, hint, |ui| {
        ui.horizontal(|ui| {
            ui.add(field(&mut form.model));
            if !form.kind.is_cli() {
                load_button(ui, lang, listing, false, load);
            }
        });
        sheet.show_problems(ui, &form.model, |problem| *problem == Problem::Model);
        if !form.kind.is_cli() && !listing.offering {
            model_list(
                ui,
                lang,
                listing.models,
                listing.filter,
                Pick::Model(&mut form.model),
            );
        }
    });
}

fn offered_row(
    ui: &mut Ui,
    sheet: &Sheet<'_>,
    form: &mut Form,
    listing: &mut Listing<'_>,
    load: &mut Option<bool>,
) {
    let lang = sheet.lang;
    sheet.row(ui, AiText::Offered, AiText::OfferedHint, |ui| {
        model_lines(ui, lang, sheet.marks, &mut form.models);
        ui.horizontal(|ui| {
            if ui.show_button(label(lang, AiText::OfferedAdd)).clicked() {
                form.models.push(AiModel::default());
            }
            if !form.kind.is_cli() {
                load_button(ui, lang, listing, true, load);
            }
        });
        if sheet.problems.contains(&Problem::ModelTwice) {
            error_label(ui, problem_text(lang, &Problem::ModelTwice));
        }
        if !form.kind.is_cli() && listing.offering {
            model_list(
                ui,
                lang,
                listing.models,
                listing.filter,
                Pick::Offered(&mut form.models),
            );
        }
    });
}

/// The button asking the server for its models, disabled while a list is asked.
fn load_button(
    ui: &mut Ui,
    lang: Lang,
    listing: &Listing<'_>,
    offering: bool,
    load: &mut Option<bool>,
) {
    let idle = !matches!(listing.models, Models::Running(..));
    ui.add_enabled_ui(listing.loadable && idle, |ui| {
        if ui.show_button(label(lang, AiText::ModelsLoad)).clicked() {
            *load = Some(offering);
        }
    });
}

/// Cancels the list of models being asked, and forgets the one shown.
pub(super) fn forget(models: &mut Models, filter: &mut String) {
    if let Models::Running(_, cancel) = std::mem::take(models) {
        cancel.cancel();
    }
    filter.clear();
}

/// One line per offered model, its name and whether it reads images, then the button
/// adding one.
fn model_lines(ui: &mut Ui, lang: Lang, marks: &Marks, models: &mut Vec<AiModel>) {
    let mut removed = None;
    for (index, model) in models.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            let name = TextEdit::singleline(&mut model.name)
                .hint_text(label(lang, AiText::HeaderName))
                .desired_width(FIELD_WIDTH * 0.8);
            ui.add(name);
            let images = marks.text(label(lang, AiText::OfferedImages));
            marks.checkbox(ui, &mut model.images, images);
            if ui.show_button(label(lang, AiText::HeaderRemove)).clicked() {
                removed = Some(index);
            }
        });
    }
    if let Some(index) = removed {
        models.remove(index);
    }
}

/// What the list of models is shown for.
enum Pick<'a> {
    /// Choosing a name fills the field and closes the list.
    Model(&'a mut String),
    /// Ticking a name offers it in the panel, and the list stays.
    Offered(&'a mut Vec<AiModel>),
}

/// Under the button that asked for them: the wait for the list of models, why there is
/// none, or the list, narrowed by its filter.
fn model_list(
    ui: &mut Ui,
    lang: Lang,
    models: &mut Models,
    filter: &mut String,
    mut pick: Pick<'_>,
) {
    let names = match models {
        Models::Idle => return,
        Models::Running(..) => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.show_label(label(lang, AiText::ModelsLoading).weak());
            });
            return;
        }
        Models::Done(Err(failure)) => {
            error_label(
                ui,
                i18n::text(lang, &Msg::Assistant(AssistantMsg::Error(failure.clone()))),
            );
            return;
        }
        Models::Done(Ok(names)) => names,
    };
    if names.is_empty() {
        ui.show_label(label(lang, AiText::ModelsEmpty).weak());
        return;
    }
    ui.add(field(filter).hint_text(label(lang, AiText::ModelsFilter)));
    let wanted = filter.trim().to_lowercase();
    let mut chosen = false;
    let mut matching = names
        .iter()
        .filter(|name| name.to_lowercase().contains(&wanted))
        .peekable();
    if matching.peek().is_none() {
        ui.show_label(label(lang, AiText::ModelsNoMatch).weak());
        return;
    }
    ScrollArea::vertical()
        .id_salt("settings_ai_models")
        .max_height(MODELS_HEIGHT)
        .show(ui, |ui| {
            for name in matching {
                let text = UiText::user(name.as_str());
                match &mut pick {
                    Pick::Model(model) => {
                        if ui.show_selectable(name == *model, text).clicked() {
                            model.clone_from(name);
                            chosen = true;
                        }
                    }
                    Pick::Offered(offered) => {
                        let at = offered.iter().position(|line| line.name.trim() == name);
                        let mut ticked = at.is_some();
                        if ui.checkbox(&mut ticked, text).changed() {
                            match at {
                                Some(index) => {
                                    offered.remove(index);
                                }
                                None => offered.push(AiModel {
                                    name: name.clone(),
                                    images: false,
                                }),
                            }
                        }
                    }
                }
            }
        });
    if chosen {
        *models = Models::Idle;
        filter.clear();
    }
}
