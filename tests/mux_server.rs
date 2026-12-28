//! `graphene --mux` on a temporary runtime folder, driven over its socket with the
//! protocol of the windows.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::let_underscore_must_use
)]

use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use graphene::mux_protocol::{
    Action, AttachedPane, AttachedWindow, BlockStatus, BlockText, CONTROL_HANDOFF_FORMAT, Change,
    ClientMessage, ControlError, Created, CreatedTab, Event, EventKind, Filter, HANDOFF_FORMAT,
    Hello, KEEP_HANDOFF_FORMAT, Kind, PaneInfo, PaneLaunch, PtySize, Reply, Request, ServerMessage,
    ServerPaneId, Share, Spawn, SpawnedPane, SplitSide, TabInfo, Target, TextRange, WindowId,
    WindowInfo, read_frame, write_frame,
};
use serde_json::{Value, json};
use uuid::Uuid;

const TIMEOUT: Duration = Duration::from_secs(10);
/// How long a `graphene ctl` may run, more than it waits for the server: a stuck one fails
/// its test instead of blocking the whole run.
const CTL_TIMEOUT: Duration = Duration::from_secs(60);
/// Size of the panes spawned by the tests.
const SIZE: PtySize = PtySize {
    cols: 80,
    rows: 24,
    cell_width: 8,
    cell_height: 16,
};

/// A `graphene --mux` process on a fresh runtime folder, killed with the folder at the
/// end of the test.
struct Server {
    root: PathBuf,
    child: Child,
}

impl Server {
    fn start() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        // Short: the path of a Unix socket is limited to about 100 bytes.
        let root = PathBuf::from("/tmp").join(format!(
            "gmux-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let child = spawn_server(&root);
        let server = Self { root, child };
        let deadline = Instant::now() + TIMEOUT;
        // Waits for the socket file rather than connecting: a client that comes and goes
        // with no pane lets the server stop.
        while !server.socket().exists() {
            assert!(Instant::now() < deadline, "the server never listened");
            std::thread::sleep(Duration::from_millis(20));
        }
        server
    }

    /// The runtime folder the server derives from the environment it was given.
    fn dir(&self) -> PathBuf {
        runtime_dir(&self.root)
    }

    fn socket(&self) -> PathBuf {
        self.dir().join("mux.sock")
    }

    /// A client that said `Hello`, of a binary that reads no handover state.
    fn connect(&self) -> Client {
        self.connect_reading(0)
    }

    /// A client that said `Hello`, of a binary that reads the handover states up to
    /// `handoff_format`.
    fn connect_reading(&self, handoff_format: u32) -> Client {
        let stream = UnixStream::connect(self.socket()).unwrap();
        stream.set_read_timeout(Some(TIMEOUT)).unwrap();
        let mut client = Client {
            stream,
            output: Vec::new(),
        };
        client.send(ClientMessage::Hello(Hello {
            version: graphene::VERSION.into(),
            handoff_format,
        }));
        match client.recv() {
            ServerMessage::Hello(hello) => assert_eq!(hello.version, graphene::VERSION),
            other => panic!("expected Hello, got {other:?}"),
        }
        client
    }

    /// Waits for the server to exit, `true` when it did within the timeout.
    fn exits(&mut self) -> bool {
        let deadline = Instant::now() + TIMEOUT;
        while Instant::now() < deadline {
            if self.child.try_wait().unwrap().is_some() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        // A failure that only happens on CI is explained by what the server logged.
        if std::thread::panicking() {
            let log = std::fs::read_to_string(self.root.join("server.log")).unwrap_or_default();
            eprintln!("server log:\n{log}");
        }
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// `graphene --mux` with its runtime folder under `root`, and without a session bus to
/// watch.
fn spawn_server(root: &Path) -> Child {
    Command::new(env!("CARGO_BIN_EXE_graphene"))
        .arg("--mux")
        .env("XDG_RUNTIME_DIR", root)
        .env("TMPDIR", root)
        // The server reads the configuration, never the user's.
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(root.join("server.log")).unwrap())
        .spawn()
        .unwrap()
}

/// `config::runtime_dir` for the environment of [`spawn_server`].
fn runtime_dir(root: &Path) -> PathBuf {
    let name = match env!("GRAPHENE_BUILD_CHANNEL") {
        "stable" => "graphene",
        _ => "graphene-dev",
    };
    if cfg!(target_os = "macos") {
        // SAFETY: `getuid` has no precondition and cannot fail.
        let uid = unsafe { libc::getuid() };
        root.join(format!("{name}-{uid}"))
    } else {
        root.join(name)
    }
}

struct Client {
    stream: UnixStream,
    /// Output received so far, of every pane.
    output: Vec<u8>,
}

impl Client {
    fn send(&mut self, message: ClientMessage) {
        write_frame(&mut self.stream, &message.to_frame()).unwrap();
    }

    fn recv(&mut self) -> ServerMessage {
        let frame = read_frame(&mut self.stream)
            .unwrap()
            .expect("the server closed the connection");
        ServerMessage::from_frame(&frame).unwrap()
    }

    /// The next message that is not `Output`, keeping the output met on the way.
    fn recv_control(&mut self) -> ServerMessage {
        loop {
            match self.recv() {
                ServerMessage::Output { bytes, .. } => self.output.extend(bytes),
                other => return other,
            }
        }
    }

    /// Reads output until it contains `text`.
    fn wait_output(&mut self, text: &str) {
        while !String::from_utf8_lossy(&self.output).contains(text) {
            match self.recv() {
                ServerMessage::Output { bytes, .. } => self.output.extend(bytes),
                other => panic!("expected output, got {other:?}"),
            }
        }
    }

    /// Reads output until none comes for `quiet`.
    fn settle(&mut self, quiet: Duration) {
        self.stream.set_read_timeout(Some(quiet)).unwrap();
        while let Ok(Some(frame)) = read_frame(&mut self.stream) {
            match ServerMessage::from_frame(&frame).unwrap() {
                ServerMessage::Output { bytes, .. } => self.output.extend(bytes),
                other => panic!("expected output, got {other:?}"),
            }
        }
        self.stream.set_read_timeout(Some(TIMEOUT)).unwrap();
    }

    fn create_window(&mut self) -> WindowId {
        self.create_identified_window().0
    }

    /// Creates a window, returning the id shown to the user too.
    fn create_identified_window(&mut self) -> (WindowId, Uuid) {
        self.send(ClientMessage::CreateWindow { token: None });
        match self.recv_control() {
            ServerMessage::WindowCreated { window, uuid } => (window, uuid),
            other => panic!("expected WindowCreated, got {other:?}"),
        }
    }

    /// Starts `program` in `window`.
    fn spawn(&mut self, window: WindowId, program: &str, args: &[&str]) -> ServerPaneId {
        self.spawn_in(window, program, args, None).pane
    }

    fn spawn_in(
        &mut self,
        window: WindowId,
        program: &str,
        args: &[&str],
        cwd: Option<PathBuf>,
    ) -> SpawnedPane {
        self.send(ClientMessage::Spawn(Spawn {
            request: 7,
            window,
            program: program.into(),
            args: args.iter().map(|arg| (*arg).to_owned()).collect(),
            env: vec![
                ("PS1".into(), "$ ".into()),
                // As a window started from a pane passes on.
                ("GRAPHENE_PANE_ID".into(), "of-another-pane".into()),
            ],
            cwd,
            size: SIZE,
        }));
        match self.recv_control() {
            ServerMessage::Spawned { request: 7, result } => result.expect("spawned"),
            other => panic!("expected Spawned, got {other:?}"),
        }
    }

    /// Reads until the server closes the connection.
    fn wait_closed(&mut self) {
        loop {
            match read_frame(&mut self.stream) {
                Ok(Some(frame)) => {
                    if let Ok(ServerMessage::Output { bytes, .. }) =
                        ServerMessage::from_frame(&frame)
                    {
                        self.output.extend(bytes);
                    }
                }
                Ok(None) => return,
                Err(error) if error.to_string().contains("timed out") => {
                    panic!("the server kept the connection open")
                }
                Err(_) => return,
            }
        }
    }

    /// Attaches the detached `window`, returning its ids and those of its panes.
    fn attach_window(&mut self, window: WindowId) -> AttachedWindow {
        self.send(ClientMessage::Attach { window });
        match self.recv_control() {
            ServerMessage::Attached { result, .. } => result.expect("attached"),
            other => panic!("expected Attached, got {other:?}"),
        }
    }

    /// Attaches the detached `window`, returning the journal replayed for `pane`.
    fn attach(&mut self, window: WindowId, pane: ServerPaneId) -> Vec<u8> {
        let attached = self.attach_window(window);
        assert_eq!(sizes(&attached), [(pane, SIZE)]);
        match self.recv_control() {
            ServerMessage::Replay {
                pane: replayed,
                bytes,
                ..
            } => {
                assert_eq!(replayed, pane);
                bytes
            }
            other => panic!("expected Replay, got {other:?}"),
        }
    }

    fn type_text(&mut self, pane: ServerPaneId, text: &str) {
        self.send(ClientMessage::Input {
            pane,
            bytes: text.as_bytes().to_vec(),
        });
    }
}

/// The panes of `attached` with their sizes.
fn sizes(attached: &AttachedWindow) -> Vec<(ServerPaneId, PtySize)> {
    let size = |pane: &AttachedPane| (pane.pane, pane.size);
    attached.panes.iter().map(size).collect()
}

/// Whether the process `pid` runs, waiting for it to end within the timeout.
fn process_ends(pid: i32) -> bool {
    let deadline = Instant::now() + TIMEOUT;
    while Instant::now() < deadline {
        // SAFETY: signal 0 only checks that the process exists.
        if unsafe { libc::kill(pid, 0) } != 0 {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

/// The number printed after `pid=` in `output`.
fn printed_pid(output: &[u8]) -> i32 {
    let text = String::from_utf8_lossy(output);
    let start = text.find("pid=").expect("pid printed") + 4;
    text[start..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap()
}

#[test]
fn the_socket_folder_is_private() {
    use std::os::unix::fs::PermissionsExt;
    let server = Server::start();
    let mode = std::fs::metadata(server.dir())
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o700);
}

#[test]
fn a_shell_receives_input_and_sends_output() {
    let server = Server::start();
    let mut client = server.connect();
    let window = client.create_window();
    let pane = client.spawn(window, "sh", &[]);
    client.type_text(pane, "echo mux-$((40 + 2))\n");
    // The echo of the line shows `$((40 + 2))`: only the shell prints `mux-42`.
    client.wait_output("mux-42");
}

#[test]
fn a_detached_window_replays_its_output_to_the_next_client() {
    let server = Server::start();
    let mut first = server.connect();
    let window = first.create_window();
    let pane = first.spawn(window, "sh", &[]);
    first.send(ClientMessage::SetLayout {
        layout: "{\"tabs\":1}".into(),
    });
    first.type_text(pane, "echo mux-$((40 + 2))\n");
    first.wait_output("mux-42");
    first.settle(Duration::from_millis(300));
    first.send(ClientMessage::Detach);
    let seen = first.output.clone();
    drop(first);

    let mut second = server.connect();
    second.send(ClientMessage::ListDetached);
    let windows = match second.recv_control() {
        ServerMessage::Windows { windows } => windows,
        other => panic!("expected Windows, got {other:?}"),
    };
    assert_eq!(windows.len(), 1);
    assert_eq!(windows[0].id, window);
    assert_eq!(windows[0].panes, vec![pane]);
    assert_eq!(windows[0].layout, "{\"tabs\":1}");

    second.send(ClientMessage::Attach { window });
    match second.recv_control() {
        ServerMessage::Attached {
            window: attached,
            result,
        } => {
            assert_eq!(attached, window);
            assert_eq!(sizes(&result.unwrap()), [(pane, SIZE)]);
        }
        other => panic!("expected Attached, got {other:?}"),
    }
    match second.recv_control() {
        ServerMessage::Replay {
            pane: replayed,
            from_offset,
            truncated,
            bytes,
        } => {
            assert_eq!(replayed, pane);
            assert_eq!(from_offset, 0);
            assert!(!truncated);
            assert_eq!(bytes, seen);
        }
        other => panic!("expected Replay, got {other:?}"),
    }
    // The output goes on after the replay.
    second.type_text(pane, "echo again-$((1 + 1))\n");
    second.wait_output("again-2");
}

#[test]
fn the_attach_answer_carries_the_pty_size_of_each_pane() {
    let server = Server::start();
    let mut client = server.connect();
    let window = client.create_window();
    let first = client.spawn(window, "sh", &[]);
    let second = client.spawn(window, "sh", &[]);
    let resized = PtySize {
        cols: 100,
        rows: 30,
        cell_width: 9,
        cell_height: 18,
    };
    client.send(ClientMessage::Resize {
        pane: first,
        size: resized,
    });
    client.send(ClientMessage::Detach);

    let mut next = server.connect();
    next.send(ClientMessage::Attach { window });
    match next.recv_control() {
        ServerMessage::Attached { result, .. } => {
            // Each pane answers with the size its PTY holds, not the one it was
            // spawned at.
            assert_eq!(sizes(&result.unwrap()), [(first, resized), (second, SIZE)]);
        }
        other => panic!("expected Attached, got {other:?}"),
    }
}

#[test]
fn a_window_attached_elsewhere_or_unknown_is_refused() {
    let server = Server::start();
    let mut first = server.connect();
    let window = first.create_window();
    first.spawn(window, "sh", &[]);

    let mut second = server.connect();
    for wanted in [window, WindowId(window.0 + 100)] {
        second.send(ClientMessage::Attach { window: wanted });
        match second.recv_control() {
            ServerMessage::Attached {
                window: refused,
                result: Err(_),
            } => assert_eq!(refused, wanted),
            other => panic!("expected a refusal, got {other:?}"),
        }
    }
}

#[test]
fn resizing_a_pane_to_its_own_size_has_its_program_redraw() {
    let server = Server::start();
    let mut client = server.connect();
    let window = client.create_window();
    let pane = client.spawn(
        window,
        "sh",
        &[
            "-c",
            "trap 'echo redraw' WINCH; echo ready; while :; do sleep 0.05; done",
        ],
    );
    client.wait_output("ready");
    // The size the pane was spawned with: the kernel sends no `SIGWINCH` for it.
    client.send(ClientMessage::Resize { pane, size: SIZE });
    client.wait_output("redraw");
}

#[test]
fn a_client_that_disappears_without_detaching_leaves_its_window_detached() {
    let server = Server::start();
    let mut first = server.connect();
    let window = first.create_window();
    let pane = first.spawn(window, "sh", &[]);
    // A crashed window: its socket closes without `Detach`.
    drop(first);

    let mut second = server.connect();
    let deadline = Instant::now() + TIMEOUT;
    loop {
        second.send(ClientMessage::ListDetached);
        match second.recv_control() {
            ServerMessage::Windows { windows } if !windows.is_empty() => {
                assert_eq!(windows[0].id, window);
                assert_eq!(windows[0].panes, vec![pane]);
                break;
            }
            ServerMessage::Windows { .. } => {
                assert!(Instant::now() < deadline, "the window never detached");
                std::thread::sleep(Duration::from_millis(20));
            }
            other => panic!("expected Windows, got {other:?}"),
        }
    }
}

#[test]
fn a_window_kept_in_the_background_survives_the_close_of_its_panes() {
    // A window closed with "Keep in background" detaches, then its panes are dropped,
    // each sending `ClosePane`: the server keeps them, the window no longer being its.
    let server = Server::start();
    let mut client = server.connect();
    let window = client.create_window();
    let pane = client.spawn(window, "sh", &["-c", "echo pid=$$; exec sleep 60"]);
    client.wait_output("pid=");
    client.settle(Duration::from_millis(100));
    let pid = printed_pid(&client.output);
    client.send(ClientMessage::Detach);
    client.send(ClientMessage::ClosePane { pane });
    client.send(ClientMessage::CloseWindow);
    drop(client);

    let mut next = server.connect();
    next.send(ClientMessage::ListDetached);
    match next.recv_control() {
        ServerMessage::Windows { windows } => {
            assert_eq!(windows.len(), 1);
            assert_eq!(
                (windows[0].id, windows[0].panes.clone()),
                (window, vec![pane])
            );
        }
        other => panic!("expected Windows, got {other:?}"),
    }
    // SAFETY: signal 0 only checks that the process exists.
    assert_eq!(unsafe { libc::kill(pid, 0) }, 0, "the kept program stopped");
    // SAFETY: stops the kept program, which the server would keep for the session.
    unsafe { libc::kill(pid, libc::SIGKILL) };
}

#[test]
fn closing_the_window_stops_its_programs_and_then_the_server() {
    let mut server = Server::start();
    let mut client = server.connect();
    let window = client.create_window();
    client.spawn(window, "sh", &["-c", "echo pid=$$; exec sleep 60"]);
    client.wait_output("pid=");
    client.settle(Duration::from_millis(100));
    let pid = printed_pid(&client.output);
    client.send(ClientMessage::CloseWindow);
    assert!(process_ends(pid), "the program survived CloseWindow");
    drop(client);
    assert!(server.exits(), "the server kept running without panes");
}

#[test]
fn a_program_that_ends_closes_its_pane_with_its_status() {
    let server = Server::start();
    let mut client = server.connect();
    let window = client.create_window();
    let pane = client.spawn(window, "sh", &["-c", "echo bye; exit 3"]);
    match client.recv_control() {
        ServerMessage::PaneExited {
            pane: exited,
            status,
        } => {
            assert_eq!(exited, pane);
            assert_eq!(status, Some(3));
        }
        other => panic!("expected PaneExited, got {other:?}"),
    }
    // The last output comes before the exit.
    assert!(String::from_utf8_lossy(&client.output).contains("bye"));
}

#[test]
fn a_missing_program_is_reported_to_the_window() {
    let server = Server::start();
    let mut client = server.connect();
    let window = client.create_window();
    client.send(ClientMessage::Spawn(Spawn {
        request: 3,
        window,
        program: "graphene-no-such-program".into(),
        ..Spawn::default()
    }));
    match client.recv_control() {
        ServerMessage::Spawned { request: 3, result } => {
            assert!(result.unwrap_err().contains("graphene-no-such-program"));
        }
        other => panic!("expected Spawned, got {other:?}"),
    }
}

#[test]
fn queries_answer_the_foreground_program_and_the_current_folder() {
    let server = Server::start();
    let mut client = server.connect();
    let window = client.create_window();
    let dir = server.root.canonicalize().unwrap();
    // Job control gives `sleep` a group of its own, as in an interactive shell.
    let pane = client
        .spawn_in(
            window,
            "sh",
            &["-c", "set -m; sleep 60; true"],
            Some(dir.clone()),
        )
        .pane;
    client.send(ClientMessage::QueryCwd { request: 1, pane });
    match client.recv_control() {
        ServerMessage::Cwd { request: 1, path } => {
            assert_eq!(path.map(|path| path.canonicalize().unwrap()), Some(dir));
        }
        other => panic!("expected Cwd, got {other:?}"),
    }
    let deadline = Instant::now() + TIMEOUT;
    loop {
        client.send(ClientMessage::QueryForeground { request: 2, pane });
        match client.recv_control() {
            ServerMessage::Foreground {
                request: 2,
                program: Some(program),
            } if program.name == "sleep" => break,
            // Until then the answer is nothing, or `sh` itself before it starts `sleep`.
            ServerMessage::Foreground { request: 2, .. } => {
                assert!(
                    Instant::now() < deadline,
                    "sleep never reached the foreground"
                );
                std::thread::sleep(Duration::from_millis(20));
            }
            other => panic!("expected Foreground, got {other:?}"),
        }
    }
    client.send(ClientMessage::CloseWindow);
}

#[test]
fn a_second_server_leaves_the_running_one_alone() {
    let server = Server::start();
    let mut second = spawn_server(&server.root);
    let status = second.wait().unwrap();
    assert!(status.success());
    // The first one still serves.
    let mut client = server.connect();
    client.create_window();
}

#[test]
fn a_client_must_say_hello_first() {
    let server = Server::start();
    let mut stream = UnixStream::connect(server.socket()).unwrap();
    stream.set_read_timeout(Some(TIMEOUT)).unwrap();
    // The server's own Hello comes first.
    let frame = read_frame(&mut stream).unwrap().unwrap();
    assert!(matches!(
        ServerMessage::from_frame(&frame).unwrap(),
        ServerMessage::Hello(_)
    ));
    write_frame(
        &mut stream,
        &ClientMessage::CreateWindow { token: None }.to_frame(),
    )
    .unwrap();
    assert!(matches!(read_frame(&mut stream), Ok(None) | Err(_)));
}

#[test]
fn a_server_handed_over_to_a_new_binary_keeps_its_programs() {
    let mut server = Server::start();
    let mut first = server.connect_reading(HANDOFF_FORMAT);
    let window = first.create_window();
    let pane = first.spawn(window, "sh", &[]);
    first.send(ClientMessage::SetLayout {
        layout: "{\"tabs\":1}".into(),
    });
    // Quoted so that the echo of the command line holds no `pid=`.
    first.type_text(pane, "echo \"pid\"=$$\n");
    first.wait_output("pid=");
    first.settle(Duration::from_millis(300));
    let shell = printed_pid(&first.output);
    // Written while the server hands over: nothing is lost.
    first.type_text(pane, "sleep 0.5; echo late-$((20 + 1))\n");
    first.settle(Duration::from_millis(100));
    first.send(ClientMessage::Upgrade {
        exe: env!("CARGO_BIN_EXE_graphene").into(),
    });
    first.wait_closed();
    let seen = first.output.clone();

    let mut second = server.connect_reading(HANDOFF_FORMAT);
    second.send(ClientMessage::ListDetached);
    let windows = match second.recv_control() {
        ServerMessage::Windows { windows } => windows,
        other => panic!("expected Windows, got {other:?}"),
    };
    assert_eq!(windows.len(), 1);
    assert_eq!(windows[0].id, window);
    assert_eq!(windows[0].layout, "{\"tabs\":1}");
    let replayed = second.attach(window, pane);
    assert!(replayed.starts_with(&seen));
    second.output = replayed;
    second.wait_output("late-21");
    // The same shell, child of the same process.
    second.type_text(pane, "echo \"again-pid\"=$$\n");
    second.wait_output("again-pid=");
    second.settle(Duration::from_millis(200));
    let text = String::from_utf8_lossy(&second.output).into_owned();
    let again = text.rfind("again-pid=").unwrap();
    assert_eq!(printed_pid(&text.as_bytes()[again + 6..]), shell);
    assert!(server.child.try_wait().unwrap().is_none());
    // The handed over server still reaps its programs.
    second.type_text(pane, "exit 3\n");
    loop {
        match second.recv_control() {
            ServerMessage::PaneExited {
                pane: ended,
                status,
            } if ended == pane => {
                assert_eq!(status, Some(3));
                break;
            }
            ServerMessage::Output { .. } => {}
            other => panic!("expected PaneExited, got {other:?}"),
        }
    }
    // A new window and pane get new ids.
    let next = second.create_window();
    assert_ne!(next, window);
    assert_ne!(second.spawn(next, "sh", &[]), pane);
}

#[test]
fn windows_and_panes_keep_their_uuid_when_detached_attached_and_handed_over() {
    let server = Server::start();
    let mut first = server.connect_reading(HANDOFF_FORMAT);
    let (window, window_uuid) = first.create_identified_window();
    let pane = first.spawn_in(window, "sh", &[], None);
    let other = first.spawn_in(window, "sh", &[], None);
    let ids = [window_uuid, pane.uuid, other.uuid];
    assert!(ids.iter().all(|uuid| uuid.get_version_num() == 7));
    assert!(ids[0] != ids[1] && ids[1] != ids[2] && ids[0] != ids[2]);
    // The programs of a pane find its id, not the one the window passed on.
    first.type_text(pane.pane, "echo \"id\"=$GRAPHENE_PANE_ID.\n");
    first.wait_output(&format!("id={}.", pane.uuid));
    first.send(ClientMessage::Detach);
    drop(first);

    let expected = AttachedWindow {
        uuid: window_uuid,
        panes: [pane, other]
            .map(|SpawnedPane { pane, uuid }| AttachedPane {
                pane,
                uuid,
                size: SIZE,
            })
            .to_vec(),
    };
    let mut second = server.connect_reading(HANDOFF_FORMAT);
    assert_eq!(second.attach_window(window), expected);
    second.send(ClientMessage::Upgrade {
        exe: env!("CARGO_BIN_EXE_graphene").into(),
    });
    second.wait_closed();

    let mut third = server.connect_reading(HANDOFF_FORMAT);
    assert_eq!(third.attach_window(window), expected);
}

#[test]
fn a_pane_ended_by_a_signal_is_logged_with_it() {
    let server = Server::start();
    let mut client = server.connect();
    let window = client.create_window();
    let pane = client.spawn(window, "sh", &["-c", "kill -KILL $$"]);
    match client.recv_control() {
        ServerMessage::PaneExited {
            pane: ended,
            status: None,
        } => assert_eq!(ended, pane),
        other => panic!("expected PaneExited, got {other:?}"),
    }
    let log = std::fs::read_to_string(server.root.join("server.log")).unwrap();
    assert!(log.contains("ended by signal 9"), "{log}");
}

#[test]
fn programs_do_not_inherit_the_descriptors_left_by_what_starts_the_new_binary() {
    use std::os::unix::fs::PermissionsExt;
    let server = Server::start();
    // As the runtime of an AppImage: same process, with a descriptor of its own.
    let wrapper = server.dir().join("wrapper");
    let graphene = env!("CARGO_BIN_EXE_graphene");
    std::fs::write(
        &wrapper,
        format!("#!/bin/bash\nexec 99</dev/null\nexec '{graphene}' \"$@\"\n"),
    )
    .unwrap();
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o700)).unwrap();
    let mut first = server.connect_reading(HANDOFF_FORMAT);
    let window = first.create_window();
    first.spawn(window, "sh", &[]);
    first.send(ClientMessage::Upgrade { exe: wrapper });
    first.wait_closed();

    let mut second = server.connect_reading(HANDOFF_FORMAT);
    let next = second.create_window();
    let check = "if [ -e /dev/fd/99 ]; then echo fd-left; else echo fd-closed; fi; sleep 30";
    second.spawn(next, "sh", &["-c", check]);
    second.wait_output("fd-");
    second.settle(Duration::from_millis(100));
    assert!(String::from_utf8_lossy(&second.output).contains("fd-closed"));
}

#[test]
fn a_handover_the_window_cannot_read_is_refused() {
    let mut server = Server::start();
    let mut first = server.connect();
    let window = first.create_window();
    let pane = first.spawn(window, "sh", &[]);
    first.type_text(pane, "echo before-$((1 + 1))\n");
    first.wait_output("before-2");
    first.send(ClientMessage::Upgrade {
        exe: env!("CARGO_BIN_EXE_graphene").into(),
    });
    // The connection closes, and the server goes on with its window detached.
    first.wait_closed();
    let mut second = server.connect();
    let replayed = second.attach(window, pane);
    assert!(String::from_utf8_lossy(&replayed).contains("before-2"));
    assert!(server.child.try_wait().unwrap().is_none());
}

#[test]
fn a_handover_to_a_missing_binary_leaves_the_server_running() {
    let mut server = Server::start();
    let mut first = server.connect_reading(HANDOFF_FORMAT);
    let window = first.create_window();
    let pane = first.spawn(window, "sh", &[]);
    first.type_text(pane, "echo kept-$((2 + 2))\n");
    first.wait_output("kept-4");
    first.send(ClientMessage::Upgrade {
        exe: "/nonexistent/graphene".into(),
    });
    first.wait_closed();
    let mut second = server.connect_reading(HANDOFF_FORMAT);
    let replayed = second.attach(window, pane);
    assert!(String::from_utf8_lossy(&replayed).contains("kept-4"));
    second.type_text(pane, "echo still-$((3 + 3))\n");
    second.output = replayed;
    second.wait_output("still-6");
    assert!(server.child.try_wait().unwrap().is_none());
}

#[test]
fn a_range_kept_is_replayed_before_the_journal_it_was_trimmed_from() {
    let server = Server::start();
    let mut first = server.connect_reading(KEEP_HANDOFF_FORMAT);
    let window = first.create_window();
    let pane = first.spawn(window, "sh", &[]);
    first.type_text(pane, "echo mux-$((40 + 2))\n");
    first.wait_output("mux-42");
    first.settle(Duration::from_millis(300));
    let end = first.output.len() as u64;
    let kept = first.output[..4].to_vec();
    first.send(ClientMessage::Keep {
        pane,
        ranges: vec![(0, 4)],
    });
    first.send(ClientMessage::Trim { pane, offset: end });
    first.send(ClientMessage::Detach);
    drop(first);

    let mut second = server.connect_reading(KEEP_HANDOFF_FORMAT);
    second.send(ClientMessage::Attach { window });
    assert!(matches!(
        second.recv_control(),
        ServerMessage::Attached { result: Ok(_), .. }
    ));
    assert_eq!(
        second.recv_control(),
        ServerMessage::ReplayKept {
            pane,
            start: 0,
            bytes: kept,
        }
    );
    match second.recv_control() {
        ServerMessage::Replay { from_offset, .. } => assert_eq!(from_offset, end),
        other => panic!("expected Replay, got {other:?}"),
    }
    second.send(ClientMessage::Detach);
    drop(second);

    // A window that does not know the segments only gets the journal.
    let mut older = server.connect_reading(KEEP_HANDOFF_FORMAT - 1);
    older.attach(window, pane);
}

/// `graphene ctl` with `args`, on the runtime folder and the configuration of `root`.
fn ctl(root: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_graphene"));
    command
        .arg("ctl")
        .args(args)
        .env("XDG_RUNTIME_DIR", root)
        .env("TMPDIR", root)
        .env("XDG_CONFIG_HOME", root.join("config"))
        // The tests may run in a pane of the user.
        .env_remove("GRAPHENE_PANE_ID")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

/// Runs `graphene ctl` with `args` against `server`: its exit code, its output and its
/// errors.
fn run_ctl(server: &Server, args: &[&str]) -> (i32, String, String) {
    outcome(ctl(&server.root, args).spawn().unwrap())
}

fn outcome(ctl: Child) -> (i32, String, String) {
    let (done, output) = mpsc::channel();
    // A stuck command ends with its server, that the failed test stops.
    std::thread::spawn(move || done.send(ctl.wait_with_output()));
    let output = output
        .recv_timeout(CTL_TIMEOUT)
        .expect("graphene ctl is stuck")
        .unwrap();
    (
        output.status.code().expect("an exit code"),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

/// The windows printed by `graphene ctl list --json`, which must succeed.
fn listed((code, stdout, stderr): (i32, String, String)) -> Vec<Value> {
    assert_eq!(code, 0, "{stderr}");
    let snapshot: Value = serde_json::from_str(&stdout).unwrap();
    snapshot["windows"].as_array().unwrap().clone()
}

impl Client {
    /// Waits for the server to ask this window to describe itself, and returns the
    /// number of the command.
    fn asked_to_describe(&mut self) -> u64 {
        match self.recv_control() {
            ServerMessage::Command {
                request,
                action: Action::Describe,
                ..
            } => request,
            other => panic!("expected Command, got {other:?}"),
        }
    }

    /// Describes this window, of one tab per pane of `panes`, then waits for the action
    /// relayed to it and returns it with its number and its target.
    fn relayed(&mut self, panes: &[SpawnedPane]) -> (u64, Action, Target) {
        let request = self.asked_to_describe();
        self.describe(request, panes);
        match self.recv_control() {
            ServerMessage::Command {
                request,
                action,
                target,
            } => (request, action, target),
            other => panic!("expected Command, got {other:?}"),
        }
    }

    fn done(&mut self, request: u64, result: Result<Reply, ControlError>) {
        self.send(ClientMessage::CommandDone { request, result });
    }

    /// Answers the command `request` with a window of one tab per pane of `panes`.
    fn describe(&mut self, request: u64, panes: &[SpawnedPane]) {
        let tabs = panes
            .iter()
            .enumerate()
            .map(|(index, pane)| TabInfo {
                id: Uuid::from_u128(index as u128 + 1),
                title: format!("tab {index}"),
                active: index == 0,
                panes: vec![PaneInfo {
                    id: pane.uuid,
                    title: format!("pane {index}"),
                    active: true,
                    ..PaneInfo::default()
                }],
            })
            .collect();
        self.send(ClientMessage::CommandDone {
            request,
            result: Ok(Reply::Described(WindowInfo {
                focused: true,
                tabs,
                ..WindowInfo::default()
            })),
        });
    }
}

/// A layout blob of tabs of one pane each, as a window writes it; the tabs have an id
/// when `identified`.
fn layout_of(panes: &[ServerPaneId], identified: bool) -> String {
    let tabs: Vec<_> = (0..panes.len())
        .map(|index| {
            let mut tab = json!({
                "title": format!("kept {index}"),
                "tree": { "Pane": { "cwd": null } },
                "active": 0,
                "zoomed": false,
            });
            if identified {
                tab["id"] = json!(Uuid::from_u128(index as u128 + 1));
            }
            tab
        })
        .collect();
    json!({
        "version": 1,
        "window": {
            "version": 1,
            "kind": "Normal",
            "window": { "width": 800, "height": 600, "maximized": false },
            "placement": null,
            "tabs": tabs,
            "active_tab": panes.len() - 1,
            "closed_at": null,
        },
        "panes": panes.iter().map(|pane| json!({ "pane": pane })).collect::<Vec<_>>(),
    })
    .to_string()
}

#[test]
fn ctl_lists_the_attached_window_with_what_the_server_knows_of_its_panes() {
    let server = Server::start();
    let dir = server.root.join("project");
    std::fs::create_dir(&dir).unwrap();
    let mut window = server.connect_reading(CONTROL_HANDOFF_FORMAT);
    let (id, uuid) = window.create_identified_window();
    let first = window.spawn_in(id, "sh", &[], Some(dir.clone()));
    let second = window.spawn_in(id, "sleep", &["60"], None);
    window.type_text(first.pane, "echo mux-$((40 + 2)); sleep 60\n");
    window.wait_output("mux-42");

    // The shell puts `sleep` in the foreground right after its output.
    let deadline = Instant::now() + TIMEOUT;
    let windows = loop {
        let ctl = ctl(&server.root, &["list", "--json"]).spawn().unwrap();
        let request = window.asked_to_describe();
        window.describe(request, &[first, second]);
        let windows = listed(outcome(ctl));
        if windows[0]["tabs"][0]["panes"][0]["command"] == "sleep" {
            break windows;
        }
        assert!(Instant::now() < deadline, "no command: {windows:?}");
    };
    assert_eq!(windows.len(), 1);
    let listed_window = &windows[0];
    assert_eq!(listed_window["id"], json!(uuid));
    assert_eq!(listed_window["title"], "tab 0");
    for key in ["attached", "focused", "controllable", "responding"] {
        assert_eq!(listed_window[key], true, "{key}");
    }
    let pane = &listed_window["tabs"][0]["panes"][0];
    assert_eq!(pane["id"], json!(first.uuid));
    let cwd = Path::new(pane["cwd"].as_str().unwrap());
    assert_eq!(cwd, dir.canonicalize().unwrap());

    // The conditions narrow the list down to what matches.
    let ctl = ctl(
        &server.root,
        &["list", "--match", "cmd:sleep", "--match", "cwd:/project"],
    )
    .spawn()
    .unwrap();
    let request = window.asked_to_describe();
    window.describe(request, &[first, second]);
    let (code, text, _) = outcome(ctl);
    assert_eq!(code, 0);
    assert!(text.starts_with(&format!("window {uuid}  tab 0  [focused]\n")));
    assert!(text.contains(&first.uuid.to_string()));
    assert!(!text.contains(&second.uuid.to_string()));
}

#[test]
fn ctl_describes_a_detached_window_from_its_layout_with_stable_ids() {
    let server = Server::start();
    let mut window = server.connect();
    let (id, uuid) = window.create_identified_window();
    let panes = [
        window.spawn_in(id, "sleep", &["60"], None),
        window.spawn_in(id, "sleep", &["60"], None),
        window.spawn_in(id, "sleep", &["60"], None),
    ];
    // Written before the tabs had an id, and before the last pane opened.
    window.send(ClientMessage::SetLayout {
        layout: layout_of(&[panes[0].pane, panes[1].pane], false),
    });
    window.send(ClientMessage::Detach);

    let first = listed(run_ctl(&server, &["list", "--json"]));
    assert_eq!(first.len(), 1);
    assert_eq!(first[0]["id"], json!(uuid));
    assert_eq!(first[0]["attached"], false);
    assert_eq!(first[0]["title"], "kept 1");
    let tabs = first[0]["tabs"].as_array().unwrap();
    assert_eq!(tabs.len(), 3);
    for (tab, pane) in tabs.iter().zip(&panes) {
        assert_eq!(tab["panes"][0]["id"], json!(pane.uuid));
        assert_eq!(tab["panes"][0]["active"], true);
    }
    assert_eq!(tabs[1]["active"], true);
    assert_eq!(tabs[2]["id"], json!(panes[2].uuid));

    assert_eq!(listed(run_ctl(&server, &["list", "--json"])), first);
    let tab = tabs[0]["id"].as_str().unwrap();
    let narrowed = listed(run_ctl(&server, &["list", "--json", "--tab", tab]));
    assert_eq!(narrowed[0]["tabs"].as_array().unwrap().len(), 1);
}

#[test]
fn ctl_describes_a_window_that_detaches_instead_of_answering() {
    let server = Server::start();
    let mut window = server.connect_reading(CONTROL_HANDOFF_FORMAT);
    let (id, _) = window.create_identified_window();
    let pane = window.spawn_in(id, "sleep", &["60"], None);
    window.send(ClientMessage::SetLayout {
        layout: layout_of(&[pane.pane], true),
    });
    let ctl = ctl(&server.root, &["list", "--json"]).spawn().unwrap();
    window.asked_to_describe();
    drop(window);
    let windows = listed(outcome(ctl));
    assert_eq!(windows[0]["attached"], false);
    assert_eq!(windows[0]["tabs"][0]["id"], json!(Uuid::from_u128(1)));
}

#[test]
fn ctl_does_not_wait_for_ever_for_a_silent_window_nor_ask_an_older_one() {
    let server = Server::start();
    let mut silent = server.connect_reading(CONTROL_HANDOFF_FORMAT);
    let (id, silent_uuid) = silent.create_identified_window();
    silent.spawn(id, "sleep", &["60"]);
    let mut older = server.connect_reading(CONTROL_HANDOFF_FORMAT - 1);
    let (id, older_uuid) = older.create_identified_window();
    older.spawn(id, "sleep", &["60"]);

    let started = Instant::now();
    let windows = listed(run_ctl(&server, &["list", "--json"]));
    assert!(started.elapsed() >= Duration::from_secs(2));
    assert_eq!(windows.len(), 2);
    assert_eq!(windows[0]["id"], json!(silent_uuid));
    assert_eq!(windows[0]["controllable"], true);
    assert_eq!(windows[0]["responding"], false);
    assert_eq!(windows[1]["id"], json!(older_uuid));
    assert_eq!(windows[1]["controllable"], false);
    assert_eq!(windows[1]["responding"], true);

    // The late answer is ignored, and the window still served.
    let request = silent.asked_to_describe();
    silent.describe(request, &[]);
    silent.send(ClientMessage::ListDetached);
    assert!(matches!(
        silent.recv_control(),
        ServerMessage::Windows { .. }
    ));
    // Nothing the older window would not understand was sent to it.
    older.send(ClientMessage::ListDetached);
    assert!(matches!(
        older.recv_control(),
        ServerMessage::Windows { .. }
    ));
}

/// The target of an action on `pane`, as relayed to its window.
fn on_pane(pane: SpawnedPane) -> Target {
    Target {
        pane: Some(pane.uuid),
        ..Target::default()
    }
}

#[test]
fn ctl_has_the_window_do_an_action_and_prints_the_ids_created() {
    let server = Server::start();
    let mut window = server.connect_reading(CONTROL_HANDOFF_FORMAT);
    let (id, uuid) = window.create_identified_window();
    let pane = window.spawn_in(id, "sleep", &["60"], None);

    let args = [
        "new-tab",
        "--json",
        "--title",
        "logs",
        "--profile",
        "my work",
        "--cwd",
        "/",
        "--",
        "top",
        "-d",
        "1",
    ];
    let new_tab = ctl(&server.root, &args).spawn().unwrap();
    let (request, action, target) = window.relayed(&[pane]);
    assert_eq!(
        action,
        Action::NewTab {
            title: Some("logs".into()),
            launch: PaneLaunch {
                profile: Some("my work".into()),
                cwd: Some("/".into()),
                command: Some(vec!["top".into(), "-d".into(), "1".into()]),
            },
        }
    );
    // The window that had the focus last, as nothing else is designated.
    assert_eq!(target.window, Some(uuid));
    let created = Created {
        tab: Uuid::from_u128(7),
        pane: Uuid::from_u128(8),
        ..Created::default()
    };
    window.done(request, Ok(Reply::Created(created.clone())));
    let (code, stdout, stderr) = outcome(new_tab);
    assert_eq!(code, 0, "{stderr}");
    assert_eq!(
        serde_json::from_str::<Value>(&stdout).unwrap(),
        json!({ "window": uuid, "tab": created.tab, "pane": created.pane })
    );

    // The pane of the shell that runs the command, and what the window refuses.
    let split = ctl(&server.root, &["split", "--direction", "down"])
        .env("GRAPHENE_PANE_ID", pane.uuid.to_string())
        .spawn()
        .unwrap();
    let (request, _, target) = window.relayed(&[pane]);
    assert_eq!(target, on_pane(pane));
    window.done(request, Err(ControlError::NoRoom));
    let (code, stdout, stderr) = outcome(split);
    assert_eq!((code, stdout.as_str()), (1, ""));
    assert!(stderr.contains("too small"));
}

#[test]
fn ctl_sends_the_text_of_its_input() {
    use std::io::Write;
    let server = Server::start();
    let mut window = server.connect_reading(CONTROL_HANDOFF_FORMAT);
    let (id, _) = window.create_identified_window();
    let pane = window.spawn_in(id, "sleep", &["60"], None);
    let target = pane.uuid.to_string();
    let mut send = ctl(&server.root, &["send-text", "--stdin", "--pane", &target])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = send.stdin.take().unwrap();
    stdin.write_all("écho\n".as_bytes()).unwrap();
    drop(stdin);
    let (request, action, target) = window.relayed(&[pane]);
    assert_eq!(
        action,
        Action::SendText {
            text: "écho\n".into()
        }
    );
    assert_eq!(target, on_pane(pane));
    window.done(request, Ok(Reply::Done));
    assert_eq!(outcome(send), (0, String::new(), String::new()));
}

#[test]
fn ctl_prints_the_text_of_a_pane() {
    let server = Server::start();
    let mut window = server.connect_reading(CONTROL_HANDOFF_FORMAT);
    let (id, _) = window.create_identified_window();
    let pane = window.spawn_in(id, "sleep", &["60"], None);
    let uuid = pane.uuid.to_string();
    let mut get = |options: &[&str], range, ansi, result| {
        let args = [&["get-text", "--pane", &uuid], options].concat();
        let get = ctl(&server.root, &args).spawn().unwrap();
        let (request, action, target) = window.relayed(&[pane]);
        assert_eq!(action, Action::GetText { range, ansi });
        assert_eq!(target, on_pane(pane));
        window.done(request, result);
        outcome(get)
    };

    // More than what the server lets wait for a window before it stops reading its panes.
    let long = "é \"quoted\"\n".repeat(600_000);
    let text = long.trim_end().to_owned();
    let (code, stdout, stderr) = get(
        &["--history", "--ansi"],
        TextRange::History,
        true,
        Ok(Reply::Text { text }),
    );
    assert_eq!(code, 0, "{stderr}");
    assert!(stdout == long, "{} bytes printed", stdout.len());

    let block = TextRange::Block { number: 2 };
    let make = BlockText {
        command: Some("make".into()),
        output: "failed".into(),
        status: BlockStatus::Failure,
        exit_code: Some(2),
    };
    let (code, stdout, _) = get(&["--block", "2"], block, false, Ok(Reply::Block(make)));
    assert_eq!((code, &*stdout), (0, "make\nfailed\n[exit code 2]\n"));

    let refused = Err(ControlError::NoBlock { count: 1 });
    let (code, stdout, stderr) = get(&["--block", "2"], block, false, refused);
    assert_eq!((code, &*stdout), (1, ""));
    assert!(stderr.contains("only one finished"), "{stderr}");
}

#[test]
fn ctl_gives_up_on_a_window_that_does_not_act_and_ignores_its_late_answer() {
    let server = Server::start();
    let mut window = server.connect_reading(CONTROL_HANDOFF_FORMAT);
    let (id, _) = window.create_identified_window();
    let pane = window.spawn_in(id, "sleep", &["60"], None);

    let started = Instant::now();
    let focus = ctl(&server.root, &["focus"]).spawn().unwrap();
    let (late, _, _) = window.relayed(&[pane]);
    let (code, _, stderr) = outcome(focus);
    assert_eq!(code, 1);
    assert!(stderr.contains("did not answer in time"), "{stderr}");
    assert!(started.elapsed() >= Duration::from_secs(2));

    let close = ctl(&server.root, &["close"]).spawn().unwrap();
    let (request, _, _) = window.relayed(&[pane]);
    window.done(late, Err(ControlError::NoRoom));
    window.done(request, Ok(Reply::Done));
    assert_eq!(outcome(close), (0, String::new(), String::new()));
}

#[test]
fn ctl_takes_a_window_that_leaves_as_closed_but_not_as_having_done_the_rest() {
    let server = Server::start();
    // The server stops with its last client.
    let _other = server.connect();
    for (action, expected) in [("close", 0), ("focus", 1)] {
        let mut window = server.connect_reading(CONTROL_HANDOFF_FORMAT);
        let (id, uuid) = window.create_identified_window();
        let pane = window.spawn_in(id, "sleep", &["60"], None);
        let ctl = ctl(&server.root, &[action, "--window", &uuid.to_string()])
            .spawn()
            .unwrap();
        let (_, _, target) = window.relayed(&[pane]);
        assert_eq!(target.window, Some(uuid));
        window.send(ClientMessage::CloseWindow);
        drop(window);
        let (code, _, stderr) = outcome(ctl);
        assert_eq!(code, expected, "{action}: {stderr}");
    }
}

#[test]
fn ctl_only_waits_for_the_window_it_acts_on() {
    let server = Server::start();
    let mut stuck = server.connect_reading(CONTROL_HANDOFF_FORMAT);
    let (id, stuck_uuid) = stuck.create_identified_window();
    let stuck_pane = stuck.spawn_in(id, "sleep", &["60"], None);
    let mut older = server.connect_reading(CONTROL_HANDOFF_FORMAT - 1);
    let (id, older_uuid) = older.create_identified_window();
    older.spawn(id, "sleep", &["60"]);
    let mut window = server.connect_reading(CONTROL_HANDOFF_FORMAT);
    let (id, _) = window.create_identified_window();
    let pane = window.spawn_in(id, "sleep", &["60"], None);

    let started = Instant::now();
    let args = ["send-key", "enter", "--pane", &pane.uuid.to_string()];
    let send = ctl(&server.root, &args).spawn().unwrap();
    let (request, _, _) = window.relayed(&[pane]);
    window.done(request, Ok(Reply::Done));
    assert_eq!(outcome(send).0, 0);
    assert!(started.elapsed() < Duration::from_secs(2));

    let refused = |option: &str, id: Uuid, reason: &str| {
        let (code, _, stderr) = run_ctl(&server, &["send-text", "x", option, &id.to_string()]);
        assert_eq!(code, 1);
        assert!(stderr.contains(reason), "{stderr}");
    };
    refused("--window", older_uuid, "too old");
    refused("--window", stuck_uuid, "did not answer in time");
    refused("--pane", stuck_pane.uuid, "did not answer in time");
    let started = Instant::now();
    refused("--pane", Uuid::from_u128(1), "no window, tab or pane");
    assert!(started.elapsed() < Duration::from_secs(2));
}

/// The request `action` on `target`, as `graphene ctl` sends it.
fn control_request(action: Action, target: Target) -> ClientMessage {
    ClientMessage::Control(Request {
        request: 5,
        action,
        target,
    })
}

fn new_window() -> ClientMessage {
    let action = Action::NewWindow {
        title: None,
        layout: None,
        launch: PaneLaunch::default(),
    };
    control_request(action, Target::default())
}

fn new_tab(target: Target) -> ClientMessage {
    let action = Action::NewTab {
        title: None,
        launch: PaneLaunch::default(),
    };
    control_request(action, target)
}

impl Client {
    /// The answer to the request of this `graphene ctl`.
    fn answered(&mut self) -> Result<Reply, ControlError> {
        match self.recv() {
            ServerMessage::ControlReply { request: 5, result } => result,
            other => panic!("expected ControlReply, got {other:?}"),
        }
    }

    /// The token of the window this `graphene ctl` is told to start.
    fn told_to_open(&mut self) -> Uuid {
        match self.answered() {
            Ok(Reply::Open { token }) => token,
            other => panic!("expected Open, got {other:?}"),
        }
    }

    /// Creates the window started with `token`.
    fn open_with(&mut self, token: Uuid) -> (WindowId, Uuid) {
        self.send(ClientMessage::CreateWindow { token: Some(token) });
        match self.recv_control() {
            ServerMessage::WindowCreated { window, uuid } => (window, uuid),
            other => panic!("expected WindowCreated, got {other:?}"),
        }
    }
}

#[test]
fn ctl_gets_the_ids_of_the_window_it_started_not_of_another() {
    let server = Server::start();
    let mut ctls = [(); 2].map(|()| server.connect());
    let tokens = ctls.each_mut().map(|ctl| {
        ctl.send(new_window());
        ctl.told_to_open()
    });
    assert_ne!(tokens[0], tokens[1]);
    // A window the user opens meanwhile, then the two asked, the last one first.
    server
        .connect_reading(CONTROL_HANDOFF_FORMAT)
        .create_window();
    for index in [1, 0] {
        let mut window = server.connect_reading(CONTROL_HANDOFF_FORMAT);
        let (id, uuid) = window.open_with(tokens[index]);
        let pane = window.spawn_in(id, "sleep", &["60"], None);
        let request = window.asked_to_describe();
        window.describe(request, &[pane]);
        let created = Created {
            window: uuid,
            tab: Uuid::from_u128(1),
            pane: pane.uuid,
            tabs: Vec::new(),
        };
        assert_eq!(ctls[index].answered(), Ok(Reply::Created(created)));
    }
}

#[test]
fn ctl_gets_the_ids_of_all_the_tabs_of_a_layout() {
    let server = Server::start();
    let with_layout = Action::NewWindow {
        title: None,
        layout: Some("dev".into()),
        launch: PaneLaunch::default(),
    };
    let open_layout = Action::OpenLayout { name: "dev".into() };
    // Without any window, both open one.
    let mut windows = Vec::new();
    let mut ctls = [with_layout, open_layout.clone()].map(|action| {
        let mut ctl = server.connect();
        ctl.send(control_request(action, Target::default()));
        let token = ctl.told_to_open();
        (ctl, token)
    });
    for (ctl, token) in &mut ctls {
        let mut window = server.connect_reading(CONTROL_HANDOFF_FORMAT);
        let (id, uuid) = window.open_with(*token);
        let first = window.spawn_in(id, "sleep", &["60"], None);
        let request = window.asked_to_describe();
        let panes = [first, window.spawn_in(id, "sleep", &["60"], None)];
        window.describe(request, &panes);
        let Ok(Reply::Created(created)) = ctl.answered() else {
            panic!("the window opened");
        };
        assert_eq!(created.window, uuid);
        let opened: Vec<_> = created.tabs.iter().flat_map(|tab| &tab.panes).collect();
        assert_eq!(opened, [&panes[0].uuid, &panes[1].uuid]);
        assert!(created.tabs.iter().any(|tab| tab.tab == created.tab));
        assert!(opened.contains(&&created.pane));
        windows.push((window, uuid, panes));
    }

    // In an open window, the window tells what it opened.
    let (window, uuid, panes) = &mut windows[1];
    let mut ctl = server.connect();
    ctl.send(control_request(open_layout.clone(), on_window(*uuid)));
    let (request, action, _) = window.relayed(panes);
    assert_eq!(action, open_layout);
    let created = Created {
        tab: Uuid::from_u128(5),
        pane: Uuid::from_u128(6),
        tabs: vec![CreatedTab {
            tab: Uuid::from_u128(5),
            panes: vec![Uuid::from_u128(6)],
        }],
        ..Created::default()
    };
    window.done(request, Ok(Reply::Created(created.clone())));
    let expected = Created {
        window: *uuid,
        ..created
    };
    assert_eq!(ctl.answered(), Ok(Reply::Created(expected)));
}

#[test]
fn ctl_is_told_when_the_window_it_started_fails() {
    let server = Server::start();
    let mut ctl = server.connect();

    ctl.send(new_window());
    let mut window = server.connect_reading(CONTROL_HANDOFF_FORMAT);
    let (id, _) = window.open_with(ctl.told_to_open());
    window.send(ClientMessage::Spawn(Spawn {
        request: 7,
        window: id,
        program: "/nonexistent/program".into(),
        size: SIZE,
        ..Spawn::default()
    }));
    assert_eq!(ctl.answered(), Err(ControlError::SpawnFailed));

    ctl.send(new_window());
    let mut window = server.connect_reading(CONTROL_HANDOFF_FORMAT);
    window.open_with(ctl.told_to_open());
    drop(window);
    assert_eq!(ctl.answered(), Err(ControlError::WindowGone));
}

#[test]
fn a_window_that_never_opens_is_given_up_and_may_still_open_later() {
    let server = Server::start();
    let mut ctl = server.connect();
    ctl.stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    ctl.send(new_window());
    let token = ctl.told_to_open();
    let started = Instant::now();
    assert_eq!(ctl.answered(), Err(ControlError::NotOpened));
    assert!(started.elapsed() >= Duration::from_secs(9));

    // The late window is one like the others: nobody asks it to describe itself.
    let mut window = server.connect_reading(CONTROL_HANDOFF_FORMAT);
    let (id, _) = window.open_with(token);
    window.spawn(id, "sleep", &["60"]);
    window.send(ClientMessage::ListDetached);
    assert!(matches!(
        window.recv_control(),
        ServerMessage::Windows { .. }
    ));
}

#[test]
fn a_ctl_that_leaves_is_forgotten_and_its_window_served() {
    let server = Server::start();
    // The server stops with its last client.
    let mut other = server.connect();
    let mut ctl = server.connect();
    ctl.send(new_window());
    let token = ctl.told_to_open();
    drop(ctl);
    // The server saw it leave before it answers this one.
    std::thread::sleep(Duration::from_millis(200));
    other.send(ClientMessage::ListDetached);
    other.recv();

    let mut window = server.connect_reading(CONTROL_HANDOFF_FORMAT);
    let (id, _) = window.open_with(token);
    window.spawn(id, "sleep", &["60"]);
    window.send(ClientMessage::ListDetached);
    assert!(matches!(
        window.recv_control(),
        ServerMessage::Windows { .. }
    ));
}

#[test]
fn a_new_tab_opens_a_window_only_when_none_can_take_it() {
    let server = Server::start();
    let mut older = server.connect_reading(CONTROL_HANDOFF_FORMAT - 1);
    let id = older.create_window();
    older.spawn(id, "sleep", &["60"]);
    let mut kept = server.connect();
    let id = kept.create_window();
    let pane = kept.spawn_in(id, "sleep", &["60"], None);
    kept.send(ClientMessage::Detach);

    let mut ctl = server.connect();
    ctl.send(new_tab(Target::default()));
    ctl.told_to_open();
    // Run from a pane of the detached window.
    let mut ctl = server.connect();
    ctl.send(new_tab(Target {
        current: Some(pane.uuid),
        ..Target::default()
    }));
    ctl.told_to_open();
    // What the user designates is never replaced by a new window.
    let mut ctl = server.connect();
    ctl.send(new_tab(on_pane(pane)));
    assert_eq!(ctl.answered(), Err(ControlError::Detached));

    let mut window = server.connect_reading(CONTROL_HANDOFF_FORMAT);
    let id = window.create_window();
    let pane = window.spawn_in(id, "sleep", &["60"], None);
    let mut ctl = server.connect();
    ctl.send(new_tab(Target::default()));
    let (_, action, _) = window.relayed(&[pane]);
    assert!(matches!(action, Action::NewTab { .. }));
}

/// A runtime folder without server, removed at the end of the test.
#[cfg(target_os = "linux")]
struct NoServer(PathBuf);

#[cfg(target_os = "linux")]
impl Drop for NoServer {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

// On macOS, the window would open on the screen of the user.
#[cfg(target_os = "linux")]
#[test]
fn ctl_starts_the_server_for_a_new_window_and_tells_that_it_cannot_open() {
    let root = PathBuf::from("/tmp").join(format!("gmux-none-{}", std::process::id()));
    std::fs::create_dir_all(root.join("config/graphene")).unwrap();
    let root = NoServer(root);
    let run = |args: &[&str]| {
        outcome(
            ctl(&root.0, args)
                .env("XDG_STATE_HOME", root.0.join("state"))
                .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent")
                // No window can open.
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .env_remove("WAYLAND_SOCKET")
                .spawn()
                .unwrap(),
        )
    };
    assert_eq!(run(&["list"]).0, 3);
    let unknown = Uuid::from_u128(1).to_string();
    assert_eq!(run(&["new-tab", "--window", &unknown]).0, 3);
    assert!(!runtime_dir(&root.0).join("mux.sock").exists());

    for action in ["new-window", "new-tab"] {
        let started = Instant::now();
        let (code, stdout, stderr) = run(&[action]);
        assert_eq!((code, stdout.as_str()), (1, ""), "{stderr}");
        assert!(stderr.contains("ended before it opened"), "{stderr}");
        assert!(started.elapsed() < Duration::from_secs(8));
    }

    // Refused before any window starts.
    let layouts = root.0.join("config/graphene/layouts");
    std::fs::create_dir_all(&layouts).unwrap();
    std::fs::write(layouts.join("broken.toml"), "[[tab").unwrap();
    for (args, error) in [
        (
            &["new-window", "--profile", "my prod"][..],
            "no profile is named 'my prod'",
        ),
        (
            &["new-tab", "--profile", "prod"],
            "no profile is named 'prod'",
        ),
        (
            &["new-window", "--layout", "dev"],
            "no layout is named 'dev'",
        ),
        (&["open-layout", "dev"], "no layout is named 'dev'"),
        (
            &["open-layout", "broken"],
            "the layout 'broken' cannot be opened",
        ),
    ] {
        let (code, stdout, stderr) = run(args);
        assert_eq!((code, stdout.as_str()), (1, ""), "{args:?}: {stderr}");
        assert!(stderr.contains(error), "{args:?}: {stderr}");
    }

    std::fs::write(
        root.0.join("config/graphene/config.toml"),
        "[window]\nremote_control = false\n",
    )
    .unwrap();
    let (code, _, stderr) = run(&["new-window"]);
    assert_eq!(code, 4, "{stderr}");
}

#[test]
fn ctl_tells_why_it_fails_by_its_exit_code() {
    let mut server = Server::start();
    let mut window = server.connect();
    let id = window.create_window();
    window.spawn(id, "sleep", &["60"]);
    window.send(ClientMessage::Detach);

    let (code, stdout, stderr) = run_ctl(&server, &["list", "--match", "title:nothing"]);
    assert_eq!((code, stdout.as_str()), (1, ""));
    assert!(stderr.contains("no window, tab or pane matches"));

    let (code, _, stderr) = run_ctl(&server, &["list", "--pane", "3"]);
    assert_eq!(code, 2);
    assert!(stderr.contains("--pane requires an id"));

    let (code, stdout, _) = run_ctl(&server, &["list", "--help"]);
    assert_eq!(code, 0);
    assert!(stdout.starts_with("Usage: graphene ctl list"));

    // Read again for each command.
    let config = server.root.join("config/graphene");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(
        config.join("config.toml"),
        "[window]\nremote_control = false\n",
    )
    .unwrap();
    let (code, stdout, stderr) = run_ctl(&server, &["list"]);
    assert_eq!((code, stdout.as_str()), (4, ""));
    assert!(stderr.contains("window.remote_control"));

    window.send(ClientMessage::Attach { window: id });
    window.send(ClientMessage::CloseWindow);
    drop(window);
    assert!(server.exits());
    let (code, _, stderr) = run_ctl(&server, &["list"]);
    assert_eq!(code, 3, "{stderr}");
}

#[test]
fn a_connection_is_the_one_of_a_window_or_of_ctl_never_both() {
    let server = Server::start();
    // The server stops with its last client: this one stays while the others are dropped.
    let _other = server.connect();
    let request = |action| {
        ClientMessage::Control(Request {
            request: 5,
            action,
            ..Request::default()
        })
    };
    let mut window = server.connect_reading(CONTROL_HANDOFF_FORMAT);
    window.create_window();
    window.send(request(Action::List));
    window.wait_closed();

    let mut control = server.connect_reading(CONTROL_HANDOFF_FORMAT);
    control.send(request(Action::Unknown));
    assert_eq!(
        control.recv(),
        ServerMessage::ControlReply {
            request: 5,
            result: Err(ControlError::Unsupported),
        }
    );
    control.send(ClientMessage::CreateWindow { token: None });
    control.wait_closed();
}

/// The token of the block signals in the layouts of [`Client::keep`].
const TOKEN: &str = "0123456789abcdef";

/// A detached window of one tab per pane.
struct Kept {
    window: WindowId,
    uuid: Uuid,
    panes: Vec<SpawnedPane>,
}

impl Server {
    /// A detached window whose panes each ran a script of `scripts`, up to its `ready`.
    fn keep(&self, scripts: &[&str]) -> Kept {
        let mut client = self.connect();
        let (window, uuid) = client.create_identified_window();
        let panes: Vec<_> = scripts
            .iter()
            .map(|script| {
                client.output.clear();
                let pane = client.spawn_in(window, "sh", &["-c", script], None);
                client.wait_output("ready");
                pane
            })
            .collect();
        let ids: Vec<_> = panes.iter().map(|pane| pane.pane).collect();
        let mut layout: Value = serde_json::from_str(&layout_of(&ids, true)).unwrap();
        for pane in layout["panes"].as_array_mut().unwrap() {
            pane["token"] = json!(TOKEN);
        }
        client.send(ClientMessage::SetLayout {
            layout: layout.to_string(),
        });
        client.send(ClientMessage::Detach);
        // Answered once the window is detached.
        client.send(ClientMessage::ListDetached);
        assert!(matches!(
            client.recv_control(),
            ServerMessage::Windows { .. }
        ));
        Kept {
            window,
            uuid,
            panes,
        }
    }

    /// Sends `signal` to the server.
    fn signal(&self, signal: libc::c_int) {
        let pid = libc::pid_t::try_from(self.child.id()).unwrap();
        // SAFETY: `pid` is the server this test started and has not waited for.
        assert_eq!(unsafe { libc::kill(pid, signal) }, 0);
        if signal == libc::SIGSTOP {
            let mut status = 0;
            // SAFETY: `status` is valid to write, and a stopped child is not reaped.
            let stopped = unsafe { libc::waitpid(pid, &raw mut status, libc::WUNTRACED) };
            assert_eq!(stopped, pid);
        }
    }

    /// A `graphene ctl` that asked `action` on `target`.
    fn ask(&self, action: Action, target: Target) -> Client {
        let mut ctl = self.connect();
        ctl.send(control_request(action, target));
        ctl
    }
}

/// Prints enough for its replay to take a while, then `ready`, then shows what it reads.
const LONG: &str = "yes 'a line of the long output of a program' | head -n 40000; \
     printf '\\033[?1hready\\n'; exec cat";

fn screen() -> Action {
    Action::GetText {
        range: TextRange::Screen,
        ansi: false,
    }
}

fn up() -> Action {
    Action::SendKey {
        keys: vec!["up".into()],
    }
}

fn typed(text: &str) -> Action {
    Action::SendText { text: text.into() }
}

fn on_window(uuid: Uuid) -> Target {
    Target {
        window: Some(uuid),
        ..Target::default()
    }
}

/// Whether `answer` is a text that holds `text`.
fn holds(answer: &Result<Reply, ControlError>, text: &str) -> bool {
    matches!(answer, Ok(Reply::Text { text: read }) if read.contains(text))
}

#[test]
fn ctl_reads_a_detached_pane() {
    let server = Server::start();
    let script = format!(
        "s() {{ printf '\\033]6973;{TOKEN};%s\\007' \"$1\"; }}
         s prompt; printf '$ make\\n'; s \"start;$(printf make | base64)\"
         printf '\\033[31mfailed\\033[0m\\n'; s 'end;2'; s prompt; printf ready; exec sleep 60"
    );
    let kept = server.keep(&[&script]);
    let pane = kept.panes[0].uuid.to_string();
    let read = |options: &[&str]| {
        let args = [&["get-text", "--pane", &pane], options].concat();
        run_ctl(&server, &args)
    };
    let (code, history, stderr) = read(&["--history"]);
    assert_eq!(code, 0, "{stderr}");
    assert!(
        history.contains("failed\n") && history.ends_with("ready\n"),
        "{history:?}"
    );
    let (_, colored, _) = read(&["--history", "--ansi"]);
    assert!(colored.contains("\u{1b}["), "{colored:?}");
    let (_, block, _) = read(&["--block", "1"]);
    assert_eq!(block, "make\nfailed\n[exit code 2]\n");
    let (code, _, stderr) = read(&["--block", "2"]);
    assert_eq!(code, 1);
    assert!(stderr.contains("block"), "{stderr}");
    // The window stays detached, and its pane as it was.
    assert_eq!(
        listed(run_ctl(&server, &["list", "--json"]))[0]["attached"],
        false
    );
}

#[test]
fn ctl_types_in_a_detached_pane_in_order_and_in_the_mode_of_its_program() {
    let server = Server::start();
    let kept = server.keep(&[LONG]);
    let target = on_pane(kept.panes[0]);
    // The keys wait for the mode; the text sent after them does not pass them.
    let mut key = server.ask(up(), target.clone());
    let mut text = server.ask(typed("then\n"), target.clone());
    assert_eq!(key.answered(), Ok(Reply::Done));
    assert_eq!(text.answered(), Ok(Reply::Done));
    // What the terminal echoes of `ESC O A`.
    let deadline = Instant::now() + TIMEOUT;
    while !holds(&server.ask(screen(), target.clone()).answered(), "^[OAthen") {
        assert!(Instant::now() < deadline, "nothing was typed");
    }
    let keys = vec!["a".into(), "nokey".into()];
    assert_eq!(
        server.ask(Action::SendKey { keys }, target).answered(),
        Err(ControlError::InvalidKey {
            key: "nokey".into()
        })
    );
}

#[test]
fn ctl_does_not_type_in_a_detached_pane_that_controls_tmux() {
    let server = Server::start();
    let script = "printf '\\033P1000p%%message ready\\r\\n'; exec sleep 60";
    let kept = server.keep(&[script]);
    let target = on_pane(kept.panes[0]);
    for action in [typed("kill-server\n"), up()] {
        assert_eq!(
            server.ask(action, target.clone()).answered(),
            Err(ControlError::TmuxControl)
        );
    }
    let pane = kept.panes[0].uuid.to_string();
    let (code, _, stderr) = run_ctl(&server, &["send-text", "--pane", &pane, "x"]);
    assert_eq!(code, 1);
    assert!(stderr.contains("tmux send-keys"), "{stderr}");
}

#[test]
fn ctl_closes_a_detached_pane_tab_or_window_with_its_programs() {
    let server = Server::start();
    let _other = server.connect();
    let script = "printf 'pid=%s ready' $$; exec sleep 60";
    let kept = server.keep(&[script, script, script]);
    let pid = |pane: SpawnedPane| match server.ask(screen(), on_pane(pane)).answered() {
        Ok(Reply::Text { text }) => printed_pid(text.as_bytes()),
        other => panic!("expected a text, got {other:?}"),
    };
    let pids: Vec<_> = kept.panes.iter().map(|pane| pid(*pane)).collect();
    let tabs = || {
        let windows = listed(run_ctl(&server, &["list", "--json"]));
        windows
            .first()
            .map_or(0, |window| window["tabs"].as_array().unwrap().len())
    };
    assert_eq!(tabs(), 3);
    let by_tab = Target {
        tab: Some(Uuid::from_u128(2)),
        ..Target::default()
    };
    let close = |target| server.ask(Action::Close, target).answered();
    assert_eq!(close(on_pane(kept.panes[0])), Ok(Reply::Done));
    assert!(process_ends(pids[0]));
    assert_eq!(close(by_tab), Ok(Reply::Done));
    assert!(process_ends(pids[1]));
    assert_eq!(tabs(), 1);
    assert_eq!(close(on_window(kept.uuid)), Ok(Reply::Done));
    assert!(process_ends(pids[2]));
    assert_eq!(tabs(), 0);
}

#[test]
fn ctl_does_not_change_the_layout_of_a_detached_window() {
    let server = Server::start();
    let kept = server.keep(&["printf ready; exec sleep 60"]);
    let split = Action::Split {
        side: SplitSide::default(),
        share: Share::default(),
        launch: PaneLaunch::default(),
    };
    let new_tab = Action::NewTab {
        title: None,
        launch: PaneLaunch::default(),
    };
    let layout = Action::OpenLayout { name: "dev".into() };
    for action in [split, new_tab, layout, Action::Focus] {
        assert_eq!(
            server.ask(action, on_window(kept.uuid)).answered(),
            Err(ControlError::Detached)
        );
    }
}

#[test]
fn ctl_opens_a_detached_window_again() {
    let server = Server::start();
    let kept = server.keep(&["printf ready; exec sleep 60"]);
    let show = || server.ask(Action::Show, on_window(kept.uuid));
    let told = Ok(Reply::Attach {
        window: kept.window.0,
        kind: Kind::Normal,
    });
    let mut ctl = show();
    assert_eq!(ctl.answered(), told);
    // One that leaves is forgotten.
    let mut gone = show();
    assert_eq!(gone.answered(), told);
    drop(gone);
    let mut window = server.connect_reading(CONTROL_HANDOFF_FORMAT);
    window.attach(kept.window, kept.panes[0].pane);
    assert_eq!(ctl.answered(), Ok(Reply::Done));

    // Open already: nothing to start.
    let mut ctl = show();
    let request = window.asked_to_describe();
    window.describe(request, &kept.panes);
    assert_eq!(ctl.answered(), Ok(Reply::Done));

    // Closed instead of opened.
    window.send(ClientMessage::Detach);
    window.send(ClientMessage::ListDetached);
    window.recv_control();
    let mut ctl = show();
    assert_eq!(ctl.answered(), told);
    let mut close = server.ask(Action::Close, on_window(kept.uuid));
    assert_eq!(close.answered(), Ok(Reply::Done));
    assert_eq!(ctl.answered(), Err(ControlError::WindowGone));
}

fn on_quick() -> Target {
    Target {
        filters: vec![Filter::Kind(Kind::Quick)],
        ..Target::default()
    }
}

/// The description of a quick terminal of one tab.
fn quick(pane: SpawnedPane, hidden: bool) -> Result<Reply, ControlError> {
    Ok(Reply::Described(WindowInfo {
        kind: Kind::Quick,
        hidden,
        tabs: vec![TabInfo {
            id: Uuid::from_u128(1),
            active: true,
            panes: vec![PaneInfo {
                id: pane.uuid,
                active: true,
                ..PaneInfo::default()
            }],
            ..TabInfo::default()
        }],
        ..WindowInfo::default()
    }))
}

#[test]
fn ctl_shows_and_hides_the_quick_terminal() {
    let server = Server::start();
    let mut window = server.connect_reading(CONTROL_HANDOFF_FORMAT);
    let (id, uuid) = window.create_identified_window();
    let pane = window.spawn_in(id, "sleep", &["60"], None);
    for (action, hidden) in [
        (Action::Show, true),
        (Action::Show, false),
        (Action::Hide, false),
        (Action::Hide, true),
    ] {
        let mut ctl = server.ask(action.clone(), on_quick());
        let request = window.asked_to_describe();
        window.done(request, quick(pane, hidden));
        // Relayed as it is, whatever the state told: it may change meanwhile.
        match window.recv_control() {
            ServerMessage::Command {
                request,
                action: relayed,
                target,
            } => {
                assert_eq!((relayed, target), (action, on_window(uuid)));
                window.done(request, Ok(Reply::Done));
            }
            other => panic!("expected Command, got {other:?}"),
        }
        assert_eq!(ctl.answered(), Ok(Reply::Done));
    }

    // Hidden, it does not take the tab of a command that designates nothing.
    let mut ctl = server.connect();
    ctl.send(new_tab(Target::default()));
    let request = window.asked_to_describe();
    window.done(request, quick(pane, true));
    ctl.told_to_open();
}

#[test]
fn ctl_reaches_the_quick_terminal_the_server_does_not_know() {
    let server = Server::start();
    let show = ["show", "--match", "kind:quick"];
    let hide = ["hide", "--match", "kind:quick"];
    let mut ctl = server.ask(Action::Show, on_quick());
    assert_eq!(ctl.answered(), Ok(Reply::StartQuick));
    let (code, _, stderr) = run_ctl(&server, &hide);
    assert_eq!(code, 1);
    assert!(stderr.contains("not running"), "{stderr}");

    // It runs its programs itself, or is starting.
    let socket = runtime_dir(&server.root).join("quick.sock");
    let listener = std::os::unix::net::UnixListener::bind(socket).unwrap();
    let received = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        std::io::read_to_string(stream).unwrap()
    });
    assert_eq!(run_ctl(&server, &show).0, 0);
    assert_eq!(received.join().unwrap(), "show\n");

    // Refused by the server, which starts nothing.
    server.turn_remote_control_off();
    assert_eq!(run_ctl(&server, &show).0, 4);
    assert_eq!(run_ctl(&server, &hide).0, 4);
}

#[cfg(target_os = "linux")]
#[test]
fn ctl_starts_the_quick_terminal_and_tells_that_it_is_disabled() {
    let root = PathBuf::from("/tmp").join(format!("gmux-quick-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let root = NoServer(root);
    let run = |args: &[&str]| {
        outcome(
            ctl(&root.0, args)
                .env("XDG_STATE_HOME", root.0.join("state"))
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .env_remove("WAYLAND_SOCKET")
                .spawn()
                .unwrap(),
        )
    };
    // Without a server, only the one that starts something starts it.
    assert_eq!(run(&["hide", "--match", "kind:quick"]).0, 3);
    let (code, _, stderr) = run(&["show", "--match", "kind:quick"]);
    assert_eq!(code, 1, "{stderr}");
    assert!(
        stderr.contains("the quick terminal is disabled"),
        "{stderr}"
    );
}

// On macOS, the window would open on the screen of the user.
#[cfg(target_os = "linux")]
#[test]
fn ctl_tells_that_a_detached_window_cannot_open_again() {
    let server = Server::start();
    let kept = server.keep(&["printf ready; exec sleep 60"]);
    let window = kept.uuid.to_string();
    let show = ctl(&server.root, &["show", "--window", &window])
        // No screen to open a window on.
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("WAYLAND_SOCKET")
        .env("XDG_STATE_HOME", server.root.join("state"))
        .spawn()
        .unwrap();
    let (code, _, stderr) = outcome(show);
    assert_eq!(code, 1, "{stderr}");
    assert!(stderr.contains("ended before it opened"), "{stderr}");
    let read = server.ask(screen(), on_pane(kept.panes[0])).answered();
    assert!(holds(&read, "ready"), "{read:?}");
}

#[test]
fn replays_are_done_one_after_the_other_whatever_becomes_of_the_others() {
    let server = Server::start();
    let kept = server.keep(&[LONG, "printf ready; exec sleep 60"]);
    let [long, short] = [0, 1].map(|index| on_pane(kept.panes[index]));
    let mut first = server.ask(screen(), long.clone());
    // One whose command leaves while it waits, and one while it runs.
    drop(server.ask(screen(), long.clone()));
    let mut key = server.ask(up(), long.clone());
    let mut last = server.ask(screen(), short);
    // The pane ends while the first is read: its text is still good, but no key can be
    // pressed any more.
    let mut close = server.ask(Action::Close, long);
    assert_eq!(close.answered(), Ok(Reply::Done));
    assert!(holds(&first.answered(), "ready"));
    assert_eq!(key.answered(), Err(ControlError::NotFound));
    assert!(holds(&last.answered(), "ready"));
}

#[test]
fn a_window_taken_back_does_the_actions_that_waited_for_a_replay() {
    let server = Server::start();
    let kept = server.keep(&[LONG]);
    let target = on_pane(kept.panes[0]);
    let mut key = server.ask(up(), target.clone());
    let mut text = server.ask(typed("then"), target.clone());
    let mut window = server.connect_reading(CONTROL_HANDOFF_FORMAT);
    window.attach(kept.window, kept.panes[0].pane);
    // The window describes itself for both, then gets them in order.
    let asked = [window.asked_to_describe(), window.asked_to_describe()];
    for request in asked {
        window.describe(request, &kept.panes);
    }
    for (ctl, expected) in [(&mut key, up()), (&mut text, typed("then"))] {
        match window.recv_control() {
            ServerMessage::Command {
                request,
                action,
                target: relayed,
            } => {
                assert_eq!((action, relayed.pane), (expected, target.pane));
                window.done(request, Ok(Reply::Done));
            }
            other => panic!("expected Command, got {other:?}"),
        }
        assert_eq!(ctl.answered(), Ok(Reply::Done));
    }
}

#[test]
fn an_action_read_in_the_same_turn_as_an_attach_is_done_first() {
    let server = Server::start();
    let kept = server.keep(&["printf ready; exec cat"]);
    let mut ctl = server.connect();
    let mut window = server.connect_reading(CONTROL_HANDOFF_FORMAT);
    // A round trip, so that the server read both greetings and waits.
    window.send(ClientMessage::ListDetached);
    assert!(matches!(
        window.recv_control(),
        ServerMessage::Windows { .. }
    ));
    // Stopped, the server finds both messages in the same turn once it goes on.
    server.signal(libc::SIGSTOP);
    ctl.send(control_request(typed("then"), on_pane(kept.panes[0])));
    window.send(ClientMessage::Attach {
        window: kept.window,
    });
    server.signal(libc::SIGCONT);
    assert_eq!(ctl.answered(), Ok(Reply::Done));
}

#[test]
fn a_handover_during_a_replay_ends_the_command_and_not_the_programs() {
    let server = Server::start();
    let mut window = server.connect_reading(HANDOFF_FORMAT);
    window.create_window();
    let kept = server.keep(&[LONG]);
    let target = on_pane(kept.panes[0]);
    let mut running = server.ask(screen(), target.clone());
    let mut queued = server.ask(up(), target.clone());
    window.send(ClientMessage::Upgrade {
        exe: env!("CARGO_BIN_EXE_graphene").into(),
    });
    window.wait_closed();
    running.wait_closed();
    queued.wait_closed();
    let mut again = server.ask(screen(), target);
    assert!(holds(&again.answered(), "ready"));
}

/// The `count` events told to `client`, and those that would follow them at once: none is
/// expected.
fn told(client: &mut Client, count: usize) -> Vec<Event> {
    let event = |message| match message {
        ServerMessage::ControlEvent(event) => event,
        other => panic!("expected ControlEvent, got {other:?}"),
    };
    let mut events: Vec<_> = (0..count).map(|_| event(client.recv())).collect();
    let quiet = Duration::from_millis(300);
    client.stream.set_read_timeout(Some(quiet)).unwrap();
    while let Ok(Some(frame)) = read_frame(&mut client.stream) {
        events.push(event(ServerMessage::from_frame(&frame).unwrap()));
    }
    client.stream.set_read_timeout(Some(TIMEOUT)).unwrap();
    events
}

fn changes(client: &mut Client, count: usize) -> Vec<Change> {
    let events = told(client, count).into_iter();
    events.map(|event| event.change).collect()
}

fn watching(on: bool, opened: bool) -> ServerMessage {
    ServerMessage::Watching { on, opened }
}

fn event(change: Change) -> ClientMessage {
    // The server knows better.
    let window = Uuid::nil();
    ClientMessage::Event(Event { change, window })
}

fn tab_opened(id: u128) -> Change {
    let tab = Uuid::from_u128(id);
    Change::TabOpened { tab }
}

fn finished(command: &str) -> Change {
    Change::CommandFinished {
        tab: Uuid::from_u128(1),
        pane: Uuid::from_u128(2),
        command: command.into(),
        exit_code: Some(0),
        duration_ms: 1,
    }
}

impl Server {
    /// A `graphene ctl` that watches the events of these `kinds`.
    fn watch(&self, kinds: &[EventKind]) -> Client {
        let events = kinds.to_vec();
        let mut ctl = self.ask(Action::Watch { events }, Target::default());
        assert_eq!(ctl.answered(), Ok(Reply::Done));
        ctl
    }

    fn turn_remote_control_off(&self) {
        let config = self.root.join("config/graphene");
        std::fs::create_dir_all(&config).unwrap();
        std::fs::write(
            config.join("config.toml"),
            "[window]\nremote_control = false\n",
        )
        .unwrap();
    }
}

/// Reads the next line of `output`.
fn next_line(output: &mut impl std::io::BufRead) -> String {
    let mut line = String::new();
    output.read_line(&mut line).unwrap();
    line
}

#[test]
fn a_window_is_told_opened_detached_and_closed_once() {
    let server = Server::start();
    let mut watch = server.watch(&[]);
    let mut first = server.connect();
    let (window, uuid) = first.create_identified_window();
    let pane = first.spawn(window, "sleep", &["60"]);
    assert_eq!(
        told(&mut watch, 1),
        [Event {
            change: Change::WindowOpened,
            window: uuid
        }]
    );
    first.send(ClientMessage::Detach);
    assert_eq!(changes(&mut watch, 1), [Change::WindowDetached]);
    drop(first);
    assert_eq!(changes(&mut watch, 0), []);
    let mut second = server.connect();
    second.attach(window, pane);
    assert_eq!(changes(&mut watch, 1), [Change::WindowOpened]);
    // Its pane closes with it.
    second.send(ClientMessage::CloseWindow);
    drop(second);
    assert_eq!(changes(&mut watch, 1), [Change::WindowClosed]);
}

#[test]
fn the_end_of_a_program_is_told_with_its_exit_code() {
    let server = Server::start();
    let mut watch = server.watch(&[]);
    let mut client = server.connect();
    let window = client.create_window();
    let kept = client.spawn(window, "sleep", &["60"]);
    let exited = client.spawn_in(window, "sh", &["-c", "exit 3"], None).uuid;
    assert_eq!(
        changes(&mut watch, 2),
        [
            Change::WindowOpened,
            Change::PaneExited {
                pane: exited,
                exit_code: Some(3)
            }
        ]
    );
    assert!(matches!(
        client.recv_control(),
        ServerMessage::PaneExited {
            status: Some(3),
            ..
        }
    ));
    let killed = client
        .spawn_in(window, "sh", &["-c", "kill -KILL $$"], None)
        .uuid;
    assert_eq!(
        changes(&mut watch, 1),
        [Change::PaneExited {
            pane: killed,
            exit_code: None
        }]
    );
    // A pane the user closes did not end by itself: its window tells that it closed.
    client.send(ClientMessage::ClosePane { pane: kept });
    assert_eq!(changes(&mut watch, 0), []);
}

#[test]
fn what_closes_in_a_detached_window_is_told_by_the_server() {
    let server = Server::start();
    let script = "printf ready; exec sleep 60";
    let kept = server.keep(&[script, "printf ready; read line; exit 4", script]);
    let mut watch = server.watch(&[]);
    let (tab, pane) = (Uuid::from_u128(1), kept.panes[0].uuid);
    let close = |target| server.ask(Action::Close, target).answered();
    assert_eq!(close(on_pane(kept.panes[0])), Ok(Reply::Done));
    let closed = |tab, pane| [Change::PaneClosed { tab, pane }, Change::TabClosed { tab }];
    assert_eq!(changes(&mut watch, 2), closed(tab, pane));

    let (tab, pane) = (Uuid::from_u128(2), kept.panes[1].uuid);
    let answer = server.ask(typed("\n"), on_pane(kept.panes[1])).answered();
    assert_eq!(answer, Ok(Reply::Done));
    let events = changes(&mut watch, 3);
    let exit_code = Some(4);
    assert_eq!(events[0], Change::PaneExited { pane, exit_code });
    assert_eq!(events[1..], closed(tab, pane));

    // The window stands for the last of its tabs.
    assert_eq!(close(on_window(kept.uuid)), Ok(Reply::Done));
    assert_eq!(changes(&mut watch, 1), [Change::WindowClosed]);
}

#[test]
fn a_window_tells_its_events_only_while_someone_watches() {
    let server = Server::start();
    let mut window = server.connect_reading(CONTROL_HANDOFF_FORMAT);
    let (id, uuid) = window.create_identified_window();
    window.spawn(id, "sleep", &["60"]);
    window.settle(Duration::from_millis(200));

    let mut all = server.watch(&[]);
    assert_eq!(window.recv_control(), watching(true, false));
    // Told once, whatever the number of commands.
    let mut some = server.watch(&[EventKind::CommandFinished]);
    window.settle(Duration::from_millis(200));
    window.send(event(tab_opened(7)));
    window.send(event(finished("make")));
    // Not for the window to tell.
    window.send(event(Change::WindowClosed));
    let told_by_window = |change| Event {
        change,
        window: uuid,
    };
    assert_eq!(
        told(&mut all, 2),
        [
            told_by_window(tab_opened(7)),
            told_by_window(finished("make"))
        ]
    );
    assert_eq!(told(&mut some, 1), [told_by_window(finished("make"))]);

    drop(all);
    window.settle(Duration::from_millis(200));
    drop(some);
    assert_eq!(window.recv_control(), watching(false, false));
    // One sent meanwhile is lost, and disturbs nothing.
    window.send(event(finished("late")));
    window.send(ClientMessage::ListDetached);
    assert!(matches!(
        window.recv_control(),
        ServerMessage::Windows { .. }
    ));
    let mut again = server.watch(&[]);
    assert_eq!(window.recv_control(), watching(true, false));
    window.send(event(finished("again")));
    assert_eq!(changes(&mut again, 1), [finished("again")]);
}

#[test]
fn a_window_that_opens_while_someone_watches_is_told_so() {
    let server = Server::start();
    let _watch = server.watch(&[EventKind::TabOpened]);
    let mut first = server.connect_reading(CONTROL_HANDOFF_FORMAT);
    let window = first.create_window();
    assert_eq!(first.recv_control(), watching(true, true));
    let pane = first.spawn(window, "sleep", &["60"]);
    first.send(ClientMessage::Detach);
    drop(first);

    let mut second = server.connect_reading(CONTROL_HANDOFF_FORMAT);
    second.attach(window, pane);
    assert_eq!(second.recv_control(), watching(true, true));

    // It would not know the message.
    let mut older = server.connect_reading(CONTROL_HANDOFF_FORMAT - 1);
    older.create_window();
    older.settle(Duration::from_millis(300));
}

#[test]
fn a_command_that_does_not_read_its_events_is_given_up_alone() {
    let server = Server::start();
    let mut window = server.connect_reading(CONTROL_HANDOFF_FORMAT);
    let id = window.create_window();
    let pane = window.spawn(id, "sh", &[]);
    window.settle(Duration::from_millis(200));
    let mut slow = server.watch(&[EventKind::CommandFinished]);
    let mut other = server.watch(&[EventKind::TabOpened]);
    assert_eq!(window.recv_control(), watching(true, false));
    let long = "a".repeat(100_000);
    for _ in 0..60 {
        window.send(event(finished(&long)));
    }
    // Neither the window nor the other command waits for it.
    window.send(event(tab_opened(1)));
    assert_eq!(changes(&mut other, 1), [tab_opened(1)]);
    window.type_text(pane, "echo mux-$((40 + 2))\n");
    window.wait_output("mux-42");

    let mut read = 0;
    loop {
        match slow.recv() {
            ServerMessage::ControlEvent(_) => read += 1,
            ServerMessage::ControlReply { request: 5, result } => {
                assert_eq!(result, Err(ControlError::EventsLost));
                break;
            }
            other => panic!("expected an event or the end, got {other:?}"),
        }
    }
    assert!((1..60).contains(&read), "{read} events");
}

#[test]
fn watching_ends_when_the_remote_control_is_turned_off() {
    let server = Server::start();
    let mut window = server.connect_reading(CONTROL_HANDOFF_FORMAT);
    window.create_window();
    let ctl = ctl(&server.root, &["watch"]).spawn().unwrap();
    assert_eq!(window.recv_control(), watching(true, false));
    server.turn_remote_control_off();
    std::thread::sleep(Duration::from_millis(1100));
    window.send(event(tab_opened(1)));
    let (code, stdout, stderr) = outcome(ctl);
    assert_eq!((code, stdout.as_str()), (4, ""), "{stderr}");
    assert_eq!(window.recv_control(), watching(false, false));
    let (code, ..) = run_ctl(&server, &["watch"]);
    assert_eq!(code, 4);
}

#[test]
fn ctl_prints_each_event_as_it_comes_until_the_server_goes() {
    let server = Server::start();
    let mut window = server.connect_reading(HANDOFF_FORMAT);
    let (id, uuid) = window.create_identified_window();
    window.spawn(id, "sleep", &["60"]);
    let mut json = ctl(&server.root, &["watch", "--json"]).spawn().unwrap();
    assert_eq!(window.recv_control(), watching(true, false));
    let mut text = ctl(&server.root, &["watch", "--event", "tab-opened"])
        .spawn()
        .unwrap();
    let mut json_lines = std::io::BufReader::new(json.stdout.take().unwrap());
    let mut text_lines = std::io::BufReader::new(text.stdout.take().unwrap());
    // The second command may still be starting: its events are told until it prints one.
    let printed = std::thread::spawn(move || (next_line(&mut text_lines), text_lines));
    let deadline = Instant::now() + TIMEOUT;
    while !printed.is_finished() {
        assert!(Instant::now() < deadline, "no event printed");
        window.send(event(tab_opened(1)));
        std::thread::sleep(Duration::from_millis(50));
    }
    let tab = Uuid::from_u128(1);
    let (line, _text_lines) = printed.join().unwrap();
    assert_eq!(line, format!("tab-opened  window {uuid}  tab {tab}\n"));
    let line: Value = serde_json::from_str(&next_line(&mut json_lines)).unwrap();
    assert_eq!(
        line,
        json!({ "type": "tab-opened", "window": uuid, "tab": tab })
    );

    // The new server knows nothing of the commands of the previous one.
    window.send(ClientMessage::Upgrade {
        exe: env!("CARGO_BIN_EXE_graphene").into(),
    });
    window.wait_closed();
    for ctl in [json, text] {
        let (code, _, stderr) = outcome(ctl);
        assert_eq!(code, 3, "{stderr}");
        assert!(stderr.contains("stopped or was updated"), "{stderr}");
    }
}

#[test]
fn ctl_stops_watching_once_nobody_reads_it() {
    let server = Server::start();
    let mut window = server.connect_reading(CONTROL_HANDOFF_FORMAT);
    window.create_window();
    let mut ctl = ctl(&server.root, &["watch"]).spawn().unwrap();
    assert_eq!(window.recv_control(), watching(true, false));
    // As `head` when it has its lines: no other event comes.
    drop(ctl.stdout.take());
    let (code, _, stderr) = outcome(ctl);
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(window.recv_control(), watching(false, false));
}

#[test]
fn ctl_tells_an_unknown_event_or_a_missing_server_at_once() {
    let mut server = Server::start();
    let (code, stdout, stderr) = run_ctl(&server, &["watch", "--event", "tab"]);
    assert_eq!((code, stdout.as_str()), (2, ""));
    assert!(stderr.contains("unknown event 'tab'"), "{stderr}");
    drop(server.connect());
    assert!(server.exits());
    let (code, _, stderr) = run_ctl(&server, &["watch"]);
    assert_eq!(code, 3, "{stderr}");
}

/// The windows `client` can move panes to.
fn other_windows(client: &mut Client) -> Vec<(WindowId, String, usize)> {
    client.send(ClientMessage::ListWindows);
    match client.recv_control() {
        ServerMessage::OtherWindows { windows } => windows
            .into_iter()
            .map(|window| (window.window, window.title, window.tabs))
            .collect(),
        other => panic!("expected OtherWindows, got {other:?}"),
    }
}

/// A layout of one tab titled `title`, of a window of kind `kind`.
fn one_tab_layout(kind: &str, title: &str) -> String {
    json!({
        "version": 1,
        "window": {
            "version": 1,
            "kind": kind,
            "window": {"width": 800, "height": 600, "maximized": false},
            "placement": null,
            "tabs": [{
                "title": title,
                "tree": {"Pane": {"cwd": null}},
                "active": 0,
                "zoomed": false,
            }],
            "active_tab": 0,
            "closed_at": null,
        },
        "panes": [null],
    })
    .to_string()
}

#[test]
fn only_recent_normal_attached_windows_take_panes() {
    let server = Server::start();
    let window = |format: u32, kind: &str| {
        let mut client = server.connect_reading(format);
        let id = client.create_window();
        let pane = client.spawn(id, "sh", &[]);
        client.send(ClientMessage::SetLayout {
            layout: one_tab_layout(kind, kind),
        });
        // Answered once the layout is stored.
        other_windows(&mut client);
        (client, id, pane)
    };
    let (mut source, source_window, pane) = window(HANDOFF_FORMAT, "Normal");
    let (_older, older_window, _) = window(HANDOFF_FORMAT - 1, "Normal");
    let (_quick, quick_window, _) = window(HANDOFF_FORMAT, "Quick");
    let (_target, target_window, _) = window(HANDOFF_FORMAT, "Normal");

    assert_eq!(
        other_windows(&mut source),
        [(target_window, "Normal".to_owned(), 1)]
    );
    for refused in [source_window, older_window, quick_window, WindowId(999)] {
        source.send(ClientMessage::MovePanes {
            panes: vec![pane],
            layout: one_tab_layout("Normal", "moved"),
            to: Some(refused),
        });
        match source.recv_control() {
            ServerMessage::Moved { result } => assert!(result.is_err(), "{refused:?}"),
            other => panic!("expected Moved, got {other:?}"),
        }
    }
    // Nothing moved: the pane still takes input.
    source.type_text(pane, "echo still-$((1 + 1))\n");
    source.wait_output("still-2");
}
