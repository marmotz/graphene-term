#![allow(clippy::unwrap_used)]

use std::io::{BufRead, BufReader};
use std::os::unix::net::UnixStream;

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
