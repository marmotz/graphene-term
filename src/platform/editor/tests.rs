use super::*;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("graphene-editor-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temporary directory");
    dir
}

fn file(dir: &Path, name: &str, content: &[u8]) -> PathBuf {
    let file = dir.join(name);
    std::fs::write(&file, content).expect("test file");
    file
}

fn target(file: &Path, line: Option<u32>, column: Option<u32>) -> FileTarget<'_> {
    FileTarget {
        file,
        line,
        column,
        directory: None,
    }
}

fn editor(command: &str) -> Variables<'_> {
    Variables {
        editor: Some(command),
        ..Variables::default()
    }
}

fn rule(extension: &str, command: &str, mode: OpenMode) -> OpenRule {
    OpenRule {
        extensions: vec![extension.to_owned()],
        command: command.to_owned(),
        mode,
    }
}

fn launch(plan: Plan) -> (bool, Launch) {
    match plan {
        Plan::Pane(launch) => (true, launch),
        Plan::External(launch) => (false, launch),
        Plan::Desktop(file) => panic!("opened by the desktop: {}", file.display()),
    }
}

fn args(launch: &Launch) -> Vec<String> {
    launch
        .args
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect()
}

#[test]
fn a_rule_wins_over_the_content_and_the_variables() {
    let dir = temp_dir("rule");
    let image = file(&dir, "a.PNG", b"\x89PNG\0\0");
    let rules = [
        rule("png", "gimp {file}", OpenMode::External),
        rule("png", "other", OpenMode::Pane),
    ];
    let (pane, launch) = launch(plan(&rules, target(&image, None, None), editor("vim")));
    assert!(!pane);
    assert_eq!(launch.name, "gimp");
    assert_eq!(launch.args, [image.as_os_str()]);
}

#[test]
fn a_file_that_is_not_text_goes_to_the_desktop() {
    let dir = temp_dir("binary");
    for (name, content) in [("a.bin", &b"ab\0cd"[..]), ("a.pdf", b"%PDF-1.7\n")] {
        let binary = file(&dir, name, content);
        assert_eq!(
            plan(&[], target(&binary, Some(3), None), editor("vim")),
            Plan::Desktop(binary.clone())
        );
    }
}

#[test]
fn empty_and_utf16_files_are_text() {
    let dir = temp_dir("text");
    for (name, content) in [
        ("empty", &b""[..]),
        ("le", b"\xff\xfea\0"),
        ("be", b"\xfe\xff\0a"),
    ] {
        let text = file(&dir, name, content);
        let (pane, _) = launch(plan(&[], target(&text, None, None), editor("vim")));
        assert!(pane, "{name}");
    }
}

#[test]
fn visual_wins_over_editor_and_neither_means_the_desktop() {
    let dir = temp_dir("variables");
    let text = file(&dir, "a.txt", b"a");
    let both = Variables {
        visual: Some("nano"),
        editor: Some("vim"),
        path: None,
    };
    assert_eq!(
        launch(plan(&[], target(&text, None, None), both)).1.name,
        "nano"
    );
    let empty_visual = Variables {
        visual: Some(""),
        ..both
    };
    assert_eq!(
        launch(plan(&[], target(&text, None, None), empty_visual))
            .1
            .name,
        "vim"
    );
    for variables in [Variables::default(), editor("  "), editor("vim 'open")] {
        assert_eq!(
            plan(&[], target(&text, None, None), variables),
            Plan::Desktop(text.clone())
        );
    }
}

#[test]
fn known_editors_are_given_the_line_in_their_syntax() {
    let dir = temp_dir("syntax");
    let text = file(&dir, "a.rs", b"a");
    let path = text.to_string_lossy().into_owned();
    let suffixed = format!("{path}:12:5");
    let jetbrains = ["--line", "12", "--column", "5", &path];
    let cases: &[(&[&str], bool, Vec<&str>)] = &[
        (&["vim", "vi", "nvim"], true, vec!["+12", &path]),
        (&["nano"], true, vec!["+12,5", &path]),
        (&["micro", "kak"], true, vec!["+12:5", &path]),
        (&["hx", "helix"], true, vec![&suffixed]),
        (&["emacs", "emacsclient"], false, vec!["+12:5", &path]),
        (
            &["code", "code-insiders", "codium", "cursor", "windsurf"],
            false,
            vec!["-g", &suffixed],
        ),
        (&["zed", "zeditor", "subl"], false, vec![&suffixed]),
        (
            &[
                "idea",
                "webstorm",
                "phpstorm",
                "pycharm",
                "clion",
                "goland",
                "rustrover",
                "rider",
                "rubymine",
            ],
            false,
            jetbrains.to_vec(),
        ),
        (&["kate"], false, vec!["-l", "12", "-c", "5", &path]),
        (&["gvim"], false, vec!["+12", &path]),
        (&["gedit"], false, vec!["+12:5", &path]),
        (&["gnome-text-editor"], false, vec![&path, "+12:5"]),
    ];
    for (names, in_pane, expected) in cases {
        for name in *names {
            let program = format!("/opt/bin/{name}");
            let (pane, with_line) = launch(plan(
                &[],
                target(&text, Some(12), Some(5)),
                editor(&program),
            ));
            assert_eq!(pane, *in_pane, "{name}");
            assert_eq!(args(&with_line), *expected, "{name}");
            assert_eq!(with_line.name, *name);
            let (_, without) = launch(plan(&[], target(&text, None, None), editor(name)));
            assert_eq!(args(&without), [path.as_str()], "{name}");
        }
    }
}

#[test]
fn a_line_without_a_column_takes_the_first_one() {
    let dir = temp_dir("column");
    let text = file(&dir, "a.rs", b"a");
    let (_, launch) = launch(plan(&[], target(&text, Some(3), None), editor("nano")));
    assert_eq!(args(&launch)[0], "+3,1");
}

#[test]
fn emacs_runs_in_a_pane_without_a_window_system() {
    let dir = temp_dir("emacs");
    let text = file(&dir, "a.el", b"a");
    for command in ["emacs -nw", "emacsclient -t", "emacsclient -tty"] {
        let (pane, launch) = launch(plan(&[], target(&text, Some(2), None), editor(command)));
        assert!(pane, "{command}");
        assert_eq!(args(&launch)[1], "+2:1");
    }
}

#[test]
fn an_unknown_editor_is_given_the_file_in_a_pane() {
    let dir = temp_dir("unknown");
    let text = file(&dir, "a.txt", b"a");
    let (pane, launch) = launch(plan(
        &[],
        target(&text, Some(12), Some(5)),
        editor("ed -p '> '"),
    ));
    assert!(pane);
    assert_eq!(args(&launch), ["-p", "> ", &text.to_string_lossy()]);
}

#[test]
fn markers_are_replaced_and_the_mode_of_a_rule_is_kept() {
    let dir = temp_dir("markers");
    let text = file(&dir, "a.md", b"a");
    let path = text.to_string_lossy().into_owned();
    let rules = [rule(
        "md",
        "nvim '+call cursor({line},{column})' --log={file}.log",
        OpenMode::External,
    )];
    let (pane, placed) = launch(plan(
        &rules,
        target(&text, None, None),
        Variables::default(),
    ));
    assert!(!pane);
    assert_eq!(
        args(&placed),
        ["+call cursor(1,1)".to_owned(), format!("--log={path}.log")]
    );
    let rules = [rule("md", "code", OpenMode::Pane)];
    let (pane, placed) = launch(plan(
        &rules,
        target(&text, Some(4), None),
        Variables::default(),
    ));
    assert!(pane);
    assert_eq!(args(&placed), ["-g".to_owned(), format!("{path}:4:1")]);
}

#[test]
fn a_hostile_file_name_stays_one_argument() {
    let dir = temp_dir("hostile");
    let text = file(&dir, "$(touch x); `y` {line} 'z'.txt", b"a");
    let rules = [rule("txt", "vim +{line} {file}", OpenMode::Auto)];
    let (_, launch) = launch(plan(
        &rules,
        target(&text, Some(7), None),
        Variables::default(),
    ));
    assert_eq!(launch.args, [OsStr::new("+7"), text.as_os_str()]);
}

#[test]
fn the_program_is_looked_up_in_the_path_of_the_shell() {
    let dir = temp_dir("path");
    let text = file(&dir, "a.txt", b"a");
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).expect("bin directory");
    let program = file(&bin, "my-editor", b"#!/bin/sh\n");
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("executable");
    for path in [bin.to_string_lossy().into_owned(), "bin".to_owned()] {
        let variables = Variables {
            path: Some(&path),
            editor: Some("my-editor"),
            visual: None,
        };
        let mut target = target(&text, None, None);
        target.directory = Some(&dir);
        let (_, launch) = launch(plan(&[], target, variables));
        assert_eq!(launch.program, program, "{path}");
        assert_eq!(launch.path.as_deref(), Some(path.as_str()));
        assert_eq!(launch.directory.as_deref(), Some(dir.as_path()));
        let command = command(&launch);
        assert_eq!(command.get_current_dir(), Some(dir.as_path()));
        assert!(
            command
                .get_envs()
                .any(|(name, value)| name == "PATH" && value == Some(OsStr::new(&path)))
        );
    }
    let missing = Variables {
        path: Some("/nonexistent"),
        editor: Some("my-editor"),
        visual: None,
    };
    let (_, launch) = launch(plan(&[], target(&text, None, None), missing));
    assert_eq!(launch.program, PathBuf::from("my-editor"));
}

#[test]
fn a_program_that_does_not_start_is_reported() {
    let program = |program: &str| Launch {
        program: PathBuf::from(program),
        args: Vec::new(),
        directory: None,
        path: None,
        name: program.to_owned(),
    };
    assert!(launch_external(program("/nonexistent/editor")).is_err());
    assert!(launch_external(program("true")).is_ok());
}
