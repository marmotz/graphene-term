use super::*;
use crate::config::Config;

fn temporary(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "graphene-edit-profiles-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn config(dir: &Path) -> String {
    std::fs::read_to_string(dir.join(CONFIG_FILE)).unwrap()
}

fn rule(profile: &str, when: &str) -> RuleEntry {
    RuleEntry {
        profile: profile.to_owned(),
        when: when.to_owned(),
    }
}

fn set(name: &str, path: &[&str], value: Option<ProfileValue>) -> ProfileOp {
    ProfileOp::Set {
        name: name.to_owned(),
        path: path.iter().map(|key| (*key).to_owned()).collect(),
        value,
    }
}

#[test]
fn profile_files_are_created_edited_copied_and_deleted() {
    let dir = temporary("files");
    ProfileOp::Create("work".into()).write(&dir).unwrap();
    assert!(ProfileOp::Create("work".into()).write(&dir).is_err());
    let file = dir.join("profiles/work.toml");
    std::fs::write(&file, "# mine\ntheme = \"a\" # kept\n").unwrap();
    for op in [
        set("work", &["theme"], Some(ProfileValue::Text("b".into()))),
        set(
            "work",
            &["command"],
            Some(ProfileValue::List(vec!["ssh".into(), "prod".into()])),
        ),
        set("work", &["env", "A"], Some(ProfileValue::Text("1".into()))),
        set("work", &["font", "size"], Some(ProfileValue::Float(14.0))),
        set(
            "work",
            &["tab_color"],
            Some(ProfileValue::Text("cyan".into())),
        ),
        set(
            "work",
            &["colors", "normal", "red"],
            Some(ProfileValue::Text("#ff0000".into())),
        ),
    ] {
        op.write(&dir).unwrap();
    }
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.starts_with("# mine\ntheme = \"b\" # kept\n"), "{text}");
    let (profile, errors) = profiles::parse(&text, &file, None);
    assert_eq!(errors, []);
    assert_eq!(
        profile.tab_color.map(|color| color.to_string()).as_deref(),
        Some("cyan")
    );
    assert_eq!(profile.command, Some(vec!["ssh".into(), "prod".into()]));
    assert_eq!(profile.env, [("A".to_owned(), "1".to_owned())]);
    assert_eq!(profile.colors.len(), 1);

    set("work", &["env", "A"], None).write(&dir).unwrap();
    ProfileOp::Duplicate {
        from: "work".into(),
        to: "copy".into(),
    }
    .write(&dir)
    .unwrap();
    assert_eq!(profiles::list(&dir), ["copy", "work"]);
    ProfileOp::Delete("copy".into()).write(&dir).unwrap();
    assert_eq!(profiles::list(&dir), ["work"]);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn renaming_and_deleting_follow_the_default_profile_and_the_rules() {
    let dir = temporary("rename");
    std::fs::write(
            dir.join(CONFIG_FILE),
            "[profiles]\ndefault = \"a\" # main\n\n[[profiles.rules]]\nprofile = \"a\"\nwhen = 'user == \"root\"'\n",
        )
        .unwrap();
    ProfileOp::Create("a".into()).write(&dir).unwrap();
    ProfileOp::Create("other".into()).write(&dir).unwrap();
    let rename = |from: &str, to: &str| ProfileOp::Rename {
        from: from.to_owned(),
        to: to.to_owned(),
    };
    assert!(rename("a", "other").write(&dir).is_err());
    rename("a", "b").write(&dir).unwrap();
    assert!(
        config(&dir).contains("default = \"b\" # main"),
        "{}",
        config(&dir)
    );
    assert_eq!(read_rules(&dir), [rule("b", "user == \"root\"")]);
    ProfileOp::Delete("b".into()).write(&dir).unwrap();
    assert!(!config(&dir).contains("default"), "{}", config(&dir));
    // The rule stays: its expression is the user's.
    assert_eq!(read_rules(&dir).len(), 1);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn renaming_a_profile_follows_the_layouts_and_the_shortcuts() {
    let dir = temporary("rename-references");
    ProfileOp::Create("a".into()).write(&dir).unwrap();
    std::fs::create_dir_all(dir.join("layouts")).unwrap();
    std::fs::write(
            dir.join("layouts/dev.toml"),
            "[[tab]]\n[tab.split]\ndirection = \"right\"\n\n[tab.split.first]\nprofile = \"a\" # kept\n\n[tab.split.second]\nprofile = \"other\"\nenv = { profile = \"a\" }\n\n[[tab]]\npane = { profile = \"a\" }\n",
        )
        .unwrap();
    std::fs::write(dir.join("layouts/broken.toml"), "[[tab]\n").unwrap();
    std::fs::write(
            dir.join("keybindings.toml"),
            "[keybindings]\n\"Ctrl+Alt+A\" = \"new_tab_profile:a\"\n\"Ctrl+Alt+B\" = \"split_right_profile:a\"\n\"Ctrl+Alt+C\" = \"split_down_profile:a\"\n\"Ctrl+Alt+D\" = \"open_layout:a\"\n",
        )
        .unwrap();
    ProfileOp::Rename {
        from: "a".into(),
        to: "b".into(),
    }
    .write(&dir)
    .unwrap();
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap();
    let layout = read("layouts/dev.toml");
    assert!(layout.contains("profile = \"b\" # kept"), "{layout}");
    assert!(layout.contains("pane = { profile = \"b\" }"), "{layout}");
    assert!(layout.contains("env = { profile = \"a\" }"), "{layout}");
    assert_eq!(read("layouts/broken.toml"), "[[tab]\n");
    let keys = read("keybindings.toml");
    for action in ["new_tab", "split_right", "split_down"] {
        assert!(keys.contains(&format!("{action}_profile:b")), "{keys}");
    }
    assert!(keys.contains("open_layout:a"), "{keys}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rules_are_added_edited_reordered_and_removed_keeping_comments() {
    let dir = temporary("rules");
    std::fs::write(
            dir.join(CONFIG_FILE),
            "[font]\nsize = 12\n\n# first\n[[profiles.rules]]\nprofile = \"a\"\nwhen = 'user == \"a\"' # why\n\n# second\n[[profiles.rules]]\nprofile = \"b\"\nwhen = 'user == \"b\"'\n\n[window]\npadding = 4\n",
        )
        .unwrap();
    ProfileOp::MoveRule { index: 1, up: true }
        .write(&dir)
        .unwrap();
    let text = config(&dir);
    assert!(
        text.find("# second").unwrap() < text.find("# first").unwrap(),
        "{text}"
    );
    assert!(
        text.find("# first").unwrap() < text.find("[window]").unwrap(),
        "{text}"
    );
    assert_eq!(read_rules(&dir)[0].profile, "b");
    ProfileOp::MoveRule {
        index: 0,
        up: false,
    }
    .write(&dir)
    .unwrap();
    assert_eq!(read_rules(&dir)[0].profile, "a");
    // Out of range: nothing moves.
    ProfileOp::MoveRule { index: 0, up: true }
        .write(&dir)
        .unwrap();
    ProfileOp::SetRuleWhen {
        index: 0,
        when: "user == \"z\"".into(),
    }
    .write(&dir)
    .unwrap();
    ProfileOp::SetRuleProfile {
        index: 1,
        profile: "c".into(),
    }
    .write(&dir)
    .unwrap();
    ProfileOp::AddRule(rule("d", "host == \"x\""))
        .write(&dir)
        .unwrap();
    assert!(config(&dir).contains("# why"), "{}", config(&dir));
    assert_eq!(
        read_rules(&dir),
        [
            rule("a", "user == \"z\""),
            rule("c", "user == \"b\""),
            rule("d", "host == \"x\""),
        ]
    );
    ProfileOp::RemoveRule(1).write(&dir).unwrap();
    assert_eq!(read_rules(&dir).len(), 2);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_first_rule_goes_after_the_commented_defaults_and_is_read() {
    let dir = temporary("first-rule");
    ProfileOp::AddRule(rule("a", "user == \"root\""))
        .write(&dir)
        .unwrap();
    let text = config(&dir);
    assert!(text.starts_with(&default_file_text()), "{text}");
    let (parsed, errors) = Config::parse(&text, &Config::default(), &dir.join(CONFIG_FILE));
    assert_eq!(errors, []);
    assert_eq!(parsed.profiles.rules.len(), 1);

    std::fs::write(
        dir.join(CONFIG_FILE),
        "[profiles]\nrules = [{ profile = \"a\", when = 'user == \"a\"' }]\n",
    )
    .unwrap();
    ProfileOp::AddRule(rule("b", "user == \"b\""))
        .write(&dir)
        .unwrap();
    assert_eq!(read_rules(&dir).len(), 2);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_rule_cannot_be_written_over_a_value_of_another_type() {
    let dir = temporary("wrong-type");
    for (text, key, detail) in [
        (
            "profiles = 1\n",
            "profiles",
            ConfigMsg::MustBeTable("profiles".to_owned()),
        ),
        (
            "[profiles]\nrules = 1\n",
            "profiles.rules",
            ConfigMsg::MustBeTableList("profiles.rules".to_owned()),
        ),
    ] {
        std::fs::write(dir.join(CONFIG_FILE), text).unwrap();
        let error = ProfileOp::AddRule(rule("work", "host:a"))
            .write(&dir)
            .unwrap_err();
        assert_eq!(error.key.as_deref(), Some(key));
        assert_eq!(*error.detail, detail);
        assert_eq!(config(&dir), text);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
