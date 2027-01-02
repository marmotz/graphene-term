use super::*;

fn launch(file: std::ffi::OsString) -> Launch {
    Launch {
        program: "/usr/bin/vim".into(),
        args: vec!["+3".into(), file],
        name: "vim".into(),
        path: Some("/opt/bin:/usr/bin".into()),
        directory: Some("/work".into()),
    }
}

#[test]
fn an_editor_pane_runs_the_command_in_its_directory_with_its_path() {
    let (spec, name) = editor_spec(launch("/work/a b.rs".into())).unwrap();
    assert_eq!(name, "vim");
    assert_eq!(
        spec.program.unwrap(),
        ["/usr/bin/vim", "+3", "/work/a b.rs"]
    );
    assert_eq!(spec.cwd, Some(PathBuf::from("/work")));
    assert_eq!(
        spec.env,
        [("PATH".to_owned(), "/opt/bin:/usr/bin".to_owned())]
    );
}

#[test]
fn an_editor_command_that_is_not_utf8_is_not_run() {
    use std::os::unix::ffi::OsStringExt;
    let file = std::ffi::OsString::from_vec(vec![b'/', 0xff]);
    assert!(matches!(
        editor_spec(launch(file)),
        Err(ToastNotice::EditorNotStarted { name, .. }) if name == "vim"
    ));
}

/// A config directory holding the profile `work`.
fn config_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("graphene-launch-{name}-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("profiles")).unwrap();
    std::fs::write(
        dir.join("profiles/work.toml"),
        format!(
            "command = [\"top\"]\ncwd = {:?}\n[env]\nA = \"1\"",
            dir.display().to_string()
        ),
    )
    .unwrap();
    dir
}

#[test]
fn the_profile_gives_its_command_directory_and_variables() {
    let dir = config_dir("spec");
    let current = Some(PathBuf::from("/"));
    let (spec, name) = launch_spec(Some(&dir), Some("work"), None, current.clone(), None);
    assert_eq!(name.as_deref(), Some("work"));
    assert_eq!(spec.program, Some(vec!["top".to_owned()]));
    assert_eq!(spec.cwd, Some(dir.clone()));
    assert_eq!(spec.env, [("A".to_owned(), "1".to_owned())]);
    // The default applies without a requested profile.
    let (_, name) = launch_spec(Some(&dir), None, Some("work"), current, None);
    assert_eq!(name.as_deref(), Some("work"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn without_a_profile_the_pane_starts_as_before() {
    let current = Some(PathBuf::from("/"));
    for default in [None, Some("gone")] {
        let (spec, name) = launch_spec(None, None, default, current.clone(), None);
        assert_eq!(name, None);
        assert_eq!(
            spec,
            SpawnSpec {
                cwd: current.clone(),
                ..SpawnSpec::default()
            }
        );
    }
}

#[test]
fn a_reopened_pane_keeps_its_saved_directory() {
    let dir = config_dir("reopened");
    let (_, profile) = profiles::resolve(Some(&dir), Some("work"), None, None).unwrap();
    let spec = SpawnSpec::reopened(Some(&profile), Some(PathBuf::from("/")), None);
    assert_eq!(spec.cwd, Some(PathBuf::from("/")));
    assert_eq!(spec.program, Some(vec!["top".to_owned()]));
    assert_eq!(
        SpawnSpec::reopened(Some(&profile), None, None).cwd,
        Some(dir.clone())
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_program_of_the_command_line_wins_over_the_profile() {
    let dir = config_dir("program");
    let (spec, _) = launch_spec(Some(&dir), None, Some("work"), None, None);
    let program = with_program(spec.clone(), Some(vec!["vim".to_owned()]));
    assert_eq!(program.program, Some(vec!["vim".to_owned()]));
    assert_eq!(program.cwd, None);
    assert_eq!(program.env, spec.env);
    assert_eq!(with_program(spec.clone(), None), spec);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn what_a_pane_is_asked_to_start_with_wins_over_the_profile() {
    let dir = config_dir("start");
    let (spec, _) = launch_spec(Some(&dir), None, Some("work"), None, None);
    assert_eq!(PaneStart::default().over(spec.clone()), spec);
    let start = PaneStart {
        cwd: Some("/tmp".into()),
        program: Some(vec!["vim".to_owned()]),
        ..PaneStart::default()
    };
    let started = start.over(spec.clone());
    assert_eq!(started.cwd, Some(PathBuf::from("/tmp")));
    assert_eq!(started.program, Some(vec!["vim".to_owned()]));
    assert_eq!(started.env, spec.env);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_pane_of_an_ssh_host_runs_the_shell_without_the_command_of_the_profile() {
    let mut spec = SpawnSpec::new(None, Some("/tmp".into()), None);
    spec.program = Some(vec!["htop".to_owned()]);
    let started = PaneStart::shell().over(spec);
    assert_eq!(started.program, None);
    assert_eq!(started.cwd, Some(PathBuf::from("/tmp")));
}

#[test]
fn the_ssh_line_quotes_the_host_for_the_shell() {
    assert_eq!(ssh_line("user@server"), "ssh user@server");
    assert_eq!(ssh_line("a;id"), "ssh 'a;id'");
    assert_eq!(ssh_line("[::1]"), "ssh '[::1]'");
}

#[test]
fn only_a_split_inherits_the_font_offset_of_the_active_pane() {
    assert_eq!(NewPane::Split.font_offset(3.0), 3.0);
    assert_eq!(NewPane::Split.font_offset(-2.0), -2.0);
    // A new tab starts at the configured size.
    assert_eq!(NewPane::Tab.font_offset(3.0), 0.0);
}
