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
