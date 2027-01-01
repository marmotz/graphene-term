use super::*;

fn identity(ino: u64, mtime_ns: i64) -> Option<ServerIdentity> {
    Some(ServerIdentity {
        dev: 1,
        ino,
        mtime_s: 10,
        mtime_ns,
    })
}

#[test]
fn a_server_identity_needs_both_sides_known_and_equal() {
    assert!(ServerIdentity::same(identity(5, 1), identity(5, 1)));
    // A reused inode, bound again at another time.
    assert!(!ServerIdentity::same(identity(5, 1), identity(5, 2)));
    assert!(!ServerIdentity::same(identity(5, 1), identity(6, 1)));
    assert!(!ServerIdentity::same(None, identity(5, 1)));
    assert!(!ServerIdentity::same(identity(5, 1), None));
    assert!(!ServerIdentity::same(None, None));
}

#[test]
fn no_socket_means_an_unknown_server_identity() {
    let dir = std::env::temp_dir().join(format!("graphene-identity-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    assert_eq!(ServerIdentity::read(&dir), None);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn only_a_newer_server_is_left_alone() {
    let own = Version::parse("0.12.0-dev.20261128120000").unwrap();
    assert!(newer("0.12.0-dev.20261128130000", &own));
    assert!(newer("0.13.0", &own));
    assert!(!newer("0.12.0-dev.20261128120000", &own));
    assert!(!newer("0.12.0-dev.20261127120000", &own));
    assert!(!newer("not a version", &own));
}

#[test]
fn only_an_older_server_that_can_hand_over_is_upgraded() {
    let own = Version::parse("0.12.0").unwrap();
    let hello = |version: &str, handoff_format| Hello {
        version: version.into(),
        handoff_format,
    };
    assert!(upgradable(&hello("0.11.0", 1), &own));
    assert!(upgradable(&hello("0.12.0-dev.20261128120000", 1), &own));
    // Same version, newer, or not a version.
    assert!(!upgradable(&hello("0.12.0", 1), &own));
    assert!(!upgradable(&hello("0.13.0", 1), &own));
    assert!(!upgradable(&hello("not a version", 1), &own));
    // A server that cannot hand over, or writes a format this binary cannot read.
    assert!(!upgradable(&hello("0.11.0", 0), &own));
    assert!(!upgradable(&hello("0.11.0", HANDOFF_FORMAT + 1), &own));
}

/// A fake server of version `version` on the socket of `dir`: it greets, takes the
/// `Hello` and the `Upgrade` of the window, then closes the connection and greets
/// the next one as `then`. Returns the messages the window sent.
fn old_server(
    dir: &Path,
    version: &'static str,
    then: &'static str,
) -> std::thread::JoinHandle<Vec<ClientMessage>> {
    let listener = std::os::unix::net::UnixListener::bind(socket_path(dir)).unwrap();
    std::thread::spawn(move || {
        let mut received = Vec::new();
        for version in [version, then] {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            write_frame(
                &mut stream,
                &ServerMessage::Hello(Hello {
                    version: version.into(),
                    handoff_format: HANDOFF_FORMAT,
                })
                .to_frame(),
            )
            .unwrap();
            let hello = read_frame(&mut stream).unwrap().unwrap();
            received.push(ClientMessage::from_frame(&hello).unwrap());
            if version == then {
                return received;
            }
            let upgrade = read_frame(&mut stream).unwrap().unwrap();
            received.push(ClientMessage::from_frame(&upgrade).unwrap());
        }
        received
    })
}

#[test]
fn a_server_that_cannot_move_panes_is_not_asked_to() {
    let dir = fake_dir("moves");
    let listener = std::os::unix::net::UnixListener::bind(socket_path(&dir)).unwrap();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        write_frame(
            &mut stream,
            &ServerMessage::Hello(Hello {
                version: crate::VERSION.to_owned(),
                handoff_format: MOVE_HANDOFF_FORMAT - 1,
            })
            .to_frame(),
        )
        .unwrap();
        assert!(matches!(read_message(&mut stream), ClientMessage::Hello(_)));
        read_message(&mut stream)
    });
    let connection = Connection::<Recorder>::open(&dir, &launcher()).unwrap();
    assert!(!connection.can_move());
    assert_eq!(connection.list_windows().unwrap(), Vec::new());
    assert!(
        connection
            .move_panes(vec![ServerPaneId(1)], String::new(), None)
            .is_err()
    );
    assert!(connection.merge(WindowId(1), &[ServerPaneId(1)]).is_err());
    connection.detach();
    assert_eq!(server.join().unwrap(), ClientMessage::Detach);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_server_that_cannot_keep_ranges_is_not_told_any() {
    #[derive(Clone)]
    struct Nothing;
    impl EventListener for Nothing {
        fn send_event(&self, _: Event) {}
    }
    for (handoff_format, told) in [
        (KEEP_HANDOFF_FORMAT - 1, false),
        (KEEP_HANDOFF_FORMAT, true),
    ] {
        let dir = fake_dir(&format!("keep-{handoff_format}"));
        let listener = std::os::unix::net::UnixListener::bind(socket_path(&dir)).unwrap();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            write_frame(
                &mut stream,
                &ServerMessage::Hello(Hello {
                    version: crate::VERSION.to_owned(),
                    handoff_format,
                })
                .to_frame(),
            )
            .unwrap();
            assert!(matches!(read_message(&mut stream), ClientMessage::Hello(_)));
            read_message(&mut stream)
        });
        let connection = Connection::<Nothing>::open(&dir, &launcher()).unwrap();
        let timeline = Mutex::new(Timeline::new(10));
        {
            let mut timeline = lock(&timeline);
            timeline.set_replaying(true);
            timeline.set_replaying(false);
        }
        connection.sync_keep(ServerPaneId(1), &timeline);
        connection.detach();
        let message = server.join().unwrap();
        assert_eq!(
            matches!(message, ClientMessage::Keep { .. }),
            told,
            "{message:?}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn an_older_server_is_handed_over_to_the_binary_of_the_window() {
    let dir = std::env::temp_dir().join(format!("gmux-upgrade-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let server = old_server(&dir, "0.0.1", crate::VERSION);
    let launcher = Launcher {
        program: PathBuf::from("/opt/graphene/new"),
        env: Vec::new(),
    };
    #[derive(Clone)]
    struct Quiet;
    impl EventListener for Quiet {
        fn send_event(&self, _: Event) {}
    }
    let connection = Connection::<Quiet>::open(&dir, &launcher).unwrap();
    let received = server.join().unwrap();
    let hello = ClientMessage::Hello(Hello {
        version: crate::VERSION.to_owned(),
        handoff_format: HANDOFF_FORMAT,
    });
    assert_eq!(
        received,
        vec![
            hello.clone(),
            ClientMessage::Upgrade {
                exe: PathBuf::from("/opt/graphene/new"),
            },
            hello,
        ]
    );
    drop(connection);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_window_asks_the_server_to_hand_over_on_its_own_connection() {
    #[derive(Clone)]
    struct Quiet;
    impl EventListener for Quiet {
        fn send_event(&self, _: Event) {}
    }
    let dir = fake_dir("window-upgrade");
    let listener = std::os::unix::net::UnixListener::bind(socket_path(&dir)).unwrap();
    let server = std::thread::spawn(move || {
        let mut stream = accept_greeting(&listener, crate::VERSION);
        // The window greets once to read the version, then again for good.
        read_frame(&mut stream).unwrap().unwrap();
        let upgrade = read_frame(&mut stream).unwrap().unwrap();
        ClientMessage::from_frame(&upgrade).unwrap()
    });
    let connection = Connection::<Quiet>::open(&dir, &launcher()).unwrap();
    assert!(connection.upgrade(Path::new("/opt/graphene/new")));
    assert_eq!(
        server.join().unwrap(),
        ClientMessage::Upgrade {
            exe: PathBuf::from("/opt/graphene/new"),
        }
    );
    // No answer is waited for, and a closed connection reports that nothing was sent.
    connection.inner.closed.store(true, Ordering::Release);
    assert!(!connection.upgrade(Path::new("/opt/graphene/new")));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A fresh runtime folder for a fake server.
fn fake_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gmux-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn launcher() -> Launcher {
    Launcher {
        program: PathBuf::from("/opt/graphene/new"),
        env: Vec::new(),
    }
}

/// Accepts a connection of the fake server, greets as `version` and reads the
/// `Hello` of the window.
fn accept_greeting(listener: &std::os::unix::net::UnixListener, version: &str) -> UnixStream {
    let (mut stream, _) = listener.accept().unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    write_frame(
        &mut stream,
        &ServerMessage::Hello(Hello {
            version: version.into(),
            handoff_format: HANDOFF_FORMAT,
        })
        .to_frame(),
    )
    .unwrap();
    stream
}

fn read_message(stream: &mut UnixStream) -> ClientMessage {
    let frame = read_frame(stream).unwrap().unwrap();
    ClientMessage::from_frame(&frame).unwrap()
}

#[test]
fn a_restart_without_server_starts_nothing() {
    let dir = fake_dir("restart-none");
    // Neither a socket, nor a server: nothing is started.
    assert_eq!(
        restart_server(&dir, &launcher()),
        Ok(RestartOutcome::NoServer)
    );
    // A socket file nobody listens on is no server either.
    drop(std::os::unix::net::UnixListener::bind(socket_path(&dir)).unwrap());
    assert_eq!(
        restart_server(&dir, &launcher()),
        Ok(RestartOutcome::NoServer)
    );
    let names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, [std::ffi::OsString::from("mux.sock")]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_server_that_runs_the_new_binary_closes_both_connections() {
    let dir = fake_dir("restart-done");
    let listener = std::os::unix::net::UnixListener::bind(socket_path(&dir)).unwrap();
    let server = std::thread::spawn(move || {
        let mut observer = accept_greeting(&listener, crate::VERSION);
        let hello = read_message(&mut observer);
        let mut command = accept_greeting(&listener, crate::VERSION);
        let received = vec![
            hello,
            read_message(&mut command),
            read_message(&mut command),
        ];
        // `exec` closes every connection, and the listener goes on.
        drop((observer, command));
        let _again = accept_greeting(&listener, crate::VERSION);
        received
    });
    assert_eq!(restart_server(&dir, &launcher()), Ok(RestartOutcome::Done));
    let hello = ClientMessage::Hello(Hello {
        version: crate::VERSION.to_owned(),
        handoff_format: HANDOFF_FORMAT,
    });
    assert_eq!(
        server.join().unwrap(),
        vec![
            hello.clone(),
            hello,
            ClientMessage::Upgrade {
                exe: PathBuf::from("/opt/graphene/new"),
            },
        ]
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_server_that_refuses_the_handover_leaves_the_observation_open() {
    let dir = fake_dir("restart-refused");
    let listener = std::os::unix::net::UnixListener::bind(socket_path(&dir)).unwrap();
    let server = std::thread::spawn(move || {
        let mut observer = accept_greeting(&listener, crate::VERSION);
        read_message(&mut observer);
        let mut command = accept_greeting(&listener, crate::VERSION);
        read_message(&mut command);
        read_message(&mut command);
        // The server closes the connection of the requester and goes on.
        drop(command);
        // The observation stays open until the window gives up.
        let mut buf = [0u8; 8];
        observer.read(&mut buf).unwrap()
    });
    assert_eq!(
        restart_server(&dir, &launcher()),
        Err("the server did not hand over".to_owned())
    );
    // The window closed its side, nobody else did before.
    assert_eq!(server.join().unwrap(), 0);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_observation_that_never_greeted_is_not_a_success() {
    let dir = fake_dir("restart-silent");
    let listener = std::os::unix::net::UnixListener::bind(socket_path(&dir)).unwrap();
    let server = std::thread::spawn(move || {
        // A connection closed without a `Hello` could be mistaken for an `exec`.
        drop(listener.accept().unwrap());
        listener
    });
    assert!(restart_server(&dir, &launcher()).is_err());
    // Nothing else connected: no command connection was opened, or it would be waiting.
    let listener = server.join().unwrap();
    listener.set_nonblocking(true).unwrap();
    assert!(listener.accept().is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_server_the_binary_cannot_take_over_is_not_restarted() {
    for (name, version, handoff_format, expected) in [
        ("restart-newer", "999.0.0", HANDOFF_FORMAT, "newer"),
        // It writes a handover state this binary cannot read.
        (
            "restart-format",
            crate::VERSION,
            HANDOFF_FORMAT + 1,
            "cannot read",
        ),
    ] {
        let dir = fake_dir(name);
        let listener = std::os::unix::net::UnixListener::bind(socket_path(&dir)).unwrap();
        let server = std::thread::spawn(move || {
            let (mut observer, _) = listener.accept().unwrap();
            write_frame(
                &mut observer,
                &ServerMessage::Hello(Hello {
                    version: version.into(),
                    handoff_format,
                })
                .to_frame(),
            )
            .unwrap();
            // The window leaves without saying `Hello`, nor connecting again.
            let mut buf = [0u8; 8];
            let closed = observer.read(&mut buf).unwrap() == 0;
            listener.set_nonblocking(true).unwrap();
            closed && listener.accept().is_err()
        });
        let error = restart_server(&dir, &launcher()).unwrap_err();
        assert!(error.contains(expected), "{name}: {error}");
        assert!(server.join().unwrap(), "{name}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn a_server_is_only_waited_for_when_it_could_be_started() {
    let dir = fake_dir("client-wait");
    let launcher = |program: &str| Launcher {
        program: PathBuf::from(program),
        env: Vec::new(),
    };
    // It cannot start: unreachable without waiting. The error of the launch tells it,
    // as waiting would end on that of the socket, a plain file which refuses it. The
    // time taken tells nothing: a launch alone may exceed `CONNECT_WAIT` under load.
    std::fs::write(socket_path(&dir), "").unwrap();
    let error = connect(&dir, &launcher("/nonexistent/graphene")).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::NotFound);
    // Starts, ignores `--mux` and exits: nothing ever listens. Found in `PATH`, as it
    // is `/bin/true` on Linux and `/usr/bin/true` on macOS.
    let started = Instant::now();
    assert!(connect(&dir, &launcher("true")).is_err());
    assert!(started.elapsed() >= CONNECT_WAIT);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn descriptors_are_closed_on_exec_from_the_first_one_given() {
    // A pipe opened by `libc::pipe`, without `O_CLOEXEC`, as a library could.
    let mut fds = [0; 2];
    // SAFETY: `fds` holds two descriptors.
    assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
    let cloexec = |fd| {
        // SAFETY: `fd` is open.
        let flags = unsafe { libc::fcntl(fd, libc::F_GETFD) };
        flags & libc::FD_CLOEXEC != 0
    };
    assert!(!cloexec(fds[0]) && !cloexec(fds[1]));
    close_on_exec_from(fds[1]);
    assert!(!cloexec(fds[0]));
    assert!(cloexec(fds[1]));
    // SAFETY: both are open and owned here.
    unsafe {
        libc::close(fds[0]);
        libc::close(fds[1]);
    }
}

use alacritty_terminal::term::Config;
use alacritty_terminal::term::test::TermSize;

use std::time::{SystemTime, UNIX_EPOCH};

use crate::config::HistoryConfig;
use crate::mux::journal::Journal;
use crate::platform::keychain::fake::FakeKeychain;
use crate::renderer::graphics::ImageStore;
use crate::state::history::key;
use crate::state::history::store::{Filter, Store};
use crate::state::history::writer::History;
use crate::terminal::tmux::command::CapturePart;
use crate::terminal::tmux::{Gateway, GatewayHandle, Notification, PaneSink, TmuxEvent};
use crate::timeline::PaneNotice;
use crate::timeline::testing::{
    TOKEN, TOKEN_A, base64, end, leave, prompt, signal, signal_from, start, texts,
};

/// Keeps the events of a pane, through its replay gate.
#[derive(Clone)]
struct Recorder {
    events: Arc<Mutex<Vec<String>>>,
    gate: ReplayGate,
}

impl EventListener for Recorder {
    fn send_event(&self, event: Event) {
        if let Some(event) = self.gate.filter(event) {
            lock(&self.events).push(format!("{event:?}"));
        }
    }
}

const SIZE: WindowSize = WindowSize {
    num_lines: 5,
    num_cols: 20,
    cell_width: 8,
    cell_height: 16,
};

/// A size wider than [`SIZE`]: the grid a journal was recorded in, wider
/// than the pane that replays it.
const WIDE: WindowSize = WindowSize {
    num_lines: 5,
    num_cols: 30,
    cell_width: 8,
    cell_height: 16,
};

type Images = Arc<Mutex<ImageStore>>;

/// A fresh pane output keeping `scrollback` rows, with its events.
fn pane(scrollback: usize) -> (PaneOutput<Recorder>, Arc<Mutex<Vec<String>>>) {
    let (output, events, _) = pane_of_size(scrollback, SIZE);
    (output, events)
}

/// [`pane`], with its images.
fn pane_with_images(scrollback: usize) -> (PaneOutput<Recorder>, Arc<Mutex<Vec<String>>>, Images) {
    pane_of_size(scrollback, SIZE)
}

/// A fresh pane output of `size`, keeping `scrollback` rows, with its events
/// and images.
fn pane_of_size(
    scrollback: usize,
    size: WindowSize,
) -> (PaneOutput<Recorder>, Arc<Mutex<Vec<String>>>, Images) {
    let images = Arc::new(Mutex::new(ImageStore::new()));
    let events = Arc::new(Mutex::new(Vec::new()));
    let gate = ReplayGate::default();
    let listener = Recorder {
        events: events.clone(),
        gate: gate.clone(),
    };
    let config = Config {
        scrolling_history: scrollback,
        ..Config::default()
    };
    let dims = TermSize::new(size.num_cols as usize, size.num_lines as usize);
    let term = Term::new(config, &dims, listener.clone());
    let output = PaneOutput {
        term: Arc::new(FairMutex::new(term)),
        timeline: Arc::new(Mutex::new(Timeline::new(scrollback))),
        reader: OutputReader::new(TOKEN, images.clone(), size),
        listener,
        gate,
        size,
        recorded: None,
        folds: Vec::new(),
        bookmarks: Vec::new(),
        tmux_control: false,
        links: Vec::new(),
    };
    (output, events, images)
}

/// What the pane shows: the commands, header and output texts of the finished
/// blocks, then the live grid.
fn shown(output: &PaneOutput<Recorder>) -> Vec<String> {
    let term = output.term.lock();
    let timeline = lock(&output.timeline);
    let mut shown = Vec::new();
    for block in timeline.blocks() {
        shown.push(format!("[{}]", block.command));
        shown.extend(texts(&block.header));
        shown.extend(texts(&block.output));
    }
    shown.extend(texts(&*term));
    shown
}

/// A session with blocks, an answer asked by the program (`DA`), a bell, a kitty
/// image sent in line, the alternate screen and a title.
fn session() -> String {
    format!(
        "{p}$ ls\r\n{}file-a\r\n{}{p}$ vim\r\n{}\x1b[?1049h\x1b[cfull\x1b[?1049l{}\
             \x1b]0;my title\x07{p}$ img\r\n{}\x1b_Ga=T,i=5,f=24,s=1,v=1;AAAA\x1b\\\x07\r\n{}{p}$ ",
        start("ls"),
        end(0),
        start("vim"),
        end(0),
        start("img"),
        end(1),
        p = prompt(),
    )
}

/// A stream that redraws one line in place, as a progress bar does: three
/// frames of 30 columns, each written over the previous one.
fn frames() -> String {
    let mut stream = String::from("$ run\r\n");
    for (fill, percent) in [(8, "33"), (16, "66"), (24, "99")] {
        stream += &format!("\r[{:<25}] {percent}", "#".repeat(fill));
    }
    stream
}

#[test]
fn a_replayed_journal_rebuilds_the_remote_levels_and_drops_the_requests() {
    use crate::timeline::testing::{base64, enter, signal};

    let host = base64(b"me@prod");
    let stream = format!(
        "{}{}{}",
        signal(&format!("ssh-mode;1;{host}")),
        "$ ssh prod\r\n",
        start("ssh prod") + &enter(1, "me@prod"),
    );
    let (mut replayed, _) = pane(100);
    replayed.replay(0, false, stream.as_bytes());
    let mut timeline = lock(&replayed.timeline);
    assert!(timeline.take_ssh_events().is_empty());
    assert_eq!(timeline.current().host.as_deref(), Some("me@prod"));
}

#[test]
fn a_replayed_journal_times_commands_from_the_shell_only() {
    use crate::timeline::testing::signal;

    let timed = start("a") + &signal("duration;1500") + &end(0);
    let untimed = start("b") + &end(0);
    let stream = format!("{timed}{untimed}{}", start("c"));
    let (mut replayed, _) = pane(100);
    replayed.replay(0, false, stream.as_bytes());
    // Started before the window came back, ended after.
    replayed.parse(end(0).as_bytes());
    // Run entirely live.
    replayed.parse((start("d") + &end(0)).as_bytes());

    let timeline = lock(&replayed.timeline);
    let durations: Vec<_> = timeline
        .blocks()
        .iter()
        .map(|block| block.duration)
        .collect();
    assert_eq!(
        durations[..3],
        [Some(Duration::from_millis(1500)), None, None]
    );
    assert!(durations[3].is_some());
}

#[test]
fn a_replayed_match_is_never_notified_again() {
    let (configs, errors) = crate::config::parse_triggers(
        "[[trigger]]\nname = \"t\"\npattern = \"boom\"\nnotify = true\n",
    );
    assert!(errors.is_empty());
    let triggers =
        crate::timeline::triggers::Triggers::default().updated(&configs, crate::i18n::Lang::EnUs);
    let stream = format!("{}boom\r\n", start("a"));
    let (mut replayed, _) = pane(100);
    lock(&replayed.timeline).set_triggers(triggers);
    replayed.replay(0, false, stream.as_bytes());
    replayed.parse(b"boom\r\n");
    replayed.parse(end(0).as_bytes());
    let notices = lock(&replayed.timeline).take_notices();
    assert!(
        matches!(notices[..], [PaneNotice::CommandFinished { .. }]),
        "{notices:?}"
    );
}

#[test]
fn a_replayed_journal_shows_the_same_without_answering_the_program_again() {
    let stream = session();
    let (mut live, live_events) = pane(100);
    let replies = live.parse(stream.as_bytes()).replies;
    // The program got its answers the first time.
    assert!(!replies.is_empty(), "kitty reply");
    assert!(lock(&live_events).iter().any(|e| e.starts_with("PtyWrite")));
    assert!(lock(&live_events).iter().any(|e| e.starts_with("Bell")));

    let (mut replayed, recorded, images) = pane_with_images(100);
    assert_eq!(replayed.replay(0, false, stream.as_bytes()).trim, None);
    assert_eq!(shown(&replayed), shown(&live));
    assert_eq!(shown(&replayed)[0], "[ls]");
    assert!(lock(&images).get(5).is_some());
    let events = lock(&recorded).clone();
    assert!(
        !events.iter().any(|e| e.starts_with("PtyWrite")),
        "{events:?}"
    );
    assert!(!events.iter().any(|e| e.starts_with("Bell")), "{events:?}");
    let titles: Vec<_> = events.iter().filter(|e| e.starts_with("Title")).collect();
    assert_eq!(titles, ["Title(my title)"]);
    assert_eq!(events.last().map(String::as_str), Some("Wakeup"));
    // The commands replayed ended long ago: no notice of them.
    assert!(lock(&replayed.timeline).take_notices().is_empty());
    // After the replay, events go through again.
    replayed.parse(b"\x07");
    assert!(lock(&recorded).iter().any(|e| e.starts_with("Bell")));

    // Recorded at the size of the pane: the resize around the replay changes
    // nothing.
    let (mut sized, _) = pane(100);
    sized.recorded = Some(SIZE);
    sized.replay(0, false, stream.as_bytes());
    assert_eq!(shown(&sized), shown(&live));
}

#[test]
fn redrawn_frames_only_stack_in_a_replay_without_the_recorded_size() {
    let stream = frames();
    // The same stream parsed live at the recorded size, then resized to the
    // narrower pane, as a window that shrank while the program ran.
    let (mut live, _, _) = pane_of_size(100, WIDE);
    live.parse(stream.as_bytes());
    let dims = TermSize::new(SIZE.num_cols as usize, SIZE.num_lines as usize);
    live.term.lock().resize(dims);

    // Replayed into the narrower pane, at the recorded size: no frame piles
    // up, one reflow of the faithful content.
    let (mut replayed, _) = pane(100);
    replayed.recorded = Some(WIDE);
    replayed.replay(0, false, stream.as_bytes());
    assert_eq!(shown(&replayed), shown(&live));
    let shown = shown(&replayed);
    assert_eq!(shown.iter().filter(|line| line.starts_with('[')).count(), 1);
    // Only the last frame is left: the intermediate ones did not pile up.
    assert!(shown.iter().any(|line| line.contains("99")));
    assert!(!shown.iter().any(|line| line.contains("33")));
    assert!(!shown.iter().any(|line| line.contains("66")));

    // The guard of the fix: an old server answers with no size, and the
    // replay runs in the grid of the pane, as it always did. The three
    // frames pile up, one under the other.
    let (mut unsized_pane, _) = pane(100);
    unsized_pane.replay(0, false, stream.as_bytes());
    let shown = self::shown(&unsized_pane);
    let heads = shown.iter().filter(|line| line.starts_with('[')).count();
    assert_eq!(heads, 3, "{shown:?}");
}

#[test]
fn the_cells_of_the_pane_size_the_images_that_follow_a_replay() {
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;

    // Recorded with cells twice as big as those of the pane (8x16).
    let big_cells = WindowSize {
        cell_width: 16,
        cell_height: 32,
        ..WIDE
    };
    let (mut output, _, images) = pane_with_images(100);
    output.reader.set_inline_images(true);
    output.recorded = Some(big_cells);
    output.replay(0, false, b"$ ");
    // A live image of 16x32 pixels: 2x2 cells at the cells of the pane, 1x1
    // at the recorded ones.
    let data = STANDARD.encode(vec![7u8; 16 * 32 * 4]);
    output.parse(format!("\x1b_Ga=T,f=32,s=16,v=32,i=9;{data}\x1b\\").as_bytes());
    let images = lock(&images);
    let (_, placement) = images.placements_of(9).next().unwrap();
    assert_eq!((placement.cols, placement.rows), (2, 2));
}

#[test]
fn an_image_sent_by_temp_file_comes_back_in_a_replay_once_patched() {
    let pixels = [4u8; 4];
    let (path, data) = crate::renderer::graphics::testing::temp_image_file("replay", &pixels);
    let stream = format!(
        "{p}$ icat\r\n{}\x1b_Ga=T,f=32,s=1,v=1,i=7,t=t;{data}\x1b\\\r\n{}{p}$ ",
        start("icat"),
        end(0),
        p = prompt(),
    );
    let (mut live, _, live_images) = pane_with_images(100);
    live.reader.set_inline_images(true);
    let parsed = live.parse(stream.as_bytes());
    assert!(lock(&live_images).get(7).is_some());
    assert!(!path.exists(), "the source is gone");
    assert_eq!(parsed.patches.len(), 1);

    // What the server keeps: the journal as received, then patched.
    let mut journal = Journal::new();
    journal.append(stream.as_bytes());
    let unpatched = journal.replay();
    for patch in &parsed.patches {
        journal.patch(patch.start, patch.end, &patch.bytes).unwrap();
    }
    assert_eq!(journal.end(), live.reader.received());

    let replayed_journal = journal.replay();
    let (mut replayed, _, images) = pane_with_images(100);
    replayed.reader.set_inline_images(true);
    let parsed = replayed.replay(0, false, &replayed_journal.bytes);
    assert_eq!(lock(&images).get(7).unwrap().frames[0].rgba, pixels);
    assert_eq!(shown(&replayed), shown(&live));
    assert_eq!(replayed.reader.received(), live.reader.received());
    // In line already: nothing left to rewrite.
    assert!(parsed.patches.is_empty());

    // Not patched (sent while no window was attached) and its source gone: the
    // image is lost.
    let (mut lost, _, lost_images) = pane_with_images(100);
    lost.reader.set_inline_images(true);
    assert!(lost.replay(0, false, &unpatched.bytes).patches.is_empty());
    assert!(lock(&lost_images).get(7).is_none());
}

#[test]
fn a_replay_rewrites_an_image_sent_while_detached_whose_source_is_still_there() {
    let pixels = [6u8; 4];
    let (path, data) = crate::renderer::graphics::testing::temp_image_file("detached", &pixels);
    let stream = format!("a\x1b_Ga=T,f=32,s=1,v=1,i=8,t=t;{data}\x1b\\b");
    let (mut replayed, _, images) = pane_with_images(100);
    replayed.reader.set_inline_images(true);
    let parsed = replayed.replay(100, false, stream.as_bytes());
    assert!(lock(&images).get(8).is_some());
    assert!(!path.exists());
    let [patch] = &parsed.patches[..] else {
        panic!("{:?}", parsed.patches);
    };
    assert_eq!(
        (patch.start, patch.end),
        (101, 100 + stream.len() as u64 - 1)
    );
    // Patched, the journal replays the image again.
    let mut journal = Journal::new();
    journal.append(&[b'.'; 100]);
    journal.append(stream.as_bytes());
    journal.patch(patch.start, patch.end, &patch.bytes).unwrap();
    assert_eq!(journal.end(), replayed.reader.received());
    let (mut again, _, again_images) = pane_with_images(100);
    again.replay(100, false, &journal.read_from(100).bytes);
    assert!(lock(&again_images).get(8).is_some());
}

#[test]
fn a_journal_replayed_from_its_trim_offset_gives_back_the_blocks_kept() {
    let mut stream = String::new();
    for name in ["a", "b", "c", "d", "e"] {
        stream += &format!(
            "{p}$ {name}\r\n{}1\r\n2\r\n{}",
            start(name),
            end(0),
            p = prompt()
        );
    }
    stream += &format!("{}$ ", prompt());
    let (mut live, _) = pane(10);
    let trim = live.parse(stream.as_bytes()).trim;
    let trim = trim.expect("blocks evicted");
    let kept: Vec<_> = lock(&live.timeline)
        .blocks()
        .iter()
        .map(|block| block.command.clone())
        .collect();
    assert_eq!(kept, ["c", "d", "e"]);

    let (mut replayed, _) = pane(10);
    let journal = &stream.as_bytes()[trim as usize..];
    replayed.replay(trim, false, journal);
    assert_eq!(shown(&replayed), shown(&live));
    let opened = |output: &PaneOutput<Recorder>| -> Vec<u64> {
        lock(&output.timeline)
            .blocks()
            .iter()
            .map(|b| b.opened)
            .collect()
    };
    assert_eq!(opened(&replayed), opened(&live));
}

/// A pane whose reader has a tmux gateway, its handle and its events.
fn tmux_pane() -> (
    PaneOutput<Recorder>,
    GatewayHandle,
    std::sync::mpsc::Receiver<TmuxEvent>,
) {
    let (mut output, _) = pane(100);
    let handle = GatewayHandle::default();
    let (sender, events) = std::sync::mpsc::channel();
    let gateway = Gateway::new(handle.clone(), move |event| sender.send(event).unwrap());
    output.reader = OutputReader::new(TOKEN, Arc::default(), SIZE).with_tmux(gateway);
    (output, handle, events)
}

#[test]
fn a_tmux_session_over_in_the_journal_leaves_no_trace() {
    let (mut output, handle, events) = tmux_pane();
    output.replay(
        0,
        false,
        b"$ \x1bP1000p%window-add @1\r\n%exit\r\n\x1b\\back",
    );
    assert_eq!(events.try_iter().count(), 0);
    assert!(!handle.active());
    assert_eq!(texts(&*output.term.lock())[0], "$ back");
}

#[test]
fn a_tmux_session_still_on_at_the_end_of_the_journal_starts_after_the_replay() {
    let (mut output, handle, events) = tmux_pane();
    // The journal stops in the middle of a reply.
    output.replay(
        0,
        false,
        b"$ \x1bP1000p%window-add @1\r\n%begin 1 1 1\r\n%window-a",
    );
    assert_eq!(events.try_iter().collect::<Vec<_>>(), [TmuxEvent::Started]);
    assert!(handle.active());
    output.parse(b"dd @2\r\n%end 1 1 1\r\n%window-add @3\r\n");
    assert_eq!(
        events.try_iter().collect::<Vec<_>>(),
        [TmuxEvent::Notification(Notification::WindowAdd(3))]
    );
    assert_eq!(texts(&*output.term.lock())[0], "$");
}

#[test]
fn a_kept_range_cut_in_a_tmux_session_does_not_hide_the_journal() {
    let (mut output, handle, events) = tmux_pane();
    output.replay_kept(0, b"a\r\n\x1bP1000p%window-add @1\r\n");
    output.replay(4096, true, b"b\r\n");
    assert_eq!(events.try_iter().count(), 0);
    assert!(!handle.active());
    assert!(shown(&output).iter().any(|line| line == "b"));
}

/// What the server keeps of a control pane: its output, then the changes the window
/// sends back.
struct Recorded {
    journal: Journal,
    output: PaneOutput<Recorder>,
    handle: GatewayHandle,
    events: std::sync::mpsc::Receiver<TmuxEvent>,
}

impl Recorded {
    /// A window on `journal`, which it replays.
    fn window(journal: Journal, tmux_control: bool) -> Self {
        let (mut output, handle, events) = tmux_pane();
        output.reader.set_inline_images(true);
        output.tmux_control = tmux_control;
        let mut window = Self {
            journal,
            output,
            handle,
            events,
        };
        let replay = window.journal.replay();
        let parsed = window
            .output
            .replay(replay.from_offset, replay.truncated, &replay.bytes);
        window.apply(parsed);
        window
    }

    fn read(&mut self, bytes: &[u8]) {
        self.journal.append(bytes);
        let parsed = self.output.parse(bytes);
        self.apply(parsed);
    }

    fn apply(&mut self, parsed: Parsed) {
        for patch in parsed.patches {
            self.journal
                .patch(patch.start, patch.end, &patch.bytes)
                .unwrap();
        }
        if let Some(trim) = parsed.trim {
            self.journal.trim(trim);
        }
        assert_eq!(self.journal.end(), self.output.reader.received());
    }

    fn kept(&self) -> Vec<u8> {
        self.journal.replay().bytes
    }

    fn opened(&self) -> Vec<u64> {
        let timeline = lock(&self.output.timeline);
        timeline.blocks().iter().map(|block| block.opened).collect()
    }
}

/// The parts of a pane where a command runs, then a tmux session, then another command.
fn control_session() -> [String; 3] {
    let p = prompt();
    [
        format!(
            "{p}$ ls\r\n{}a\r\n{}{p}$ tmux -CC\r\n{}",
            start("ls"),
            end(0),
            start("tmux -CC")
        ),
        "%begin 1 1 0\r\n%end 1 1 0\r\n%window-add @1\r\n%output %1 x\\033\r\n\
             %begin 1 2 1\r\n\x1b]8;;a\x1b\\l\r\n%end 1 2 1\r\n%exit\r\n"
            .to_owned(),
        format!("{}{p}$ pwd\r\n{}/\r\n{}{p}$ ", end(0), start("pwd"), end(0)),
    ]
}

const ENTER: &str = "\x1bP1000p";
const EXIT: &str = "\x1b\\";

#[test]
fn the_journal_forgets_the_protocol_read_wherever_the_reads_stop() {
    let [before, protocol, after] = control_session();
    let stream = [&before, ENTER, &protocol, EXIT, &after].concat();
    let expected = [&before, ENTER, EXIT, &after].concat();
    // Every cut must leave the same journal: what a window shows of it is read once.
    let mut read = Journal::new();
    read.append(expected.as_bytes());
    let slice = read.replay();
    let reference = Recorded::window(read, false);
    let (screen, opened) = (shown(&reference.output), reference.opened());
    for at in 0..=stream.len() {
        let (first, second) = stream.as_bytes().split_at(at);
        let mut window = Recorded::window(Journal::new(), false);
        window.read(first);
        // At most the message in progress is left of the protocol.
        let inside = at.saturating_sub(before.len() + ENTER.len());
        if (1..protocol.len()).contains(&inside) {
            let read = &protocol.as_bytes()[..inside];
            let kept = window.kept();
            let left = kept.strip_prefix([&before, ENTER].concat().as_bytes());
            let left = left.unwrap_or_else(|| panic!("cut at {at}"));
            assert!(read.ends_with(left), "cut at {at}");
            assert!(left.len() < 40, "cut at {at}");
        }

        // The window crashes, its last changes to the journal lost with it or not.
        let mut lost = Journal::new();
        lost.append(first);
        // Nothing was rewritten yet: both are the same journal, tried once.
        let lost = (lost.replay() != window.journal.replay()).then_some(lost);
        for journal in std::iter::once(window.journal.clone()).chain(lost) {
            let mut next = Recorded::window(journal, true);
            assert_eq!(next.handle.active(), window.handle.active(), "cut at {at}");
            next.read(second);
            assert_eq!(next.journal.replay(), slice, "cut at {at}");
            assert_eq!(shown(&next.output), screen, "cut at {at}");
            assert_eq!(next.opened(), opened, "cut at {at}");
        }

        window.read(second);
        assert_eq!(window.journal.replay(), slice, "cut at {at}");
        assert!(!window.handle.active());
        assert_eq!(shown(&window.output), screen, "cut at {at}");
        // The offsets do not depend on the reads.
        assert_eq!(window.opened(), opened, "cut at {at}");
    }
}

#[test]
fn a_block_after_a_tmux_session_is_trimmed_at_its_place() {
    let [before, protocol, after] = control_session();
    let mut window = Recorded::window(Journal::new(), false);
    window.read(
        [&before, ENTER, &protocol, EXIT, &after]
            .concat()
            .as_bytes(),
    );
    // The last finished block.
    let opened = *window.opened().last().unwrap();
    window.journal.trim(opened);
    let kept = window.kept();
    assert!(
        String::from_utf8(kept).unwrap().contains("$ pwd\r\n"),
        "{opened}"
    );
    let again = Recorded::window(window.journal.clone(), false);
    assert_eq!(again.opened(), [opened]);
    assert_eq!(
        lock(&again.output.timeline).blocks()[0].command,
        "pwd".to_owned()
    );
}

#[test]
fn an_image_and_a_tmux_session_are_both_rewritten_in_the_journal() {
    let (_, data) = crate::renderer::graphics::testing::temp_image_file("tmux", &[7u8; 4]);
    let image = format!("\x1b_Ga=T,f=32,s=1,v=1,i=8,t=t;{data}\x1b\\");
    let mut window = Recorded::window(Journal::new(), false);
    let stream = ["a", &image, ENTER, "%window-add @1\r\n%exit\r\n", EXIT, "b"].concat();
    window.read(stream.as_bytes());
    let kept = String::from_utf8(window.kept()).unwrap();
    assert!(
        kept.starts_with("a\x1b_G") && kept.contains("t=d"),
        "{kept:?}"
    );
    assert!(kept.ends_with(&[ENTER, EXIT, "b"].concat()), "{kept:?}");
}

#[test]
fn a_forced_exit_takes_the_session_out_of_the_journal() {
    let mut window = Recorded::window(Journal::new(), false);
    window.read(
        ["$ ", ENTER, "%window-add @1\r\n%begin 1 1 1\r\na"]
            .concat()
            .as_bytes(),
    );
    assert!(window.handle.force_exit());
    window.read(b"%window-add @2\r\n$ ");
    assert_eq!(window.kept(), b"$ %window-add @2\r\n$ ");
    let again = Recorded::window(window.journal, true);
    assert!(!again.handle.active());
}

#[test]
fn a_journal_cut_inside_a_tmux_session_is_still_in_control_mode() {
    let mut journal = Journal::with_cap(200);
    journal.append(["$ tmux -CC\r\n", ENTER].concat().as_bytes());
    for line in 0..40 {
        journal.append(format!("%output %1 line {line}\r\n").as_bytes());
    }
    journal.append(b"%output %1 par");
    assert!(journal.is_truncated());
    // Not known to have been in control mode: shown as any output.
    assert!(!Recorded::window(journal.clone(), false).handle.active());

    let mut window = Recorded::window(journal, true);
    assert!(window.handle.active());
    assert_eq!(window.events.try_iter().count(), 1);
    assert!(shown(&window.output).iter().all(String::is_empty));
    // The journal tells it again by itself.
    assert_eq!(window.kept(), [ENTER, "%output %1 par"].concat().as_bytes());
    window.read(b"tial\r\n%window-add @3\r\n");
    assert_eq!(
        window.events.try_iter().collect::<Vec<_>>(),
        [TmuxEvent::Notification(Notification::WindowAdd(3))]
    );
    let mut next = Recorded::window(window.journal, false);
    assert!(next.handle.active());
    next.read(b"%exit\r\n\x1b\\$ ");
    assert!(!next.handle.active());
    assert_eq!(texts(&*next.output.term.lock())[0], "$");
}

#[test]
fn a_cut_journal_of_a_pane_that_left_tmux_shows_its_shell() {
    // tmux ended while no window was there: the layout still tells it was on.
    let mut journal = Journal::with_cap(100);
    journal.append(
        [ENTER, "%window-add @1\r\n%exit\r\n", EXIT]
            .concat()
            .as_bytes(),
    );
    for line in 0..20 {
        journal.append(format!("line {line}\r\n").as_bytes());
    }
    let window = Recorded::window(journal.clone(), true);
    assert!(!window.handle.active());
    assert!(shown(&window.output).iter().any(|line| line == "line 19"));
    assert_eq!(window.kept(), journal.replay().bytes);
    // Cut just before the end of the session.
    let mut journal = Journal::with_cap(30);
    journal.append(
        [
            ENTER,
            "%window-add @1\r\n%exit\r\n",
            EXIT,
            "$ ls\r\na\r\n$ ",
        ]
        .concat()
        .as_bytes(),
    );
    assert!(journal.is_truncated());
    let window = Recorded::window(journal, true);
    assert!(!window.handle.active());
    assert_eq!(texts(&*window.output.term.lock())[..3], ["$ ls", "a", "$"]);
}

/// The server cut the journal further than the window knows.
#[test]
fn the_offsets_stay_right_when_the_server_forgets_the_protocol_first() {
    let mut window = Recorded::window(Journal::with_cap(60), false);
    window.read(["$ ", ENTER].concat().as_bytes());
    for line in 0..20 {
        window.read(format!("%output %1 a long line of tmux {line}\r\n%output").as_bytes());
        window.read(b" %1 x\r\n");
    }
    // Cut in one go, before the window read it.
    let long = "%output %1 a long line of tmux\r\n".repeat(10);
    window.read(long.as_bytes());
    window.read(b"%exit\r\n\x1b\\$ ");
    assert!(window.kept().ends_with(b"\x1b\\$ "));
}

/// The sink of a tmux pane, which needs the terminal of the control pane: it is
/// released while the output of the tmux panes is parsed.
#[test]
fn the_control_terminal_is_free_while_a_tmux_pane_takes_its_output() {
    struct Sink(Arc<FairMutex<Term<Recorder>>>, bool);
    impl PaneSink for Sink {
        fn output(&mut self, _: &[u8]) {
            self.1 = self.0.try_lock_unfair().is_some();
        }
        fn captured(&mut self, _: CapturePart, _: Option<Vec<Vec<u8>>>) {}
        fn resized(&mut self, _: usize, _: usize) {}
        fn sync_deadline(&self) -> Option<Instant> {
            None
        }
        fn end_sync(&mut self, _: Instant) {}
    }
    let (mut output, handle, _events) = tmux_pane();
    output.parse(b"\x1bP1000p");
    let sink = Arc::new(Mutex::new(Sink(output.term.clone(), false)));
    handle.register(1, sink.clone());
    output.parse(b"%output %1 a\r\n");
    assert!(lock(&sink).1);
}

#[test]
fn a_journal_cut_by_its_cap_is_replayed_from_a_full_reset() {
    let (mut replayed, _) = pane(100);
    // Left by the bytes cut: a color and the cursor away from the origin.
    replayed.parse(b"\x1b[31m\x1b[3;5H");
    replayed.replay(4096, true, b"line\r\n$ ");
    let term = replayed.term.lock();
    assert_eq!(texts(&*term)[..2], ["line", "$"]);
    drop(term);
    assert_eq!(lock(&replayed.timeline).current().opened, 4096);
    assert_eq!(replayed.reader.received(), 4096 + 8);
}

#[test]
fn the_folds_saved_with_the_layout_are_applied_after_the_replay() {
    let stream = session();
    let (mut live, _) = pane(100);
    live.parse(stream.as_bytes());
    let second = lock(&live.timeline).blocks()[1].opened;
    let (mut replayed, _) = pane(100);
    replayed.folds = vec![second];
    replayed.replay(0, false, stream.as_bytes());
    let timeline = lock(&replayed.timeline);
    let folded: Vec<_> = timeline.blocks().iter().map(|b| b.folded).collect();
    assert_eq!(folded[..3], [false, true, false]);
}

/// The commands of [`session_with_gaps`], two output rows each.
fn commands(names: &[&str]) -> String {
    names
        .iter()
        .map(|name| {
            format!(
                "{}$ {name}\r\n{}1\r\n2\r\n{}",
                prompt(),
                start(name),
                end(0)
            )
        })
        .collect()
}

/// A live pane of 10 rows of scrollback where `a` and `c` are marked then left far
/// behind, the output it was fed, and what it asked the server: the ranges to keep
/// and the offset to trim at.
fn session_with_gaps() -> (PaneOutput<Recorder>, String, Vec<(u64, u64)>, u64) {
    let (mut live, _) = pane(10);
    let mut stream = commands(&["a", "b", "c"]);
    live.parse(stream.as_bytes());
    {
        let mut timeline = lock(&live.timeline);
        let ids: Vec<_> = timeline.blocks().iter().map(|block| block.id).collect();
        timeline.add_bookmark(ids[0]);
        timeline.name_bookmark(ids[2], "build");
    }
    let rest = commands(&["d", "e", "f", "g", "h"]) + &prompt() + "$ ";
    let trim = live.parse(rest.as_bytes()).trim.expect("blocks evicted");
    stream += &rest;
    let ranges = lock(&live.timeline).take_keep().expect("a changed list");
    (live, stream, ranges, trim)
}

/// Commands, bookmarks and offsets of the finished blocks.
fn marks(output: &PaneOutput<Recorder>) -> Vec<(String, Option<Option<String>>, u64, u64)> {
    lock(&output.timeline)
        .blocks()
        .iter()
        .map(|block| {
            (
                block.command.clone(),
                block.bookmark.as_ref().map(|b| b.name.clone()),
                block.opened,
                block.closed,
            )
        })
        .collect()
}

fn saved_bookmarks(output: &PaneOutput<Recorder>) -> Vec<BookmarkLayout> {
    lock(&output.timeline)
        .saved_bookmarks()
        .into_iter()
        .map(|(opened, name)| BookmarkLayout { opened, name })
        .collect()
}

fn replay_ranges(
    output: &mut PaneOutput<Recorder>,
    stream: &str,
    ranges: &[(u64, u64)],
    trim: u64,
) {
    for &(start, end) in ranges.iter().filter(|(start, _)| *start < trim) {
        output.replay_kept(start, &stream.as_bytes()[start as usize..end as usize]);
    }
    output.replay(trim, true, &stream.as_bytes()[trim as usize..]);
}

#[test]
fn a_timeline_with_gaps_comes_back_with_its_bookmarks() {
    let (live, stream, ranges, trim) = session_with_gaps();
    let kept = marks(&live);
    let names: Vec<_> = kept.iter().map(|block| block.0.as_str()).collect();
    assert_eq!(names, ["a", "c", "f", "g", "h"]);
    assert_eq!(ranges.len(), 2, "one range for each block before the gap");

    let (mut replayed, events) = pane(10);
    replayed.bookmarks = saved_bookmarks(&live);
    replay_ranges(&mut replayed, &stream, &ranges, trim);

    assert_eq!(marks(&replayed), kept);
    assert_eq!(shown(&replayed), shown(&live));
    assert_eq!(replayed.reader.received(), stream.len() as u64);
    assert!(!lock(&replayed.timeline).is_replaying());
    assert_eq!(lock(&replayed.timeline).take_keep(), Some(ranges));
    assert_eq!(lock(&events).iter().filter(|e| *e == "Wakeup").count(), 1);
}

#[test]
fn a_block_unmarked_behind_the_gap_is_kept_until_it_is_evicted() {
    let (live, stream, ranges, trim) = session_with_gaps();
    {
        let mut timeline = lock(&live.timeline);
        let first = timeline.blocks()[0].id;
        timeline.remove_bookmark(first);
        // Still shown: a window taking it back needs its range.
        assert_eq!(timeline.take_keep(), Some(ranges.clone()));
    }
    // Without its bookmark, the caps of the replay evict it as the next command
    // would have.
    let (mut replayed, _) = pane(10);
    replayed.bookmarks = saved_bookmarks(&live);
    replay_ranges(&mut replayed, &stream, &ranges, trim);
    assert_eq!(marks(&replayed)[0].0, "c");
    assert_eq!(
        lock(&replayed.timeline).take_keep(),
        Some(ranges[1..].to_vec())
    );
}

#[test]
fn nothing_is_told_to_keep_while_a_replay_is_in_progress() {
    let (live, stream, ranges, _) = session_with_gaps();
    let (mut replayed, _) = pane(10);
    replayed.bookmarks = saved_bookmarks(&live);
    let (start, end) = ranges[0];
    replayed.replay_kept(start, &stream.as_bytes()[start as usize..end as usize]);
    assert_eq!(lock(&replayed.timeline).take_keep(), None);
}

#[test]
fn a_line_abandoned_before_a_range_comes_back_as_cancelled() {
    // The `prompt` of `typed` closed the block before it: it is not in the range.
    let range = format!("$ typed^C\r\n\x1b]6973;{TOKEN};cancel\x07");
    let (mut replayed, _) = pane(100);
    replayed.bookmarks = vec![BookmarkLayout {
        opened: 100,
        name: None,
    }];
    replayed.replay_kept(100, range.as_bytes());
    replayed.replay(1000, false, format!("{}$ ", prompt()).as_bytes());
    let timeline = lock(&replayed.timeline);
    let blocks = timeline.blocks();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].status, crate::timeline::Status::Cancelled);
    assert_eq!(
        (blocks[0].opened, blocks[0].closed),
        (100, 100 + range.len() as u64)
    );
    assert!(blocks[0].bookmark.is_some());
    assert_eq!(timeline.current().opened, 1000);
}

#[test]
fn a_range_left_on_the_alternate_screen_is_closed_on_the_main_one() {
    let range = format!("{}$ vi\r\n{}\x1b[?1049hfull", prompt(), start("vi"));
    let (mut replayed, _) = pane(100);
    replayed.replay_kept(100, range.as_bytes());
    replayed.replay(1000, false, format!("{}$ ", prompt()).as_bytes());
    assert!(!replayed.term.lock().mode().contains(TermMode::ALT_SCREEN));
    let timeline = lock(&replayed.timeline);
    assert_eq!(timeline.blocks().len(), 1);
    assert_eq!(timeline.blocks()[0].command, "vi");
    assert_eq!(
        timeline.blocks()[0].status,
        crate::timeline::Status::Cancelled
    );
}

/// A live pane in a `ssh` session, its output, and the offset of a command of the host:
/// a journal trimmed there holds neither `ssh-mode` nor `enter`.
fn remote_session() -> (PaneOutput<Recorder>, String, usize) {
    let host = base64(b"me@prod");
    let mut stream = format!(
        "{}$ ssh prod\r\n{}{}Welcome\r\n{}{}$ ",
        prompt(),
        start("ssh prod"),
        signal(&format!("ssh-mode;1;{host};{TOKEN_A}")),
        signal_from(TOKEN_A, &format!("enter;1;{host};{}", base64(b"/home/me"))),
        signal_from(TOKEN_A, "prompt"),
    );
    let cut = stream.len();
    stream += &format!(
        "ls\r\n{}a\r\n{}{}$ ",
        signal_from(TOKEN_A, &format!("start;{}", base64(b"ls"))),
        signal_from(TOKEN_A, "end;0"),
        signal_from(TOKEN_A, "prompt"),
    );
    let (mut live, _) = pane(100);
    live.parse(stream.as_bytes());
    (live, stream, cut)
}

fn replayed_hosts(output: &PaneOutput<Recorder>) -> (Vec<Option<String>>, Option<String>) {
    let timeline = lock(&output.timeline);
    let blocks = timeline.blocks();
    (
        blocks
            .iter()
            .map(|block| block.host.as_deref().map(str::to_owned))
            .collect(),
        timeline.remote().map(|level| level.host.to_string()),
    )
}

#[test]
fn a_connection_comes_back_from_a_journal_cut_after_its_start() {
    let (live, stream, cut) = remote_session();
    let prod = Some("me@prod".to_owned());

    let (mut replayed, _) = pane(100);
    replayed.links = lock(&live.timeline).saved_links();
    replayed.replay(cut as u64, true, &stream.as_bytes()[cut..]);

    assert_eq!(replayed_hosts(&replayed), (vec![prod.clone()], prod));
    // The connection ends once reattached, as in the former window.
    let end = format!("{}{}{}$ ", leave(1, 0), end(0), prompt());
    replayed.parse(end.as_bytes());
    assert_eq!(replayed_hosts(&replayed).1, None);
}

#[test]
fn a_reattach_marks_the_block_running_ssh_again() {
    let (live, stream, _) = remote_session();
    let (mut replayed, _) = pane(100);
    replayed.links = lock(&live.timeline).saved_links();
    replayed.replay(0, false, stream.as_bytes());

    let timeline = lock(&replayed.timeline);
    let marks: Vec<bool> = timeline.blocks().iter().map(|b| b.remote_output).collect();
    assert_eq!(marks, [true, false]);
}

#[test]
fn a_connection_ended_while_detached_stays_ended_after_the_replay() {
    let (mut live, mut stream, cut) = remote_session();
    let closing = format!("{}{}{}$ ", leave(1, 0), end(0), prompt());
    live.parse(closing.as_bytes());
    stream += &closing;

    let (mut replayed, _) = pane(100);
    replayed.links = lock(&live.timeline).saved_links();
    replayed.replay(cut as u64, true, &stream.as_bytes()[cut..]);
    assert_eq!(replayed_hosts(&replayed).1, None);
    replayed.parse(signal_from(TOKEN_A, "prompt").as_bytes());
    replayed.parse(signal_from(TOKEN_A, &format!("start;{}", base64(b"ls"))).as_bytes());
    assert_eq!(replayed_hosts(&replayed).1, None);
    assert_eq!(
        lock(&replayed.timeline).current().phase,
        crate::timeline::Phase::Prompt
    );
}

#[test]
fn the_host_of_a_kept_range_does_not_carry_over_to_what_follows() {
    let (live, stream, cut) = remote_session();
    let mut links = lock(&live.timeline).saved_links();
    // Ended in the output the server dropped.
    let closed = serde_json::to_string(&links)
        .unwrap()
        .replace("\"closed\":false", "\"closed\":true");
    links = serde_json::from_str(&closed).unwrap();

    let (mut replayed, _) = pane(100);
    replayed.links = links;
    replayed.replay_kept(cut as u64, &stream.as_bytes()[cut..]);
    assert_eq!(replayed_hosts(&replayed).1, None);
    let after = format!("$ pwd\r\n{}{}{}$ ", start("pwd"), end(0), prompt());
    replayed.replay(stream.len() as u64, true, after.as_bytes());

    // `ls` and the line the range ends on, then the local command.
    let prod = Some("me@prod".to_owned());
    assert_eq!(replayed_hosts(&replayed).0, [prod.clone(), prod, None]);
}

#[test]
fn only_titles_and_cursor_blinking_survive_a_replay() {
    assert_eq!(replayed(&Event::CursorBlinkingChange), Replayed::Kept);
    assert_eq!(replayed(&Event::Title("t".into())), Replayed::Last);
    assert_eq!(replayed(&Event::ResetTitle), Replayed::Last);
    for event in [
        Event::PtyWrite("x".into()),
        Event::Bell,
        Event::Wakeup,
        Event::ClipboardStore(
            alacritty_terminal::term::ClipboardType::Clipboard,
            "x".into(),
        ),
    ] {
        assert_eq!(replayed(&event), Replayed::Dropped, "{event:?}");
    }
}

/// Replays `stream` into a fresh pane recording its blocks in `history`, as a window
/// which takes the pane back does.
fn replay_recorded(history: &History, stream: &str) {
    let (mut output, _events) = pane(100);
    {
        let mut timeline = lock(&output.timeline);
        timeline.set_token(TOKEN);
        timeline.set_history(history.sink());
    }
    output.replay(0, false, stream.as_bytes());
}

#[test]
fn replaying_a_journal_twice_records_each_command_once() {
    let dir = std::env::temp_dir().join(format!("graphene-replay-{}", std::process::id()));
    let keychain = FakeKeychain::default();
    let config = HistoryConfig {
        enabled: true,
        ..HistoryConfig::default()
    };
    let history = History::start(keychain.clone(), dir.clone(), &config, |_| {});
    history.flush(Duration::from_secs(30));
    // Run while no window was attached, after the history was turned on.
    let later = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        + 60;
    let stream: String = ["ls", "pwd"]
        .into_iter()
        .map(|command| {
            format!(
                "{}{}$ {command}\r\n{}out\r\n{}",
                signal("prompt"),
                signal(&format!("time;{later}")),
                start(command),
                end(0)
            )
        })
        .collect();

    replay_recorded(&history, &stream);
    replay_recorded(&history, &stream);
    history.flush(Duration::from_secs(30));

    let key = key::load_or_create(&keychain, &dir).unwrap();
    let store = Store::open(&dir, &key).unwrap();
    let mut commands: Vec<String> = store
        .list(&Filter::default(), 0, 100)
        .unwrap()
        .into_iter()
        .map(|block| block.command)
        .collect();
    drop(store);
    std::fs::remove_dir_all(&dir).unwrap();
    commands.sort();
    assert_eq!(commands, ["ls", "pwd"]);
}

#[test]
fn a_reattached_window_does_not_get_the_replaced_runs_of_a_watch_back() {
    let mut window = Recorded::window(Journal::new(), false);
    let command = |name: &str| format!("{}$ {name}\r\n{}", prompt(), start(name));
    let result = |text: &str| format!("{text}\r\n{}", end(0));
    window.read(format!("{}{}", command("make"), result("origin")).as_bytes());
    lock(&window.output.timeline).watch = Some(crate::terminal::watch::State::new(
        crate::timeline::BlockId(0),
        "make".to_owned(),
        None,
        "/work".into(),
        crate::timeline::Status::Success,
    ));
    for text in ["first", "second", "third"] {
        let mut timeline = lock(&window.output.timeline);
        let watch = timeline.watch.as_mut().expect("a watch");
        watch.changed();
        watch.requested(Instant::now());
        drop(timeline);
        // The signals and the output in separate reads, as a program writes them.
        window.read(command("make").as_bytes());
        window.read(result(text).as_bytes());
    }
    window.read(format!("{}$ ", prompt()).as_bytes());
    let opened = window.opened();
    assert_eq!(opened.len(), 2);

    let replayed = Recorded::window(window.journal.clone(), false);

    assert_eq!(replayed.opened(), opened);
    let timeline = lock(&replayed.output.timeline);
    let outputs: Vec<String> = timeline
        .blocks()
        .iter()
        .map(|block| texts(&block.output).join("\n"))
        .collect();
    assert_eq!(outputs, ["origin", "third"]);
}
