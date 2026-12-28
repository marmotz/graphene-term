use super::*;
use std::time::{Duration, Instant};

fn spawn(program: &str, args: &[&str]) -> PanePty {
    PanePty::spawn(&Spawn {
        program: program.into(),
        args: args.iter().map(|arg| (*arg).to_owned()).collect(),
        env: vec![("GRAPHENE_MUX_TEST".into(), "yes".into())],
        size: PtySize {
            cols: 80,
            rows: 24,
            cell_width: 8,
            cell_height: 16,
        },
        ..Spawn::default()
    })
    .unwrap()
}

/// Everything the program writes until the PTY ends, or 5 s pass.
fn read_all(pty: &PanePty) -> String {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut out = Vec::new();
    let mut buf = [0u8; 4096];
    while Instant::now() < deadline {
        match pty.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => out.extend_from_slice(&buf[..n]),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(error) => panic!("{error}"),
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn reap(pid: libc::pid_t) -> i32 {
    let mut status = 0;
    // SAFETY: `status` is a valid out pointer.
    assert_eq!(unsafe { libc::waitpid(pid, &mut status, 0) }, pid);
    status
}

#[test]
fn the_program_runs_on_its_own_terminal_with_the_extra_variables() {
    let pty = spawn(
        "sh",
        &[
            "-c",
            "stty size; echo \"var=$GRAPHENE_MUX_TEST\"; test -t 0 && echo tty",
        ],
    );
    let out = read_all(&pty);
    assert!(out.contains("24 80"), "{out:?}");
    assert!(out.contains("var=yes"), "{out:?}");
    assert!(out.contains("tty"), "{out:?}");
    reap(pty.pid());
}

#[test]
fn the_input_of_the_terminal_is_utf8() {
    let pty = spawn("sh", &["-c", "stty -a"]);
    let out = read_all(&pty);
    assert!(out.contains(" iutf8"), "{out:?}");
    assert!(!out.contains("-iutf8"), "{out:?}");
    reap(pty.pid());
}

#[test]
fn input_reaches_the_program() {
    let pty = spawn("sh", &["-c", "read line; echo \"got:$line\""]);
    assert_eq!(pty.write(b"hello\n").unwrap(), 6);
    assert!(read_all(&pty).contains("got:hello"));
    reap(pty.pid());
}

#[test]
fn resizing_changes_the_size_the_program_sees() {
    let pty = spawn("sh", &["-c", "read _; stty size"]);
    pty.resize(PtySize {
        cols: 100,
        rows: 30,
        ..PtySize::default()
    })
    .unwrap();
    pty.write(b"\n").unwrap();
    assert!(read_all(&pty).contains("30 100"));
    reap(pty.pid());
}

#[test]
fn the_size_of_the_pty_reads_back_with_its_cell_dimensions() {
    // `spawn` opens the PTY at 80x24 cells of 8x16 pixels.
    let pty = spawn("sleep", &["30"]);
    assert_eq!(
        pty_size(pty.size().unwrap()),
        PtySize {
            cols: 80,
            rows: 24,
            cell_width: 8,
            cell_height: 16,
        }
    );
    let resized = PtySize {
        cols: 100,
        rows: 30,
        cell_width: 9,
        cell_height: 18,
    };
    pty.resize(resized).unwrap();
    assert_eq!(pty_size(pty.size().unwrap()), resized);
    pty.hang_up();
    reap(pty.pid());
}

#[test]
fn a_winsize_without_cells_or_pixels_reads_an_unknown_cell_size() {
    // A grid resized without cell dimensions, as `stty` does: the cell size is
    // unknown, not guessed.
    assert_eq!(
        pty_size(winsize(PtySize {
            cols: 100,
            rows: 30,
            ..PtySize::default()
        })),
        PtySize {
            cols: 100,
            rows: 30,
            ..PtySize::default()
        }
    );
    // A grid without cells: the pixels cannot be divided back.
    assert_eq!(
        pty_size(libc::winsize {
            ws_row: 0,
            ws_col: 0,
            ws_xpixel: 640,
            ws_ypixel: 384,
        }),
        PtySize::default()
    );
}

#[test]
fn a_missing_program_fails_to_spawn() {
    let error = PanePty::spawn(&Spawn {
        program: "graphene-no-such-program".into(),
        ..Spawn::default()
    })
    .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::NotFound);
    assert!(
        spawn_error("graphene-no-such-program", &error).starts_with("graphene-no-such-program: ")
    );
}

#[test]
fn hanging_up_stops_the_program() {
    let pty = spawn("sleep", &["30"]);
    pty.hang_up();
    let status = reap(pty.pid());
    assert!(libc::WIFSIGNALED(status));
    assert_eq!(libc::WTERMSIG(status), libc::SIGHUP);
}

#[test]
fn the_foreground_is_the_program_the_shell_runs() {
    // Job control (`set -m`) gives `sleep` a process group of its own, as an
    // interactive shell does; the trailing `true` keeps `sh` from replacing itself
    // with `sleep`.
    let pty = spawn("sh", &["-c", "set -m; sleep 30; true"]);
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut foreground = None;
    while foreground.is_none() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
        foreground = pty.foreground();
    }
    let program = foreground.expect("sleep is in the foreground");
    assert_eq!(program.name, "sleep");
    assert_ne!(program.pid, pty.pid());
    pty.hang_up();
    reap(pty.pid());
}

#[test]
fn the_pane_process_in_the_foreground_is_no_program() {
    assert_eq!(foreground_group(10, 10), None);
    assert_eq!(foreground_group(10, -1), None);
    assert_eq!(foreground_group(10, 0), None);
    assert_eq!(foreground_group(10, 11), Some(11));
}

#[test]
fn the_current_dir_is_the_one_asked_for() {
    let dir = std::env::temp_dir().canonicalize().unwrap();
    let pty = PanePty::spawn(&Spawn {
        program: "sleep".into(),
        args: vec!["30".into()],
        cwd: Some(dir.clone()),
        ..Spawn::default()
    })
    .unwrap();
    assert_eq!(
        pty.current_dir().map(|path| path.canonicalize().unwrap()),
        Some(dir)
    );
    pty.hang_up();
    reap(pty.pid());
}
