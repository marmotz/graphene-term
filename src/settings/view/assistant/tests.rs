use egui::{Pos2, Rect, Shape, Vec2};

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

/// Draws one frame of the section: its texts with their places.
fn frame(ctx: &egui::Context, view: &mut View, model: &SettingsModel) -> Vec<(String, Rect)> {
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 2000.0))),
        ..egui::RawInput::default()
    };
    let mut ops = Vec::new();
    let mut output = ctx.run_ui(input, |ui| {
        view.assistant_providers(ui, Lang::EnUs, model, &mut ops);
    });
    output.textures_delta.clear();
    output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Text(text) => Some((
                text.galley.text().to_owned(),
                text.galley.rect.translate(text.pos.to_vec2()),
            )),
            _ => None,
        })
        .collect()
}

fn shown(text: AiText) -> String {
    i18n::text(Lang::EnUs, &Msg::Settings(SettingsMsg::AiSettings(text))).to_string()
}

fn place(texts: &[(String, Rect)], wanted: &str) -> Option<Rect> {
    let found = texts.iter().find(|(text, _)| text == wanted);
    found.map(|(_, rect)| *rect)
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
fn the_form_stacks_the_rows_of_its_type_of_provider() {
    let http_rows: &[AiText] = &[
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
    ];
    let command_rows: &[AiText] = &[
        AiText::Name,
        AiText::Type,
        AiText::Command,
        AiText::Model,
        AiText::Offered,
        AiText::Preview,
        AiText::Test,
    ];
    let not_of_http: &[AiText] = &[AiText::Command];
    let not_of_command: &[AiText] = &[
        AiText::Address,
        AiText::Key,
        AiText::Auth,
        AiText::Headers,
        AiText::ModelsLoad,
    ];
    for (toml, rows, absent) in [
        (http("a"), http_rows, not_of_http),
        (table("a", "run"), command_rows, not_of_command),
    ] {
        let (ctx, mut view) = (context(), View::default());
        let model = model(&toml);
        frame(&ctx, &mut view, &model);
        let texts = frame(&ctx, &mut view, &model);
        assert_stacked(&texts, rows);
        for &row in absent {
            assert!(place(&texts, &shown(row)).is_none(), "{row:?}");
        }
    }
}
