use std::time::Duration;

use crate::timeline::testing::*;
use crate::timeline::{BlockId, PaneNotice, Phase, Status};

const C: &str = "\x1b]133;C\x07";

fn d(status: i32) -> String {
    format!("\x1b]133;D;{status}\x07")
}

/// A command as a shell without the integration shows it: prompt, typed line, output.
fn command(session: &mut Session, name: &str, output: &str, status: i32) {
    session.feed(&format!("> {name}\r\n{C}{output}\r\n{}", d(status)));
}

#[test]
fn marks_cut_blocks_with_no_command_and_their_status_and_duration() {
    let mut session = Session::new(100);
    session.feed(&format!("> ls\r\n{C}a\r\n"));
    assert_eq!(session.timeline.current().phase, Phase::Running);
    session.now += Duration::from_secs(3);
    session.feed(&d(0));
    command(&mut session, "false", "b", 1);
    session.feed(&format!("> x\r\n{C}\x1b]133;D\x07"));

    let blocks = session.timeline.blocks();
    assert_eq!(blocks.len(), 3);
    assert_eq!(blocks[0].command, "");
    assert_eq!(texts(&blocks[0].header), ["> ls"]);
    assert_eq!(texts(&blocks[0].output), ["a"]);
    assert_eq!(blocks[0].status, Status::Success);
    assert_eq!(blocks[0].duration, Some(Duration::from_secs(3)));
    assert!(blocks[0].started_at.is_some());
    assert_eq!(blocks[1].status, Status::Failure(1));
    assert_eq!(blocks[2].status, Status::Unknown);
    assert_eq!(session.timeline.current().phase, Phase::Prompt);
    assert!(!session.timeline.current().editing);
    assert!(!session.timeline.current().runnable);
}

#[test]
fn an_end_of_a_marked_command_queues_its_notice() {
    let mut session = Session::new(100);
    command(&mut session, "ls", "a", 2);
    assert!(matches!(
        session.timeline.take_notices()[..],
        [PaneNotice::CommandFinished {
            status: Status::Failure(2),
            ..
        }]
    ));
}

#[test]
fn a_start_while_running_and_an_end_at_the_prompt_are_ignored() {
    let mut session = Session::new(100);
    session.feed(&d(0));
    assert!(session.timeline.blocks().is_empty());
    session.feed(&format!("> a\r\n{C}one\r\n{C}two\r\n{}{}", d(0), d(0)));
    let blocks = session.timeline.blocks();
    assert_eq!(blocks.len(), 1);
    assert_eq!(texts(&blocks[0].output), ["one", "two"]);
}

#[test]
fn marks_on_the_alternate_screen_are_dropped() {
    let mut session = Session::new(100);
    session.feed(&format!("> vim\r\n\x1b[?1049h{C}\x1b[?1049l"));
    assert_eq!(session.timeline.current().phase, Phase::Prompt);
    session.feed(C);
    session.feed(&format!("\x1b[?1049h{}\x1b[?1049l", d(0)));
    assert_eq!(session.timeline.current().phase, Phase::Running);
    assert!(session.timeline.blocks().is_empty());
}

#[test]
fn marks_are_ignored_once_the_integration_sent_a_signal() {
    let mut session = Session::new(100);
    session.feed(&format!("{}$ ls\r\n{}", prompt(), start("ls")));
    // The marks of the shell or of its prompt theme, in the integrated shell.
    session.feed(&format!("{C}a\r\n{}", d(1)));
    assert_eq!(session.timeline.current().phase, Phase::Running);
    session.feed(&format!("{}{}$ {C}", end(0), d(1)));
    assert_eq!(session.timeline.current().phase, Phase::Prompt);
    let blocks = session.timeline.blocks();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].command, "ls");
    assert_eq!(blocks[0].status, Status::Success);
}

#[test]
fn a_forged_signal_does_not_turn_the_marks_off() {
    let mut session = Session::new(100);
    session.feed(&signal_from(TOKEN_A, "prompt"));
    command(&mut session, "ls", "a", 0);
    assert_eq!(session.timeline.blocks().len(), 1);
}

#[test]
fn the_setting_turns_the_marks_off_and_on() {
    let mut session = Session::new(100);
    session.timeline.set_standard_marks(false);
    command(&mut session, "ls", "a", 0);
    assert!(session.timeline.blocks().is_empty());
    assert_eq!(session.timeline.current().phase, Phase::Prompt);

    session.timeline.set_standard_marks(true);
    command(&mut session, "ls", "b", 0);
    assert_eq!(session.timeline.blocks().len(), 1);
}

#[test]
fn a_block_open_when_the_marks_are_turned_off_still_ends() {
    let mut session = Session::new(100);
    session.feed(&format!("> a\r\n{C}one\r\n"));
    session.timeline.set_standard_marks(false);
    session.feed(&d(0));
    assert_eq!(session.timeline.blocks().len(), 1);
    assert_eq!(session.timeline.current().phase, Phase::Prompt);
}

#[test]
fn a_replay_gives_the_blocks_back_without_timing_them() {
    let mut session = Session::new(100);
    session.timeline.set_replaying(true);
    command(&mut session, "ls", "a", 0);
    let blocks = session.timeline.blocks();
    assert_eq!(blocks[0].id, BlockId(0));
    assert_eq!(blocks[0].duration, None);
    assert_eq!(blocks[0].started_at, None);
}
