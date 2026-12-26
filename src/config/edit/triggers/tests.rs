use std::path::PathBuf;

use super::*;
use crate::config::parse_triggers;
use crate::timeline::triggers::{HighlightMode, TriggerColor};

fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "graphene-trigger-edit-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(name: &str, before: &str, ops: &[TriggerOp]) -> String {
    let dir = dir(name);
    if !before.is_empty() {
        std::fs::write(dir.join(TRIGGERS_FILE), before).unwrap();
    }
    for op in ops {
        op.write(&dir).unwrap();
    }
    let text = std::fs::read_to_string(dir.join(TRIGGERS_FILE)).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let (_, errors) = parse_triggers(&text);
    assert_eq!(errors, vec![], "{text}");
    text
}

fn trigger(name: &str) -> Box<TriggerConfig> {
    Box::new(TriggerConfig {
        preset: None,
        name: name.to_owned(),
        pattern: "done".to_owned(),
        regex: false,
        case_sensitive: false,
        highlight: Some(HighlightMode::Line),
        color: TriggerColor::Green,
        notify: true,
        bookmark: false,
        enabled: true,
        index: 0,
    })
}

const FILE: &str = "# My triggers.\n\n# first\n[[trigger]]\nname = \"a\"\npattern = \"a\"\n\n\
        # second\n[[trigger]]\nname = \"b\"\npattern = \"b\" # keep\n";

#[test]
fn a_trigger_is_added_after_the_others_and_to_a_missing_file() {
    let text = run("add-missing", "", &[TriggerOp::Add(trigger("x"))]);
    assert_eq!(
        text,
        "[[trigger]]\nname = \"x\"\npattern = \"done\"\nhighlight = \"line\"\n\
             color = \"green\"\nnotify = true\n"
    );
    let text = run("add", FILE, &[TriggerOp::Add(trigger("x"))]);
    assert!(text.starts_with(FILE), "{text}");
    assert_eq!(parse_triggers(&text).0.len(), 3);
}

#[test]
fn an_added_trigger_follows_the_comments_ending_the_file() {
    let text = run(
        "add-trailing",
        "# only a comment\n",
        &[TriggerOp::Add(trigger("x"))],
    );
    assert!(text.starts_with("# only a comment\n"), "{text}");
}

#[test]
fn a_replaced_trigger_keeps_the_comments() {
    let mut replacement = trigger("renamed");
    replacement.enabled = false;
    replacement.highlight = None;
    let text = run(
        "replace",
        FILE,
        &[TriggerOp::Replace {
            index: 1,
            trigger: replacement,
        }],
    );
    assert!(text.contains("# first\n"), "{text}");
    assert!(text.contains("# second\n"), "{text}");
    assert!(text.contains("pattern = \"done\" # keep"), "{text}");
    let (triggers, _) = parse_triggers(&text);
    assert_eq!(triggers[1].name, "renamed");
    assert!(!triggers[1].enabled);
    assert!(!text.contains("color"), "{text}");
}

#[test]
fn a_removed_trigger_takes_its_comment_and_leaves_the_header() {
    let text = run("remove-first", FILE, &[TriggerOp::Remove(0)]);
    assert!(text.starts_with("# My triggers.\n\n# second\n"), "{text}");
    assert!(!text.contains("# first"), "{text}");

    let text = run("remove-last", FILE, &[TriggerOp::Remove(1)]);
    assert!(!text.contains("# second"), "{text}");
    assert!(text.contains("# My triggers."), "{text}");

    let text = run(
        "remove-all",
        FILE,
        &[TriggerOp::Remove(1), TriggerOp::Remove(0)],
    );
    assert!(text.contains("# My triggers."), "{text}");
    assert!(!text.contains("[[trigger]]"), "{text}");
}

#[test]
fn a_trigger_is_turned_off_and_on_by_its_enabled_key() {
    let off = TriggerOp::SetEnabled {
        index: 0,
        enabled: false,
    };
    let text = run("off", FILE, std::slice::from_ref(&off));
    assert!(!parse_triggers(&text).0[0].enabled);
    let on = TriggerOp::SetEnabled {
        index: 0,
        enabled: true,
    };
    assert_eq!(run("on", FILE, &[off, on]), FILE);
}

#[test]
fn a_built_in_trigger_without_override_is_added_then_removed() {
    let enable = TriggerOp::EnablePreset(TriggerPreset::Errors);
    let text = run("preset-on", "", std::slice::from_ref(&enable));
    assert_eq!(text, "[[trigger]]\npreset = \"errors\"\n");
    let disable = TriggerOp::DisablePreset(TriggerPreset::Errors);
    let text = run("preset-off", "", &[enable, disable]);
    assert!(!text.contains("errors"), "{text}");
}

#[test]
fn a_built_in_trigger_with_overrides_is_disabled_and_enabled_again() {
    let before = "[[trigger]]\npreset = \"errors\"\nnotify = true\n";
    let disable = TriggerOp::DisablePreset(TriggerPreset::Errors);
    let text = run("override-off", before, std::slice::from_ref(&disable));
    assert!(text.contains("enabled = false"), "{text}");
    assert!(text.contains("notify = true"), "{text}");
    let enable = TriggerOp::EnablePreset(TriggerPreset::Errors);
    assert_eq!(run("override-on", before, &[disable, enable]), before);
}

#[test]
fn a_file_that_is_not_toml_is_left_untouched() {
    let dir = dir("broken");
    std::fs::write(dir.join(TRIGGERS_FILE), "[[trigger]\n").unwrap();
    let error = TriggerOp::Remove(0).write(&dir).unwrap_err();
    assert_eq!(error.kind, ConfigErrorKind::Syntax);
    assert_eq!(
        std::fs::read_to_string(dir.join(TRIGGERS_FILE)).unwrap(),
        "[[trigger]\n"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_trigger_cannot_be_added_over_a_value_of_another_type() {
    let dir = dir("wrong-type");
    std::fs::write(dir.join(TRIGGERS_FILE), "trigger = 1\n").unwrap();
    let error = TriggerOp::Add(trigger("x")).write(&dir).unwrap_err();
    assert_eq!(error.key.as_deref(), Some("trigger"));
    assert_eq!(
        *error.detail,
        ConfigMsg::MustBeTableList("trigger".to_owned())
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
