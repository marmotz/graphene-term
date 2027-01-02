use super::*;

#[test]
fn saving_the_marks_of_a_pane_does_not_deadlock() {
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let timeline = Mutex::new(Timeline::new(100));
        let _ = sender.send(saved_state(&timeline));
    });
    let marks = receiver
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("the timeline must be locked once");
    assert_eq!(marks, PaneLayout::default());
}

#[test]
fn a_pane_taken_back_keeps_what_its_layout_saved_of_its_timeline() {
    let saved = PaneLayout {
        token: "token".to_owned(),
        restored: vec![crate::state::history::Fingerprint([7; 32])],
        ..PaneLayout::default()
    };

    let timeline = attached_timeline(100, &saved);

    assert_eq!(saved_state(&timeline).restored, saved.restored);
}

#[test]
fn tmux_answers_the_queries_of_its_programs() {
    assert!(answers_the_program(&Event::PtyWrite(String::new())));
    assert!(answers_the_program(&Event::ColorRequest(
        0,
        Arc::new(|_| String::new())
    )));
    assert!(!answers_the_program(&Event::Wakeup));
    assert!(!answers_the_program(&Event::Bell));
    assert!(!answers_the_program(&Event::Title(String::new())));
}

#[test]
fn an_editor_pane_counts_as_running_its_editor() {
    let vim = || Some("vim".to_owned());
    assert_eq!(running_program(None, Some("vim")), vim());
    assert_eq!(running_program(vim(), Some("nano")), vim());
    assert_eq!(running_program(None, None), None);
}

/// The detached window `id`, its layout one of `kind`; without layout for `None`.
fn detached(id: u64, kind: Option<WindowKind>) -> DetachedWindow {
    let panes = vec![ServerPaneId(id)];
    let layout = kind.map_or_else(String::new, |kind| {
        let state = crate::state::window_state::WindowState {
            width: 800,
            height: 600,
            maximized: false,
        };
        let mut layout = Layout::fallback(&panes, state);
        layout.window.kind = kind;
        layout.to_blob()
    });
    DetachedWindow {
        id: WindowId(id),
        detached_at_ms: 0,
        layout,
        panes,
    }
}

/// The ids [`pick_detached`] takes back and reopens, the quick terminal's window
/// being the most recent of three.
fn picked(wanted: Option<u64>, quick_runs: bool) -> (Option<u64>, Vec<u64>) {
    let windows = vec![
        detached(3, Some(WindowKind::Quick)),
        detached(2, Some(WindowKind::Normal)),
        detached(1, None),
    ];
    let (taken, others) = pick_detached(windows, wanted.map(WindowId), quick_runs);
    (
        taken.map(|window| window.id.0),
        others.iter().map(|window| window.id.0).collect(),
    )
}

#[test]
fn the_window_of_a_running_quick_terminal_is_left_to_it() {
    assert_eq!(picked(None, true), (Some(2), vec![1]));
    // After a crash, nothing else would take it back.
    assert_eq!(picked(None, false), (Some(3), vec![2, 1]));
    let alone = vec![detached(3, Some(WindowKind::Quick))];
    let (taken, others) = pick_detached(alone, None, true);
    assert!(taken.is_none() && others.is_empty());
}

#[test]
fn a_given_window_is_taken_back_alone_or_not_at_all() {
    for quick_runs in [false, true] {
        assert_eq!(picked(Some(1), quick_runs), (Some(1), vec![]));
        assert_eq!(picked(Some(3), quick_runs), (Some(3), vec![]));
        assert_eq!(picked(Some(9), quick_runs), (None, vec![]));
    }
}

#[test]
fn session_tokens_are_32_hex_characters_and_differ() {
    let (a, b) = (session_token(), session_token());
    for token in [&a, &b] {
        assert_eq!(token.len(), 32);
        assert!(token.bytes().all(|c| c.is_ascii_hexdigit()));
    }
    assert_ne!(a, b);
}

#[test]
fn remote_panes_start_in_the_window_directory_unless_told_otherwise() {
    let window = Some(PathBuf::from("/home/user/project"));
    assert_eq!(remote_cwd(None, window.clone()), window);
    assert_eq!(
        remote_cwd(Some(PathBuf::from("/tmp")), window),
        Some(PathBuf::from("/tmp"))
    );
    assert_eq!(remote_cwd(None, None), None);
}

#[test]
fn a_pane_of_the_window_itself_has_no_id() {
    let env = HashMap::from([
        ("TERM".to_owned(), "xterm-256color".to_owned()),
        (PANE_ID_VAR.to_owned(), "of-another-pane".to_owned()),
    ]);
    let env = local_env(env);
    assert_eq!(env[PANE_ID_VAR], "");
    assert_eq!(env["TERM"], "xterm-256color");
}

#[test]
fn hex_is_lowercase_and_padded() {
    assert_eq!(hex(&[0x00, 0x0f, 0xab]), "000fab");
}

fn injection() -> Option<shell_integration::Injection> {
    Some(shell_integration::Injection {
        program: "/bin/zsh".to_owned(),
        args: vec!["-l".to_owned()],
        env: vec![("ZDOTDIR".to_owned(), "/tmp/hooks".to_owned())],
    })
}

#[test]
fn a_launch_is_the_program_else_the_integrated_shell_else_the_default_one() {
    // A program runs as is, without the shell integration.
    let program = Some(vec!["cat".to_owned(), "file.txt".to_owned()]);
    assert_eq!(
        launch(program, || panic!("the integration must not be prepared")),
        Some(Launch {
            program: "cat".to_owned(),
            args: vec!["file.txt".to_owned()],
            env: Vec::new(),
        })
    );
    assert_eq!(
        launch(None, injection),
        Some(Launch {
            program: "/bin/zsh".to_owned(),
            args: vec!["-l".to_owned()],
            env: vec![("ZDOTDIR".to_owned(), "/tmp/hooks".to_owned())],
        })
    );
    assert_eq!(launch(None, || None), None);
}

#[test]
fn an_unreachable_server_leaves_the_programs_in_the_window_with_a_banner() {
    let dir = std::env::temp_dir().join(format!("gmux-host-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let launcher = Launcher {
        program: PathBuf::from("/nonexistent/graphene"),
        env: Vec::new(),
    };
    let host = Host::connect_to(&dir, &launcher, None);
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(host.is_local());
    // Closing such a window has nothing to tell a server.
    host.close_window();
    let shown = crate::renderer::banner::Shown::all(
        None,
        host.is_local(),
        None,
        &crate::renderer::banner::RestartBanner::default(),
        &crate::renderer::banner::UpdateBanner::default(),
        crate::i18n::Lang::EnUs,
    );
    assert!(matches!(
        shown[..],
        [crate::renderer::banner::Shown::Local(_)]
    ));
}

fn user(shell: &str) -> ShellUser {
    ShellUser {
        user: Some("ada".to_owned()),
        home: Some("/home/ada".to_owned()),
        shell: shell.to_owned(),
    }
}

#[cfg(not(target_os = "macos"))]
#[test]
fn the_default_shell_of_a_remote_pane_is_the_users_one() {
    let launch = user("/usr/bin/fish").login_shell();
    assert_eq!(launch.program, "/usr/bin/fish");
    assert!(launch.args.is_empty());
    assert_eq!(
        shell_name(&launch, &user("/usr/bin/fish")).as_deref(),
        Some("fish")
    );
}

#[cfg(target_os = "macos")]
#[test]
fn the_default_shell_of_a_remote_pane_is_a_login_session() {
    let launch = user("/bin/zsh").login_shell();
    assert_eq!(launch.program, "/usr/bin/login");
    assert_eq!(launch.args.last().unwrap(), "exec -a -zsh /bin/zsh");
    // The title names the shell, not `login`.
    assert_eq!(
        shell_name(&launch, &user("/bin/zsh")).as_deref(),
        Some("zsh")
    );
}

#[test]
fn a_remote_pane_gets_the_window_environment_with_the_extra_variables_last() {
    let vars = [
        ("PATH", "/usr/bin"),
        ("TERM", "dumb"),
        ("XDG_ACTIVATION_TOKEN", "token"),
        ("DESKTOP_STARTUP_ID", "id"),
        ("HOME", "/home/elsewhere"),
    ]
    .map(|(key, value)| (key.into(), value.into()));
    let extra = HashMap::from([
        ("TERM".to_owned(), "xterm-256color".to_owned()),
        ("COLORTERM".to_owned(), "truecolor".to_owned()),
    ]);
    let env = remote_env(vars.into_iter(), extra, &user("/bin/sh"));
    let pairs: Vec<_> = env.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    assert_eq!(
        pairs,
        [
            ("PATH", "/usr/bin"),
            ("HOME", "/home/elsewhere"),
            ("USER", "ada"),
            ("COLORTERM", "truecolor"),
            ("TERM", "xterm-256color"),
        ]
    );
}

#[test]
fn a_spawned_program_sees_the_terminal_and_its_version() {
    let output = std::process::Command::new("/bin/sh")
        .args(["-c", r#"printf %s "$TERM_PROGRAM $TERM_PROGRAM_VERSION""#])
        // What a parent terminal would leave behind.
        .env("TERM_PROGRAM", "other")
        .env("TERM_PROGRAM_VERSION", "0.0.0-other")
        .envs(local_env(terminal_env()))
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("graphene {}", crate::VERSION)
    );
}

#[test]
fn the_password_database_knows_the_current_user() {
    let (name, home, shell) = passwd_entry().expect("an entry for the test user");
    assert!(!name.is_empty());
    assert!(home.starts_with('/'));
    assert!(shell.starts_with('/'));
}

#[test]
fn a_pending_wakeup_holds_back_the_next_ones_until_handled() {
    let gate = WakeupGate::default();
    let sender = gate.clone();
    assert!(sender.open());
    assert!(!sender.open());
    assert!(!sender.open());
    gate.handled();
    assert!(sender.open());
    assert!(!sender.open());
}

#[test]
fn the_marked_directory_wins_only_when_it_can_be_entered() {
    let read = || Some(PathBuf::from("/proc-cwd"));
    let mut session = crate::timeline::testing::Session::new(10);
    let marked = session.timeline.marked_dir();
    assert_eq!(marked_or(&marked, read), read());

    let temp = std::env::temp_dir();
    session.feed(&format!("\x1b]7;file://{}\x07", temp.display()));
    assert_eq!(marked_or(&marked, read), Some(temp));

    session.feed("\x1b]7;file:///no/such/directory\x07");
    assert_eq!(marked_or(&marked, read), read());
}
