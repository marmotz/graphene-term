//! The providers of the assistant section: the list of `[ai.providers]`, then the form of
//! the one being edited, with its key and its test.

use egui::{ComboBox, Grid, ScrollArea, TextEdit, Ui};

use super::marks::Marks;
use super::{FIELD_WIDTH, HINT_GAP, ROW_GAP, View, error_label, group, warn_label};
use crate::assistant::provider::{Cancel, Failure};
use crate::config::{AiAuth, AiModel, AiPreview, AiProvider, AiProviderType};
use crate::i18n::{
    self, AiText, ChoiceMsg, ConfigMsg, Lang, Msg, SettingsGroup, UiText, ValueError,
};
use crate::platform::keychain::KeychainError;
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::settings::assistant::{
    AssistantOp, Form, HeaderLine, KeyDone, KeyInput, Problem, Reply, request_id,
};
use crate::settings::model::SettingsModel;

/// Space between the columns of the form, in points.
const COLUMN_GAP: f32 = 16.0;
/// Height of the list of models before it scrolls, in points.
const MODELS_HEIGHT: f32 = 160.0;

/// Where the test of the provider shown stands.
#[derive(Debug, Default)]
enum Test {
    #[default]
    Idle,
    Running(u64, Cancel),
    Done(Result<(), Failure>),
}

/// Where the list of the models of the provider shown stands.
#[derive(Debug, Default)]
enum Models {
    #[default]
    Idle,
    Running(u64, Cancel),
    Done(Result<Vec<String>, Failure>),
}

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
    fn stop_test(&mut self) {
        if let Test::Running(_, cancel) = std::mem::take(&mut self.test) {
            cancel.cancel();
        }
    }

    /// Forgets the list of models, and the one being asked.
    fn drop_models(&mut self) {
        forget(&mut self.models, &mut self.filter);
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
        let label = |text: AiText| i18n::text(lang, &Msg::AiSettings(text));
        self.marks.title(ui, lang, SettingsGroup::Providers);
        group(ui, None, |ui| {
            let hint = self.marks.text(label(AiText::ProvidersHint));
            self.marks.label(ui, hint.weak().small());
            ui.add_space(ROW_GAP);
            let providers = &model.config().ai.providers;
            if providers.is_empty() {
                ui.show_label(label(AiText::NoProviders).weak());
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
                let new = self.marks.text(label(AiText::NewProvider));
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
        let label = |text: AiText| i18n::text(lang, &Msg::AiSettings(text));
        let state = &mut self.assistant;
        let marks = &self.marks;
        let Some(form) = state.form.as_mut() else {
            return;
        };
        let before = (form.clone(), state.key.clone());
        let providers = &model.config().ai.providers;
        let new = form.original.is_none();
        let problems = form.problems(new && providers.contains_key(form.name()));
        // A field left empty in a new form is not an error yet.
        let show = |ui: &mut Ui, typed: &str, wanted: fn(&Problem) -> bool| {
            if new && typed.trim().is_empty() {
                return;
            }
            for problem in problems.iter().filter(|problem| wanted(problem)) {
                error_label(ui, problem_text(lang, problem));
            }
        };
        let row = |ui: &mut Ui, title: AiText, hint: AiText, add: &mut dyn FnMut(&mut Ui)| {
            marks.label(ui, marks.text(label(title)));
            ui.vertical(|ui| add(ui));
            ui.end_row();
            ui.allocate_space(egui::Vec2::ZERO);
            ui.vertical(|ui| {
                marks.wrapped(ui, marks.text(label(hint)).weak().small());
                ui.add_space(HINT_GAP);
            });
            ui.end_row();
        };
        let mut remove_key = false;
        let loadable = form.can_load_models(new && providers.contains_key(form.name()));
        // Set to whether the list is for the offered models.
        let mut load = None;
        Grid::new(("settings_ai_provider", state.generation))
            .num_columns(2)
            .spacing([COLUMN_GAP, ROW_GAP])
            .show(ui, |ui| {
                row(ui, AiText::Name, AiText::NameHint, &mut |ui| {
                    if new {
                        ui.add(field(&mut form.name));
                        show(ui, &form.name, |problem| {
                            matches!(problem, Problem::Name(_) | Problem::NameTaken)
                        });
                    } else {
                        ui.show_label(UiText::user(form.name.as_str()));
                    }
                });
                row(ui, AiText::Type, AiText::TypeHint, &mut |ui| {
                    combo(
                        ui,
                        lang,
                        "settings_ai_type",
                        &mut form.kind,
                        &AiProviderType::VALUES,
                        ChoiceMsg::AiProviderType,
                    );
                });
                if form.kind.is_cli() {
                    row(ui, AiText::Command, AiText::CommandHint, &mut |ui| {
                        ui.add(field(&mut form.command));
                    });
                } else {
                    row(ui, AiText::Address, AiText::AddressHint, &mut |ui| {
                        ui.add(field(&mut form.base_url));
                        show(ui, &form.base_url, |problem| {
                            matches!(problem, Problem::Address(_))
                        });
                    });
                    row(ui, AiText::Key, AiText::KeyHint, &mut |ui| {
                        ui.horizontal(|ui| {
                            ui.add(
                                TextEdit::singleline(&mut state.key.0)
                                    .id_salt(("settings_ai_key", state.generation))
                                    .password(true)
                                    .hint_text(label(AiText::KeyPlaceholder))
                                    .desired_width(FIELD_WIDTH),
                            );
                            if !new && ui.show_button(label(AiText::KeyRemove)).clicked() {
                                remove_key = true;
                            }
                        });
                        key_status(ui, lang, state.key_status.as_ref());
                    });
                    row(
                        ui,
                        AiText::KeyVariable,
                        AiText::KeyVariableHint,
                        &mut |ui| {
                            ui.add(field(&mut form.api_key_env));
                            show(ui, &form.api_key_env, |problem| {
                                *problem == Problem::KeyVariable
                            });
                        },
                    );
                    row(ui, AiText::Auth, AiText::AuthHint, &mut |ui| {
                        let usual = form.kind.default_auth();
                        let mut auth = form.auth.unwrap_or(usual);
                        let shown = auth;
                        combo(
                            ui,
                            lang,
                            "settings_ai_auth",
                            &mut auth,
                            &AiAuth::VALUES,
                            ChoiceMsg::AiAuth,
                        );
                        if auth != shown {
                            // The usual way is not written, and follows the type.
                            form.auth = (auth != usual).then_some(auth);
                        }
                    });
                    row(ui, AiText::Headers, AiText::HeadersHint, &mut |ui| {
                        header_lines(ui, lang, marks, state.generation, form);
                        for problem in &problems {
                            if matches!(problem, Problem::Header(_)) {
                                error_label(ui, problem_text(lang, problem));
                            }
                        }
                    });
                }
                // Last, so that the server can be reached to list its models.
                let hint = match form.kind {
                    AiProviderType::ClaudeCode => AiText::ModelHintClaude,
                    AiProviderType::Codex => AiText::ModelHintCodex,
                    AiProviderType::OpenAi | AiProviderType::Anthropic => AiText::ModelHint,
                };
                row(ui, AiText::Model, hint, &mut |ui| {
                    ui.horizontal(|ui| {
                        ui.add(field(&mut form.model));
                        if form.kind.is_cli() {
                            return;
                        }
                        let idle = !matches!(state.models, Models::Running(..));
                        ui.add_enabled_ui(loadable && idle, |ui| {
                            if ui.show_button(label(AiText::ModelsLoad)).clicked() {
                                load = Some(false);
                            }
                        });
                    });
                    show(ui, &form.model, |problem| *problem == Problem::Model);
                    if !form.kind.is_cli() && !state.offering {
                        model_list(
                            ui,
                            lang,
                            &mut state.models,
                            &mut state.filter,
                            Pick::Model(&mut form.model),
                        );
                    }
                });
                row(ui, AiText::Offered, AiText::OfferedHint, &mut |ui| {
                    model_lines(ui, lang, marks, &mut form.models);
                    ui.horizontal(|ui| {
                        if ui.show_button(label(AiText::OfferedAdd)).clicked() {
                            form.models.push(AiModel::default());
                        }
                        if form.kind.is_cli() {
                            return;
                        }
                        let idle = !matches!(state.models, Models::Running(..));
                        ui.add_enabled_ui(loadable && idle, |ui| {
                            if ui.show_button(label(AiText::ModelsLoad)).clicked() {
                                load = Some(true);
                            }
                        });
                    });
                    if problems.contains(&Problem::ModelTwice) {
                        error_label(ui, problem_text(lang, &Problem::ModelTwice));
                    }
                    if !form.kind.is_cli() && state.offering {
                        model_list(
                            ui,
                            lang,
                            &mut state.models,
                            &mut state.filter,
                            Pick::Offered(&mut form.models),
                        );
                    }
                });
                row(ui, AiText::Preview, AiText::PreviewHint, &mut |ui| {
                    combo(
                        ui,
                        lang,
                        "settings_ai_preview",
                        &mut form.preview,
                        &AiPreview::VALUES,
                        ChoiceMsg::AiPreview,
                    );
                });
            });
        if before != (form.clone(), state.key.clone()) {
            // The result shown was for other values.
            if let Test::Running(_, cancel) = std::mem::take(&mut state.test) {
                cancel.cancel();
            }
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
        if server(&before) != server(&(form.clone(), state.key.clone())) {
            forget(&mut state.models, &mut state.filter);
        }
        if let Some(offering) = load {
            state.offering = offering;
            let id = request_id();
            forget(&mut state.models, &mut state.filter);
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

    /// Save, test and delete, then the result of the test.
    fn provider_buttons(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        ops: &mut Vec<AssistantOp>,
    ) {
        let label = |text: AiText| i18n::text(lang, &Msg::AiSettings(text));
        let state = &mut self.assistant;
        let Some(form) = &state.form else {
            return;
        };
        let new = form.original.is_none();
        let taken = new && model.config().ai.providers.contains_key(form.name());
        let valid = form.problems(taken).is_empty();
        let key = (!form.kind.is_cli()).then(|| state.key.secret()).flatten();
        let headers = form.secret_values();
        let save = valid && (form.modified() || key.is_some() || !headers.is_empty());
        let running = matches!(state.test, Test::Running(..));
        let (mut saved, mut tested, mut cancelled, mut deleted) = (false, false, false, false);
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(save, |ui| {
                saved = ui.show_button(label(AiText::Save)).clicked();
            });
            ui.add_enabled_ui(valid && !running, |ui| {
                tested = ui
                    .show_button(label(AiText::Test))
                    .on_hover_text(label(AiText::TestHint))
                    .clicked();
            });
            if new {
                cancelled = ui.show_button(label(AiText::Cancel)).clicked();
            } else {
                deleted = ui.show_button(label(AiText::Delete)).clicked();
            }
            match &state.test {
                Test::Idle => {}
                Test::Running(..) => {
                    ui.spinner();
                    ui.show_label(label(AiText::Testing).weak());
                }
                Test::Done(Ok(())) => {
                    ui.show_label(label(AiText::TestOk).strong());
                }
                Test::Done(Err(failure)) => {
                    error_label(ui, i18n::text(lang, &Msg::AssistantError(failure.clone())));
                }
            }
        });
        if let Test::Done(Err(Failure::Keychain(KeychainError::Unavailable))) = &state.test {
            warn_label(ui, label(AiText::UseVariable));
        }
        let name = form.name().to_owned();
        let provider = Box::new(form.provider());
        let kind = form.kind;
        let forgotten = form.forgotten_headers();
        // Those of the file, which the keychain may hold a value for.
        let stored: Vec<String> = form.original.as_ref().map_or_else(Vec::new, |(_, shown)| {
            shown.secret_headers.iter().cloned().collect()
        });
        if tested {
            let id = request_id();
            state.test = Test::Running(id, Cancel::default());
            ops.push(AssistantOp::Test {
                id,
                name: name.clone(),
                provider: provider.clone(),
                key: key.clone(),
                headers: headers.clone(),
            });
        }
        if saved {
            ops.push(AssistantOp::Save {
                name: name.clone(),
                provider,
                key,
                headers,
                forgotten,
            });
        }
        if cancelled {
            state.open(None);
            return;
        }
        state.confirm_delete |= deleted;
        if state.confirm_delete {
            let (mut confirmed, mut kept) = (false, false);
            ui.horizontal_wrapped(|ui| {
                warn_label(ui, label(AiText::DeleteConfirm));
                confirmed = ui.show_button(label(AiText::Delete)).clicked();
                kept = ui.show_button(label(AiText::Cancel)).clicked();
            });
            state.confirm_delete = !(confirmed || kept);
            if confirmed {
                state.stop_test();
                ops.push(AssistantOp::Remove {
                    name,
                    kind,
                    headers: stored,
                });
            }
        }
    }
}

/// Cancels the list of models being asked, and forgets the one shown.
fn forget(models: &mut Models, filter: &mut String) {
    if let Models::Running(_, cancel) = std::mem::take(models) {
        cancel.cancel();
    }
    filter.clear();
}

/// One line per offered model, its name and whether it reads images, then the button
/// adding one.
fn model_lines(ui: &mut Ui, lang: Lang, marks: &Marks, models: &mut Vec<AiModel>) {
    let label = |text: AiText| i18n::text(lang, &Msg::AiSettings(text));
    let mut removed = None;
    for (index, model) in models.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            let name = TextEdit::singleline(&mut model.name)
                .hint_text(label(AiText::HeaderName))
                .desired_width(FIELD_WIDTH * 0.8);
            ui.add(name);
            let images = marks.text(label(AiText::OfferedImages));
            marks.checkbox(ui, &mut model.images, images);
            if ui.show_button(label(AiText::HeaderRemove)).clicked() {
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
    let label = |text: AiText| i18n::text(lang, &Msg::AiSettings(text));
    let names = match models {
        Models::Idle => return,
        Models::Running(..) => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.show_label(label(AiText::ModelsLoading).weak());
            });
            return;
        }
        Models::Done(Err(failure)) => {
            error_label(ui, i18n::text(lang, &Msg::AssistantError(failure.clone())));
            return;
        }
        Models::Done(Ok(names)) => names,
    };
    if names.is_empty() {
        ui.show_label(label(AiText::ModelsEmpty).weak());
        return;
    }
    ui.add(field(filter).hint_text(label(AiText::ModelsFilter)));
    let wanted = filter.trim().to_lowercase();
    let mut chosen = false;
    let mut matching = names
        .iter()
        .filter(|name| name.to_lowercase().contains(&wanted))
        .peekable();
    if matching.peek().is_none() {
        ui.show_label(label(AiText::ModelsNoMatch).weak());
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

/// One line per header, name, value and whether it is secret, then the button adding one.
fn header_lines(ui: &mut Ui, lang: Lang, marks: &Marks, generation: u64, form: &mut Form) {
    let label = |text: AiText| i18n::text(lang, &Msg::AiSettings(text));
    let stored: Vec<bool> = form
        .headers
        .iter()
        .map(|line| form.is_stored(&line.name))
        .collect();
    let mut removed = None;
    for (index, line) in form.headers.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            let width = FIELD_WIDTH * 0.4;
            let name = TextEdit::singleline(&mut line.name)
                .hint_text(label(AiText::HeaderName))
                .desired_width(width);
            ui.add(name);
            // A stored value is never read back: an empty field keeps it.
            let hint = if line.secret && stored[index] {
                AiText::HeaderStored
            } else {
                AiText::HeaderValue
            };
            let value = TextEdit::singleline(&mut line.value)
                .id_salt(("settings_ai_header", generation, index))
                .password(line.secret)
                .hint_text(label(hint))
                .desired_width(width);
            ui.add(value);
            let secret = marks.text(label(AiText::HeaderSecret));
            marks.checkbox(ui, &mut line.secret, secret);
            if ui.show_button(label(AiText::HeaderRemove)).clicked() {
                removed = Some(index);
            }
        });
    }
    if let Some(index) = removed {
        form.headers.remove(index);
    }
    if ui.show_button(label(AiText::HeaderAdd)).clicked() {
        form.headers.push(HeaderLine::default());
    }
}

fn key_status(ui: &mut Ui, lang: Lang, status: Option<&Result<KeyDone, KeychainError>>) {
    let label = |text: AiText| i18n::text(lang, &Msg::AiSettings(text));
    match status {
        None => {}
        Some(Ok(KeyDone::Stored)) => {
            ui.show_label(label(AiText::KeyStored).small());
        }
        Some(Ok(KeyDone::Removed)) => {
            ui.show_label(label(AiText::KeyRemoved).small());
        }
        Some(Err(error)) => {
            let failure = Failure::Keychain(error.clone());
            error_label(ui, i18n::text(lang, &Msg::AssistantError(failure)));
            if *error == KeychainError::Unavailable {
                warn_label(ui, label(AiText::UseVariable));
            }
        }
    }
}

fn problem_text(lang: Lang, problem: &Problem) -> UiText {
    let invalid = |path: &str, reason: ValueError| {
        i18n::text(
            lang,
            &Msg::Config(ConfigMsg::InvalidValue {
                path: path.to_owned(),
                reason,
            }),
        )
    };
    match problem {
        Problem::Name(reason) => invalid("name", reason.clone()),
        Problem::NameTaken => i18n::text(lang, &Msg::AiSettings(AiText::NameTaken)),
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
    let label = |value: T| i18n::text(lang, &Msg::Choice(msg(value)));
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
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::settings::model::LoadErrors;
    use crate::theme::appearance::Appearance;

    fn model(providers: &str) -> SettingsModel {
        let file = std::path::PathBuf::from("/tmp/config.toml");
        let (config, _) = Config::parse(providers, &Config::default(), &file);
        SettingsModel::new(&config, &LoadErrors::default(), None, Appearance::Dark)
    }

    fn table(name: &str, command: &str) -> String {
        format!("[ai.providers.{name}]\ntype = \"claude-code\"\ncommand = \"{command}\"\n")
    }

    #[test]
    fn the_form_follows_the_file_unless_it_is_being_edited() {
        let mut ui = AssistantUi::default();
        ui.follow(&model(&table("a", "old")));
        assert_eq!(ui.form.as_ref().unwrap().command, "old");
        ui.follow(&model(&table("a", "new")));
        assert_eq!(ui.form.as_ref().unwrap().command, "new");
        ui.form.as_mut().unwrap().command = "typed".into();
        ui.follow(&model(&table("a", "other")));
        assert_eq!(ui.form.as_ref().unwrap().command, "typed");
        assert!(ui.form.as_ref().unwrap().modified());
        // Removed from the file: the next one is shown.
        ui.follow(&model(&table("b", "b")));
        assert_eq!(ui.form.as_ref().unwrap().name, "b");
        ui.follow(&model(""));
        assert!(ui.form.is_none());
    }

    #[test]
    fn a_saved_provider_is_shown_from_the_file_without_its_typed_key() {
        let mut view = View::default();
        let mut form = Form::new();
        form.name = "new".into();
        view.assistant.open(Some(form.clone()));
        view.assistant.key = KeyInput("secret".into());
        view.provider_saved("new", &form.provider());
        let shown = view.assistant.form.as_ref().unwrap();
        assert!(!shown.modified());
        assert_eq!(view.assistant.key, KeyInput::default());
    }
}
