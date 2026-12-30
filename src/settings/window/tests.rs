#![allow(clippy::unwrap_used)]

use std::io::{BufRead, BufReader};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

use super::*;
use crate::settings::TerminalState;
use crate::settings::trigger_editor::TriggerQuery;

fn terminal(terminals: &mut Terminals, pid: u32, focused_at: u64) -> BufReader<UnixStream> {
    let (ours, theirs) = UnixStream::pair().unwrap();
    terminals.handle(TerminalEvent::Connected(pid, ours));
    let state = TerminalState {
        visible: true,
        focused_at,
        ..TerminalState::default()
    };
    terminals.handle(TerminalEvent::State(pid, state));
    BufReader::new(theirs)
}

fn next(reader: &mut BufReader<UnixStream>) -> ToTerminal {
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    serde_json::from_str(&line).unwrap()
}

#[test]
fn a_picked_theme_goes_to_all_and_the_rest_to_the_last_focused() {
    let mut terminals = Terminals::default();
    let mut last = terminal(&mut terminals, 1, 2);
    let mut other = terminal(&mut terminals, 2, 1);
    let query = TriggerQuery {
        pattern: "err".to_owned(),
        ..TriggerQuery::default()
    };
    let requests = Requests {
        save_layout: Some("work".to_owned()),
        help: HelpRequest {
            changelog: true,
            ..HelpRequest::default()
        },
        trigger_query: Some(query.clone()),
        theme_picked: true,
        ..Requests::default()
    };

    forward(&mut terminals, requests);

    let name = "work".to_owned();
    assert_eq!(next(&mut last), ToTerminal::SaveLayout { name });
    assert!(matches!(next(&mut last), ToTerminal::OpenHelp(help) if help.changelog));
    assert_eq!(next(&mut last), ToTerminal::PreviewTriggers { query });
    assert_eq!(next(&mut last), ToTerminal::ThemePicked);
    assert_eq!(next(&mut other), ToTerminal::ThemePicked);
}

/// A short folder of its own: the path of a socket is limited.
fn runtime_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gw-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_running_settings_window_takes_the_request() {
    let dir = runtime_dir("running");
    let listener = control::bind(&dir).unwrap();
    let request = OpenRequest::new_trigger("error".to_owned());

    open_in(&dir, &request, |args| panic!("started with {args:?}")).unwrap();

    let (stream, _) = listener.accept().unwrap();
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).unwrap();
    assert_eq!(OpenRequest::parse(&line), Some(request));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn without_a_settings_window_one_is_started_with_the_request() {
    let dir = runtime_dir("absent");
    // A socket left by a process which died is as none.
    drop(control::bind(&dir).unwrap());
    let request = OpenRequest::new_trigger("two\nlines".to_owned());
    let mut started = Vec::new();

    open_in(&dir, &request, |args| {
        started = args.to_vec();
        Ok(())
    })
    .unwrap();

    assert_eq!(started.len(), 2);
    assert_eq!(started[0], "--settings");
    assert_eq!(
        started[1].to_str().and_then(OpenRequest::parse),
        Some(request)
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_window_which_cannot_start_is_reported() {
    let dir = runtime_dir("failing");

    let opened = open_in(&dir, &OpenRequest::default(), |_| {
        Err(io::Error::other("no binary"))
    });

    assert!(opened.is_err());
    std::fs::remove_dir_all(dir).unwrap();
}
