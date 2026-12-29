//! How the server is reached as someone: the key or its variable, the way it is sent,
//! and the headers added to the requests.

use egui::{TextEdit, Ui};

use super::{FIELD_WIDTH, Sheet, combo, error_label, field, label, problem_text, warn_label};
use crate::assistant::provider::Failure;
use crate::config::AiAuth;
use crate::i18n::{self, AiText, AssistantMsg, ChoiceMsg, Lang, Msg};
use crate::platform::keychain::KeychainError;
use crate::renderer::egui_layer::text::{Style, Texts};
use crate::settings::assistant::{Form, HeaderLine, KeyDone, KeyInput, Problem};
use crate::settings::view::marks::Marks;

/// The rows of the key, of its variable, of the authentication and of the headers.
/// Returns whether the removal of the stored key was asked.
pub(super) fn rows(
    ui: &mut Ui,
    sheet: &Sheet<'_>,
    form: &mut Form,
    key: &mut KeyInput,
    generation: u64,
    status: Option<&Result<KeyDone, KeychainError>>,
) -> bool {
    let lang = sheet.lang;
    let mut remove = false;
    sheet.row(ui, AiText::Key, AiText::KeyHint, |ui| {
        ui.horizontal(|ui| {
            ui.add(
                TextEdit::singleline(&mut key.0)
                    .id_salt(("settings_ai_key", generation))
                    .password(true)
                    .hint_text(label(lang, AiText::KeyPlaceholder))
                    .desired_width(FIELD_WIDTH),
            );
            if !sheet.new && ui.show_button(label(lang, AiText::KeyRemove)).clicked() {
                remove = true;
            }
        });
        key_status(ui, lang, status);
    });
    sheet.row(ui, AiText::KeyVariable, AiText::KeyVariableHint, |ui| {
        ui.add(field(&mut form.api_key_env));
        sheet.show_problems(ui, &form.api_key_env, |problem| {
            *problem == Problem::KeyVariable
        });
    });
    sheet.row(ui, AiText::Auth, AiText::AuthHint, |ui| {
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
    sheet.row(ui, AiText::Headers, AiText::HeadersHint, |ui| {
        header_lines(ui, lang, sheet.marks, generation, form);
        for problem in sheet.problems {
            if matches!(problem, Problem::Header(_)) {
                error_label(ui, problem_text(lang, problem));
            }
        }
    });
    remove
}

/// One line per header, name, value and whether it is secret, then the button adding one.
fn header_lines(ui: &mut Ui, lang: Lang, marks: &Marks, generation: u64, form: &mut Form) {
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
                .hint_text(label(lang, AiText::HeaderName))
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
                .hint_text(label(lang, hint))
                .desired_width(width);
            ui.add(value);
            let secret = marks.text(label(lang, AiText::HeaderSecret));
            marks.checkbox(ui, &mut line.secret, secret);
            if ui.show_button(label(lang, AiText::HeaderRemove)).clicked() {
                removed = Some(index);
            }
        });
    }
    if let Some(index) = removed {
        form.headers.remove(index);
    }
    if ui.show_button(label(lang, AiText::HeaderAdd)).clicked() {
        form.headers.push(HeaderLine::default());
    }
}

fn key_status(ui: &mut Ui, lang: Lang, status: Option<&Result<KeyDone, KeychainError>>) {
    match status {
        None => {}
        Some(Ok(KeyDone::Stored)) => {
            ui.show_label(label(lang, AiText::KeyStored).small());
        }
        Some(Ok(KeyDone::Removed)) => {
            ui.show_label(label(lang, AiText::KeyRemoved).small());
        }
        Some(Err(error)) => {
            let failure = Failure::Keychain(error.clone());
            error_label(
                ui,
                i18n::text(lang, &Msg::Assistant(AssistantMsg::Error(failure))),
            );
            if *error == KeychainError::Unavailable {
                warn_label(ui, label(lang, AiText::UseVariable));
            }
        }
    }
}
