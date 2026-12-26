use super::*;

/// A config directory holding the profile `work`.
fn config_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("graphene-leaf-{name}-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("profiles")).unwrap();
    std::fs::write(
        dir.join("profiles/work.toml"),
        "command = [\"ssh\", \"work\"]\n[env]\nA = \"1\"\nB = \"2\"\n",
    )
    .unwrap();
    dir
}

#[test]
fn the_startup_setting_decides_what_a_window_opens() {
    let opening_of = |startup| {
        let mut config = Config::default();
        config.window.startup = startup;
        config.layouts.default = Some("dev".into());
        opening(&config, None, WindowKind::Normal, false, false)
    };
    assert_eq!(opening_of(WindowStartup::Fresh), Opening::Fresh);
    assert_eq!(opening_of(WindowStartup::Session), Opening::Fresh);
    assert_eq!(
        opening_of(WindowStartup::Layout),
        Opening::Layout(Some("dev".into()))
    );
    assert_eq!(opening_of(WindowStartup::Picker), Opening::Picker);
}

#[test]
fn a_requested_layout_wins_and_other_launches_ask_nothing() {
    let mut config = Config::default();
    config.window.startup = WindowStartup::Picker;
    let requested = opening(&config, Some("ops".into()), WindowKind::Normal, true, false);
    assert_eq!(requested, Opening::Layout(Some("ops".into())));
    for (kind, own_content, reopened) in [
        (WindowKind::Quick, false, false),
        (WindowKind::Normal, true, false),
        (WindowKind::Normal, false, true),
    ] {
        let found = opening(&config, None, kind, own_content, reopened);
        assert_eq!(found, Opening::Fresh, "{kind:?} {own_content} {reopened}");
    }
    config.window.startup = WindowStartup::Layout;
    let unset = opening(&config, None, WindowKind::Normal, false, false);
    assert_eq!(unset, Opening::Layout(None));
}

#[test]
fn a_leaf_wins_over_its_profile() {
    let dir = config_dir("over");
    let leaf = LeafSpec {
        profile: Some("work".into()),
        command: Some(vec!["htop".into()]),
        cwd: Some(dir.join("gone")),
        env: vec![("B".into(), "3".into())],
        focus: false,
    };
    let spawn = leaf_spawn(Some(&dir), &leaf, None, Some("/".into()), None);
    assert_eq!(spawn.spec.program, None);
    assert_eq!(spawn.line.as_deref(), Some("htop"));
    // A directory that is gone gives its nearest parent.
    assert_eq!(spawn.spec.cwd.as_deref(), Some(dir.as_path()));
    assert_eq!(
        spawn.spec.env,
        [("A".into(), "1".into()), ("B".into(), "3".into())]
    );
    assert_eq!(spawn.profile.as_deref(), Some("work"));
    assert_eq!(spawn.missing_profile, None);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_leaf_without_profile_takes_the_default_one_and_the_current_directory() {
    let dir = config_dir("default");
    let spawn = leaf_spawn(
        Some(&dir),
        &LeafSpec::default(),
        Some("work"),
        Some("/".into()),
        None,
    );
    assert_eq!(
        spawn.spec.program,
        Some(vec!["ssh".to_owned(), "work".into()])
    );
    assert_eq!(spawn.spec.cwd, Some("/".into()));
    assert_eq!(spawn.profile.as_deref(), Some("work"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_command_of_a_leaf_is_a_line_of_the_shell() {
    let line = |words: &[&str]| {
        command_line(
            &words
                .iter()
                .map(|word| (*word).to_owned())
                .collect::<Vec<_>>(),
        )
    };
    assert_eq!(line(&["ssh", "user@host"]), "ssh user@host");
    assert_eq!(
        line(&["echo", "a b", "it's", "", "$HOME"]),
        r"echo 'a b' 'it'\''s' '' '$HOME'"
    );
}

#[test]
fn a_profile_without_file_is_reported_and_kept() {
    let dir = config_dir("missing");
    let leaf = LeafSpec {
        profile: Some("prod".into()),
        ..LeafSpec::default()
    };
    let spawn = leaf_spawn(Some(&dir), &leaf, Some("work"), None, None);
    assert_eq!(spawn.spec.program, None);
    assert_eq!(spawn.profile.as_deref(), Some("prod"));
    assert_eq!(spawn.missing_profile.as_deref(), Some("prod"));
    std::fs::remove_dir_all(&dir).unwrap();
}
