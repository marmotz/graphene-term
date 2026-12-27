use std::path::Path;

use super::*;
use crate::config::Config;

#[test]
fn only_an_action_to_a_local_provider_leaves_at_once() {
    for action in [Asked::Explain, Asked::Fix] {
        assert!(sends_directly(Locality::Local, AiPreview::Auto, action));
        assert!(!sends_directly(Locality::Remote, AiPreview::Auto, action));
        assert!(!sends_directly(Locality::Local, AiPreview::Always, action));
    }
    for action in [Asked::Suggest, Asked::Ask] {
        assert!(!sends_directly(Locality::Local, AiPreview::Auto, action));
    }
}

fn ai(text: &str) -> AiConfig {
    let previous = Config::default();
    let (config, errors) = Config::parse(text, &previous, Path::new("config.toml"));
    assert_eq!(errors, vec![]);
    config.ai
}

#[test]
fn the_panel_shows_what_is_configured_for_the_choice() {
    let ui = AssistantUi::new(ai(
        "[ai]\nenabled = true\n[ai.providers.a]\ntype = \"codex\"\npreview = \"always\"\n\
         models = [{ name = \"x\" }]\n",
    ));
    assert!(ui.enabled());
    assert_eq!(ui.providers(), vec!["a".to_owned()]);
    let choice = Choice::of("a");
    let (models, default_model) = ui.models(Some(&choice));
    assert!(models.contains(&Some("x".to_owned())));
    assert_eq!(default_model, None);
    let (locality, preview_always, _) = ui.view(Some(&choice));
    assert_eq!(locality, None);
    assert!(preview_always);
}

#[test]
fn nothing_is_shown_for_a_choice_that_is_not_configured() {
    let ui = AssistantUi::new(ai("[ai]\nenabled = false\n"));
    let gone = Choice::of("gone");
    assert!(!ui.enabled());
    assert!(ui.providers().is_empty());
    assert_eq!(ui.models(Some(&gone)), (vec![], None));
    assert_eq!(ui.view(Some(&gone)), (None, false, &[][..]));
    assert!(!ui.reads_images(&gone));
}

#[test]
fn a_pane_asks_what_it_picked_else_the_default_with_its_last_model() {
    let toml = "[ai]\nprovider = \"@last-used\"\n\
                    [ai.providers.a]\ntype = \"codex\"\nmodels = [{ name = \"x\" }]\n\
                    [ai.providers.b]\ntype = \"codex\"\nmodels = [{ name = \"y\" }]\n";
    let of = |provider: &str, model: &str| Choice {
        model: Some(model.to_owned()),
        ..Choice::of(provider)
    };
    let config = ai(toml);
    let last = of("b", "y");
    assert_eq!(choice_of(&config, None, Some(&last)), Some(last.clone()));
    // The default model picked in a pane stays, whatever was used last.
    let picked = Choice::of("b");
    assert_eq!(
        choice_of(&config, Some(&picked), Some(&last)),
        Some(picked.clone())
    );
    // What is no longer configured falls back.
    assert_eq!(
        choice_of(&config, Some(&of("a", "gone")), Some(&last)),
        Some(Choice::of("a"))
    );
    assert_eq!(
        choice_of(&config, Some(&of("gone", "x")), Some(&last)),
        Some(last.clone())
    );
    let fixed = ai(&toml.replace("@last-used", "b"));
    assert_eq!(choice_of(&fixed, None, Some(&last)), Some(Choice::of("b")));
}
