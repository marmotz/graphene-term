//! Save, test and delete under the form, and where the test of the provider stands.

use egui::Ui;

use super::{AssistantUi, View, error_label, label, warn_label};
use crate::assistant::provider::{Cancel, Failure};
use crate::i18n::{self, AiText, AssistantMsg, Lang, Msg};
use crate::platform::keychain::KeychainError;
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::settings::assistant::{AssistantOp, request_id};
use crate::settings::model::SettingsModel;

/// Where the test of the provider shown stands.
#[derive(Debug, Default)]
pub(super) enum Test {
    #[default]
    Idle,
    Running(u64, Cancel),
    Done(Result<(), Failure>),
}

impl AssistantUi {
    pub(super) fn stop_test(&mut self) {
        if let Test::Running(_, cancel) = std::mem::take(&mut self.test) {
            cancel.cancel();
        }
    }
}

impl View {
    /// Save, test and delete, then the result of the test.
    pub(super) fn provider_buttons(
        &mut self,
        ui: &mut Ui,
        lang: Lang,
        model: &SettingsModel,
        ops: &mut Vec<AssistantOp>,
    ) {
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
                saved = ui.show_button(label(lang, AiText::Save)).clicked();
            });
            ui.add_enabled_ui(valid && !running, |ui| {
                tested = ui
                    .show_button(label(lang, AiText::Test))
                    .on_hover_text(label(lang, AiText::TestHint))
                    .clicked();
            });
            if new {
                cancelled = ui.show_button(label(lang, AiText::Cancel)).clicked();
            } else {
                deleted = ui.show_button(label(lang, AiText::Delete)).clicked();
            }
            match &state.test {
                Test::Idle => {}
                Test::Running(..) => {
                    ui.spinner();
                    ui.show_label(label(lang, AiText::Testing).weak());
                }
                Test::Done(Ok(())) => {
                    ui.show_label(label(lang, AiText::TestOk).strong());
                }
                Test::Done(Err(failure)) => {
                    error_label(
                        ui,
                        i18n::text(lang, &Msg::Assistant(AssistantMsg::Error(failure.clone()))),
                    );
                }
            }
        });
        if let Test::Done(Err(Failure::Keychain(KeychainError::Unavailable))) = &state.test {
            warn_label(ui, label(lang, AiText::UseVariable));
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
                warn_label(ui, label(lang, AiText::DeleteConfirm));
                confirmed = ui.show_button(label(lang, AiText::Delete)).clicked();
                kept = ui.show_button(label(lang, AiText::Cancel)).clicked();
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
