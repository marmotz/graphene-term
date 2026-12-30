use std::path::PathBuf;
use std::time::{Duration, UNIX_EPOCH};

use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::Term;
use alacritty_terminal::term::cell::Flags;

use super::*;
use crate::state::history::writer::Captured;
use crate::timeline::block_actions::{self, Direction, Part};
use crate::timeline::pane_text;
use crate::timeline::testing::{COLUMNS, Session, TOKEN, texts};
use crate::timeline::view::{self, RowSource};

const SEPARATOR: &str = "-- before --";

fn record(command: &str, output: &str, exit_code: Option<i32>) -> Record {
    Record {
        fingerprint: fingerprint(command),
        date: UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        duration: Some(Duration::from_millis(40)),
        exit_code,
        interrupted: exit_code.is_none(),
        command: command.to_owned(),
        directory: Some(PathBuf::from("/tmp")),
        host: None,
        header: format!("$ {command}"),
        output: output.to_owned(),
        text: output.to_owned(),
    }
}

fn fingerprint(command: &str) -> Fingerprint {
    let mut bytes = [0; 32];
    bytes[..command.len()].copy_from_slice(command.as_bytes());
    Fingerprint(bytes)
}

/// A reopened pane whose closed one ran `commands`.
fn reopened(commands: &[&str]) -> Session {
    let mut session = Session::new(100);
    let fingerprints: Vec<_> = commands.iter().map(|name| fingerprint(name)).collect();
    session.timeline.reopen(&fingerprints);
    session
}

fn restore(session: &mut Session, records: &[Record]) {
    session.timeline.restore(records, SEPARATOR, COLUMNS);
}

/// The first header line of each finished block.
fn headers(session: &Session) -> Vec<String> {
    let blocks = session.timeline.blocks().iter();
    blocks.map(|block| line(&block.header)).collect()
}

fn line<L>(term: &Term<L>) -> String {
    texts(term).remove(0)
}

fn ids(session: &Session) -> Vec<BlockId> {
    let blocks = session.timeline.blocks().iter();
    blocks
        .map(|block| block.id)
        .chain([session.timeline.current().id])
        .collect()
}

fn assert_increasing(session: &Session) {
    let ids = ids(session);
    assert!(ids.windows(2).all(|pair| pair[0] < pair[1]), "{ids:?}");
}

#[test]
fn restored_blocks_come_before_those_of_the_new_shell_in_order() {
    let mut session = reopened(&["false", "make"]);
    // The shell ran before the history answered.
    session.command("new", &["output"], 0);

    restore(
        &mut session,
        &[
            record("false", "\x1b[31mnope\x1b[0m", Some(1)),
            record("make", "working", None),
        ],
    );
    session.command("next", &[], 0);

    assert_eq!(
        headers(&session),
        ["$ false", "$ make", SEPARATOR, "$ new", "$ next"]
    );
    assert_increasing(&session);
    let blocks = session.timeline.blocks();
    assert_eq!(blocks[0].kind, BlockKind::Restored);
    assert_eq!(blocks[0].status, Status::Failure(1));
    assert_eq!(blocks[0].command, "false");
    assert_eq!(blocks[0].directory, Some(PathBuf::from("/tmp")));
    assert_eq!(blocks[0].duration, Some(Duration::from_millis(40)));
    assert_eq!(line(&blocks[0].output), "nope");
    assert_eq!(blocks[1].status, Status::Unknown);
    assert!(!blocks[0].interrupted);
    assert!(blocks[1].interrupted);
    assert_eq!(blocks[2].kind, BlockKind::Note);
    assert_eq!(blocks[2].status, Status::Empty);
    let id = blocks[0].id;
    assert_eq!(
        block_actions::text(&session.timeline, id, Part::Output).as_deref(),
        Some("nope")
    );
}

#[test]
fn blocks_the_history_does_not_give_back_are_left_out() {
    let mut session = reopened(&["a", "excluded", "erased", "b"]);

    restore(
        &mut session,
        &[record("a", "1", Some(0)), record("b", "2", Some(0))],
    );

    assert_eq!(headers(&session), ["$ a", "$ b", SEPARATOR]);
    assert_increasing(&session);
}

#[test]
fn nothing_read_back_adds_no_separator() {
    let mut session = reopened(&["ls"]);

    restore(&mut session, &[]);

    assert!(session.timeline.blocks().is_empty());
}

#[test]
fn the_hint_stands_alone_before_the_new_blocks() {
    let mut session = reopened(&[]);
    session.command("ls", &[], 0);

    session.timeline.restore_hint("turn it on", COLUMNS);

    assert_eq!(headers(&session), ["turn it on", "$ ls"]);
    assert_increasing(&session);
    assert_eq!(session.timeline.blocks()[0].kind, BlockKind::Note);
}

#[test]
fn only_the_newest_blocks_the_scrollback_has_room_for_are_restored() {
    let mut session = Session::new(6);
    session
        .timeline
        .reopen(&[fingerprint("a"), fingerprint("b"), fingerprint("c")]);

    restore(
        &mut session,
        &[
            record("a", "1", Some(0)),
            record("b", "2", Some(0)),
            record("c", "3", Some(0)),
        ],
    );

    assert_eq!(headers(&session), ["$ b", "$ c", SEPARATOR]);
}

#[test]
fn the_fingerprints_stay_with_the_reopened_pane() {
    let mut session = reopened(&["a", "b"]);
    let (sink, history) = Captured::sink(true);
    session.timeline.set_token(TOKEN);
    session.timeline.set_history(sink);

    session.command("c", &[], 0);

    let sent = history.blocks()[0].fingerprint();
    assert_eq!(
        session.timeline.fingerprints().collect::<Vec<_>>(),
        [fingerprint("a"), fingerprint("b"), sent]
    );
}

#[test]
fn a_window_taking_the_pane_back_reads_only_the_restored_blocks_again() {
    let mut first = reopened(&["a"]);
    let (sink, history) = Captured::sink(true);
    first.timeline.set_token(TOKEN);
    first.timeline.set_history(sink);
    first.command("live", &[], 0);
    let saved = first.timeline.saved_restored().to_vec();
    assert_eq!(saved, [fingerprint("a")]);
    assert_eq!(history.blocks().len(), 1);

    // The new window replays the journal, then the history answers.
    let mut second = Session::new(100);
    second.timeline.reopen(&saved);
    second.timeline.set_replaying(true);
    second.command("live", &[], 0);
    second.command("detached", &[], 0);
    second.timeline.set_replaying(false);
    restore(&mut second, &[record("a", "1", Some(0))]);

    assert_eq!(headers(&second), ["$ a", SEPARATOR, "$ live", "$ detached"]);
    assert_increasing(&second);
    // It can be taken back once more.
    assert_eq!(second.timeline.saved_restored(), saved);
}

#[test]
fn a_replay_still_running_drops_the_restored_blocks_first() {
    let mut session = reopened(&["a"]);
    session.timeline.set_scrollback(8);
    session.timeline.set_replaying(true);
    restore(&mut session, &[record("a", "1", Some(0))]);
    for name in ["b", "c", "d", "e"] {
        session.command(name, &["out"], 0);
    }
    session.timeline.set_replaying(false);

    assert_eq!(headers(&session).last().map(String::as_str), Some("$ e"));
    assert!(!headers(&session).contains(&"$ a".to_owned()));
    assert_increasing(&session);
}

#[test]
fn the_restored_fingerprints_saved_are_the_newest_the_pane_keeps() {
    let mut session = Session::new(100);
    let mut fingerprints = vec![fingerprint("old")];
    fingerprints.resize(FINGERPRINTS_MAX + 1, fingerprint("a"));

    session.timeline.reopen(&fingerprints);

    assert_eq!(session.timeline.saved_restored(), &fingerprints[1..]);
}

#[test]
fn restored_blocks_have_no_place_in_the_output_of_the_pane() {
    let mut session = reopened(&["a"]);
    restore(&mut session, &[record("a", "1", Some(0))]);
    let restored = session.timeline.blocks()[0].id;
    session.timeline.toggle_fold(restored);
    session.timeline.add_bookmark(restored);

    assert!(session.timeline.folded_offsets().is_empty());
    assert!(session.timeline.saved_bookmarks().is_empty());
    assert_eq!(session.timeline.take_keep(), Some(Vec::new()));
    session.timeline.toggle_fold(restored);
    session.timeline.fold_opened(&[0]);
    assert!(!session.timeline.is_folded(restored));
}

#[test]
fn dropping_restored_blocks_trims_nothing_of_the_output() {
    let mut session = reopened(&["a"]);
    restore(&mut session, &[record("a", "1", Some(0))]);

    session.timeline.set_scrollback(0);

    assert!(session.timeline.blocks().is_empty());
    assert_eq!(session.timeline.take_trim(), None);
}

#[test]
fn the_separator_is_no_command_of_the_user() {
    let mut session = reopened(&["a"]);
    restore(&mut session, &[record("a", "1", Some(0))]);
    let timeline = &session.timeline;
    let separator = timeline.blocks()[1].id;

    assert_eq!(
        block_actions::text(timeline, separator, Part::Command),
        None
    );
    let targets = block_actions::targets(timeline, &Default::default());
    assert_eq!(targets, [timeline.blocks()[0].id]);
    assert_eq!(pane_text::block_count(timeline), 1);
    let last = pane_text::block(timeline, 1).unwrap();
    assert_eq!(last.command, "a");
    // It is still a block to walk through.
    let next = block_actions::neighbour(timeline, Some(timeline.blocks()[0].id), Direction::Next);
    assert_eq!(next, Some(separator));
}

#[test]
fn the_view_draws_the_restored_output_then_the_discreet_separator() {
    let mut session = reopened(&["a"]);
    restore(&mut session, &[record("a", "1", Some(0))]);
    let timeline = &session.timeline;
    let ids: Vec<BlockId> = timeline.blocks().iter().map(|block| block.id).collect();

    let drawn: Vec<RowSource> = view::rows(timeline, &session.term, 20)
        .iter()
        .map(|row| row.source)
        .collect();

    assert_eq!(
        drawn,
        [
            RowSource::Header(ids[0]),
            RowSource::Output(ids[0]),
            RowSource::Header(ids[1]),
            RowSource::Live,
        ]
    );
    let note = &timeline.blocks()[1].header;
    assert!(note.grid()[Line(0)][Column(0)].flags.contains(Flags::DIM));
}
