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

#[test]
fn a_pane_asks_what_it_picked_else_the_default_with_its_last_model() {
    let toml = "[ai]\nprovider = \"@last-used\"\n\
                    [ai.providers.a]\ntype = \"codex\"\nmodels = [{ name = \"x\" }]\n\
                    [ai.providers.b]\ntype = \"codex\"\nmodels = [{ name = \"y\" }]\n";
    let config = |text: &str| {
        let previous = Config::default();
        let (config, errors) = Config::parse(text, &previous, Path::new("config.toml"));
        assert_eq!(errors, vec![]);
        config.ai
    };
    let of = |provider: &str, model: &str| Choice {
        model: Some(model.to_owned()),
        ..Choice::of(provider)
    };
    let ai = config(toml);
    let last = of("b", "y");
    assert_eq!(choice_of(&ai, None, Some(&last)), Some(last.clone()));
    // The default model picked in a pane stays, whatever was used last.
    let picked = Choice::of("b");
    assert_eq!(
        choice_of(&ai, Some(&picked), Some(&last)),
        Some(picked.clone())
    );
    // What is no longer configured falls back.
    assert_eq!(
        choice_of(&ai, Some(&of("a", "gone")), Some(&last)),
        Some(Choice::of("a"))
    );
    assert_eq!(
        choice_of(&ai, Some(&of("gone", "x")), Some(&last)),
        Some(last.clone())
    );
    let fixed = config(&toml.replace("@last-used", "b"));
    assert_eq!(choice_of(&fixed, None, Some(&last)), Some(Choice::of("b")));
}
