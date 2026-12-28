//! The remote backend of the panes: a window connection starts `graphene --mux` on a
//! temporary runtime folder when none listens, then runs its programs there.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::let_underscore_must_use
)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use alacritty_terminal::event::WindowSize;
use graphene::mux_client::{Launcher, RemoteShell, RestartOutcome, SIZE};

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
        let name = match env!("GRAPHENE_BUILD_CHANNEL") {
            "stable" => "graphene",
            _ => "graphene-dev",
        };
        if cfg!(target_os = "macos") {
            // SAFETY: `getuid` has no precondition and cannot fail.
            let uid = unsafe { libc::getuid() };
            self.0.join(format!("{name}-{uid}"))
        } else {
            self.0.join(name)
        }
    }

    /// Starts this build's server on this root, away from the session bus.
    fn launcher(&self) -> Launcher {
        let root = self.0.to_string_lossy().into_owned();
        let config = self.0.join("config").to_string_lossy().into_owned();
        Launcher {
            program: PathBuf::from(env!("CARGO_BIN_EXE_graphene")),
            env: vec![
                ("XDG_RUNTIME_DIR".to_owned(), root.clone()),
                ("TMPDIR".to_owned(), root),
                // The server reads the configuration, never the user's.
                ("XDG_CONFIG_HOME".to_owned(), config),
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

/// Runs `graphene ctl list --json` on the server of `root` while `meanwhile` runs, and
/// returns the first window it prints.
fn first_listed(root: &Root, meanwhile: impl FnOnce()) -> serde_json::Value {
    let ctl = std::process::Command::new(env!("CARGO_BIN_EXE_graphene"))
        .args(["ctl", "list", "--json"])
        .envs(root.launcher().env)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    meanwhile();
    let output = ctl.wait_with_output().unwrap();
    assert!(output.status.success());
    let mut snapshot: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    snapshot["windows"][0].take()
}

#[test]
fn a_window_answers_the_remote_control_with_the_ids_of_its_panes() {
    let root = Root::new();
    let id = root.0.join("id");
    let script = format!(
        "printf '%s\\n' \"$GRAPHENE_PANE_ID\" > {}; exec sleep 30",
        id.display()
    );
    let shell = root.start(&["sh", "-c", &script]);
    // A window that cannot take the action yet refuses it at once.
    let window = first_listed(&root, || {});
    assert_eq!(window["responding"], false);

    let commands = shell.take_commands();
    let answer = |shell: &RemoteShell, commands: &std::sync::mpsc::Receiver<_>| {
        let command = commands.recv_timeout(TIMEOUT).unwrap();
        shell.describe(&command, "build");
    };
    let window = first_listed(&root, || answer(&shell, &commands));
    assert_eq!(window["title"], "build");
    assert!(eventually(
        || std::fs::read_to_string(&id).is_ok_and(|text| text.ends_with('\n'))
    ));
    let id = std::fs::read_to_string(&id).unwrap();
    let pane = &window["tabs"][0]["panes"][0];
    assert_eq!(pane["id"], id.trim());

    // The next window that takes the pane back is told the same.
    drop(shell);
    let shell = RemoteShell::reattach(&root.dir(), &root.launcher()).unwrap();
    let commands = shell.take_commands();
    let window = first_listed(&root, || answer(&shell, &commands));
    assert_eq!(window["tabs"][0]["panes"][0]["id"], id.trim());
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

/// A pane narrower than the grid the programs run on: a window taken back with
/// a shape of its own, narrower than the journal it replays.
const NARROW: WindowSize = WindowSize {
    num_lines: 5,
    num_cols: 20,
    cell_width: 8,
    cell_height: 16,
};

#[test]
fn a_window_taken_back_narrower_shows_a_line_redrawn_in_place_cleanly() {
    let root = Root::new();
    // A line redrawn in place, as a progress bar does: three frames 31 columns
    // wide, each written over the previous one.
    let script = "echo run; \
                  printf '\\r[%-25s] 33%%\\r[%-25s] 66%%\\r[%-25s] 99%%\\n' \
                      '' '#############' '#########################'; \
                  exec sleep 30";
    let shell = root.start(&["sh", "-c", script]);
    assert!(
        eventually(|| {
            let screen = shell.screen();
            screen.contains("run")
                && screen.contains("99%")
                && !screen.contains("33%")
                && !screen.contains("66%")
        }),
        "{}",
        shell.screen()
    );
    // The window closes, its program left running in the server.
    shell.detach();

    // Taken back into a pane narrower than the one the program ran at: the
    // journal the attach response carries the size of replays at that size
    // first, then flows to the narrow grid. The redrawn line comes back clean,
    // not as the frames a replay into the narrow grid alone would pile up. The
    // `run` line above the bar flowed into the scrollback when the fold pushed
    // it up, exactly as it does in a live window narrowed the same way.
    let taken = reattach_sized(&root, NARROW);
    assert!(
        eventually(|| {
            let screen = taken.screen();
            screen.contains("99%") && !screen.contains("33%") && !screen.contains("66%")
        }),
        "{}",
        taken.screen()
    );
    taken.close_window();
}

#[test]
fn a_window_left_for_a_restart_is_taken_back_with_its_last_layout() {
    let root = Root::new();
    let shell = root.start(&["sh", "-c", "echo before; exec sleep 30"]);
    assert!(eventually(|| shell.screen().contains("before")));
    let id = shell.window().unwrap();
    let (dir, launcher) = (root.dir(), root.launcher());
    assert!(shell.leave("last"));
    // The next process connects at once: the server already left the window to it.
    assert_eq!(
        RemoteShell::detached_layout(&dir, &launcher, id).as_deref(),
        Some("last")
    );
    let taken = RemoteShell::attach(&dir, &launcher, id).unwrap();
    assert!(eventually(|| taken.screen().contains("before")));

    // A server handed over meanwhile detached the window itself.
    RemoteShell::upgrade(&dir, &launcher).unwrap();
    assert_eq!(taken.wait_exit(TIMEOUT), Ok(None));
    assert!(taken.leave("too late"));
    assert_eq!(
        RemoteShell::detached_layout(&dir, &launcher, id).as_deref(),
        Some("last")
    );
    RemoteShell::attach(&dir, &launcher, id)
        .unwrap()
        .close_window();
}

#[test]
fn a_given_window_is_taken_back_once_after_the_server_is_upgraded() {
    let root = Root::new();
    let first = root.start(&["sh", "-c", "echo first; exec sleep 30"]);
    let second = root.start(&["sh", "-c", "echo second; exec sleep 30"]);
    assert!(eventually(|| first.screen().contains("first")));
    assert!(eventually(|| second.screen().contains("second")));
    let ids = [first.window().unwrap(), second.window().unwrap()];
    let (dir, launcher) = (root.dir(), root.launcher());
    RemoteShell::upgrade(&dir, &launcher).unwrap();
    // The windows of the previous version lost their connection.
    assert_eq!(first.wait_exit(TIMEOUT), Ok(None));
    assert_eq!(second.wait_exit(TIMEOUT), Ok(None));
    // They know why their panes ended: the server still listens.
    assert!(first.interrupted() && second.interrupted());
    assert!(RemoteShell::server_listens(&dir));

    // Each takes back its own window, whatever the order.
    for (id, text) in ids.into_iter().zip(["first", "second"]) {
        let taken = RemoteShell::attach(&dir, &launcher, id).unwrap();
        assert_eq!(taken.window(), Some(id));
        assert!(
            eventually(|| taken.screen().contains(text)),
            "{}",
            taken.screen()
        );
        // Another process that wants it finds nothing to open.
        assert!(RemoteShell::attach(&dir, &launcher, id).is_err());
        taken.close_window();
    }
}

#[test]
fn a_window_keeps_the_identity_of_the_server_through_a_same_version_handover() {
    let root = Root::new();
    let shell = root.start(&["sh", "-c", "echo hi; exec sleep 30"]);
    let (dir, launcher) = (root.dir(), root.launcher());
    assert!(shell.same_server(&dir));
    // The handover is explicit: this binary replaces a server of its own version.
    RemoteShell::upgrade(&dir, &launcher).unwrap();
    assert_eq!(shell.wait_exit(TIMEOUT), Ok(None));
    assert!(shell.interrupted());
    assert!(RemoteShell::server_listens(&dir));
    assert!(shell.same_server(&dir));
}

#[test]
fn restarting_without_a_server_starts_nothing() {
    let root = Root::new();
    let dir = root.dir();
    std::fs::create_dir_all(&dir).unwrap();
    assert_eq!(
        RemoteShell::restart(&dir, &root.launcher()),
        Ok(RestartOutcome::NoServer)
    );
    // Neither a socket, nor a lock, nor a state file.
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    assert!(!RemoteShell::server_listens(&dir));
}

#[test]
fn restarting_hands_the_server_over_at_the_same_version_and_keeps_its_programs() {
    let root = Root::new();
    let file = root.0.join("pid");
    let shell = root.start(&["sh", "-c", &format!("echo kept; {}", waiting(&file))]);
    assert!(eventually(|| shell.screen().contains("kept")));
    let (dir, launcher) = (root.dir(), root.launcher());
    let id = shell.window().unwrap();
    let program = pid(&file);

    assert_eq!(
        RemoteShell::restart(&dir, &launcher),
        Ok(RestartOutcome::Done)
    );
    // The window lost its connection, the same server listens, its program runs on.
    assert_eq!(shell.wait_exit(TIMEOUT), Ok(None));
    assert!(shell.interrupted());
    assert!(RemoteShell::server_listens(&dir));
    assert!(shell.same_server(&dir));
    // SAFETY: signal 0 only checks that the process exists.
    assert_eq!(unsafe { libc::kill(program, 0) }, 0);
    // The journal comes back with the window.
    let taken = RemoteShell::attach(&dir, &launcher, id).unwrap();
    assert!(
        eventually(|| taken.screen().contains("kept")),
        "{}",
        taken.screen()
    );
    taken.close_window();
}

#[test]
fn a_server_that_cannot_hand_over_keeps_its_connections_open() {
    let root = Root::new();
    let first = root.start(&["sh", "-c", "echo first; exec sleep 30"]);
    let second = root.start(&["sh", "-c", "echo second; exec sleep 30"]);
    assert!(eventually(|| first.screen().contains("first")));
    assert!(eventually(|| second.screen().contains("second")));
    let dir = root.dir();
    // The binary to run does not exist: the server cannot `exec` and goes on.
    let launcher = Launcher {
        program: PathBuf::from("/nonexistent/graphene"),
        ..root.launcher()
    };
    assert_eq!(
        RemoteShell::restart(&dir, &launcher),
        Err("the server did not hand over".to_owned())
    );
    // The other windows still hold their connection.
    assert!(!first.interrupted() && !second.interrupted());
    assert!(RemoteShell::server_listens(&dir));
    assert!(first.same_server(&dir) && second.same_server(&dir));
    first.close_window();
    second.close_window();
}

#[test]
fn a_window_restarts_the_server_on_its_own_connection_and_keeps_its_programs() {
    let root = Root::new();
    let file = root.0.join("pid");
    let shell = root.start(&["sh", "-c", &format!("echo kept; {}", waiting(&file))]);
    let other = root.start(&["sh", "-c", "echo other; exec sleep 30"]);
    assert!(eventually(|| shell.screen().contains("kept")));
    let (dir, launcher) = (root.dir(), root.launcher());
    let id = shell.window().unwrap();
    let program = pid(&file);

    assert!(shell.request_upgrade(&launcher.program));
    // Every window loses its connection and the same server listens again.
    assert_eq!(shell.wait_exit(TIMEOUT), Ok(None));
    assert_eq!(other.wait_exit(TIMEOUT), Ok(None));
    assert!(shell.interrupted() && other.interrupted());
    assert!(eventually(|| RemoteShell::server_listens(&dir)));
    assert!(shell.same_server(&dir) && other.same_server(&dir));
    // SAFETY: signal 0 only checks that the process exists.
    assert_eq!(unsafe { libc::kill(program, 0) }, 0);
    let taken = RemoteShell::attach(&dir, &launcher, id).unwrap();
    assert!(
        eventually(|| taken.screen().contains("kept")),
        "{}",
        taken.screen()
    );
    taken.close_window();
}

#[test]
fn a_refused_restart_of_a_window_closes_only_its_own_connection() {
    let root = Root::new();
    let asker = root.start(&["sh", "-c", "echo asker; exec sleep 30"]);
    let other = root.start(&["sh", "-c", "echo other; exec sleep 30"]);
    assert!(eventually(|| asker.screen().contains("asker")));
    assert!(eventually(|| other.screen().contains("other")));
    let dir = root.dir();
    // The binary to run does not exist: the server cannot `exec` and goes on.
    assert!(asker.request_upgrade(Path::new("/nonexistent/graphene")));
    assert_eq!(asker.wait_exit(TIMEOUT), Ok(None));
    assert!(asker.interrupted());
    // The server listens and is the same: the window starts again on it. The others are
    // left alone.
    assert!(RemoteShell::server_listens(&dir));
    assert!(asker.same_server(&dir) && other.same_server(&dir));
    assert!(!other.interrupted());
    let again = RemoteShell::attach(&dir, &root.launcher(), asker.window().unwrap()).unwrap();
    assert!(eventually(|| again.screen().contains("asker")));
    again.close_window();
    other.close_window();
}

#[test]
fn a_window_sees_another_server_once_the_socket_is_bound_again() {
    let root = Root::new();
    let shell = root.start(&["sh", "-c", "exec sleep 30"]);
    let dir = root.dir();
    assert!(shell.same_server(&dir));
    // The inode may be reused: the date of the file tells them apart.
    std::thread::sleep(Duration::from_millis(20));
    let path = socket(&dir);
    std::fs::remove_file(&path).unwrap();
    // Without socket, the identity is unknown, so it differs.
    assert!(!shell.same_server(&dir));
    let _listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
    assert!(!shell.same_server(&dir));
}

#[test]
fn a_program_that_ends_does_not_interrupt_the_connection() {
    let root = Root::new();
    let shell = root.start(&["sh", "-c", "kill -9 $$"]);
    // Killed by a signal: it ends without a code, as when the server closes.
    assert_eq!(shell.wait_exit(TIMEOUT), Ok(None));
    assert!(!shell.interrupted());
    assert!(RemoteShell::server_listens(&root.dir()));
}

#[test]
fn a_server_that_crashed_does_not_listen_any_more() {
    let root = Root::new();
    let file = root.0.join("server");
    let script = format!("echo $PPID > {}; exec sleep 30", file.display());
    let shell = root.start(&["sh", "-c", &script]);
    let server = pid(&file);
    // SAFETY: the process is the server of this test.
    assert_eq!(unsafe { libc::kill(server, libc::SIGKILL) }, 0);
    assert_eq!(shell.wait_exit(TIMEOUT), Ok(None));
    assert!(shell.interrupted());
    assert!(eventually(|| !RemoteShell::server_listens(&root.dir())));
}

/// A temporary file of the kitty graphics protocol holding one RGBA pixel, and the
/// command that shows it as image `id`, as `printf` prints it.
fn temp_image(root: &Root, id: u32) -> (PathBuf, String) {
    use base64::Engine as _;
    let path = root.0.join(format!("img-tty-graphics-protocol-{id}"));
    std::fs::write(&path, [1u8, 2, 3, 255]).unwrap();
    let name = base64::engine::general_purpose::STANDARD.encode(path.to_str().unwrap());
    let command = format!("\\033_Ga=T,f=32,s=1,v=1,i={id},q=2,t=t;{name}\\033\\\\");
    (path, command)
}

/// Takes back the most recently detached window of `root`, into a pane of `size`.
fn reattach_sized(root: &Root, size: WindowSize) -> RemoteShell {
    let dir = root.dir();
    let launcher = root.launcher();
    let mut taken = None;
    assert!(eventually(|| {
        taken = RemoteShell::reattach_sized(&dir, &launcher, size).ok();
        taken.is_some()
    }));
    taken.unwrap()
}

/// Takes back the most recently detached window of `root`, at the size its
/// programs run at.
fn reattach(root: &Root) -> RemoteShell {
    reattach_sized(root, SIZE)
}

#[test]
fn an_image_sent_by_temp_file_comes_back_when_the_window_is_taken_back() {
    let root = Root::new();
    let (path, image) = temp_image(&root, 7);
    let shell = root.start(&[
        "sh",
        "-c",
        &format!("printf '{image}'; echo shown; exec sleep 30"),
    ]);
    assert!(eventually(
        || shell.has_image(7) && shell.screen().contains("shown")
    ));
    // Read and deleted by the window, as the protocol requires.
    assert!(!path.exists());
    shell.detach();

    // The journal holds the image in line: it comes back, twice.
    for _ in 0..2 {
        let taken = reattach(&root);
        assert!(
            eventually(|| taken.screen().contains("shown")),
            "{}",
            taken.screen()
        );
        assert!(taken.has_image(7));
        taken.detach();
    }
    reattach(&root).close_window();
}

#[test]
fn an_image_sent_while_detached_is_lost_once_its_source_is_gone() {
    let root = Root::new();
    let trigger = root.0.join("trigger");
    let (path, image) = temp_image(&root, 9);
    let shell = root.start(&[
        "sh",
        "-c",
        &format!(
            "while [ ! -e {} ]; do sleep 0.02; done; printf '{image}'; echo sent; exec sleep 30",
            trigger.display()
        ),
    ]);
    shell.detach();
    std::fs::write(&trigger, b"").unwrap();
    // No window reads it: its program (or the system) removes it meanwhile.
    std::thread::sleep(Duration::from_millis(300));
    std::fs::remove_file(&path).unwrap();

    let taken = reattach(&root);
    assert!(
        eventually(|| taken.screen().contains("sent")),
        "{}",
        taken.screen()
    );
    assert!(!taken.has_image(9));
    taken.close_window();
}

#[test]
fn a_window_is_told_that_someone_watches_even_before_it_listens() {
    use std::io::BufRead;
    let root = Root::new();
    let shell = root.start(&["sleep", "30"]);
    let mut ctl = std::process::Command::new(env!("CARGO_BIN_EXE_graphene"))
        .args(["ctl", "watch"])
        .envs(root.launcher().env)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let told = shell.take_watching().recv_timeout(TIMEOUT).unwrap();
    assert!(told.on && !told.opened);
    // The last one is told again to who listens from now on.
    let watching = shell.take_watching();
    assert_eq!(watching.try_recv(), Ok(told));

    let tab = uuid::Uuid::from_u128(1);
    shell.tell_tab_opened(tab);
    let mut line = String::new();
    std::io::BufReader::new(ctl.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert!(line.starts_with("tab-opened  window "), "{line}");
    assert!(line.ends_with(&format!("  tab {tab}\n")), "{line}");
    assert!(ctl.wait().unwrap().success());
    assert!(!watching.recv_timeout(TIMEOUT).unwrap().on);
    shell.close_window();
}

/// A program that speaks the protocol of `tmux -CC` as tmux does, and writes the commands it
/// gets down in the file `commands` of `root`. It answers `slow` once the file `go` is there.
fn fake_tmux(root: &Root) -> String {
    format!(
        r#"cd '{}' || exit; stty raw -echo
printf '\033P1000p%%begin 1 1 0\r\n%%end 1 1 0\r\n'
n=1
while IFS= read -r line; do
  printf '%s\n' "$line" >> commands
  n=$((n + 1)); text=${{line#*\'}}; text=${{text%\'}}
  case $line in
    slow) while [ ! -e go ]; do sleep 0.02; done;;
  esac
  printf '%%begin 1 %s 1\r\n%s\r\n%%end 1 %s 1\r\n' $n "$text" $n
  case $line in
    detach-client) printf '%%exit\r\n\033\\back at the shell'; exec sleep 30;;
  esac
done"#,
        root.0.display()
    )
}

/// What [`fake_tmux`] was sent so far, without what asks for its version.
fn tmux_commands(root: &Root) -> Vec<String> {
    std::fs::read_to_string(root.0.join("commands"))
        .unwrap_or_default()
        .lines()
        .filter(|line| !line.ends_with("#{version}'"))
        .map(str::to_owned)
        .collect()
}

#[test]
fn closing_the_window_detaches_tmux_before_its_programs_stop() {
    let root = Root::new();
    let window = root.start(&["sh", "-c", &fake_tmux(&root)]);
    assert_eq!(window.greet_tmux(TIMEOUT).unwrap(), "#{version}");
    window.leave_tmux();
    assert!(!window.in_tmux());
    // Read by tmux before the pane is told to close.
    assert_eq!(tmux_commands(&root), ["detach-client"]);
    window.close_window();
    drop(window);
    assert!(eventually(|| !socket(&root.dir()).exists()));
    assert_eq!(tmux_commands(&root), ["detach-client"]);
}

#[test]
fn a_window_kept_or_that_crashes_leaves_tmux_attached() {
    type Leave = fn(RemoteShell);
    let ways: [(&str, Leave); 4] = [
        ("kept in the background", RemoteShell::detach),
        ("handed over", |window| assert!(window.leave(""))),
        ("its socket closes", drop),
        ("it panics", |window| {
            let crash = std::thread::spawn(move || {
                let _window = window;
                panic!("on purpose");
            });
            assert!(crash.join().is_err());
        }),
    ];
    for (name, leave) in ways {
        let root = Root::new();
        let window = root.start(&["sh", "-c", &fake_tmux(&root)]);
        window.greet_tmux(TIMEOUT).unwrap();
        leave(window);
        let window = reattach(&root);
        assert_eq!(window.greet_tmux(TIMEOUT).unwrap(), "#{version}", "{name}");
        assert_eq!(
            window.ask_tmux("ask 'again'", TIMEOUT),
            Ok(vec!["again".to_owned()]),
            "{name}"
        );
        assert_eq!(tmux_commands(&root), ["ask 'again'"], "{name}");
        window.close_window();
    }
}

#[test]
fn a_reply_to_the_window_before_is_not_taken_for_one_to_this_window() {
    let root = Root::new();
    let window = root.start(&["sh", "-c", &fake_tmux(&root)]);
    window.greet_tmux(TIMEOUT).unwrap();
    assert!(window.send_tmux("slow"));
    assert!(eventually(|| tmux_commands(&root) == ["slow"]));
    drop(window);
    let window = reattach(&root);
    let go = root.0.join("go");
    let late = std::thread::spawn(move || {
        // The version is asked before the late reply comes.
        std::thread::sleep(Duration::from_millis(100));
        std::fs::write(go, "").unwrap();
    });
    assert_eq!(window.greet_tmux(TIMEOUT).unwrap(), "#{version}");
    late.join().unwrap();
    window.close_window();
}

/// A tmux server of its own, stopped at the end of the test.
struct TmuxServer(PathBuf);

impl TmuxServer {
    fn run(&self, args: &[&str]) -> String {
        let output = std::process::Command::new("tmux")
            .args(["-f", "/dev/null", "-S"])
            .arg(&self.0)
            .args(args)
            .env_remove("TMUX")
            .output()
            .unwrap();
        assert!(output.status.success(), "{args:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap()
    }
}

impl Drop for TmuxServer {
    fn drop(&mut self) {
        let _ = std::process::Command::new("tmux")
            .arg("-S")
            .arg(&self.0)
            .arg("kill-server")
            .output();
    }
}

/// The control pane of a real tmux goes on when the socket of its window closes, and the next
/// window finds the session as it is then. Skipped without tmux.
#[test]
fn a_real_tmux_is_taken_back_after_the_window_crashed() {
    if std::process::Command::new("tmux")
        .arg("-V")
        .output()
        .is_err()
    {
        eprintln!("skipped: tmux is not installed");
        return;
    }
    let root = Root::new();
    let tmux = TmuxServer(root.0.join("tmux"));
    tmux.run(&["new-session", "-d", "-s", "work", "exec cat"]);
    let attach = format!(
        "unset TMUX; exec tmux -S '{}' -f /dev/null -CC attach-session -t work",
        tmux.0.display()
    );
    let windows = "list-windows -F '#{window_name}'";
    let clients = || tmux.run(&["list-clients"]).lines().count();

    let window = root.start(&["sh", "-c", &attach]);
    let version = window.greet_tmux(TIMEOUT).unwrap();
    assert!(version.contains('.'), "{version}");
    assert_eq!(window.ask_tmux(windows, TIMEOUT).unwrap().len(), 1);
    // Its reply is never read by this window, or is by the next one.
    assert!(window.send_tmux(windows));
    drop(window);
    tmux.run(&[
        "new-window",
        "-d",
        "-t",
        "work",
        "-n",
        "meanwhile",
        "exec cat",
    ]);

    let window = reattach(&root);
    assert_eq!(window.greet_tmux(TIMEOUT).unwrap(), version);
    let names = window.ask_tmux(windows, TIMEOUT).unwrap();
    assert_eq!(names.len(), 2);
    assert_eq!(names[1], "meanwhile");
    assert_eq!(clients(), 1);
    window.leave_tmux();
    assert!(!window.in_tmux());
    window.close_window();
    assert!(eventually(|| clients() == 0));
    assert!(tmux.run(&["list-sessions"]).starts_with("work:"));
}

/// Takes the other window of `shell`, waiting until the server lists it.
fn listed(shell: &RemoteShell) -> (u64, String, usize) {
    let mut windows = Vec::new();
    assert!(eventually(|| {
        windows = shell.other_windows().unwrap();
        !windows.is_empty()
    }));
    assert_eq!(windows.len(), 1, "{windows:?}");
    windows.remove(0)
}

#[test]
fn a_pane_moved_to_another_window_is_replayed_there_and_goes_on() {
    let root = Root::new();
    let file = root.0.join("pid");
    let script = format!(
        "echo $$ > {}; echo before-move; while read l; do echo \"got:$l\"; done",
        file.display()
    );
    let source = root.start(&["sh", "-c", &script]);
    let program = pid(&file);
    assert!(eventually(|| source.screen().contains("before-move")));

    let target = root.start(&["sh", "-c", "exec sleep 30"]);
    target.set_layout("target");
    assert!(source.can_move());
    let offers = target.take_offers();
    let (window, title, tabs) = listed(&source);
    assert_eq!(Some(window), target.window());
    assert_eq!((title.as_str(), tabs), ("target", 1));

    let moved = source.move_away(Some(window), "moved").unwrap();
    let (offered, pane) = offers.recv_timeout(TIMEOUT).unwrap();
    assert_eq!(offered, moved);
    // The source may close without stopping the program it gave away.
    source.close_window();
    drop(source);

    let merged = target.merge(offered, pane).unwrap();
    assert_eq!(merged.window(), target.window());
    assert!(eventually(|| merged.screen().contains("before-move")));
    merged.write(b"after\n");
    assert!(eventually(|| merged.screen().contains("got:after")));
    assert!(alive(program));
}

#[test]
fn a_window_that_cannot_take_the_offered_panes_keeps_its_own() {
    let root = Root::new();
    let file = root.0.join("pid");
    let source = root.start(&["sh", "-c", &waiting(&file)]);
    let program = pid(&file);
    let target = root.start(&["sh", "-c", "read l; echo \"got:$l\"; exec sleep 30"]);
    target.set_layout("target");
    let offers = target.take_offers();
    let (window, ..) = listed(&source);

    let moved = source.move_away(Some(window), "moved").unwrap();
    let (offered, pane) = offers.recv_timeout(TIMEOUT).unwrap();
    // Another window took it first.
    let taker = RemoteShell::attach(&root.dir(), &root.launcher(), moved).unwrap();
    let error = target.merge(offered, pane).err().unwrap();
    assert!(error.contains("attached"), "{error}");

    target.write(b"still\n");
    assert!(eventually(|| target.screen().contains("got:still")));
    assert!(alive(program));
    drop(taker);
}

#[test]
fn a_move_to_a_window_that_cannot_take_panes_moves_nothing() {
    let root = Root::new();
    let file = root.0.join("pid");
    let source = root.start(&["sh", "-c", &waiting(&file)]);
    pid(&file);
    let own = source.window();
    assert!(source.move_away(own, "moved").is_err());
    assert!(source.move_away(Some(999), "moved").is_err());
    assert_eq!(source.window(), own);
    // The pane is still the window's: it can be moved to a new one.
    let moved = source.move_away(None, "moved").unwrap();
    assert_ne!(Some(moved), own);
    let taken = RemoteShell::attach(&root.dir(), &root.launcher(), moved).unwrap();
    assert_eq!(taken.window(), Some(moved));
}
