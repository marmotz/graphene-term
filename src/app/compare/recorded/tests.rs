use std::sync::mpsc;
use std::time::{Duration, UNIX_EPOCH};

use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::{Color, NamedColor};

use super::*;
use crate::state::history::{Fingerprint, Record};
use crate::timeline::Status;
use crate::timeline::export::Span;
use crate::timeline::testing::Session as Shell;

const PANE: PaneId = PaneId(1);

fn github_token() -> String {
    format!("ghp_{}", "a1B2".repeat(9))
}

/// The record of `command` which printed `output`, as the reader replays it.
fn preview(command: &str, output: &[&str]) -> Box<Preview> {
    let record = Record {
        fingerprint: Fingerprint([7; 32]),
        date: UNIX_EPOCH + Duration::from_secs(100),
        duration: Some(Duration::from_secs(3)),
        exit_code: Some(2),
        interrupted: false,
        command: command.to_owned(),
        directory: Some("/srv/app".into()),
        host: Some("me@box".to_owned()),
        header: String::new(),
        output: String::new(),
        text: String::new(),
    };
    let line = |text: &&str| {
        vec![Span {
            text: (*text).to_owned(),
            fg: Color::Named(NamedColor::Foreground),
            bg: Color::Named(NamedColor::Background),
            flags: Flags::empty(),
        }]
    };
    Box::new(Preview {
        record,
        header: Vec::new(),
        output: output.iter().map(line).collect(),
    })
}

fn live(command: &str, lines: &[&str]) -> Side {
    Side {
        source: Source::Block {
            pane: PANE,
            block: BlockId(1),
        },
        command: Some(command.to_owned()),
        lines: lines.iter().map(|&line| line.to_owned()).collect(),
        status: Status::Success,
        directory: None,
        host: None,
        started_at: None,
        duration: None,
    }
}

#[test]
fn a_record_gives_a_side_with_all_the_history_keeps() {
    let side = Side::recorded(&preview("make", &["one", "two"]));

    assert_eq!(side.source, Source::History(Fingerprint([7; 32])));
    assert_eq!(side.command.as_deref(), Some("make"));
    assert_eq!(side.lines, ["one", "two"]);
    assert_eq!(side.status, Status::Failure(2));
    assert_eq!(side.host.as_deref(), Some("me@box"));
    assert_eq!(side.started_at, Some(UNIX_EPOCH + Duration::from_secs(100)));
    assert_eq!(side.duration, Some(Duration::from_secs(3)));
}

#[test]
fn facing_the_history_the_live_side_is_masked_as_it_was_recorded() {
    let token = github_token();
    let command = format!("deploy {token}");
    let line = format!("using {token}");
    let recorded = Side::recorded(&preview("deploy [secret 1]", &["using [secret 1]"]));
    let mut sides = [recorded, live(&command, &[&line, ""])];

    hide_secrets(&mut sides);

    assert_eq!(sides[1].command, sides[0].command);
    assert_eq!(sides[1].lines, sides[0].lines);
}

#[test]
fn two_live_sides_keep_their_secrets() {
    let token = github_token();
    let mut sides = [live(&token, &[&token]), live("ls", &[])];

    hide_secrets(&mut sides);

    assert_eq!(sides[0].command.as_deref(), Some(token.as_str()));
    assert_eq!(sides[0].lines, [token]);
}

#[test]
fn a_comparison_with_the_history_hides_the_secrets() {
    let token = github_token();
    let mut compares = Compares::default();

    let job = compares
        .open(
            [
                Side::recorded(&preview("cat", &["[secret 1]"])),
                live("cat", &[&token]),
            ],
            None,
        )
        .expect("a new tab");

    assert_eq!(job.old, job.new);
    assert!(compares.tabs()[0].has_recorded_side());
}

/// A shell which ran `make` with the token, then a command left running.
fn shell() -> (Shell, BlockId) {
    let mut shell = Shell::new(100);
    let command = format!("make {}", github_token());
    shell.command(&command, &["done"], 0);
    let id = shell.timeline.blocks().back().expect("a block").id;
    (shell, id)
}

#[test]
fn a_search_asks_for_the_masked_command_before_the_block_started() {
    let (shell, id) = shell();

    let recall = recall(&shell.timeline, PANE, id).expect("a finished command");

    let started = shell.timeline.block(id).and_then(|block| block.started_at);
    match recall.request {
        Request::Previous {
            command, before, ..
        } => {
            assert_eq!(command, "make [secret 1]");
            assert_eq!(Some(before), started);
        }
        other => panic!("not a search: {other:?}"),
    }
    assert_eq!(recall.side.lines, ["done"]);
}

#[test]
fn only_a_finished_command_can_be_searched_for() {
    let (shell, _) = shell();
    let running = shell.timeline.current().id;

    assert!(recallable(&shell.timeline, running).is_none());
    assert!(recall(&shell.timeline, PANE, running).is_none());
}

#[test]
fn the_answer_of_a_search_comes_with_the_block_searched_for() {
    let mut compares = Compares::default();
    assert!(compares.found().is_none());
    let (replies, received) = mpsc::channel();
    compares.search(live("make", &[]), received);

    assert!(compares.found().is_none(), "nothing answered yet");
    replies.send(Reply::Previous(Ok(None))).unwrap();

    let (side, previous) = compares.found().expect("the answer");
    assert_eq!(side.command.as_deref(), Some("make"));
    assert_eq!(previous, Ok(None));
    assert!(compares.found().is_none(), "taken once");
}

#[test]
fn a_search_whose_thread_ended_is_dropped() {
    let mut compares = Compares::default();
    let (replies, received) = mpsc::channel();
    compares.search(live("make", &[]), received);
    drop(replies);

    assert!(compares.found().is_none());
    assert!(compares.lookup.is_none());
}

#[test]
fn the_mark_of_a_record_keeps_its_copy_until_it_is_erased() {
    let fingerprint = Fingerprint([7; 32]);
    let mut compares = Compares::default();
    compares.mark_recorded(Side::recorded(&preview("make", &[])));

    assert_eq!(compares.marked(), Some(Source::History(fingerprint)));
    assert!(compares.recorded(fingerprint).is_some());
    compares.forget_recorded(Some(Fingerprint([8; 32])));
    assert!(compares.marked().is_some());

    compares.forget_recorded(Some(fingerprint));

    assert_eq!(compares.marked(), None);
    assert!(compares.recorded(fingerprint).is_none());
}

#[test]
fn another_mark_replaces_the_one_of_a_record_which_erasures_then_leave() {
    let mut compares = Compares::default();
    compares.mark_recorded(Side::recorded(&preview("make", &[])));
    let block = live("ls", &[]).source;

    compares.mark(block);
    compares.forget_recorded(None);

    assert_eq!(compares.marked(), Some(block));
    assert!(compares.recorded(Fingerprint([7; 32])).is_none());
}
