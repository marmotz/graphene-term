use std::path::PathBuf;
use std::time::Duration;

use crate::timeline::testing::*;
use crate::timeline::{Block, BlockId, PaneNotice, Phase, Status};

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

/// An integrated shell running `command`, which printed nothing yet.
fn integrated(command: &str) -> Session {
    let mut session = Session::new(100);
    session.feed(&format!("{}$ {command}\r\n{}", prompt(), start(command)));
    session
}

fn blocks(session: &Session) -> Vec<&Block> {
    session.timeline.blocks().iter().collect()
}

/// The command and status of the finished commands notified.
fn finished(session: &mut Session) -> Vec<(String, Status, Duration)> {
    session
        .timeline
        .take_notices()
        .into_iter()
        .filter_map(|notice| match notice {
            PaneNotice::CommandFinished {
                command,
                status,
                duration,
                ..
            } => Some((command, status, duration)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_start_mark_before_any_output_opens_no_nesting() {
    let mut session = integrated("ls");
    // fish moves to the next line and sends its own marks around the command.
    session.feed(&format!("\r\n{C}a\r\n{}", d(0)));
    assert_eq!(session.timeline.current().command, "ls");
    assert!(session.timeline.blocks().is_empty());
    session.feed(&format!("{}{}", end(0), d(0)));
    assert_eq!(session.timeline.blocks().len(), 1);
}

#[test]
fn a_shell_run_by_a_command_cuts_blocks_up_to_its_end() {
    let mut session = integrated("sudo -i");
    session.feed(&signal(&format!("cwd;{}", base64(b"/tmp"))));
    session.now += Duration::from_secs(5);
    session.feed(&format!("motd\r\n\r\n# ls\r\n{C}a\r\n{}", d(2)));
    session.feed(&format!("# sleep\r\n{C}b\r\n"));
    session.now += Duration::from_secs(2);
    session.feed(&format!("{}# exit\r\n", d(0)));

    let all = blocks(&session);
    assert_eq!(all.len(), 3);
    assert_eq!(all[0].command, "sudo -i");
    assert_eq!(texts(&all[0].header), ["$ sudo -i"]);
    assert_eq!(texts(&all[0].output), ["motd"]);
    assert_eq!(all[0].status, Status::Success);
    assert_eq!(all[1].command, "");
    assert_eq!(texts(&all[1].header), ["# ls"]);
    assert_eq!(texts(&all[1].output), ["a"]);
    assert_eq!(all[1].status, Status::Failure(2));
    assert_eq!(texts(&all[2].header), ["# sleep"]);
    assert_eq!(all[2].duration, Some(Duration::from_secs(2)));
    // The outer command is not over.
    assert!(
        finished(&mut session)
            .iter()
            .all(|(command, ..)| command.is_empty())
    );

    session.feed(&format!("{}{}", signal("duration;9000"), end(1)));
    assert_eq!(
        finished(&mut session),
        [(
            "sudo -i".to_owned(),
            Status::Failure(1),
            Duration::from_secs(9)
        )]
    );
    let all = blocks(&session);
    assert_eq!(all.len(), 4);
    assert_eq!(all[3].status, Status::Empty);
    assert_eq!(texts(&all[3].header), ["# exit"]);
    assert_eq!(session.timeline.current().phase, Phase::Prompt);

    // The integrated shell cuts alone again.
    session.feed(&format!("{}$ {C}x{}", prompt(), d(0)));
    assert_eq!(session.timeline.current().phase, Phase::Prompt);
    assert_eq!(session.timeline.blocks().len(), 4);
}

#[test]
fn the_end_of_the_outer_command_ends_the_running_command_of_the_nesting() {
    let mut session = integrated("bash");
    session.feed(&format!("> exit\r\n{C}exit\r\n"));
    session.now += Duration::from_secs(4);
    session.feed(&end(3));
    let all = blocks(&session);
    assert_eq!(all.len(), 2);
    assert_eq!(all[1].status, Status::Failure(3));
    // Only the outer command is notified, with its whole duration.
    assert_eq!(
        finished(&mut session),
        [(
            "bash".to_owned(),
            Status::Failure(3),
            Duration::from_secs(4)
        )]
    );
}

#[test]
fn a_nesting_with_nothing_left_on_screen_adds_no_block() {
    let mut session = integrated("bash");
    session.feed(&format!("> a\r\n{C}{}{}", d(0), end(0)));
    assert_eq!(session.timeline.blocks().len(), 2);
}

#[test]
fn the_blocks_of_a_nesting_get_the_directory_of_its_command() {
    let mut session = Session::new(100);
    session.feed(&format!(
        "{}{}$ sh\r\n{}",
        signal(&format!("cwd;{}", base64(b"/work"))),
        prompt(),
        start("sh")
    ));
    session.feed(&format!("> a\r\n{C}\r\n{}", d(0)));
    assert_eq!(
        session.timeline.current().directory,
        Some(PathBuf::from("/work"))
    );
    session.feed(&format!(
        "{}{}",
        signal(&format!("cwd;{}", base64(b"/after"))),
        end(0)
    ));
    let all = blocks(&session);
    assert_eq!(all[1].directory, Some(PathBuf::from("/work")));
    assert_eq!(all[1].end_directory, None);
    assert_eq!(all[0].end_directory, Some(PathBuf::from("/after")));
}

#[test]
fn a_wrapped_command_line_of_the_nesting_is_its_whole_header() {
    let mut session = integrated("sh");
    let long = "> echo a line longer than the grid";
    session.feed(&format!("hello\r\n{long}\r\n{C}"));
    let all = blocks(&session);
    assert_eq!(texts(&all[0].output), ["hello"]);
    let header = session.timeline.current().header.as_ref().map(texts);
    assert_eq!(header.unwrap(), [&long[..COLUMNS], &long[COLUMNS..]]);
}

#[test]
fn a_start_mark_on_the_command_line_takes_that_line() {
    let mut session = integrated("sh");
    session.feed(&format!("hello\r\n> ls{C}"));
    assert_eq!(texts(&blocks(&session)[0].output), ["hello"]);
    let header = session.timeline.current().header.as_ref().map(texts);
    assert_eq!(header.unwrap(), ["> ls"]);
}

#[test]
fn a_missed_end_is_closed_by_the_next_prompt() {
    for next in [prompt(), cancel()] {
        let mut session = integrated("sh");
        session.feed(&format!("> a\r\n{C}b\r\n{next}"));
        let all = blocks(&session);
        assert_eq!(all.len(), 2);
        assert_eq!(all[1].status, Status::Unknown);
        assert_eq!(session.timeline.current().phase, Phase::Prompt);
        session.feed(&format!("$ {C}x\r\n{}", d(0)));
        assert_eq!(session.timeline.blocks().len(), 2);
    }

    // At the prompt of the inner shell.
    let mut session = integrated("sh");
    session.feed(&format!("> a\r\n{C}{}> exit\r\n{}", d(0), prompt()));
    assert_eq!(blocks(&session)[2].status, Status::Empty);
}

#[test]
fn a_missed_end_is_closed_by_the_next_command() {
    let mut session = integrated("sh");
    session.feed(&format!("> a\r\n{C}b\r\n"));
    session.feed(&format!(
        "{}$ ls\r\n{}",
        signal("time;1700000000"),
        start("ls")
    ));
    let all = blocks(&session);
    assert_eq!(all.len(), 2);
    assert_eq!(all[1].status, Status::Unknown);
    assert_eq!(session.timeline.current().command, "ls");
    assert_eq!(session.timeline.current().phase, Phase::Running);

    // The inner shell was at its prompt: the line typed since heads the command.
    let mut session = integrated("sh");
    session.feed(&format!("> a\r\n{C}{}$ ls\r\n{}", d(0), start("ls")));
    assert_eq!(session.timeline.blocks().len(), 2);
    let header = session.timeline.current().header.as_ref().map(texts);
    assert_eq!(header.unwrap(), ["$ ls"]);
}

#[test]
fn a_connection_from_a_nesting_closes_it() {
    let mut session = integrated("sh");
    session.feed(&format!("> ssh h\r\n{C}hi\r\n{}", enter(1, "h")));
    assert_eq!(session.timeline.blocks().len(), 2);
    session.feed(&format!("$ {C}x\r\n{}", d(0)));
    assert_eq!(session.timeline.blocks().len(), 2);
    assert_eq!(session.timeline.current().phase, Phase::Prompt);
}

#[test]
fn a_connection_which_drops_ends_the_nesting_on_its_host() {
    let mut session = integrated("ssh h");
    session.feed(&format!(
        "{}{}$ sh\r\n{}",
        enter(1, "h"),
        prompt(),
        start("sh")
    ));
    session.feed(&format!("> a\r\n{C}b\r\n{}", leave(1, 255)));
    let all = blocks(&session);
    assert_eq!(all.last().unwrap().status, Status::Failure(255));
    assert_eq!(session.timeline.current().phase, Phase::Prompt);
    session.feed(&format!("$ {C}x\r\n{}", d(0)));
    assert_eq!(session.timeline.current().phase, Phase::Prompt);
}

#[test]
fn the_setting_keeps_a_nesting_from_opening() {
    let mut session = integrated("sh");
    session.timeline.set_standard_marks(false);
    session.feed(&format!("> a\r\n{C}b\r\n{}{}", d(0), end(0)));
    assert_eq!(session.timeline.blocks().len(), 1);
    assert_eq!(texts(&blocks(&session)[0].output), ["> a", "b"]);
}

#[test]
fn turning_the_marks_off_closes_the_nesting() {
    // While a command of the nesting runs, then at its prompt.
    for before in ["b\r\n".to_owned(), format!("b\r\n{}", d(0))] {
        let mut session = integrated("sh");
        session.feed(&format!("> a\r\n{C}{before}"));
        session.timeline.set_standard_marks(false);
        assert_eq!(session.timeline.current().phase, Phase::Running);
        let count = session.timeline.blocks().len();
        session.timeline.take_notices();
        session.feed(&format!("c\r\n{}", d(1)));
        session.timeline.set_standard_marks(true);
        session.feed(&format!("{C}e\r\n{}", d(1)));
        assert_eq!(session.timeline.blocks().len(), count);
        session.feed(&end(0));
        assert_eq!(session.timeline.blocks().len(), count + 1);
        assert_eq!(finished(&mut session)[0].0, "sh");
    }
}

#[test]
fn a_replay_gives_the_blocks_of_a_nesting_back() {
    let mut session = Session::new(100);
    session.timeline.set_replaying(true);
    session.feed(&format!("{}$ sh\r\n{}", prompt(), start("sh")));
    session.feed(&format!("> a\r\n{C}b\r\n{}{}", d(0), end(0)));
    let all = blocks(&session);
    assert_eq!(all.len(), 2);
    assert_eq!(all[1].duration, None);
}

#[test]
fn a_replay_cut_short_forgets_its_nesting() {
    let mut session = integrated("sh");
    session.feed(&format!("> a\r\n{C}b\r\n"));
    session
        .timeline
        .close_unfinished(&mut session.term, u64::MAX);
    session.feed(&format!("$ {C}x\r\n{}", d(0)));
    assert_eq!(session.timeline.current().phase, Phase::Prompt);
    assert_eq!(session.timeline.blocks().len(), 2);
}

fn cd(path: &str) -> String {
    format!("\x1b]7;file://localhost{path}\x07")
}

fn marked(session: &Session) -> Option<PathBuf> {
    session.timeline.marked_dir().get()
}

#[test]
fn a_shell_without_the_integration_tells_its_directory() {
    let mut session = Session::new(100);
    session.feed(&cd("/a"));
    assert_eq!(marked(&session), Some("/a".into()));
    session.feed(&format!("> cd /b\r\n{C}\r\n{}{}", cd("/b"), d(0)));
    let block = &session.timeline.blocks()[0];
    assert_eq!(block.directory, Some("/a".into()));
    assert_eq!(block.end_directory, Some("/b".into()));
    // Kept for the next block, told again or not.
    assert_eq!(session.timeline.current().directory, Some("/b".into()));
}

#[test]
fn only_the_directory_of_this_machine_is_taken() {
    let mut session = Session::new(100);
    session.feed("\x1b]7;file://elsewhere.invalid/a\x07");
    assert_eq!(marked(&session), None);
    session.feed("\x1b]7;file:///b\x07");
    assert_eq!(marked(&session), Some("/b".into()));
    let name = crate::platform::opener::hostname().expect("hostname");
    session.feed(&format!("\x1b]7;file://{name}/c\x07"));
    assert_eq!(marked(&session), Some("/c".into()));
}

#[test]
fn the_setting_ignores_and_forgets_the_marked_directory() {
    let mut session = Session::new(100);
    session.feed(&cd("/a"));
    session.timeline.set_standard_marks(false);
    assert_eq!(marked(&session), None);
    session.feed(&cd("/b"));
    assert_eq!(marked(&session), None);
}

#[test]
fn an_integrated_shell_is_not_told_its_directory() {
    let mut session = Session::new(100);
    // fish tells it before its first prompt signal.
    session.feed(&cd("/a"));
    session.feed(&prompt());
    assert_eq!(marked(&session), None);
    session.feed(&cd("/b"));
    assert_eq!(marked(&session), None);
    assert_ne!(session.timeline.current().directory, Some("/b".into()));
}

#[test]
fn the_directory_of_a_nesting_wins_over_the_outer_one_and_ends_with_it() {
    let mut session = Session::new(100);
    session.feed(&format!(
        "{}{}$ sh\r\n{}",
        signal(&format!("cwd;{}", base64(b"/outer"))),
        prompt(),
        start("sh")
    ));
    session.feed(&cd("/early"));
    assert_eq!(marked(&session), None);
    session.feed(&format!("> cd\r\n{C}\r\n{}{}", d(0), cd("/inner")));
    assert_eq!(marked(&session), Some("/inner".into()));
    assert_eq!(session.timeline.current().directory, Some("/inner".into()));
    command(&mut session, "ls", "a", 0);
    assert_eq!(session.timeline.current().directory, Some("/inner".into()));
    session.feed(&end(0));
    assert_eq!(marked(&session), None);
}

#[test]
fn a_missed_end_of_a_nesting_forgets_its_directory() {
    for missed in [prompt(), cancel(), start("ls")] {
        let mut session = integrated("sh");
        session.feed(&format!("> a\r\n{C}b\r\n{}", cd("/inner")));
        assert_eq!(marked(&session), Some("/inner".into()));
        session.feed(&missed);
        assert_eq!(marked(&session), None);
    }
}

#[test]
fn a_replay_cut_short_forgets_the_marked_directory() {
    let mut session = Session::new(100);
    session.feed(&format!("{}> a", cd("/a")));
    session
        .timeline
        .close_unfinished(&mut session.term, u64::MAX);
    assert_eq!(marked(&session), None);
}
