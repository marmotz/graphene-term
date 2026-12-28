use super::*;

fn read_text(text: &str) -> (Vec<TriggerConfig>, Vec<ConfigError>) {
    parse(text, &[], Path::new("triggers.toml"))
}

fn reasons(errors: &[ConfigError]) -> Vec<(Option<usize>, ConfigMsg)> {
    errors
        .iter()
        .map(|error| (error.line, (*error.detail).clone()))
        .collect()
}

fn invalid(path: &str, reason: TriggerError) -> ConfigMsg {
    ConfigMsg::InvalidTrigger {
        path: path.to_owned(),
        reason,
    }
}

#[test]
fn a_complete_entry_is_read() {
    let (triggers, errors) = read_text(concat!(
        "[[trigger]]\n",
        "name = \"Deployed\"\n",
        "pattern = 'deployed to (\\w+)'\n",
        "regex = true\n",
        "case_sensitive = true\n",
        "highlight = \"match\"\n",
        "color = \"green\"\n",
        "notify = true\n",
        "bookmark = true\n",
        "enabled = false\n",
    ));
    assert_eq!(errors, Vec::new());
    assert_eq!(
        triggers,
        [TriggerConfig {
            preset: None,
            name: "Deployed".to_owned(),
            pattern: "deployed to (\\w+)".to_owned(),
            regex: true,
            case_sensitive: true,
            highlight: Some(HighlightMode::Match),
            color: TriggerColor::Green,
            notify: true,
            bookmark: true,
            enabled: false,
            index: 0,
        }]
    );
}

#[test]
fn missing_keys_take_their_defaults() {
    let (triggers, errors) = read_text("[[trigger]]\nname = \"a\"\npattern = \"(\"\n");
    assert_eq!(errors, Vec::new());
    let trigger = &triggers[0];
    assert!(!trigger.regex && !trigger.case_sensitive && !trigger.notify);
    assert!(!trigger.bookmark && trigger.enabled);
    assert_eq!(trigger.highlight, None);
    assert_eq!(trigger.color, TriggerColor::Yellow);
}

#[test]
fn a_preset_takes_its_values_and_may_replace_its_actions() {
    let (triggers, errors) = read_text(concat!(
        "[[trigger]]\npreset = \"errors\"\n",
        "[[trigger]]\npreset = \"password\"\nnotify = false\nhighlight = \"match\"\n",
        "color = \"cyan\"\nbookmark = true\n",
    ));
    assert_eq!(errors, Vec::new());
    assert_eq!(triggers[0].preset, Some(TriggerPreset::Errors));
    assert_eq!(triggers[0].highlight, Some(HighlightMode::Line));
    assert_eq!(triggers[0].color, TriggerColor::Red);
    assert!(triggers[0].regex && triggers[0].enabled);
    assert_eq!(
        triggers[0].pattern,
        TriggerPreset::Errors.definition().pattern
    );
    assert!(!triggers[1].notify && triggers[1].bookmark);
    assert_eq!(triggers[1].highlight, Some(HighlightMode::Match));
    assert_eq!(triggers[1].color, TriggerColor::Cyan);
}

#[test]
fn a_preset_ignores_the_keys_of_its_pattern() {
    let (triggers, errors) = read_text(
        "[[trigger]]\npreset = \"errors\"\nname = \"x\"\npattern = \"y\"\nregex = false\n",
    );
    assert_eq!(
        reasons(&errors),
        [
            (
                Some(3),
                invalid("trigger[0].name", TriggerError::NotOnPreset)
            ),
            (
                Some(4),
                invalid("trigger[0].pattern", TriggerError::NotOnPreset)
            ),
            (
                Some(5),
                invalid("trigger[0].regex", TriggerError::NotOnPreset)
            ),
        ]
    );
    assert_eq!(triggers[0].name, "");
    assert!(triggers[0].regex);
}

#[test]
fn an_invalid_entry_is_reported_and_the_others_are_kept() {
    let (triggers, errors) = read_text(concat!(
        "[[trigger]]\nname = \"a\"\npattern = \"(\"\nregex = true\n",
        "[[trigger]]\npreset = \"nope\"\n",
        "[[trigger]]\npattern = \"x\"\n",
        "[[trigger]]\nname = \"b\"\npattern = \"\"\n",
        "[[trigger]]\nname = \"c\"\npattern = \"x\"\ncolor = \"pink\"\n",
        "[[trigger]]\nname = \"d\"\npattern = \"x\"\nnotify = 1\n",
        "[[trigger]]\nname = \"e\"\npattern = \"x\"\nshout = true\n",
    ));
    let names: Vec<_> = triggers
        .iter()
        .map(|t| (t.index, t.name.as_str()))
        .collect();
    assert_eq!(names, [(6, "e")]);
    assert_eq!(
        reasons(&errors),
        [
            (Some(3), invalid("trigger[0].pattern", TriggerError::Regex)),
            (
                Some(6),
                invalid(
                    "trigger[1].preset",
                    TriggerError::Unknown {
                        value: "nope".to_owned(),
                        expected: "errors, warnings, build-finished, password".to_owned(),
                    }
                )
            ),
            (
                Some(7),
                invalid("trigger[2]", TriggerError::MissingKey("name".to_owned()))
            ),
            (
                Some(11),
                invalid("trigger[3].pattern", TriggerError::NotText)
            ),
            (
                Some(15),
                invalid(
                    "trigger[4].color",
                    TriggerError::Unknown {
                        value: "pink".to_owned(),
                        expected: "red, yellow, green, blue, magenta, cyan".to_owned(),
                    }
                )
            ),
            (
                Some(19),
                invalid("trigger[5].notify", TriggerError::NotBoolean)
            ),
            (
                Some(23),
                ConfigMsg::UnknownKey("trigger[6].shout".to_owned())
            ),
        ]
    );
}

#[test]
fn a_syntax_error_keeps_the_previous_triggers() {
    let (previous, _) = read_text("[[trigger]]\npreset = \"errors\"\n");
    let (triggers, errors) = parse("[[trigger]\n", &previous, Path::new("triggers.toml"));
    assert_eq!(triggers, previous);
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].kind, ConfigErrorKind::Syntax);

    let (triggers, errors) = parse("trigger = 1\n", &previous, Path::new("triggers.toml"));
    assert_eq!(triggers, previous);
    assert_eq!(errors.len(), 1);
    assert_eq!(
        *errors[0].detail,
        ConfigMsg::MustBeTableList("trigger".to_owned())
    );
}
