use std::os::unix::net::UnixListener;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::mux::control::PaneLaunch;
use crate::mux::protocol::{Hello, read_frame, write_frame};
use crate::mux::server::socket_path;

/// A runtime folder removed at the end of the test.
struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        // Numbered: two tests running at once may give the same name.
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "gctl-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Asks for the list to a server that greets as `version` with `handoff_format`,
/// then answers the request with `result`.
fn list_from(
    name: &str,
    version: &str,
    handoff_format: u32,
    result: Result<Reply, ControlError>,
) -> Result<Reply, Failure> {
    let dir = Dir::new(name);
    let listener = UnixListener::bind(socket_path(&dir.0)).unwrap();
    let hello = ServerMessage::Hello(Hello {
        version: version.to_owned(),
        handoff_format,
    });
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        write_frame(&mut stream, &hello.to_frame()).unwrap();
        while let Ok(Some(frame)) = read_frame(&mut stream) {
            if let Ok(ClientMessage::Control(Request { request, .. })) =
                ClientMessage::from_frame(&frame)
            {
                let result = result.clone();
                let reply = ServerMessage::ControlReply { request, result };
                write_frame(&mut stream, &reply.to_frame()).unwrap();
            }
        }
    });
    let answer = request(&dir.0, Launcher::current, Action::List, Target::default());
    server.join().unwrap();
    answer
}

#[test]
fn a_quick_terminal_is_taken_back_as_one() {
    assert_eq!(attach_args(12, Kind::Normal), ["--attach", "12"]);
    assert_eq!(
        attach_args(12, Kind::Quick),
        ["--quick", "--show", "--attach", "12"]
    );
}

#[test]
fn the_answer_of_the_server_is_returned() {
    let reply = Reply::Windows(Default::default());
    let answer = list_from(
        "ok",
        crate::VERSION,
        CONTROL_HANDOFF_FORMAT,
        Ok(reply.clone()),
    );
    assert_eq!(answer.unwrap(), reply);
}

/// Asks for a window in `cwd`, started by running `program`, to a server that wants
/// one opened, then answers `last` when given.
fn window_from(
    name: &str,
    program: &str,
    cwd: Option<&str>,
    last: Option<Result<Reply, ControlError>>,
) -> Result<Reply, Failure> {
    let dir = Dir::new(name);
    let listener = UnixListener::bind(socket_path(&dir.0)).unwrap();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let hello = ServerMessage::Hello(Hello {
            version: crate::VERSION.to_owned(),
            handoff_format: CONTROL_HANDOFF_FORMAT,
        });
        write_frame(&mut stream, &hello.to_frame()).unwrap();
        for _ in 0..2 {
            read_frame(&mut stream).unwrap().unwrap();
        }
        let token = uuid::Uuid::from_u128(7);
        for result in std::iter::once(Ok(Reply::Open { token })).chain(last) {
            let reply = ServerMessage::ControlReply { request: 1, result };
            write_frame(&mut stream, &reply.to_frame()).unwrap();
        }
        // Until the command leaves.
        assert!(!matches!(read_frame(&mut stream), Ok(Some(_))));
    });
    let launcher = || {
        Ok(Launcher {
            program: program.into(),
            env: Vec::new(),
        })
    };
    let action = Action::NewWindow {
        title: None,
        layout: None,
        launch: PaneLaunch {
            cwd: cwd.map(str::to_owned),
            ..PaneLaunch::default()
        },
    };
    let answer = request(&dir.0, launcher, action, Target::default());
    server.join().unwrap();
    answer
}

#[test]
fn a_new_window_is_started_then_waited_for() {
    let created = Reply::Created(Default::default());
    // The answer counts, even once the process ended.
    let opened = window_from("opened", "true", Some("/"), Some(Ok(created.clone())));
    assert_eq!(opened.unwrap(), created);

    let started = std::time::Instant::now();
    let ended = window_from("ended", "false", None, None).unwrap_err();
    assert!(
        ended.to_string().contains("ended before it opened"),
        "{ended}"
    );
    assert_eq!(ended.exit_code(), 1);
    assert!(started.elapsed() < ANSWER_TIMEOUT);

    let missing = window_from("missing", "/nonexistent/graphene", None, None).unwrap_err();
    assert!(matches!(missing, Failure::Window(_)), "{missing}");
    let folder = window_from(
        "folder",
        "/nonexistent/graphene",
        Some("/nonexistent"),
        None,
    );
    assert!(matches!(
        folder,
        Err(Failure::Refused(ControlError::NoDirectory { .. }))
    ));
}

#[test]
fn a_window_does_not_start_without_its_profile_or_its_layout() {
    let dir = Dir::new("start");
    std::fs::create_dir_all(dir.0.join("profiles")).unwrap();
    std::fs::create_dir_all(dir.0.join("layouts")).unwrap();
    std::fs::write(dir.0.join("profiles/work.toml"), "").unwrap();
    std::fs::write(dir.0.join("layouts/dev.toml"), "[[tab]]\n").unwrap();
    let start = |action| window_start(action, Some(&dir.0));

    let with_profile = |name: &str| Action::NewTab {
        title: Some("logs".into()),
        launch: PaneLaunch {
            profile: Some(name.into()),
            ..PaneLaunch::default()
        },
    };
    let tab = start(with_profile("work")).unwrap();
    assert_eq!(tab.launch.profile.as_deref(), Some("work"));
    assert_eq!((tab.title.as_deref(), tab.layout), (Some("logs"), None));
    let name = "prod".to_owned();
    assert_eq!(
        start(with_profile(&name)),
        Err(ControlError::UnknownProfile { name })
    );

    let open = |name: &str| Action::OpenLayout { name: name.into() };
    assert_eq!(start(open("dev")).unwrap().layout.as_deref(), Some("dev"));
    let name = "ops".to_owned();
    let unknown = Err(ControlError::UnknownLayout { name: name.clone() });
    assert_eq!(start(open(&name)), unknown);
    let window = Action::NewWindow {
        title: None,
        layout: Some(name),
        launch: PaneLaunch::default(),
    };
    assert_eq!(start(window), unknown);
    assert_eq!(start(Action::List), Err(ControlError::Unsupported));
}

#[test]
fn only_an_action_that_opens_a_window_starts_a_server() {
    let new_tab = || Action::NewTab {
        title: None,
        launch: Default::default(),
    };
    let new_window = Action::NewWindow {
        title: None,
        layout: None,
        launch: Default::default(),
    };
    let open_layout = || Action::OpenLayout { name: "dev".into() };
    let by_id = Target {
        window: Some(uuid::Uuid::from_u128(7)),
        ..Target::default()
    };
    for (action, target, starts) in [
        (new_window, Target::default(), true),
        (new_tab(), Target::default(), true),
        (new_tab(), by_id.clone(), false),
        (open_layout(), Target::default(), true),
        (open_layout(), by_id, false),
        (Action::Focus, Target::default(), false),
    ] {
        let dir = Dir::new("starts");
        let asked = std::cell::Cell::new(false);
        let launcher = || {
            asked.set(true);
            Err(io::ErrorKind::NotFound.into())
        };
        let error = request(&dir.0, launcher, action.clone(), target).unwrap_err();
        assert_eq!(error.exit_code(), 3, "{action:?}: {error}");
        assert_eq!(asked.get(), starts, "{action:?}");
    }
}

#[test]
fn the_text_to_send_is_utf8_of_a_bounded_length() {
    assert_eq!(read_text("é\n".as_bytes()).unwrap(), "é\n");
    let limit = "a".repeat(MAX_INPUT as usize);
    assert_eq!(read_text(limit.as_bytes()).unwrap(), limit);
    let long = read_text(format!("{limit}a").as_bytes()).unwrap_err();
    assert_eq!(long.exit_code(), 1);
    assert!(long.to_string().contains("1 MiB"));
    assert!(read_text(&b"\xff"[..]).is_err());
}

#[test]
fn each_failure_has_its_exit_code() {
    let dir = Dir::new("none");
    let none = request(&dir.0, Launcher::current, Action::List, Target::default()).unwrap_err();
    assert_eq!(none.exit_code(), 3, "{none}");
    // No server was started.
    assert!(!socket_path(&dir.0).exists());

    let refused = |name, error| {
        list_from(name, crate::VERSION, CONTROL_HANDOFF_FORMAT, Err(error))
            .unwrap_err()
            .exit_code()
    };
    assert_eq!(refused("disabled", ControlError::Disabled), 4);
    assert_eq!(refused("missing", ControlError::NotFound), 1);
}

#[test]
fn a_server_that_cannot_be_controlled_is_told() {
    let old = list_from("old", crate::VERSION, 2, Err(ControlError::Disabled)).unwrap_err();
    assert!(matches!(old, Failure::TooOld(_)), "{old}");
    assert_eq!(old.exit_code(), 1);
    let newer = list_from("new", "999.0.0", 9, Err(ControlError::Disabled)).unwrap_err();
    assert!(
        matches!(newer, Failure::Server(ConnectError::Newer(_))),
        "{newer}"
    );
    assert_eq!(newer.exit_code(), 1);
}

#[test]
fn an_older_server_is_handed_over_to_the_installed_binary_first() {
    let dir = Dir::new("upgrade");
    let listener = UnixListener::bind(socket_path(&dir.0)).unwrap();
    let hello = |version: &str, handoff_format| {
        ServerMessage::Hello(Hello {
            version: version.to_owned(),
            handoff_format,
        })
        .to_frame()
    };
    let reply = Reply::Windows(Default::default());
    let expected = reply.clone();
    let server = std::thread::spawn(move || {
        let (mut old, _) = listener.accept().unwrap();
        write_frame(&mut old, &hello("0.0.1", 1)).unwrap();
        let mut next = || {
            let frame = read_frame(&mut old).unwrap().unwrap();
            ClientMessage::from_frame(&frame).unwrap()
        };
        assert!(matches!(next(), ClientMessage::Hello(_)));
        let upgrade = next();
        drop(old);
        let (mut new, _) = listener.accept().unwrap();
        write_frame(&mut new, &hello(crate::VERSION, CONTROL_HANDOFF_FORMAT)).unwrap();
        for _ in 0..2 {
            read_frame(&mut new).unwrap().unwrap();
        }
        let reply = ServerMessage::ControlReply {
            request: 1,
            result: Ok(reply),
        };
        write_frame(&mut new, &reply.to_frame()).unwrap();
        upgrade
    });
    let answer = request(&dir.0, Launcher::current, Action::List, Target::default());
    assert_eq!(answer.unwrap(), expected);
    assert!(matches!(
        server.join().unwrap(),
        ClientMessage::Upgrade { .. }
    ));
}
