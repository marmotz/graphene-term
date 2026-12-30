#![allow(clippy::unwrap_used)]

use std::io::Read;
use std::os::unix::net::UnixListener;
use std::sync::mpsc;

use super::*;
use crate::settings::link::listener::{Incoming, TerminalListener};

const WAIT: Duration = Duration::from_secs(10);

/// A short folder of its own: the path of a socket is limited.
fn runtime_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gt-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn state(visible: bool) -> TerminalState {
    TerminalState {
        visible,
        focused_at: 0,
        ..TerminalState::default()
    }
}

fn connected(terminals: &mut Terminals, pid: u32) -> UnixStream {
    let (ours, theirs) = UnixStream::pair().unwrap();
    terminals.handle(TerminalEvent::Connected(pid, ours));
    theirs
}

#[test]
fn the_settings_opened_without_a_terminal_stay() {
    let mut terminals = Terminals::default();
    assert!(!terminals.none_visible_left());

    // A hidden quick terminal alone does not count.
    let _quick = connected(&mut terminals, 1);
    terminals.handle(TerminalEvent::State(1, state(false)));

    assert!(!terminals.none_visible_left());
}

#[test]
fn the_settings_close_with_the_last_visible_terminal() {
    let mut terminals = Terminals::default();
    let _quick = connected(&mut terminals, 1);
    terminals.handle(TerminalEvent::State(1, state(false)));
    let _window = connected(&mut terminals, 2);
    terminals.handle(TerminalEvent::State(2, state(true)));
    let _other = connected(&mut terminals, 3);

    terminals.handle(TerminalEvent::Disconnected(2));
    // The other one has not said yet where it stands.
    assert!(!terminals.none_visible_left());
    terminals.handle(TerminalEvent::State(3, state(true)));
    assert!(!terminals.none_visible_left());
    terminals.handle(TerminalEvent::Disconnected(3));

    assert!(terminals.none_visible_left());
}

#[test]
fn a_quick_terminal_which_hides_closes_them() {
    let mut terminals = Terminals::default();
    let _quick = connected(&mut terminals, 1);
    terminals.handle(TerminalEvent::State(1, state(true)));
    assert!(!terminals.none_visible_left());

    terminals.handle(TerminalEvent::State(1, state(false)));

    assert!(terminals.none_visible_left());
}

#[test]
fn terminals_opening_later_are_found_and_their_loss_told() {
    let runtime = runtime_dir("found");
    let (sender, events) = mpsc::channel();
    watch(&runtime, move |event| sender.send(event).is_ok()).unwrap();
    let (incoming, received) = mpsc::channel();
    let listener = TerminalListener::bind(&runtime, 7, move |message| {
        incoming.send(message).unwrap();
    })
    .unwrap();
    listener.publish(state(true));
    let mut terminals = Terminals::default();

    let event = events.recv_timeout(WAIT).unwrap();
    assert!(matches!(event, TerminalEvent::Connected(7, _)));
    terminals.handle(event);
    let event = events.recv_timeout(WAIT).unwrap();
    assert!(matches!(event, TerminalEvent::State(7, ref told) if *told == state(true)));
    terminals.handle(event);

    terminals.broadcast(&ToTerminal::ThemePicked);
    assert_eq!(received.recv_timeout(WAIT).unwrap(), Incoming::Connected);
    assert_eq!(
        received.recv_timeout(WAIT).unwrap(),
        Incoming::Message(ToTerminal::ThemePicked)
    );
    std::fs::remove_dir_all(runtime).unwrap();
}

#[test]
fn the_end_of_a_terminal_is_told() {
    let runtime = runtime_dir("end");
    let dir = protocol::windows_dir(&runtime);
    std::fs::create_dir_all(&dir).unwrap();
    let listener = UnixListener::bind(protocol::socket_path(&dir, 8)).unwrap();
    let (sender, events) = mpsc::channel();
    watch(&runtime, move |event| sender.send(event).is_ok()).unwrap();

    let (stream, _) = listener.accept().unwrap();
    assert!(matches!(
        events.recv_timeout(WAIT).unwrap(),
        TerminalEvent::Connected(8, _)
    ));
    std::fs::remove_file(protocol::socket_path(&dir, 8)).unwrap();
    stream.shutdown(std::net::Shutdown::Both).unwrap();

    assert!(matches!(
        events.recv_timeout(WAIT).unwrap(),
        TerminalEvent::Disconnected(8)
    ));
    std::fs::remove_dir_all(runtime).unwrap();
}

#[test]
fn the_files_of_a_dead_terminal_are_removed() {
    let runtime = runtime_dir("stale");
    let dir = protocol::windows_dir(&runtime);
    std::fs::create_dir_all(&dir).unwrap();
    // A socket nobody listens on any more, and its free lock.
    drop(UnixListener::bind(protocol::socket_path(&dir, 9)).unwrap());
    std::fs::write(protocol::lock_path(&dir, 9), "").unwrap();

    assert!(scan(&dir, &Known::default(), &|_| true));

    assert!(!protocol::socket_path(&dir, 9).exists());
    assert!(!protocol::lock_path(&dir, 9).exists());
    std::fs::remove_dir_all(runtime).unwrap();
}

fn focused(focused_at: u64, dir: &str) -> TerminalState {
    TerminalState {
        visible: true,
        focused_at,
        pane_dirs: vec![PathBuf::from(dir)],
        active_dir: Some(PathBuf::from(dir)),
    }
}

/// What was sent to `stream` since the last call.
fn sent(stream: &UnixStream) -> Vec<ToTerminal> {
    stream.set_nonblocking(true).unwrap();
    let mut bytes = Vec::new();
    let mut reader = stream;
    // Ends with `WouldBlock` once everything is read.
    assert!(reader.read_to_end(&mut bytes).is_err());
    String::from_utf8(bytes)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn query() -> TriggerQuery {
    TriggerQuery {
        pattern: "err".to_owned(),
        ..TriggerQuery::default()
    }
}

#[test]
fn the_requests_go_to_the_last_focused_terminal() {
    let mut terminals = Terminals::default();
    let first = connected(&mut terminals, 1);
    terminals.handle(TerminalEvent::State(1, focused(20, "/first")));
    let second = connected(&mut terminals, 2);
    terminals.handle(TerminalEvent::State(2, focused(10, "/second")));
    let message = ToTerminal::SaveLayout {
        name: "work".to_owned(),
    };

    terminals.send(&message);

    assert_eq!(sent(&first), [message]);
    assert_eq!(sent(&second), []);
    let dir = PathBuf::from("/first");
    assert_eq!(terminals.dirs(), Some((vec![dir.clone()], Some(dir))));
}

#[test]
fn the_preview_and_the_focus_follow_the_last_focused_terminal() {
    let mut terminals = Terminals::default();
    // Asked before any terminal is there.
    terminals.settings_focus(true);
    terminals.preview_triggers(query());
    let first = connected(&mut terminals, 1);
    assert_eq!(sent(&first), []);

    terminals.handle(TerminalEvent::State(1, focused(10, "/first")));
    let asked = ToTerminal::PreviewTriggers { query: query() };
    let gained = ToTerminal::SettingsFocus { focused: true };
    let lost = ToTerminal::SettingsFocus { focused: false };
    assert_eq!(sent(&first), [asked.clone(), gained.clone()]);
    assert!(terminals.answers(1));
    // Sent once while the target stays.
    terminals.handle(TerminalEvent::State(1, focused(11, "/first")));
    assert_eq!(sent(&first), []);

    let second = connected(&mut terminals, 2);
    terminals.handle(TerminalEvent::State(2, focused(20, "/second")));
    assert_eq!(sent(&first), std::slice::from_ref(&lost));
    assert_eq!(sent(&second), [asked.clone(), gained]);
    assert!(terminals.answers(2) && !terminals.answers(1));

    terminals.settings_focus(false);
    assert_eq!(sent(&second), [lost]);

    terminals.handle(TerminalEvent::Disconnected(2));
    assert_eq!(sent(&first), [asked]);
}
