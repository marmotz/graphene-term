//! The providers of the assistant section: the list of `[ai.providers]`, then the form of
//! the one being edited, with its key and its test.

use egui::{ComboBox, Grid, TextEdit, Ui};

use super::marks::Marks;
use super::{FIELD_WIDTH, HINT_GAP, ROW_GAP, View, error_label, group, warn_label};
use crate::assistant::provider::Cancel;
use crate::config::{AiPreview, AiProvider};
use crate::i18n::{
    self, AiText, ChoiceMsg, ConfigMsg, ErrorMsg, Lang, Msg, SettingsGroup, SettingsMsg, UiText,
    ValueError,
};
use crate::platform::keychain::KeychainError;
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::settings::assistant::{
    AssistantOp, Form, KeyDone, KeyInput, Problem, Reply, request_id,
};
use crate::settings::model::SettingsModel;
use connection_test::Test;
use models::Models;

mod connection_test;
mod identity;
mod key;
mod models;

/// Space between the columns of the form, in points.
const COLUMN_GAP: f32 = 16.0;

/// The provider being edited.
#[derive(Debug, Default)]
pub(super) struct AssistantUi {
    form: Option<Form>,
    key: KeyInput,
    /// Changes the identity of the key field, so that egui forgets what was typed in it.
    generation: u64,
    confirm_delete: bool,
    /// What the last change of the key did.
    key_status: Option<Result<KeyDone, KeychainError>>,
    test: Test,
    models: Models,
    /// Whether the list was asked from the offered models, and not from the model.
    offering: bool,
    /// What is typed to narrow the list of models.
    filter: String,
}

impl Drop for AssistantUi {
    fn drop(&mut self) {
        self.stop_test();
        self.drop_models();
    }
}

impl AssistantUi {
    /// Forgets the list of models, and the one being asked.
    fn drop_models(&mut self) {
        models::forget(&mut self.models, &mut self.filter);
    }

    fn clear_key(&mut self) {
        self.key = KeyInput::default();
        self.generation += 1;
    }

    /// Shows `form`, leaving behind what belonged to the previous one.
    fn open(&mut self, form: Option<Form>) {
        self.stop_test();
        self.drop_models();
        self.clear_key();
        self.confirm_delete = false;
        self.key_status = None;
        self.form = form;
    }

    /// Keeps the form in step with the file: a provider changed there is shown again
    /// unless it is being edited, a removed one is closed, and with none open the default
    /// one is.
    fn follow(&mut self, model: &SettingsModel) {
        let ai = &model.config().ai;
        if let Some(form) = &mut self.form
            && let Some((name, shown)) = &form.original
        {
            match ai.providers.get(name) {
                None => self.open(None),
                Some(provider) if provider != shown => {
                    if form.modified() {
                        form.original = Some((name.clone(), provider.clone()));
                    } else {
                        let new = Form::of(name, provider);
                        self.open(Some(new));
                    }
                }
                Some(_) => {}
            }
        }
        if self.form.is_none() {
            let first = ai.default_provider(None).or_else(|| {
                let first = ai.providers.first_key_value();
                first.map(|(name, provider)| (name.as_str(), provider))
            });
            if let Some((name, provider)) = first {
                self.open(Some(Form::of(name, provider)));
            }
        }
    }
}

impl View {
    /// The provider `name` was written: its form now shows the file.
    pub(in crate::settings) fn provider_saved(&mut self, name: &str, provider: &AiProvider) {
        let ui = &mut self.assistant;
        if ui.form.as_ref().is_some_and(|form| form.name() == name) {
            ui.form = Some(Form::of(name, provider));
            ui.clear_key();
            ui.key_status = None;
        }
    }

    /// The token of the test `id`, `None` once it is no longer waited for.
    pub(in crate::settings) fn test_cancel(&self, id: u64) -> Option<Cancel> {
        match &self.assistant.test {
            Test::Running(running, cancel) if *running == id => Some(cancel.clone()),
            _ => None,
        }
    }

    /// The token of the list of models `id`, `None` once it is no longer waited for.
    pub(in crate::settings) fn models_cancel(&self, id: u64) -> Option<Cancel> {
        match &self.assistant.models {
            Models::Running(running, cancel) if *running == id => Some(cancel.clone()),
            _ => None,
        }
    }

    #[cfg(test)]
    pub(in crate::settings) fn start_models_for_tests(&mut self) -> (u64, Cancel) {
        let (id, cancel) = (request_id(), Cancel::default());
        self.assistant.models = Models::Running(id, cancel.clone());
        (id, cancel)
    }

    #[cfg(test)]
    pub(in crate::settings) fn start_test_for_tests(&mut self) -> Cancel {
        let cancel = Cancel::default();
        self.assistant.test = Test::Running(request_id(), cancel.clone());
        cancel
    }

    /// Takes what a thread of the section replied; a reply for another provider or an
    /// older test is dropped.
    pub(in crate::settings) fn assistant_reply(&mut self, reply: Reply) {
        let ui = &mut self.assistant;
        match reply {
            Reply::Key { name, result } => {
                if ui.form.as_ref().is_some_and(|form| form.name() == name) {
                    ui.key_status = Some(result);
                }
            }
            Reply::Models { id, result } => {
                if matches!(ui.models, Models::Running(running, _) if running == id) {
                    ui.models = Models::Done(result);
                }
            }
            Reply::Test { id, result } => {
                if matches!(ui.test, Test::Running(running, _) if running == id) {
                    ui.test = Test::Done(result);
                }
            }
            // The theme editor's, taken by the settings window.
            Reply::ThemeFile(_) => {}
        }
    }

    pub(super) fn assistant_providers(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        ops: &mut Vec<AssistantOp>,
    ) {
        self.assistant.follow(model);
        self.marks.title(ui, lang, SettingsGroup::Providers);
        group(ui, None, |ui| {
            let hint = self.marks.text(label(lang, AiText::ProvidersHint));
            self.marks.label(ui, hint.weak().small());
            ui.add_space(ROW_GAP);
            let providers = &model.config().ai.providers;
            if providers.is_empty() {
                ui.show_label(label(lang, AiText::NoProviders).weak());
                ui.add_space(ROW_GAP);
            }
            let mut opened = None;
            ui.horizontal_wrapped(|ui| {
                let form = self.assistant.form.as_ref();
                let shown = form.and_then(|form| form.original.as_ref());
                for (name, provider) in providers {
                    let selected = shown.is_some_and(|(shown, _)| shown == name);
                    let text = self.marks.text(UiText::user(name.as_str()));
                    if self.marks.selectable(ui, selected, text).clicked() && !selected {
                        opened = Some(Form::of(name, provider));
                    }
                }
                ui.add_space(COLUMN_GAP);
                let new = self.marks.text(label(lang, AiText::NewProvider));
                if ui.show_button(new).clicked() {
                    opened = Some(Form::new());
                }
            });
            if let Some(form) = opened {
                self.assistant.open(Some(form));
            }
            if self.assistant.form.is_some() {
                ui.separator();
                self.provider_form(ui, lang, model, ops);
            }
        });
    }

    fn provider_form(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        ops: &mut Vec<AssistantOp>,
    ) {
        let state = &mut self.assistant;
        let Some(form) = state.form.as_mut() else {
            return;
        };
        let before = (form.clone(), state.key.clone());
        let providers = &model.config().ai.providers;
        let new = form.original.is_none();
        let taken = new && providers.contains_key(form.name());
        let problems = form.problems(taken);
        let sheet = Sheet {
            lang,
            marks: &self.marks,
            new,
            problems: &problems,
        };
        let loadable = form.can_load_models(taken);
        let mut remove_key = false;
        // Set to whether the list is for the offered models.
        let mut load = None;
        Grid::new(("settings_ai_provider", state.generation))
            .num_columns(2)
            .spacing([COLUMN_GAP, ROW_GAP])
            .show(ui, |ui| {
                identity::rows(ui, &sheet, form);
                if !form.kind.is_cli() {
                    remove_key = key::rows(
                        ui,
                        &sheet,
                        form,
                        &mut state.key,
                        state.generation,
                        state.key_status.as_ref(),
                    );
                }
                // Last, so that the server can be reached to list its models.
                load = models::rows(
                    ui,
                    &sheet,
                    form,
                    &mut models::Listing {
                        models: &mut state.models,
                        filter: &mut state.filter,
                        offering: state.offering,
                        loadable,
                    },
                );
                identity::preview_row(ui, &sheet, form);
            });
        if before != (form.clone(), state.key.clone()) {
            // The result shown was for other values.
            state.stop_test();
            state.confirm_delete = false;
        }
        // The list stays while a model is chosen, not once another server could answer.
        let server = |(form, key): &(Form, KeyInput)| {
            let mut form = form.clone();
            form.model.clear();
            form.models.clear();
            form.preview = AiPreview::default();
            (form, key.clone())
        };
        let Some(form) = &state.form else {
            return;
        };
        if server(&before) != server(&(form.clone(), state.key.clone())) {
            models::forget(&mut state.models, &mut state.filter);
        }
        if let Some(offering) = load {
            state.offering = offering;
            let id = request_id();
            models::forget(&mut state.models, &mut state.filter);
            state.models = Models::Running(id, Cancel::default());
            ops.push(AssistantOp::Models {
                id,
                name: form.name().to_owned(),
                provider: Box::new(form.provider()),
                key: state.key.secret(),
                headers: form.secret_values(),
            });
        }
        self.provider_buttons(ui, lang, model, ops);
        if remove_key && let Some(form) = &self.assistant.form {
            ops.push(AssistantOp::RemoveKey(form.name().to_owned()));
            self.assistant.key_status = None;
        }
    }
}

/// What the sub-forms draw their rows with.
struct Sheet<'a> {
    lang: Lang,
    marks: &'a Marks,
    /// Whether the provider is not written yet.
    new: bool,
    problems: &'a [Problem],
}

impl Sheet<'_> {
    /// A row of the form: its title, then its controls, then its hint under them.
    fn row(&self, ui: &mut Ui, title: AiText, hint: AiText, add: impl FnOnce(&mut Ui)) {
        let marks = self.marks;
        marks.label(ui, marks.text(label(self.lang, title)));
        ui.vertical(add);
        ui.end_row();
        ui.allocate_space(egui::Vec2::ZERO);
        ui.vertical(|ui| {
            marks.wrapped(ui, marks.text(label(self.lang, hint)).weak().small());
            ui.add_space(HINT_GAP);
        });
        ui.end_row();
    }

    /// The problems of the field holding `typed`, those `wanted` picks.
    fn show_problems(&self, ui: &mut Ui, typed: &str, wanted: fn(&Problem) -> bool) {
        // A field left empty in a new form is not an error yet.
        if self.new && typed.trim().is_empty() {
            return;
        }
        for problem in self.problems.iter().filter(|problem| wanted(problem)) {
            error_label(ui, problem_text(self.lang, problem));
        }
    }
}

fn label(lang: Lang, text: AiText) -> UiText {
    i18n::text(lang, &Msg::Settings(SettingsMsg::AiSettings(text)))
}

fn problem_text(lang: Lang, problem: &Problem) -> UiText {
    let invalid = |path: &str, reason: ValueError| {
        i18n::text(
            lang,
            &Msg::Error(ErrorMsg::Config(ConfigMsg::InvalidValue {
                path: path.to_owned(),
                reason,
            })),
        )
    };
    match problem {
        Problem::Name(reason) => invalid("name", reason.clone()),
        Problem::NameTaken => i18n::text(
            lang,
            &Msg::Settings(SettingsMsg::AiSettings(AiText::NameTaken)),
        ),
        Problem::Model => invalid("model", ValueError::NotEmpty),
        Problem::Address(reason) => invalid("base_url", reason.clone()),
        Problem::KeyVariable => invalid("api_key_env", ValueError::VariableName),
        Problem::Header(reason) => invalid("headers", reason.clone()),
        Problem::ModelTwice => invalid("models", ValueError::ModelTwice),
    }
}

fn field(text: &mut String) -> TextEdit<'_> {
    TextEdit::singleline(text).desired_width(FIELD_WIDTH)
}

/// A combo box of the values of a key.
fn combo<T: Copy + PartialEq>(
    ui: &mut Ui,
    lang: Lang,
    id: &str,
    current: &mut T,
    values: &[(&str, T)],
    msg: fn(T) -> ChoiceMsg,
) {
    let label = |value: T| i18n::text(lang, &Msg::Settings(SettingsMsg::Choice(msg(value))));
    ComboBox::from_id_salt(id)
        .width(FIELD_WIDTH)
        .selected_text(label(*current))
        .show_ui(ui, |ui| {
            for &(_, value) in values {
                if ui
                    .show_selectable(value == *current, label(value))
                    .clicked()
                {
                    *current = value;
                }
            }
        });
}

#[cfg(test)]
mod tests;
