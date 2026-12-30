#![allow(clippy::unwrap_used)]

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
    assert!(matches!(event, TerminalEvent::State(7, told) if told == state(true)));
    terminals.handle(event);

    terminals.broadcast(&ToTerminal::ThemePicked);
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
