use egui::{Event, Modifiers, PointerButton, Pos2, Rect, Shape, Vec2};

use super::*;
use crate::config::Config;
use crate::renderer::egui_layer::fonts;
use crate::settings::model::LoadErrors;
use crate::theme::appearance::Appearance;

fn model(providers: &str) -> SettingsModel {
    let file = std::path::PathBuf::from("/tmp/config.toml");
    let (config, _) = Config::parse(providers, &Config::default(), &file);
    SettingsModel::new(&config, &LoadErrors::default(), None, Appearance::DARK)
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

fn context() -> egui::Context {
    let ctx = egui::Context::default();
    ctx.set_fonts(fonts::definitions(fonts::Faces::default()));
    ctx
}

/// Draws one frame of the section with `events`: its texts with their places, and what
/// it asks for.
fn frame(
    ctx: &egui::Context,
    view: &mut View,
    model: &SettingsModel,
    events: Vec<Event>,
) -> (Vec<(String, Rect)>, Vec<AssistantOp>) {
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 2000.0))),
        events,
        ..egui::RawInput::default()
    };
    let mut ops = Vec::new();
    let mut output = ctx.run_ui(input, |ui| {
        view.assistant_providers(ui, Lang::EnUs, model, &mut ops);
    });
    output.textures_delta.clear();
    let texts = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Text(text) => Some((
                text.galley.text().to_owned(),
                text.galley.rect.translate(text.pos.to_vec2()),
            )),
            _ => None,
        })
        .collect();
    (texts, ops)
}

fn shown(text: AiText) -> String {
    i18n::text(Lang::EnUs, &Msg::Settings(SettingsMsg::AiSettings(text))).to_string()
}

fn place(texts: &[(String, Rect)], wanted: &str) -> Option<Rect> {
    let found = texts.iter().find(|(text, _)| text == wanted);
    found.map(|(_, rect)| *rect)
}

/// Lays the section out, then clicks the text `wanted`; returns the texts drawn after it
/// and what the click asked for.
fn click(
    ctx: &egui::Context,
    view: &mut View,
    model: &SettingsModel,
    wanted: &str,
) -> (Vec<(String, Rect)>, Vec<AssistantOp>) {
    frame(ctx, view, model, Vec::new());
    let (texts, _) = frame(ctx, view, model, Vec::new());
    let pos = place(&texts, wanted)
        .unwrap_or_else(|| panic!("no {wanted:?} text in {texts:?}"))
        .center();
    let button = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let events = vec![Event::PointerMoved(pos), button(true), button(false)];
    let (_, ops) = frame(ctx, view, model, events);
    let (texts, _) = frame(ctx, view, model, Vec::new());
    (texts, ops)
}

fn http(name: &str) -> String {
    format!(
        "[ai.providers.{name}]\ntype = \"openai\"\nbase_url = \"http://localhost:1\"\nmodel = \"m\"\n"
    )
}

/// The rows of the sub-forms, each one under the previous one.
fn assert_stacked(texts: &[(String, Rect)], rows: &[AiText]) {
    let tops: Vec<f32> = rows
        .iter()
        .map(|&row| {
            let wanted = shown(row);
            let found = place(texts, &wanted);
            found
                .unwrap_or_else(|| panic!("no {wanted:?} text in {texts:?}"))
                .top()
        })
        .collect();
    assert!(tops.windows(2).all(|pair| pair[0] < pair[1]), "{tops:?}");
}

#[test]
fn an_http_provider_shows_its_identity_key_models_and_test() {
    let (ctx, mut view) = (context(), View::default());
    let model = model(&http("a"));
    frame(&ctx, &mut view, &model, Vec::new());
    let (texts, _) = frame(&ctx, &mut view, &model, Vec::new());
    assert_stacked(
        &texts,
        &[
            AiText::Name,
            AiText::Type,
            AiText::Address,
            AiText::Key,
            AiText::KeyVariable,
            AiText::Auth,
            AiText::Headers,
            AiText::Model,
            AiText::Offered,
            AiText::Preview,
            AiText::Test,
        ],
    );
    assert!(place(&texts, &shown(AiText::Command)).is_none());
}

#[test]
fn a_command_provider_has_no_key_and_lists_no_models() {
    let (ctx, mut view) = (context(), View::default());
    let model = model(&table("a", "run"));
    frame(&ctx, &mut view, &model, Vec::new());
    let (texts, _) = frame(&ctx, &mut view, &model, Vec::new());
    assert_stacked(
        &texts,
        &[
            AiText::Name,
            AiText::Type,
            AiText::Command,
            AiText::Model,
            AiText::Offered,
            AiText::Preview,
            AiText::Test,
        ],
    );
    for absent in [
        AiText::Address,
        AiText::Key,
        AiText::Auth,
        AiText::Headers,
        AiText::ModelsLoad,
    ] {
        assert!(place(&texts, &shown(absent)).is_none(), "{absent:?}");
    }
}

#[test]
fn the_test_button_asks_for_a_test_and_shows_its_result() {
    let (ctx, mut view) = (context(), View::default());
    let model = model(&http("a"));
    let (texts, ops) = click(&ctx, &mut view, &model, &shown(AiText::Test));
    let [AssistantOp::Test { id, name, .. }] = ops.as_slice() else {
        panic!("{ops:?}");
    };
    assert_eq!(name, "a");
    assert!(place(&texts, &shown(AiText::Testing)).is_some());
    view.assistant_reply(Reply::Test {
        id: *id,
        result: Ok(()),
    });
    let (texts, _) = frame(&ctx, &mut view, &model, Vec::new());
    assert!(place(&texts, &shown(AiText::TestOk)).is_some());
}

#[test]
fn a_listed_model_chosen_fills_the_model_and_closes_the_list() {
    let (ctx, mut view) = (context(), View::default());
    let model = model(&http("a"));
    let (texts, ops) = click(&ctx, &mut view, &model, &shown(AiText::ModelsLoad));
    let [AssistantOp::Models { id, .. }] = ops.as_slice() else {
        panic!("{ops:?}");
    };
    assert!(place(&texts, &shown(AiText::ModelsLoading)).is_some());
    view.assistant_reply(Reply::Models {
        id: *id,
        result: Ok(vec!["listed-model".into()]),
    });
    let (texts, _) = click(&ctx, &mut view, &model, "listed-model");
    assert_eq!(view.assistant.form.as_ref().unwrap().model, "listed-model");
    assert!(place(&texts, &shown(AiText::ModelsFilter)).is_none());
}

#[test]
fn deleting_a_provider_asks_to_confirm_first() {
    let (ctx, mut view) = (context(), View::default());
    let model = model(&http("a"));
    let (texts, ops) = click(&ctx, &mut view, &model, &shown(AiText::Delete));
    assert!(ops.is_empty(), "{ops:?}");
    assert!(place(&texts, &shown(AiText::DeleteConfirm)).is_some());
}
