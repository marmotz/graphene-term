#![allow(clippy::unwrap_used)]

use std::io::{BufRead, BufReader};
use std::sync::mpsc;
use std::time::Duration;

use super::*;

const WAIT: Duration = Duration::from_secs(10);

/// A short folder of its own: the path of a socket is limited.
fn runtime_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gl-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn visible(visible: bool) -> TerminalState {
    TerminalState {
        visible,
        focused_at: 5,
        ..TerminalState::default()
    }
}

fn next_state(reader: &mut BufReader<UnixStream>) -> ToSettings {
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    serde_json::from_str(&line).unwrap()
}

#[test]
fn a_connection_gets_the_state_and_hands_its_messages() {
    let runtime = runtime_dir("talk");
    let (sender, incoming) = mpsc::channel();
    let listener = TerminalListener::bind(&runtime, 1, move |message| {
        sender.send(message).unwrap();
    })
    .unwrap();
    assert!(!listener.connected());
    listener.publish(visible(true));
    let socket = protocol::socket_path(&protocol::windows_dir(&runtime), 1);

    let stream = UnixStream::connect(socket).unwrap();
    stream.set_read_timeout(Some(WAIT)).unwrap();
    let mut reader = BufReader::new(stream.try_clone().unwrap());

    assert_eq!(next_state(&mut reader), ToSettings::State(visible(true)));
    // Sent once per change.
    listener.publish(visible(true));
    listener.publish(visible(false));
    assert_eq!(next_state(&mut reader), ToSettings::State(visible(false)));

    assert_eq!(incoming.recv_timeout(WAIT).unwrap(), Incoming::Connected);
    assert!(listener.connected());
    listener.send(&ToSettings::LayoutsSaved);
    assert_eq!(next_state(&mut reader), ToSettings::LayoutsSaved);

    protocol::write(&stream, &ToTerminal::ThemePicked).unwrap();
    assert_eq!(
        incoming.recv_timeout(WAIT).unwrap(),
        Incoming::Message(ToTerminal::ThemePicked)
    );
    // Shut down and closed, as when the settings end: macOS has missed a shutdown alone.
    stream.shutdown(std::net::Shutdown::Both).unwrap();
    drop(reader);
    drop(stream);
    assert_eq!(incoming.recv_timeout(WAIT).unwrap(), Incoming::Closed);
    std::fs::remove_dir_all(runtime).unwrap();
}

#[test]
fn its_files_go_with_the_listener() {
    let runtime = runtime_dir("files");
    let dir = protocol::windows_dir(&runtime);
    let listener = TerminalListener::bind(&runtime, 2, |_| {}).unwrap();
    assert!(protocol::socket_path(&dir, 2).exists());
    assert!(TerminalListener::bind(&runtime, 2, |_| {}).is_err());

    drop(listener);

    assert!(!protocol::socket_path(&dir, 2).exists());
    assert!(!protocol::lock_path(&dir, 2).exists());
    std::fs::remove_dir_all(runtime).unwrap();
}
