use super::*;

fn configs(text: &str) -> Vec<TriggerConfig> {
    let (configs, errors) = crate::config::parse_triggers(text);
    assert_eq!(errors, Vec::new());
    configs
}

#[test]
fn only_enabled_entries_are_compiled_with_stable_ids_and_names() {
    let configs = configs(concat!(
        "[[trigger]]\nname = \"a\"\npattern = \"x\"\nenabled = false\n",
        "[[trigger]]\npreset = \"password\"\n",
        "[[trigger]]\nname = \"b\"\npattern = \"y\"\n",
    ));
    let triggers = Triggers::default().updated(&configs, Lang::Fr);
    let ids: Vec<_> = triggers.list().iter().map(|trigger| trigger.id).collect();
    assert_eq!(
        ids,
        [
            TriggerId::Preset(TriggerPreset::Password),
            TriggerId::User(2)
        ]
    );
    assert_eq!(triggers.list()[0].name, "Demande de mot de passe");
    assert_eq!(triggers.list()[1].name, "b");
    assert!(triggers.list()[0].notify);
}

#[test]
fn the_generation_only_changes_with_the_set() {
    let one = configs("[[trigger]]\nname = \"a\"\npattern = \"x\"\n");
    let empty = Triggers::default().updated(&[], Lang::EnUs);
    assert_eq!(empty.generation(), 0);
    let first = empty.updated(&one, Lang::EnUs);
    assert_eq!(first.generation(), 1);
    assert_eq!(first.updated(&one, Lang::Fr).generation(), 1);
    assert_eq!(first.updated(&[], Lang::EnUs).generation(), 2);
    // A translated name is part of the set.
    let preset = configs("[[trigger]]\npreset = \"errors\"\n");
    let english = empty.updated(&preset, Lang::EnUs);
    assert_eq!(english.updated(&preset, Lang::Fr).generation(), 2);
}
