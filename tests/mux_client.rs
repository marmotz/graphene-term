//! The remote backend of the panes: a window connection starts `graphene --mux` on a
//! temporary runtime folder when none listens, then runs its programs there.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use graphene::mux_client::{Launcher, RemoteShell};

const TIMEOUT: Duration = Duration::from_secs(10);

/// A fresh runtime root, removed at the end of the test.
struct Root(PathBuf);

impl Root {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        // Short: the path of a Unix socket is limited to about 100 bytes.
        let root = PathBuf::from("/tmp").join(format!(
            "gmuxc-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        Self(root)
    }

    /// `config::runtime_dir` for the environment of [`Root::launcher`].
    fn dir(&self) -> PathBuf {
        if cfg!(target_os = "macos") {
            // SAFETY: `getuid` has no precondition and cannot fail.
            let uid = unsafe { libc::getuid() };
            self.0.join(format!("graphene-{uid}"))
        } else {
            self.0.join("graphene")
        }
    }

    /// Starts this build's server on this root, away from the session bus.
    fn launcher(&self) -> Launcher {
        let root = self.0.to_string_lossy().into_owned();
        Launcher {
            program: PathBuf::from(env!("CARGO_BIN_EXE_graphene")),
            env: vec![
                ("XDG_RUNTIME_DIR".to_owned(), root.clone()),
                ("TMPDIR".to_owned(), root),
                (
                    "DBUS_SESSION_BUS_ADDRESS".to_owned(),
                    "unix:path=/nonexistent".to_owned(),
                ),
            ],
        }
    }

    fn start(&self, argv: &[&str]) -> RemoteShell {
        std::fs::create_dir_all(self.dir()).unwrap();
        RemoteShell::start(&self.dir(), &self.launcher(), argv).unwrap()
    }
}

impl Drop for Root {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Waits until `done` holds, `false` when it never does within the timeout.
fn eventually(mut done: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + TIMEOUT;
    while Instant::now() < deadline {
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

fn socket(dir: &Path) -> PathBuf {
    dir.join("mux.sock")
}

/// A program that writes its process id to `file`, then waits.
fn waiting(file: &Path) -> String {
    format!("echo $$ > {}; exec sleep 30", file.display())
}

/// The process id written by [`waiting`].
fn pid(file: &Path) -> libc::pid_t {
    assert!(eventually(
        || std::fs::read_to_string(file).is_ok_and(|text| text.ends_with('\n'))
    ));
    std::fs::read_to_string(file)
        .unwrap()
        .trim()
        .parse()
        .unwrap()
}

/// Whether the process `pid` still runs (or waits to be reaped).
fn alive(pid: libc::pid_t) -> bool {
    // SAFETY: signal 0 only checks that the process exists.
    unsafe { libc::kill(pid, 0) == 0 }
}

#[test]
fn a_window_starts_the_server_and_runs_its_program_there() {
    let root = Root::new();
    let shell = root.start(&["sh", "-c", "read l; printf 'got:%s' \"$l\"; exit 3"]);
    // The server was started for the window, detached from it.
    assert!(socket(&root.dir()).exists());
    shell.write(b"abc\n");
    assert_eq!(shell.wait_exit(TIMEOUT), Ok(Some(3)));
    assert!(shell.screen().contains("got:abc"), "{}", shell.screen());
    drop(shell);
    // Nothing left to keep: the server stops.
    assert!(eventually(|| !socket(&root.dir()).exists()));
}

#[test]
fn a_second_window_uses_the_running_server() {
    let root = Root::new();
    let first = root.start(&["sh", "-c", "sleep 30"]);
    // A launcher that cannot start anything: the running server is used.
    let unusable = Launcher {
        program: PathBuf::from("/nonexistent/graphene"),
        env: Vec::new(),
    };
    let second = RemoteShell::start(&root.dir(), &unusable, &["sh", "-c", "echo second"]).unwrap();
    assert_eq!(second.wait_exit(TIMEOUT), Ok(Some(0)));
    assert!(second.screen().contains("second"));
    first.close_window();
}

#[test]
fn closing_the_window_stops_its_programs_and_the_server() {
    let root = Root::new();
    let file = root.0.join("pid");
    let shell = root.start(&["sh", "-c", &waiting(&file)]);
    let pid = pid(&file);
    assert!(alive(pid));
    shell.close_window();
    assert!(eventually(|| !alive(pid)));
    drop(shell);
    assert!(eventually(|| !socket(&root.dir()).exists()));
}

#[test]
fn closing_a_pane_stops_its_program() {
    let root = Root::new();
    let file = root.0.join("pid");
    let shell = root.start(&["sh", "-c", &waiting(&file)]);
    let pid = pid(&file);
    shell.close_pane();
    assert!(eventually(|| !alive(pid)));
}

#[test]
fn the_current_dir_and_the_foreground_come_from_the_server() {
    let root = Root::new();
    let shell = root.start(&["sh", "-c", "cd /tmp && exec sleep 30"]);
    assert!(eventually(|| shell
        .current_dir()
        .and_then(|dir| dir.canonicalize().ok())
        == Path::new("/tmp").canonicalize().ok()));
    // `sleep` is the pane's own process: no other program in the foreground.
    assert_eq!(shell.foreground(), None);
    shell.close_window();
}

#[test]
fn a_kitty_query_gets_its_reply_through_the_server() {
    let root = Root::new();
    // The reply is 12 bytes: `ESC _ G i=31;OK ESC \`, printed with `ESC` as `E`.
    let shell = root.start(&[
        "sh",
        "-c",
        "stty -icanon -echo; \
         printf '\\033_Ga=q,i=31,f=24,s=1,v=1;AAAA\\033\\\\'; \
         r=$(dd bs=1 count=12 2>/dev/null); \
         printf 'got:%s' \"$r\" | tr '\\033' E",
    ]);
    assert_eq!(shell.wait_exit(TIMEOUT), Ok(Some(0)));
    assert!(
        shell.screen().contains("got:E_Gi=31;OKE\\"),
        "{}",
        shell.screen()
    );
}

#[test]
fn a_program_that_cannot_start_is_reported() {
    let root = Root::new();
    std::fs::create_dir_all(root.dir()).unwrap();
    let error = RemoteShell::start(&root.dir(), &root.launcher(), &["/nonexistent/program"])
        .err()
        .unwrap();
    assert!(error.contains("/nonexistent/program"), "{error}");
}

#[test]
fn a_window_taken_back_shows_what_its_program_printed_and_goes_on() {
    let root = Root::new();
    let shell = root.start(&["sh"]);
    shell.write(b"echo replay-$((40 + 2))\n");
    assert!(eventually(|| shell.screen().contains("replay-42")));
    // The window closes, its program left running in the server.
    shell.detach();

    let dir = root.dir();
    let launcher = root.launcher();
    let mut taken = None;
    assert!(eventually(|| {
        taken = RemoteShell::reattach(&dir, &launcher).ok();
        taken.is_some()
    }));
    let taken = taken.unwrap();
    assert!(
        eventually(|| taken.screen().contains("replay-42")),
        "{}",
        taken.screen()
    );
    // The replay answered nothing to the program: no event but the redraws.
    assert!(
        taken
            .events()
            .iter()
            .all(|event| matches!(event, alacritty_terminal::event::Event::Wakeup))
    );
    taken.write(b"echo again-$((1 + 1))\n");
    assert!(eventually(|| taken.screen().contains("again-2")));
    taken.close_window();
}
