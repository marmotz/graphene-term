use super::*;
use std::sync::mpsc;

/// A fresh runtime folder for one test.
fn runtime(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("graphene-quick-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Serves the socket of `dir` and returns the commands it receives.
fn server(dir: &Path) -> mpsc::Receiver<QuickCommand> {
    let (sender, receiver) = mpsc::channel();
    serve(bind(dir).unwrap(), move |command| {
        sender.send(command).is_ok()
    })
    .unwrap();
    receiver
}

/// Leaves a file nothing listens on at the socket path of `dir`.
fn leave_dead_socket(dir: &Path) {
    std::fs::write(socket_path(dir), b"").unwrap();
    assert!(UnixStream::connect(socket_path(dir)).is_err());
}

fn shell(script: &str) -> io::Result<Child> {
    Command::new("sh").args(["-c", script]).spawn()
}

#[test]
fn toggle_reaches_the_listening_process() {
    let dir = runtime("toggle");
    let received = server(&dir);
    let spawned = || -> io::Result<Child> { panic!("nothing to start") };
    assert_eq!(
        reach(
            &socket_path(&dir),
            QuickCommand::Toggle,
            spawned,
            STARTUP_WAIT
        ),
        Ok(())
    );
    assert_eq!(
        received.recv_timeout(Duration::from_secs(5)),
        Ok(QuickCommand::Toggle)
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_quick_terminal_listens_only_while_its_process_runs() {
    let dir = runtime("listens");
    assert!(!listens(&dir));
    leave_dead_socket(&dir);
    assert!(!listens(&dir));
    let received = server(&dir);
    assert!(listens(&dir));
    // Asking is not a command.
    assert!(received.recv_timeout(Duration::from_millis(100)).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn toggle_starts_the_quick_terminal_when_nothing_listens() {
    let dir = runtime("start");
    // A socket file left by a process that died. A plain file stands for it: a
    // socket bound here could live on in a child another test forks meanwhile,
    // where the close-on-exec flag is set after the socket is created (macOS).
    leave_dead_socket(&dir);
    let socket = socket_path(&dir);
    let mut started = None;
    let spawn = || {
        // The started process listens.
        started = Some(bind(&dir).unwrap());
        shell("sleep 10")
    };
    assert_eq!(
        reach(&socket, QuickCommand::Toggle, spawn, STARTUP_WAIT),
        Ok(())
    );
    assert!(started.is_some());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn toggle_reports_wayland_from_the_exit_code() {
    let dir = runtime("wayland");
    let socket = socket_path(&dir);
    assert_eq!(
        reach(
            &socket,
            QuickCommand::Toggle,
            || shell("exit 3"),
            STARTUP_WAIT
        ),
        Err(ToggleError::Wayland)
    );
    assert_eq!(
        ToggleError::Wayland.to_string(),
        "the quick terminal needs XWayland under Wayland, and no X server is available \
         (DISPLAY is empty)"
    );
    assert!(matches!(
        reach(
            &socket,
            QuickCommand::Toggle,
            || shell("exit 1"),
            STARTUP_WAIT
        ),
        Err(ToggleError::Failed(_))
    ));
    // A second process that handed `toggle` to the first.
    assert_eq!(
        reach(
            &socket,
            QuickCommand::Toggle,
            || shell("exit 0"),
            STARTUP_WAIT
        ),
        Ok(())
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn toggle_reports_disabled_from_the_exit_code() {
    let dir = runtime("disabled");
    let socket = socket_path(&dir);
    assert_eq!(
        reach(
            &socket,
            QuickCommand::Toggle,
            || shell("exit 4"),
            STARTUP_WAIT
        ),
        Err(ToggleError::Disabled)
    );
    assert_eq!(
        ToggleError::Disabled.to_string(),
        "the quick terminal is disabled, set enabled = true in the [quick_terminal] \
             section of config.toml, or turn it on in the settings"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn toggle_gives_up_when_the_process_never_listens() {
    let dir = runtime("timeout");
    let mut child = None;
    let result = reach(
        &socket_path(&dir),
        QuickCommand::Toggle,
        || {
            let spawned = shell("sleep 10")?;
            child = Some(spawned.id());
            Ok(spawned)
        },
        Duration::from_millis(200),
    );
    assert!(matches!(result, Err(ToggleError::Failed(_))));
    if let Some(pid) = child {
        // SAFETY: plain signal to the test's own child.
        unsafe { libc::kill(pid as i32, libc::SIGKILL) };
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn quit_reaches_the_listening_process() {
    let dir = runtime("quit");
    let received = server(&dir);
    quit(&dir).unwrap();
    assert_eq!(
        received.recv_timeout(Duration::from_secs(5)),
        Ok(QuickCommand::Quit)
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn quit_without_a_quick_terminal_does_nothing() {
    let dir = runtime("quit-none");
    quit(&dir).unwrap();
    assert!(!socket_path(&dir).exists());
    // Nor does it take the lock a starting process needs.
    assert!(!lock_path(&dir).exists());
    // A socket left by a process that died. A real one, unlike `leave_dead_socket`:
    // macOS reports a plain file with another error. If a child another test forks
    // meanwhile still holds it, the command is sent to nobody, which succeeds too.
    drop(bind(&dir).unwrap());
    assert!(socket_path(&dir).exists());
    quit(&dir).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn second_instance_toggles_the_first_and_exits() {
    let dir = runtime("single");
    let first = claim(&dir, Some(QuickCommand::Toggle)).unwrap();
    assert!(first.is_some());
    let received = server(&dir);

    assert!(claim(&dir, Some(QuickCommand::Toggle)).unwrap().is_none());
    assert_eq!(
        received.recv_timeout(Duration::from_secs(5)),
        Ok(QuickCommand::Toggle)
    );
    // Started hidden, it leaves the first one alone.
    assert!(claim(&dir, None).unwrap().is_none());
    assert!(received.recv_timeout(Duration::from_millis(200)).is_err());

    // The lock is free once the first process is gone. A child another test forks
    // meanwhile holds the lock file until it runs its program, which closes it:
    // the claim is tried again for a while.
    drop(first);
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut lock = claim(&dir, None).unwrap();
    while lock.is_none() && Instant::now() < deadline {
        std::thread::sleep(POLL_INTERVAL);
        lock = claim(&dir, None).unwrap();
    }
    assert!(lock.is_some());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn showing_never_toggles_the_one_that_runs() {
    let dir = runtime("show");
    let _lock = claim(&dir, None).unwrap().unwrap();
    // Two at once: neither finds a quick terminal, and the lock is taken.
    let shows = [(); 2].map(|()| {
        let dir = dir.clone();
        std::thread::spawn(move || claim(&dir, Some(QuickCommand::Show)).unwrap().is_none())
    });
    let received = server(&dir);
    assert!(shows.into_iter().all(|show| show.join().unwrap()));
    // Nor does one that reaches it.
    show(&dir).unwrap();
    for _ in 0..3 {
        assert_eq!(
            received.recv_timeout(Duration::from_secs(5)),
            Ok(QuickCommand::Show)
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn hidden_start_is_skipped_when_the_quick_terminal_listens() {
    let dir = runtime("hidden-running");
    let received = server(&dir);
    let spawned = || -> io::Result<Child> { panic!("nothing to start") };
    assert!(!start_hidden_with(&[socket_path(&dir)], spawned).unwrap());
    // The probe sends no command: the window stays as it is.
    assert!(received.recv_timeout(Duration::from_millis(200)).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn hidden_start_is_skipped_when_the_quick_terminal_of_a_release_listens() {
    let dir = runtime("hidden-dev");
    let release = runtime("hidden-release");
    let _received = server(&release);
    let spawned = || -> io::Result<Child> { panic!("nothing to start") };
    let sockets = [socket_path(&dir), socket_path(&release)];
    assert!(!start_hidden_with(&sockets, spawned).unwrap());
    std::fs::remove_dir_all(&dir).unwrap();
    std::fs::remove_dir_all(&release).unwrap();
}

#[test]
fn hidden_start_spawns_and_waits_when_nothing_listens() {
    let dir = runtime("hidden-start");
    // A socket file left by a process that died. A plain file stands for it: a
    // socket bound here could live on in a child another test forks meanwhile,
    // where the close-on-exec flag is set after the socket is created (macOS).
    leave_dead_socket(&dir);
    assert!(start_hidden_with(&[socket_path(&dir)], || shell("exit 0")).unwrap());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_timeout_refused_after_the_peer_closed_is_ignored() {
    assert!(timeout_set(Ok(())).is_ok());
    assert!(timeout_set(Err(io::Error::from_raw_os_error(libc::EINVAL))).is_ok());
    let refused = timeout_set(Err(io::Error::from_raw_os_error(libc::EBADF)));
    assert_eq!(refused.unwrap_err().raw_os_error(), Some(libc::EBADF));
}

#[test]
fn a_command_sent_and_closed_before_it_is_read_still_arrives() {
    let dir = runtime("closed");
    let listener = bind(&dir).unwrap();
    // Sent and closed before the server accepts it.
    send(&socket_path(&dir), QuickCommand::Show).unwrap();
    let (sender, received) = mpsc::channel();
    serve(listener, move |command| sender.send(command).is_ok()).unwrap();
    assert_eq!(
        received.recv_timeout(Duration::from_secs(5)),
        Ok(QuickCommand::Show)
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn unknown_lines_are_dropped() {
    let dir = runtime("unknown");
    let received = server(&dir);
    let mut stream = UnixStream::connect(socket_path(&dir)).unwrap();
    stream.write_all(b"restart\n").unwrap();
    drop(stream);
    send(&socket_path(&dir), QuickCommand::Hide).unwrap();
    assert_eq!(
        received.recv_timeout(Duration::from_secs(5)),
        Ok(QuickCommand::Hide)
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
