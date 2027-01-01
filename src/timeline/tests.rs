use super::testing::*;
use super::*;
use crate::state::history::Fingerprint;
use crate::state::history::writer::Captured;
use crate::terminal::progress::ProgressState;
use crate::timeline::private::PrivateSpan;
use alacritty_terminal::vte::ansi::NamedColor;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn content_rows_ends_at_the_last_text_or_the_cursor_past_column_zero() {
    let mut session = Session::new(100);
    assert_eq!(content_rows(session.term.grid()), 0);
    session.feed("a\r\n\r\n");
    assert_eq!(content_rows(session.term.grid()), 1);
    session.feed("b");
    assert_eq!(content_rows(session.term.grid()), 3);
}

#[test]
fn detach_keeps_content_rows_with_history_and_resets_the_live_grid() {
    let mut session = Session::new(100);
    session.feed("1\r\n2\r\n3\r\n4\r\n5\r\n6\r\n7\r\n");
    assert_eq!(session.term.grid().history_size(), 3);

    let frozen = detach(&mut session.term, 100);

    assert_eq!(texts(&frozen), ["1", "2", "3", "4", "5", "6", "7"]);
    assert_eq!(frozen.grid().history_size(), 0);
    assert_eq!(frozen.columns(), COLUMNS);
    assert_eq!(session.live(), ["", "", "", "", ""]);
    assert_eq!(
        session.term.grid().cursor.point,
        Point::new(Line(0), Column(0))
    );
    assert_eq!(session.term.screen_lines(), LINES);
}

#[test]
fn detach_carries_the_sgr_template_to_the_live_grid() {
    let mut session = Session::new(100);
    session.feed("x\x1b[31m");

    detach(&mut session.term, 100);
    session.feed("red");

    let cell = &session.term.grid()[Point::new(Line(0), Column(0))];
    assert_eq!(cell.c, 'r');
    assert_eq!(cell.fg, Color::Named(NamedColor::Red));
}

#[test]
fn detach_of_an_empty_grid_gives_one_blank_row() {
    let mut session = Session::new(100);
    let frozen = detach(&mut session.term, 100);
    assert_eq!(frozen.screen_lines(), 1);
    assert_eq!(content_rows(frozen.grid()), 0);
}

#[test]
fn contains_finished_blocks_and_the_current_one() {
    let mut session = Session::new(100);
    session.command("ls", &["a"], 0);
    session.feed("$ ");
    let timeline = &session.timeline;
    assert!(timeline.contains(BlockId(0)));
    assert!(timeline.contains(timeline.current().id));
    assert!(!timeline.contains(BlockId(42)));
}

#[test]
fn start_and_end_split_header_and_output() {
    let mut session = Session::new(100);
    session.command("ls", &["a", "b"], 0);
    session.command("false", &[], 1);

    let blocks = session.timeline.blocks();
    assert_eq!(blocks.len(), 2);

    assert_eq!(blocks[0].id, BlockId(0));
    assert_eq!(texts(&blocks[0].header), ["$ ls"]);
    assert_eq!(texts(&blocks[0].output), ["a", "b"]);
    assert_eq!(blocks[0].command, "ls");
    assert_eq!(blocks[0].status, Status::Success);

    assert_eq!(texts(&blocks[1].header), ["$ false"]);
    assert!(blocks[1].output_is_empty());
    assert_eq!(blocks[1].status, Status::Failure(1));

    let current = session.timeline.current();
    assert_eq!(current.id, BlockId(2));
    assert_eq!(current.phase, Phase::Prompt);
    assert!(current.header.is_none());
}

#[test]
fn prompt_signal_starts_editing_until_the_command_runs() {
    let mut session = Session::new(100);
    session.feed("motd\r\n");
    assert!(!session.timeline.current().editing);
    assert_eq!(session.timeline.current().prompt_start(&session.term), None);

    session.feed(&format!("{}$ ls", prompt()));
    let current = session.timeline.current();
    assert!(current.editing);
    assert_eq!(
        current.prompt_start(&session.term),
        Some(Point::new(Line(1), Column(0)))
    );

    session.feed(&format!("\r\n{}", start("ls")));
    assert!(!session.timeline.current().editing);

    // A prompt while the command runs is ignored.
    session.feed(&prompt());
    assert!(!session.timeline.current().editing);

    // The next block edits again only once its prompt is signalled.
    session.feed(&end(0));
    assert!(!session.timeline.current().editing);
    session.feed(&format!("{}$ ", prompt()));
    assert!(session.timeline.current().editing);
}

#[test]
fn prompt_start_follows_the_screen_scroll_and_the_clear() {
    let mut session = Session::new(100);
    session.feed(&format!("{}$ a\r\n> b", prompt()));
    // Five more lines scroll the prompt into the history.
    session.feed("\r\n\r\n\r\n\r\n\r\n");
    let top = -(session.term.grid().history_size() as i32);
    assert_eq!(top, -2);
    assert_eq!(
        session.timeline.current().prompt_start(&session.term),
        Some(Point::new(Line(-2), Column(0)))
    );

    session.feed("\x1b[H\x1b[2J\x1b[3J$ ");
    assert_eq!(
        session.timeline.current().prompt_start(&session.term),
        Some(Point::new(Line(0), Column(0)))
    );
}

#[test]
fn cancel_turns_the_abandoned_prompt_into_a_cancelled_block() {
    let mut session = Session::new(100);
    session.command("ls", &["a"], 0);
    session.feed(&format!("{}$ qsd\r\n", prompt()));
    session.feed(&format!("{}{}$ ", cancel(), prompt()));

    let blocks = session.timeline.blocks();
    assert_eq!(blocks.len(), 2);
    let cancelled = &blocks[1];
    assert_eq!(cancelled.id, BlockId(1));
    assert_eq!(texts(&cancelled.header), ["$ qsd"]);
    assert!(cancelled.output_is_empty());
    assert_eq!(cancelled.command, "");
    assert_eq!(cancelled.status, Status::Cancelled);

    // The new prompt is the next block, editing from the top of the live grid.
    let current = session.timeline.current();
    assert_eq!(current.id, BlockId(2));
    assert_eq!(current.phase, Phase::Prompt);
    assert!(current.editing);
    assert_eq!(
        current.prompt_start(&session.term),
        Some(Point::new(Line(0), Column(0)))
    );
    assert_eq!(session.live()[0], "$");
}

#[test]
fn each_cancel_gives_its_own_block() {
    let mut session = Session::new(100);
    session.feed(&format!("{}$ a\r\n", prompt()));
    session.feed(&format!("{}{}$ \r\n", cancel(), prompt()));
    session.feed(&format!("{}{}$ ls\r\n{}", cancel(), prompt(), start("ls")));
    session.feed(&format!("x\r\n{}", end(0)));

    let headers: Vec<_> = session
        .timeline
        .blocks()
        .iter()
        .map(|block| (texts(&block.header), block.status))
        .collect();
    assert_eq!(
        headers,
        [
            (vec!["$ a".to_owned()], Status::Cancelled),
            (vec!["$".to_owned()], Status::Cancelled),
            (vec!["$ ls".to_owned()], Status::Success),
        ]
    );
}

#[test]
fn empty_command_line_gives_an_empty_block() {
    let mut session = Session::new(100);
    session.feed(&format!("{}$ ", prompt()));
    assert!(session.timeline.blocks().is_empty());

    session.feed(&format!(
        "\r\n{}$ \r\n{}$ ls\r\n{}",
        prompt(),
        prompt(),
        start("ls")
    ));
    session.feed(&format!("x\r\n{}", end(0)));

    let headers: Vec<_> = session
        .timeline
        .blocks()
        .iter()
        .map(|block| (texts(&block.header), block.output_is_empty(), block.status))
        .collect();
    assert_eq!(
        headers,
        [
            (vec!["$".to_owned()], true, Status::Empty),
            (vec!["$".to_owned()], true, Status::Empty),
            (vec!["$ ls".to_owned()], false, Status::Success),
        ]
    );
}

#[test]
fn cancel_before_any_prompt_or_while_running_is_ignored() {
    let mut session = Session::new(100);
    session.feed(&format!("motd\r\n{}", cancel()));
    assert!(session.timeline.blocks().is_empty());

    session.feed(&format!("{}$ a\r\n{}", prompt(), start("a")));
    session.feed(&cancel());
    assert!(session.timeline.blocks().is_empty());
    assert_eq!(session.timeline.current().phase, Phase::Running);
}

#[test]
fn cancel_after_a_clear_keeps_the_cancelled_block_on_top() {
    let mut session = Session::new(100);
    session.command("ls", &["a"], 0);
    session.feed(&format!("{}\x1b[H\x1b[2J\x1b[3J$ x\r\n", prompt()));
    session.feed(&format!("{}{}$ ", cancel(), prompt()));

    let cancelled = session.timeline.blocks().back().unwrap();
    assert_eq!(cancelled.status, Status::Cancelled);
    assert_eq!(session.timeline.pinned(), Some(cancelled.id));
}

#[test]
fn header_leaves_out_the_blank_rows_above_the_prompt() {
    let mut session = Session::new(100);
    session.command("a", &["a1"], 0);
    session.feed(&format!("{}\r\n\r\n$ b\r\n{}", prompt(), start("b")));
    let header = session.timeline.current().header.as_ref().unwrap();
    assert_eq!(texts(header), ["$ b"]);

    session.feed(&end(0));
    session.feed(&format!("{}\r\n$ c\r\n{}{}", prompt(), cancel(), prompt()));
    session.feed(&format!("\r\n$ \r\n{}", prompt()));
    let headers: Vec<_> = session
        .timeline
        .blocks()
        .iter()
        .map(|block| texts(&block.header))
        .collect();
    assert_eq!(headers, [vec!["$ a"], vec!["$ b"], vec!["$ c"], vec!["$"]]);
}

#[test]
fn a_blank_header_keeps_one_row() {
    let mut session = Session::new(100);
    session.feed(&format!("{}\r\n\r\n{}", prompt(), start("")));
    let header = session.timeline.current().header.as_ref().unwrap();
    assert_eq!(header.screen_lines(), 1);
    assert_eq!(texts(header), [""]);
}

#[test]
fn end_at_the_prompt_is_ignored() {
    let mut session = Session::new(100);
    session.feed("$ ");
    session.feed(&end(0));

    assert!(session.timeline.blocks().is_empty());
    assert_eq!(session.timeline.current().phase, Phase::Prompt);
    assert_eq!(session.live()[0], "$");
}

#[test]
fn start_while_running_is_ignored() {
    let mut session = Session::new(100);
    session.feed(&format!("$ a\r\n{}", start("a")));
    session.feed(&format!("out\r\n{}", start("b")));

    let current = session.timeline.current();
    assert_eq!(current.phase, Phase::Running);
    assert_eq!(current.command, "a");
    assert_eq!(session.live()[0], "out");
}

#[test]
fn running_block_has_its_header_frozen_and_output_live() {
    let mut session = Session::new(100);
    session.feed(&format!("$ top\r\n{}progress", start("top")));

    let current = session.timeline.current();
    assert_eq!(current.phase, Phase::Running);
    assert_eq!(texts(current.header.as_ref().unwrap()), ["$ top"]);
    assert_eq!(session.live()[0], "progress");
}

fn cwd(path: &str) -> String {
    signal(&format!("cwd;{}", base64(path.as_bytes())))
}

#[test]
fn each_block_keeps_the_directory_it_ran_in() {
    let mut session = Session::new(100);
    session.feed(&format!("{}$ a{}", cwd("/tmp/é d"), start("a")));
    // The command moves: the block keeps where it started.
    session.feed(&format!("{}{}", cwd("/elsewhere"), end(0)));
    session.feed(&format!("$ b{}{}", start("b"), end(0)));

    let blocks = session.timeline.blocks();
    assert_eq!(
        blocks[0].directory.as_deref(),
        Some(std::path::Path::new("/tmp/é d"))
    );
    // Without the signal (older shell), no directory is carried over.
    assert_eq!(blocks[1].directory, None);
}

#[test]
fn invalid_or_foreign_cwd_and_env_signals_are_ignored() {
    let mut session = Session::new(100);
    let foreign = |fields: &str| format!("\x1b]6973;{};{fields}\x07", "f".repeat(32));
    let long = "/a".repeat(ssh::MAX_DIRECTORY_LEN);
    session.feed(&format!(
        "{}{}{}",
        foreign(&format!("cwd;{}", base64(b"/x"))),
        cwd(&long),
        signal("cwd;!!")
    ));
    assert_eq!(session.timeline.current().directory, None);

    let long = "x".repeat(2 * crate::timeline::signals::MAX_COMMAND_LEN);
    session.feed(&format!(
        "{}{}{}{}",
        foreign("env;EDITOR=vim"),
        env("EDITOR"),
        env("EDITOR=a\tb"),
        env(&format!("PATH={long}"))
    ));
    assert_eq!(*session.timeline.shell_env(), ShellEnv::default());
}

#[test]
fn cwd_and_env_on_the_alternate_screen_wait_like_the_other_signals() {
    let mut session = Session::new(100);
    session.feed("\x1b[?1049h");
    session.feed(&format!(
        "{}{}{}",
        env("EDITOR=vim"),
        cwd("/tmp"),
        start("vim")
    ));
    assert_eq!(session.timeline.current().directory, None);
    assert_eq!(session.timeline.shell_env().editor, None);

    session.feed("\x1b[?1049l");

    assert_eq!(session.timeline.current().phase, Phase::Running);
    assert_eq!(
        session.timeline.current().directory.as_deref(),
        Some(std::path::Path::new("/tmp"))
    );
    assert_eq!(session.timeline.shell_env().editor.as_deref(), Some("vim"));
}

#[test]
fn a_command_that_changes_directory_keeps_both() {
    let mut session = Session::new(100);
    session.feed(&format!("{}$ a{}", cwd("/a"), start("cd x && a")));
    session.feed(&format!("{}{}", cwd("/a/x"), end(0)));
    session.feed(&format!("$ b{}{}", start("b"), end(0)));

    let blocks = session.timeline.blocks();
    assert_eq!(
        blocks[0].directory.as_deref(),
        Some(std::path::Path::new("/a"))
    );
    assert_eq!(
        blocks[0].end_directory.as_deref(),
        Some(std::path::Path::new("/a/x"))
    );
    assert_eq!(blocks[1].end_directory, None);
}

fn env(assignment: &str) -> String {
    signal(&format!("env;{assignment}"))
}

#[test]
fn keeps_the_last_variables_of_the_shell() {
    let mut session = Session::new(100);
    assert_eq!(*session.timeline.shell_env(), ShellEnv::default());

    session.feed(&format!(
        "{}{}{}",
        env("PATH=/usr/bin:/a;b=c"),
        env("VISUAL="),
        env("EDITOR=vim")
    ));
    session.feed(&format!("{}{}", env("EDITOR=code -w"), env("HOME=/x")));

    assert_eq!(
        *session.timeline.shell_env(),
        ShellEnv {
            path: Some("/usr/bin:/a;b=c".to_owned()),
            visual: Some(String::new()),
            editor: Some("code -w".to_owned()),
        }
    );
}

#[test]
fn a_replay_of_the_output_restores_the_variables_and_directories() {
    let output = format!(
        "{}{}$ a{}{}{}",
        env("EDITOR=vim"),
        cwd("/a"),
        start("a"),
        cwd("/b"),
        end(0)
    );
    let mut session = Session::new(100);
    session.timeline.start_at(10);
    session.feed(&output);

    let block = &session.timeline.blocks()[0];
    assert_eq!(
        block.end_directory.as_deref(),
        Some(std::path::Path::new("/b"))
    );
    assert_eq!(session.timeline.shell_env().editor.as_deref(), Some("vim"));
}

#[test]
fn without_signals_one_block_keeps_growing() {
    let mut session = Session::new(100);
    for line in 0..20 {
        session.feed(&format!("$ cmd {line}\r\nout\r\n"));
    }
    assert!(session.timeline.blocks().is_empty());
    assert_eq!(session.timeline.current().phase, Phase::Prompt);
    assert_eq!(content_rows(session.term.grid()), 40);
}

#[test]
fn signals_on_the_alternate_screen_wait_until_it_is_left() {
    let mut session = Session::new(100);
    session.feed(&format!("$ vim\r\n{}", start("vim")));
    session.feed("\x1b[?1049h");
    session.feed(&format!("screen{}", end(0)));

    assert!(session.timeline.blocks().is_empty());
    assert_eq!(session.timeline.current().phase, Phase::Running);

    session.feed("\x1b[?1049l");

    assert_eq!(session.timeline.blocks().len(), 1);
    assert_eq!(session.timeline.blocks()[0].status, Status::Success);
    assert_eq!(session.timeline.current().phase, Phase::Prompt);
}

fn program(title: Option<&str>, body: &str) -> PaneNotice {
    PaneNotice::Program(Notice::Program {
        title: title.map(str::to_owned),
        body: body.to_owned(),
    })
}

#[test]
fn notifications_are_queued_until_taken() {
    let mut session = Session::new(100);
    session.feed("\x1b]9;one\x07out\r\n\x1b]777;notify;T;two\x1b\\");
    assert_eq!(
        session.timeline.take_notices(),
        [program(None, "one"), program(Some("T"), "two")]
    );
    assert!(session.timeline.take_notices().is_empty());
    assert_eq!(session.live()[0], "out");
}

fn progress_of(session: &Session) -> Option<(ProgressState, u8)> {
    session
        .timeline
        .progress
        .map(|progress| (progress.state, progress.value))
}

#[test]
fn progress_is_applied_and_cleared() {
    let mut session = Session::new(100);
    session.feed("\x1b]9;4;1;30\x07");
    assert_eq!(progress_of(&session), Some((ProgressState::Normal, 30)));
    assert_eq!(session.timeline.progress.unwrap().updated, session.now);
    session.feed("\x1b]9;4;2\x07");
    assert_eq!(progress_of(&session), Some((ProgressState::Error, 30)));
    session.feed("\x1b]9;4;0\x07");
    assert_eq!(progress_of(&session), None);
}

#[test]
fn progress_and_notifications_on_the_alternate_screen_are_not_held() {
    let mut session = Session::new(100);
    session.feed(&format!("$ vim\r\n{}", start("vim")));
    session.feed("\x1b[?1049h\x1b]9;4;3\x07\x1b]9;saved\x07");
    assert_eq!(
        progress_of(&session),
        Some((ProgressState::Indeterminate, 0))
    );
    assert_eq!(session.timeline.take_notices(), [program(None, "saved")]);
    assert_eq!(session.timeline.current().phase, Phase::Running);
}

#[test]
fn command_end_clears_the_progress() {
    let mut session = Session::new(100);
    session.feed(&format!("$ make\r\n{}", start("make")));
    session.feed("\x1b]9;4;1;80\x07");
    assert!(session.timeline.progress.is_some());
    session.feed(&end(0));
    assert_eq!(progress_of(&session), None);
}

#[test]
fn progress_is_kept_at_the_prompt() {
    // Without shell integration, or at the prompt, only the expiry clears it.
    let mut session = Session::new(100);
    session.feed("\x1b]9;4;1;50\x07");
    session.feed(&end(0));
    assert_eq!(progress_of(&session), Some((ProgressState::Normal, 50)));
}

fn finished(command: &str, status: Status, seconds: u64) -> PaneNotice {
    PaneNotice::CommandFinished {
        unchanged: false,
        command: command.to_owned(),
        status,
        duration: Duration::from_secs(seconds),
        triggered: false,
    }
}

fn last_duration(session: &Session) -> Option<Duration> {
    session.timeline.blocks().back().unwrap().duration
}

/// `name` starts, then ends `seconds` later with the shell's `duration`.
fn timed(session: &mut Session, name: &str, seconds: u64, duration: Option<u64>) {
    session.feed(&format!("$ {name}\r\n{}", start(name)));
    session.now += Duration::from_secs(seconds);
    if let Some(millis) = duration {
        session.feed(&signal(&format!("duration;{millis}")));
    }
    session.feed(&end(0));
}

#[test]
fn a_block_keeps_the_shell_duration_else_the_measured_one() {
    let mut session = Session::new(100);
    timed(&mut session, "make", 5, Some(1234));
    assert_eq!(last_duration(&session), Some(Duration::from_millis(1234)));
    assert!(matches!(
        session.timeline.take_notices()[..],
        [PaneNotice::CommandFinished { duration, .. }] if duration.as_millis() == 1234
    ));
    // The duration of a command is not carried to the next one.
    timed(&mut session, "ls", 5, None);
    assert_eq!(last_duration(&session), Some(Duration::from_secs(5)));
    // An invalid value is ignored.
    session.feed(&format!("$ x\r\n{}", start("x")));
    session.now += Duration::from_secs(2);
    session.feed(&format!("{}{}", signal("duration;abc"), end(0)));
    assert_eq!(last_duration(&session), Some(Duration::from_secs(2)));
}

#[test]
fn a_replayed_command_has_the_shell_duration_or_none() {
    let mut session = Session::new(100);
    session.timeline.set_replaying(true);
    timed(&mut session, "old", 0, None);
    assert_eq!(last_duration(&session), None);
    timed(&mut session, "timed", 0, Some(700));
    assert_eq!(last_duration(&session), Some(Duration::from_millis(700)));
    // Started during the replay, ended live: the chronometer says nothing.
    session.feed(&format!("$ long\r\n{}", start("long")));
    session.timeline.set_replaying(false);
    session.now += Duration::from_secs(9);
    session.feed(&end(0));
    assert_eq!(last_duration(&session), None);
    timed(&mut session, "live", 3, None);
    assert_eq!(last_duration(&session), Some(Duration::from_secs(3)));
}

#[test]
fn a_duration_on_the_alternate_screen_waits_with_the_end() {
    let mut session = Session::new(100);
    session.feed(&format!("$ vim\r\n{}\x1b[?1049h", start("vim")));
    session.now += Duration::from_secs(1);
    session.feed(&format!("{}{}", signal("duration;40"), end(0)));
    assert!(session.timeline.blocks().is_empty());
    session.now += Duration::from_secs(1);
    session.feed("\x1b[?1049l");
    assert_eq!(last_duration(&session), Some(Duration::from_millis(40)));
}

#[test]
fn a_prompt_without_a_command_has_no_duration() {
    let mut session = Session::new(100);
    session.feed(&format!("{}$ {}", prompt(), signal("duration;5")));
    session.feed(&format!("{}{}$ ", cancel(), prompt()));
    assert_eq!(last_duration(&session), None);
}

#[test]
fn command_end_queues_its_duration_and_status() {
    let mut session = Session::new(100);
    session.feed(&format!("$ make\r\n{}", start("make")));
    session.now += Duration::from_secs(42);
    session.feed(&format!("done\r\n{}", end(0)));
    session.command("false", &[], 3);
    // An `end` without status.
    session.feed(&format!("$ x\r\n{}\x1b]6973;{TOKEN};end\x07", start("x")));
    assert_eq!(
        session.timeline.take_notices(),
        [
            finished("make", Status::Success, 42),
            finished("false", Status::Failure(3), 0),
            finished("x", Status::Unknown, 0),
        ]
    );
    assert_eq!(
        session.timeline.blocks().back().unwrap().status,
        Status::Unknown
    );
}

#[test]
fn command_end_held_on_the_alternate_screen_is_measured_when_left() {
    let mut session = Session::new(100);
    session.feed(&format!("$ vim\r\n{}", start("vim")));
    session.feed("\x1b[?1049h");
    session.now += Duration::from_secs(5);
    session.feed(&end(0));
    assert!(session.timeline.take_notices().is_empty());

    session.now += Duration::from_secs(2);
    session.feed("\x1b[?1049l");
    assert_eq!(
        session.timeline.take_notices(),
        [finished("vim", Status::Success, 7)]
    );
}

#[test]
fn cancelled_or_empty_command_lines_queue_nothing() {
    let mut session = Session::new(100);
    session.feed(&format!("{}$ ", prompt()));
    session.feed(&format!("{}{}$ ", cancel(), prompt()));
    session.feed(&format!("{}$ ", prompt()));
    assert_eq!(session.timeline.blocks().len(), 2);
    assert!(session.timeline.take_notices().is_empty());
}

#[test]
fn clear_on_the_alternate_screen_does_not_pin() {
    let mut session = Session::new(100);
    session.feed("\x1b[?1049h\x1b[2J\x1b[?1049l");
    assert_eq!(session.timeline.pinned(), None);
}

#[test]
fn clear_command_pins_the_next_prompt() {
    let mut session = Session::new(100);
    session.command("ls", &["a"], 0);
    session.feed(&format!("$ clear\r\n{}", start("clear")));
    session.feed("\x1b[H\x1b[2J\x1b[3J");
    assert_eq!(session.timeline.pinned(), Some(BlockId(1)));

    session.feed(&end(0));

    let blocks = session.timeline.blocks();
    assert!(blocks[1].output_is_empty());
    assert!(!blocks[1].pin_top);
    assert_eq!(session.timeline.pinned(), Some(BlockId(2)));
}

#[test]
fn command_that_clears_then_prints_stays_pinned() {
    let mut session = Session::new(100);
    session.feed(&format!("$ watch\r\n{}", start("watch")));
    session.feed("old\r\n\x1b[H\x1b[2Jnew\r\n");
    session.feed(&end(0));

    let block = &session.timeline.blocks()[0];
    assert!(block.pin_top);
    assert_eq!(texts(&block.output), ["new"]);
    assert_eq!(session.timeline.pinned(), Some(BlockId(0)));
    assert!(!session.timeline.current().pin_top);
}

#[test]
fn ctrl_l_at_the_prompt_pins_the_current_block_and_drops_the_old_prompt() {
    let mut session = Session::new(100);
    session.command("ls", &["a"], 0);
    session.feed("$ ");
    session.feed("\x1b[H\x1b[2J$ ");

    assert_eq!(session.timeline.pinned(), Some(BlockId(1)));
    assert_eq!(session.term.grid().history_size(), 0);

    session.command("pwd", &["/"], 0);
    let block = &session.timeline.blocks()[1];
    assert_eq!(texts(&block.header), ["$ $ pwd"]);
    assert!(block.pin_top);
}

#[test]
fn a_new_clear_moves_the_pin() {
    let mut session = Session::new(100);
    session.feed("\x1b[2J");
    session.command("a", &["x"], 0);
    assert_eq!(session.timeline.pinned(), Some(BlockId(0)));

    session.feed("\x1b[2J");
    assert_eq!(session.timeline.pinned(), Some(BlockId(1)));
    assert!(!session.timeline.blocks()[0].pin_top);
}

#[test]
fn eviction_drops_the_oldest_blocks_whole() {
    let mut session = Session::new(10);
    for name in ["a", "b", "c", "d"] {
        session.command(name, &["1", "2"], 0);
    }

    // Each block holds 3 rows: 10 rows keep the last 3 blocks.
    let ids: Vec<BlockId> = session.timeline.blocks().iter().map(|b| b.id).collect();
    assert_eq!(ids, [BlockId(1), BlockId(2), BlockId(3)]);
    assert!(session.timeline.frozen_rows() <= 10);
}

#[test]
fn eviction_leaves_the_offset_of_the_oldest_block_kept_to_trim() {
    let mut session = Session::new(10);
    for (index, name) in ["a", "b", "c", "d"].iter().enumerate() {
        // The signals of this command end at this offset.
        session.timeline.set_offset((index as u64 + 1) * 100);
        session.command(name, &["1", "2"], 0);
    }
    let opened: Vec<u64> = session.timeline.blocks().iter().map(|b| b.opened).collect();
    assert_eq!(opened, [100, 200, 300]);
    assert_eq!(session.timeline.current().opened, 400);
    assert_eq!(session.timeline.take_trim(), Some(100));
    assert_eq!(session.timeline.take_trim(), None);
}

#[test]
fn folds_are_found_again_by_the_offset_of_their_block() {
    let mut session = Session::new(100);
    for (index, name) in ["a", "b"].iter().enumerate() {
        session.timeline.set_offset((index as u64 + 1) * 10);
        session.command(name, &["1"], 0);
    }
    session.timeline.toggle_fold(BlockId(1));
    session.timeline.toggle_fold(BlockId(2));
    assert_eq!(session.timeline.folded_offsets(), [10, 20]);

    let mut other = Session::new(100);
    for (index, name) in ["a", "b"].iter().enumerate() {
        other.timeline.set_offset((index as u64 + 1) * 10);
        other.command(name, &["1"], 0);
    }
    other.timeline.fold_opened(&[10, 20]);
    assert!(!other.timeline.is_folded(BlockId(0)));
    assert!(other.timeline.is_folded(BlockId(1)));
    assert!(other.timeline.is_folded(BlockId(2)));
}

#[test]
fn lowering_the_scrollback_evicts_at_once() {
    let mut session = Session::new(100);
    for name in ["a", "b", "c", "d"] {
        session.command(name, &["1", "2"], 0);
    }
    assert_eq!(session.timeline.blocks().len(), 4);

    session.timeline.set_scrollback(6);

    let ids: Vec<BlockId> = session.timeline.blocks().iter().map(|b| b.id).collect();
    assert_eq!(ids, [BlockId(2), BlockId(3)]);
}

#[test]
fn fold_toggles_per_block_and_for_all_finished_blocks() {
    let mut session = Session::new(100);
    session.command("a", &["x"], 0);
    session.command("b", &["y"], 0);

    session.timeline.toggle_fold(BlockId(0));
    assert!(session.timeline.is_folded(BlockId(0)));
    assert!(!session.timeline.is_folded(BlockId(1)));

    session.timeline.toggle_fold_all();
    assert!(session.timeline.is_folded(BlockId(0)));
    assert!(session.timeline.is_folded(BlockId(1)));
    assert!(!session.timeline.is_folded(BlockId(2)));

    session.timeline.toggle_fold_all();
    assert!(!session.timeline.is_folded(BlockId(0)));
    assert!(!session.timeline.is_folded(BlockId(1)));

    session.timeline.toggle_fold(BlockId(2));
    assert!(session.timeline.is_folded(BlockId(2)));
}

#[test]
fn current_fold_carries_to_the_finished_block() {
    let mut session = Session::new(100);
    session.feed(&format!("$ a\r\n{}", start("a")));
    session.timeline.toggle_fold(BlockId(0));
    session.feed(&format!("x\r\n{}", end(0)));
    assert!(session.timeline.blocks()[0].folded);
}

#[test]
fn reflow_narrows_and_widens_a_frozen_block_without_losing_rows() {
    let mut session = Session::new(100);
    session.command("echo", &["0123456789abcdefghij0123456789"], 0);
    let block = session.timeline.block_mut(BlockId(0)).unwrap();
    assert_eq!(texts(&block.output), ["0123456789abcdefghij", "0123456789"]);

    block.reflow(10);
    assert_eq!(block.output.columns(), 10);
    assert_eq!(
        texts(&block.output),
        ["0123456789", "abcdefghij", "0123456789"]
    );
    assert_eq!(texts(&block.header), ["$ echo"]);

    block.reflow(40);
    assert_eq!(texts(&block.output), ["0123456789abcdefghij0123456789"]);
}

/// `seconds` after the Unix epoch.
fn at(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(seconds)
}

fn last_start(session: &Session) -> Option<SystemTime> {
    session.timeline.blocks().back().unwrap().started_at
}

#[test]
fn a_block_keeps_the_start_time_of_the_shell_else_graphenes() {
    let mut session = Session::new(100);
    session.feed(&signal("time;100"));
    session.command("make", &[], 0);
    assert_eq!(last_start(&session), Some(at(100)));
    // The time of a command is not carried to the next one.
    let before = SystemTime::now();
    session.command("ls", &[], 0);
    let started = last_start(&session).unwrap();
    assert!(before <= started && started <= SystemTime::now());
    // Known as soon as the command runs, and not moved by a later `time`.
    session.feed(&format!(
        "{}$ x\r\n{}{}",
        signal("time;200"),
        start("x"),
        signal("time;300")
    ));
    assert_eq!(session.timeline.current().started_at, Some(at(200)));
    session.feed(&end(0));
    assert_eq!(last_start(&session), Some(at(200)));
}

#[test]
fn a_replayed_command_has_the_start_time_of_the_shell_or_none() {
    let mut session = Session::new(100);
    session.timeline.set_replaying(true);
    session.command("old", &[], 0);
    assert_eq!(last_start(&session), None);
    session.feed(&signal("time;100"));
    session.command("timed", &[], 0);
    assert_eq!(last_start(&session), Some(at(100)));
}

#[test]
fn a_line_without_a_command_has_no_start_time() {
    let mut session = Session::new(100);
    session.feed(&format!("{}$ {}$ ", prompt(), prompt()));
    assert_eq!(last_start(&session), None);
}

/// The live duration of a session running `sleep`, read after `elapsed` from its view.
fn stopwatch_of(session: &Session, elapsed: u64) -> Option<Stopwatch> {
    let rows = view::rows(&session.timeline, &session.term, LINES);
    session.timeline.stopwatch(
        &rows,
        session.now + Duration::from_secs(elapsed),
        SystemTime::now() + Duration::from_secs(elapsed),
    )
}

/// A session with header bars, at its prompt.
fn timed_session() -> Session {
    let mut session = Session::new(100);
    session.timeline.set_bar(BlocksConfig {
        show_duration: true,
        ..BlocksConfig::default()
    });
    session.feed("$ sleep\r\n");
    session
}

#[test]
fn the_stopwatch_runs_with_the_command_of_a_visible_bar() {
    let mut session = timed_session();
    assert_eq!(stopwatch_of(&session, 3), None);
    session.feed(&start("sleep"));
    let read = stopwatch_of(&session, 3).expect("a running command");
    assert_eq!(read.reading(), Duration::from_secs(3));
    // Scrolled out of the view, nothing to refresh.
    assert_eq!(
        session
            .timeline
            .stopwatch(&[], session.now, SystemTime::now()),
        None
    );
    session.feed(&end(0));
    assert_eq!(stopwatch_of(&session, 3), None);
}

#[test]
fn the_stopwatch_needs_the_duration_turned_on() {
    let mut session = timed_session();
    session.timeline.set_bar(BlocksConfig {
        show_exit_code: true,
        ..BlocksConfig::default()
    });
    session.feed(&start("sleep"));
    assert_eq!(stopwatch_of(&session, 3), None);
}

#[test]
fn the_stopwatch_of_a_replayed_command_counts_from_its_start_time() {
    let mut session = timed_session();
    let started = SystemTime::now() - Duration::from_secs(100);
    let seconds = started.duration_since(UNIX_EPOCH).unwrap().as_secs();
    session.timeline.set_replaying(true);
    session.feed(&format!(
        "{}{}",
        signal(&format!("time;{seconds}")),
        start("sleep")
    ));
    session.timeline.set_replaying(false);
    let read = stopwatch_of(&session, 0).expect("a start time").reading();
    assert!((100..=102).contains(&read.as_secs()), "{read:?}");
}

#[test]
fn the_stopwatch_of_a_replayed_command_without_start_time_shows_nothing() {
    let mut session = timed_session();
    session.timeline.set_replaying(true);
    session.feed(&start("sleep"));
    session.timeline.set_replaying(false);
    assert_eq!(stopwatch_of(&session, 3), None);
}

/// A session whose finished blocks are sent to a history.
fn recorded_session() -> (Session, Captured) {
    let mut session = Session::new(100);
    let (sink, captured) = Captured::sink(true);
    session.timeline.set_token(TOKEN);
    session.timeline.set_history(sink);
    (session, captured)
}

#[test]
fn a_finished_command_is_handed_to_the_history() {
    let (mut session, history) = recorded_session();
    session.feed(&signal("cwd;L3RtcA=="));
    session.feed(&signal("time;1700000000"));
    session.feed(&format!("$ false\r\n{}", start("false")));
    session.feed("nope\r\n");
    session.feed(&signal("duration;12"));
    session.feed(&end(1));

    let blocks = history.blocks();

    assert_eq!(blocks.len(), 1);
    let block = &blocks[0];
    assert_eq!(block.token, TOKEN);
    assert_eq!(block.command, "false");
    assert_eq!(block.exit_code, Some(1));
    let shell_time = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    assert_eq!(block.shell_time, Some(shell_time));
    assert_eq!(block.date, shell_time);
    assert_eq!(block.shell_duration, Some(Duration::from_millis(12)));
    assert_eq!(block.host, None);
    let record = block.clone().into_record();
    assert_eq!(record.header, "$ false");
    assert_eq!(record.text, "nope");
}

#[test]
fn a_command_without_shell_clock_gives_no_shell_time_nor_duration() {
    let (mut session, history) = recorded_session();
    session.command("ls", &["file"], 0);

    let blocks = history.blocks();

    assert_eq!(blocks[0].shell_time, None);
    assert_eq!(blocks[0].shell_duration, None);
    // Graphene's own measure.
    assert!(blocks[0].duration.is_some());
}

#[test]
fn a_replayed_command_without_shell_time_is_not_handed_to_the_history() {
    let (mut session, history) = recorded_session();
    session.timeline.set_replaying(true);
    session.command("ls", &["file"], 0);
    session.feed(&format!("$ sleep 9\r\n{}", start("sleep 9")));
    session.timeline.set_replaying(false);
    // Started while no window watched, ended live.
    session.feed(&end(0));

    let blocks = history.blocks();

    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].command, "sleep 9");
    assert!(!blocks[0].replayed);
}

#[test]
fn a_replayed_command_with_its_shell_time_is_handed_to_the_history() {
    let (mut session, history) = recorded_session();
    session.timeline.set_replaying(true);
    session.feed(&signal("time;1700000000"));
    session.command("ls", &["file"], 0);
    session.timeline.set_replaying(false);

    let blocks = history.blocks();

    assert_eq!(blocks.len(), 1);
    assert!(blocks[0].replayed);
    let started = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    assert_eq!(blocks[0].date, started);
}

#[test]
fn nothing_replayed_is_handed_to_the_history_without_the_token_of_the_pane() {
    let (mut session, history) = recorded_session();
    session.timeline.set_token("");
    session.timeline.set_replaying(true);
    session.feed(&signal("time;1700000000"));
    session.command("ls", &["file"], 0);
    session.timeline.set_replaying(false);

    assert_eq!(session.timeline.blocks().len(), 1);
    assert!(history.blocks().is_empty());
}

#[test]
fn a_replayed_private_command_is_not_handed_to_the_history() {
    let (mut session, history) = recorded_session();
    let secret = format!(
        "{}$ secret\r\n{}",
        signal("time;1700000000"),
        start("secret")
    );
    session.timeline.restore_private(vec![PrivateSpan {
        from: 0,
        to: Some(secret.len() as u64),
    }]);
    let mut offset = 0;
    session.timeline.set_replaying(true);
    feed_counted(&mut session, &mut offset, &secret);
    feed_counted(&mut session, &mut offset, &end(0));
    feed_counted(&mut session, &mut offset, &signal("time;1700000001"));
    run_counted(&mut session, &mut offset, "after");
    session.timeline.set_replaying(false);

    assert_eq!(recorded(&history), ["after"]);
}

#[test]
fn empty_and_cancelled_lines_are_not_handed_to_the_history() {
    let (mut session, history) = recorded_session();
    session.feed(&prompt());
    session.feed("$ \r\n");
    session.feed(&prompt());
    session.feed("$ gone");
    session.feed(&signal("cancel"));

    assert_eq!(session.timeline.blocks().len(), 2);
    assert!(history.blocks().is_empty());
}

#[test]
fn the_blocks_of_an_ssh_session_are_handed_to_the_history_with_their_host() {
    let (mut session, history) = recorded_session();
    session.feed(&format!("$ ssh me@box\r\n{}", start("ssh me@box")));
    session.feed(&enter(1, "me@box"));
    session.command("uptime", &[], 0);

    let blocks: Vec<(String, Option<String>)> = history
        .blocks()
        .into_iter()
        .map(|b| (b.command, b.host))
        .collect();

    // The history thread keeps only the listed hosts.
    assert_eq!(
        blocks,
        [
            ("ssh me@box".to_owned(), None),
            ("uptime".to_owned(), Some("me@box".to_owned())),
        ]
    );
}

#[test]
fn a_block_too_long_to_stay_is_still_recorded() {
    let (mut session, history) = recorded_session();
    session.timeline.set_scrollback(1);
    session.command("seq", &["1", "2", "3"], 0);

    assert!(session.timeline.blocks().is_empty());
    assert_eq!(history.blocks().len(), 1);
}

/// Feeds `bytes`, counting the output as the reader of a pane does.
fn feed_counted(session: &mut Session, offset: &mut u64, bytes: &str) {
    *offset += bytes.len() as u64;
    session.timeline.set_offset(*offset);
    session.feed(bytes);
}

/// A whole command, its start, output and end counted apart.
fn run_counted(session: &mut Session, offset: &mut u64, name: &str) {
    feed_counted(session, offset, &format!("$ {name}\r\n{}", start(name)));
    feed_counted(session, offset, "out\r\n");
    feed_counted(session, offset, &end(0));
}

fn recorded(history: &Captured) -> Vec<String> {
    history.blocks().into_iter().map(|b| b.command).collect()
}

#[test]
fn the_commands_of_a_private_pane_are_not_handed_to_the_history() {
    let (mut session, history) = recorded_session();
    let mut offset = 0;
    run_counted(&mut session, &mut offset, "before");
    session.timeline.set_private(true);
    run_counted(&mut session, &mut offset, "secret");
    session.timeline.set_private(false);
    run_counted(&mut session, &mut offset, "after");

    let blocks = history.blocks();
    let commands: Vec<_> = blocks.iter().map(|b| b.command.as_str()).collect();
    assert_eq!(commands, ["before", "after"]);
    // The pane keeps the fingerprints of the blocks sent, and of those only.
    let sent: Vec<_> = blocks.iter().map(|b| b.fingerprint()).collect();
    assert_eq!(kept(&session), sent);
}

#[test]
fn a_command_private_at_any_time_while_it_ran_is_not_recorded() {
    let (mut session, history) = recorded_session();
    let mut offset = 0;
    // Turned on while it runs.
    feed_counted(&mut session, &mut offset, &start("on"));
    session.timeline.set_private(true);
    feed_counted(&mut session, &mut offset, &end(0));
    // Turned off while it runs.
    feed_counted(&mut session, &mut offset, &start("off"));
    session.timeline.set_private(false);
    feed_counted(&mut session, &mut offset, &end(0));
    // Both while a silent command runs.
    feed_counted(&mut session, &mut offset, &start("both"));
    session.timeline.set_private(true);
    session.timeline.set_private(false);
    feed_counted(&mut session, &mut offset, &end(0));
    run_counted(&mut session, &mut offset, "next");

    assert_eq!(recorded(&history), ["next"]);
}

#[test]
fn a_mode_left_at_the_prompt_does_not_hide_the_next_command() {
    let (mut session, history) = recorded_session();
    let mut offset = 0;
    session.timeline.set_private(true);
    feed_counted(&mut session, &mut offset, &prompt());
    session.timeline.set_private(false);
    run_counted(&mut session, &mut offset, "ls");

    assert_eq!(recorded(&history), ["ls"]);
}

#[test]
fn the_ssh_command_of_a_private_pane_is_not_recorded() {
    let (mut session, history) = recorded_session();
    let mut offset = 0;
    session.timeline.set_private(true);
    feed_counted(&mut session, &mut offset, &start("ssh me@box"));
    feed_counted(&mut session, &mut offset, &enter(1, "me@box"));

    assert!(history.blocks().is_empty());
}

#[test]
fn saved_private_spans_hide_the_replayed_commands_from_a_later_window() {
    let (mut first, _) = recorded_session();
    let mut offset = 0;
    let shown = |session: &mut Session, offset: &mut u64| {
        run_counted(session, offset, "before");
        session.timeline.set_private(true);
        run_counted(session, offset, "secret");
    };
    shown(&mut first, &mut offset);
    let saved = first.timeline.saved_private();

    // A window replaying the same output, then watching it go on.
    let (mut second, history) = recorded_session();
    second.timeline.restore_private(saved);
    let mut offset = 0;
    second.timeline.set_replaying(true);
    run_counted(&mut second, &mut offset, "before");
    run_counted(&mut second, &mut offset, "secret");
    // Left before the replay ends: it must not uncover what was replayed.
    second.timeline.set_private(false);
    run_counted(&mut second, &mut offset, "detached");
    second.timeline.set_replaying(false);
    run_counted(&mut second, &mut offset, "live");

    assert_eq!(recorded(&history), ["live"]);
    let spans = second.timeline.saved_private();
    assert_eq!(spans.len(), 1);
    assert!(spans[0].to.is_some());
}

/// The fingerprints of the blocks `history` got, as it computes them itself.
fn sent(history: &Captured) -> Vec<Fingerprint> {
    history.blocks().iter().map(|b| b.fingerprint()).collect()
}

fn kept(session: &Session) -> Vec<Fingerprint> {
    session.timeline.fingerprints().collect()
}

#[test]
fn nothing_is_handed_to_a_history_which_is_off_and_no_fingerprint_kept() {
    let mut session = Session::new(100);
    let (sink, history) = Captured::sink(false);
    session.timeline.set_token(TOKEN);
    session.timeline.set_history(sink);
    session.command("ls", &[], 0);

    assert!(history.blocks().is_empty());
    assert!(kept(&session).is_empty());
}

#[test]
fn only_the_newest_fingerprints_are_kept() {
    let (mut session, history) = recorded_session();
    for number in 0..=FINGERPRINTS_MAX {
        session.command(&format!("echo {number}"), &[], 0);
    }

    let sent = sent(&history);
    assert_eq!(sent.len(), FINGERPRINTS_MAX + 1);
    assert_eq!(kept(&session), sent[1..]);
}

/// Starts `name` with the output `working`, and leaves it running.
fn run_unfinished(session: &mut Session, name: &str) {
    session.feed(&format!("$ {name}\r\n{}working\r\n", start(name)));
}

fn interrupt(session: &mut Session) {
    session.timeline.interrupt(&mut session.term, session.now);
}

#[test]
fn a_command_interrupted_by_the_closure_of_its_pane_is_recorded() {
    let (mut session, history) = recorded_session();
    session.feed(&signal("time;1700000000"));
    run_unfinished(&mut session, "make");
    session.now += Duration::from_secs(30);

    interrupt(&mut session);

    assert_eq!(kept(&session).len(), 1);
    let blocks = history.blocks();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].command, "make");
    assert!(blocks[0].interrupted);
    assert!(!blocks[0].replayed);
    assert_eq!(blocks[0].exit_code, None);
    assert_eq!(blocks[0].duration, Some(Duration::from_secs(30)));
    assert_eq!(blocks[0].fingerprint(), kept(&session)[0]);
    let record = blocks[0].clone().into_record();
    assert!(record.interrupted);
    assert_eq!(record.header, "$ make");
    assert_eq!(record.text, "working");
    assert_eq!(session.timeline.blocks()[0].status, Status::Unknown);
    assert_eq!(session.timeline.current().phase, Phase::Prompt);
    // Once: the next closure of the same pane finds nothing running.
    interrupt(&mut session);
    assert!(history.blocks().is_empty());
}

#[test]
fn a_finished_command_is_not_interrupted() {
    let (mut session, history) = recorded_session();
    session.command("ls", &["file"], 0);

    interrupt(&mut session);

    let blocks = history.blocks();
    assert_eq!(blocks.len(), 1);
    assert!(!blocks[0].interrupted);
    assert_eq!(session.timeline.blocks().len(), 1);
}

#[test]
fn nothing_is_interrupted_at_the_prompt() {
    let (mut session, history) = recorded_session();
    session.feed(&format!("{}$ typed", prompt()));

    interrupt(&mut session);

    assert!(history.blocks().is_empty());
    assert!(session.timeline.blocks().is_empty());
}

#[test]
fn an_interrupted_full_screen_program_gives_the_output_of_the_main_screen() {
    let (mut session, history) = recorded_session();
    run_unfinished(&mut session, "vim");
    session.feed("\x1b[?1049h\x1b[2Jfull screen");

    interrupt(&mut session);

    assert!(!session.term.mode().contains(TermMode::ALT_SCREEN));
    let record = history.blocks()[0].clone().into_record();
    assert_eq!(record.text, "working");
}

#[test]
fn a_command_which_ended_on_the_alternate_screen_is_not_interrupted() {
    let (mut session, history) = recorded_session();
    run_unfinished(&mut session, "editor");
    session.feed("\x1b[?1049h");
    session.feed(&end(0));

    interrupt(&mut session);

    let blocks = history.blocks();
    assert_eq!(blocks.len(), 1);
    assert!(!blocks[0].interrupted);
    assert_eq!(blocks[0].exit_code, Some(0));
    assert_eq!(kept(&session).len(), 1);
}

#[test]
fn an_interrupted_command_of_a_private_pane_is_not_recorded() {
    let (mut session, history) = recorded_session();
    let mut offset = 0;
    session.timeline.set_private(true);
    feed_counted(&mut session, &mut offset, &start("secret"));
    interrupt(&mut session);
    session.timeline.set_private(false);
    // Turned on while it runs, with no output since.
    feed_counted(&mut session, &mut offset, &start("silent"));
    session.timeline.set_private(true);
    interrupt(&mut session);

    assert!(history.blocks().is_empty());
    assert!(kept(&session).is_empty());
}

#[test]
fn an_interrupted_command_follows_the_history_being_off_and_the_replay() {
    let mut off = Session::new(100);
    let (sink, history) = Captured::sink(false);
    off.timeline.set_history(sink);
    run_unfinished(&mut off, "make");
    interrupt(&mut off);
    assert!(history.blocks().is_empty());

    // Its end may only not be read yet.
    let (mut replaying, history) = recorded_session();
    replaying.timeline.set_replaying(true);
    run_unfinished(&mut replaying, "make");
    interrupt(&mut replaying);
    assert!(history.blocks().is_empty());
    assert_eq!(replaying.timeline.current().phase, Phase::Running);
}

#[test]
fn a_command_which_ended_its_shell_is_not_interrupted() {
    let (mut session, history) = recorded_session();
    run_unfinished(&mut session, "exit");
    session.timeline.program_ended();

    interrupt(&mut session);

    assert!(history.blocks().is_empty());
}

/// Text of each row of a view of 20 lines, the live rows of a frozen view read from
/// its copy.
fn shown(session: &Session) -> Vec<String> {
    let timeline = &session.timeline;
    view::rows(timeline, &session.term, 20)
        .iter()
        .map(|row| {
            let term = match row.source {
                RowSource::Live => timeline.frozen_live().unwrap_or(&session.term),
                RowSource::Bar(_) => return "[bar]".to_owned(),
                RowSource::Summary(_) => return format!("[folded] {}", row.hidden),
                RowSource::Explanation(_) => return "[why]".to_owned(),
                source => match view::frozen_term(timeline, source) {
                    Some(term) => term,
                    None => {
                        &timeline
                            .block(row.block.expect("a card"))
                            .expect("block")
                            .output
                    }
                },
            };
            let top = -(term.grid().history_size() as i32);
            texts(term)[(row.line.0 - top) as usize].clone()
        })
        .collect()
}

/// A session where `make` runs, with one command done before it.
fn running_session(scrollback: usize) -> Session {
    let mut session = Session::new(scrollback);
    session.command("a", &["a1"], 0);
    session.feed(&format!("$ make\r\n{}", start("make")));
    session.feed("one\r\n");
    session
}

#[test]
fn a_frozen_view_ignores_what_comes_after_the_current_block() {
    let mut session = running_session(1000);
    let current = session.timeline.current().id;
    session.timeline.freeze_view(&session.term);
    let frozen = shown(&session);
    assert_eq!(frozen, ["$ a", "a1", "$ make", "one", ""]);
    let sources = view::sources(&session.timeline, &session.term);

    session.feed("two\r\n");
    assert_eq!(shown(&session), frozen);
    session.feed(&end(0));
    session.command("b", &["b1"], 0);

    assert_eq!(shown(&session), frozen);
    // Same sources as before: the finished block is still read from the copy.
    assert_eq!(view::sources(&session.timeline, &session.term), sources);
    assert_eq!(sources.last(), Some(&RowSource::Live));
    assert_eq!(sources[sources.len() - 2], RowSource::Header(current));

    session.timeline.unfreeze_view();
    assert!(session.timeline.frozen_live().is_none());
    assert_eq!(
        shown(&session),
        ["$ a", "a1", "$ make", "one", "two", "$ b", "b1", ""]
    );
}

#[test]
fn a_view_frozen_at_the_prompt_keeps_the_typed_line() {
    let mut session = Session::new(1000);
    session.feed("$ ma");
    session.timeline.freeze_view(&session.term);

    session.feed(&format!("ke\r\n{}one\r\n{}", start("make"), end(0)));

    assert_eq!(shown(&session), ["$ ma"]);
}

#[test]
fn a_frozen_view_keeps_its_scroll_and_still_scrolls_and_folds() {
    let mut session = running_session(1000);
    let id = session.timeline.current().id;
    session.feed("two\r\nthree\r\nfour\r\n");
    let lines = 4;
    view::scroll_block(&mut session.timeline, &session.term, id, lines, 1);
    session.timeline.freeze_view(&session.term);
    let mut anchor = view::Anchor::default();
    let rows = view::prepare(&mut session.timeline, &session.term, lines, &mut anchor);
    let scroll = session.timeline.scroll;

    session.feed("five\r\n");
    session.feed(&end(0));
    session.command("b", &["b1", "b2"], 0);
    assert_eq!(
        view::prepare(&mut session.timeline, &session.term, lines, &mut anchor),
        rows
    );
    assert_eq!(session.timeline.scroll, scroll);

    // The finished block still scrolls and folds, and the history above it shows.
    assert_eq!(
        view::scroll_block(&mut session.timeline, &session.term, id, lines, 1),
        1
    );
    session.timeline.toggle_fold(id);
    assert!(
        view::rows(&session.timeline, &session.term, lines)
            .iter()
            .any(|row| row.source == RowSource::Summary(id))
    );
}

#[test]
fn a_frozen_view_stays_on_the_screen_it_was_frozen_on() {
    let mut session = running_session(1000);
    session.timeline.freeze_view(&session.term);
    let frozen = shown(&session);

    session.feed("\x1b[?1049hfull screen");

    assert_eq!(shown(&session), frozen);
}

#[test]
fn a_block_evicted_leaves_the_frozen_view() {
    let mut session = running_session(5);
    let id = session.timeline.current().id;
    session.timeline.freeze_view(&session.term);

    session.feed(&end(0));
    session.command("b", &["b1", "b2"], 0);

    // The first block is gone, the frozen one stays.
    assert!(session.timeline.block(BlockId(0)).is_none());
    assert!(session.timeline.block(id).is_some());
    assert_eq!(shown(&session), ["$ make", "one", ""]);

    // Evicted in turn, it is still read from its copies, and still folds.
    session.command("c", &["c1", "c2", "c3"], 0);
    assert!(session.timeline.block(id).is_none());
    assert_eq!(shown(&session), ["$ make", "one", ""]);
    session.timeline.toggle_fold(id);
    assert_eq!(shown(&session), ["$ make", "[folded] 2"]);
}

#[test]
fn a_frozen_view_keeps_the_block_shown_at_its_top_by_a_clear() {
    let mut session = Session::new(1000);
    session.command("a", &["a1"], 0);
    session.feed("\x1b[H\x1b[2J$ ");
    session.timeline.freeze_view(&session.term);
    let mut anchor = view::Anchor::default();
    let rows = view::prepare(&mut session.timeline, &session.term, 20, &mut anchor);
    let frozen = shown(&session);

    session.feed(&format!("b\r\n{}b1\r\n{}", start("b"), end(0)));
    session.feed("\x1b[H\x1b[2J$ ");

    assert_eq!(shown(&session), frozen);
    assert_eq!(view::rows(&session.timeline, &session.term, 20), rows);
}

#[test]
fn the_spans_of_a_block_are_its_header_then_its_output_or_summary() {
    let mut session = Session::sized(20, 10, 100);
    session.command("ls", &["a", "b"], 0);
    let id = BlockId(0);
    let spans = |session: &Session| view::block_spans(&session.timeline, &session.term, id);
    let span = |source, rows| view::Span {
        source,
        first: Line(0),
        rows,
    };

    assert_eq!(
        spans(&session),
        [
            span(RowSource::Header(id), 1),
            span(RowSource::Output(id), 2)
        ]
    );
    session.timeline.toggle_fold(id);
    assert_eq!(
        spans(&session),
        [
            span(RowSource::Header(id), 1),
            span(RowSource::Summary(id), 1)
        ]
    );
    assert_eq!(
        view::block_ids(&session.timeline, &session.term),
        [id, session.timeline.current().id]
    );
}

#[test]
fn revealing_a_summary_row_scrolls_to_it() {
    let mut session = Session::sized(20, 5, 100);
    session.command("ls", &["a"], 0);
    let id = BlockId(0);
    session.timeline.toggle_fold(id);
    session.command("seq", &["1", "2", "3", "4", "5", "6"], 0);

    view::reveal_line(
        &mut session.timeline,
        &session.term,
        5,
        RowSource::Summary(id),
        Line(0),
    );

    let rows = view::rows(&session.timeline, &session.term, 5);
    assert!(rows.iter().any(|row| row.source == RowSource::Summary(id)));
}

/// One finished command watched from the fresh prompt after it.
fn watched() -> Session {
    let mut session = Session::new(100);
    session.command("make", &["ok"], 0);
    session.feed("$ ");
    session.timeline.watch = Some(watch::State::new(
        BlockId(0),
        "make".to_owned(),
        None,
        "/work".into(),
        Status::Success,
    ));
    session
}

/// Runs the due command of the watch of `session`, ending with `status`.
fn watched_command(session: &mut Session, status: i32) {
    let now = session.now;
    session.timeline.take_notices();
    let watch = session.timeline.watch.as_mut().expect("a watch");
    watch.changed();
    watch.requested(now);
    session.feed(&format!("make\r\n{}", start("make")));
    session.now += Duration::from_secs(20);
    session.feed(&end(status));
}

fn unchanged(session: &mut Session) -> bool {
    match &session.timeline.take_notices()[..] {
        [PaneNotice::CommandFinished { unchanged, .. }] => *unchanged,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_watched_run_is_notified_only_when_its_status_changes() {
    let mut session = watched();
    watched_command(&mut session, 0);
    assert!(unchanged(&mut session));
    session.feed("$ ");
    watched_command(&mut session, 1);
    assert!(!unchanged(&mut session));
    session.feed("$ ");
    watched_command(&mut session, 2);
    assert!(unchanged(&mut session));
    // A command of another origin is notified.
    session.timeline.watch = None;
    session.timeline.take_notices();
    session.feed("$ ");
    session.command("ls", &[], 0);
    assert!(!unchanged(&mut session));
}

#[test]
fn the_indicator_has_its_bar_with_every_element_hidden_and_follows_the_runs() {
    let mut session = watched();
    assert!(session.timeline.watches(BlockId(0)));
    assert!(session.timeline.has_bar(BlockId(0)));
    watched_command(&mut session, 0);
    let run = session.timeline.blocks()[1].id;
    assert!(session.timeline.has_bar(run));
    assert!(!session.timeline.has_bar(BlockId(0)));
}

#[test]
fn clearing_the_screen_ends_the_watch() {
    let mut session = watched();
    session.feed("\x1b[H\x1b[2J$ ");
    assert!(session.timeline.watch.is_none());
    assert_eq!(session.timeline.take_watch_end(), Some(watch::End::Cleared));
    assert_eq!(session.timeline.take_watch_end(), None);
}

#[test]
fn a_full_screen_program_clearing_its_screen_keeps_the_watch() {
    let mut session = watched();
    session.feed("\x1b[?1049h\x1b[2J\x1b[?1049l");
    assert!(session.timeline.watch.is_some());
}

#[test]
fn a_change_of_host_ends_the_watch() {
    let mut session = watched();
    session.feed(&enter(1, "me@server"));
    assert!(session.timeline.watch.is_none());
    assert_eq!(
        session.timeline.take_watch_end(),
        Some(watch::End::HostChanged)
    );
}

/// Runs the due command of the watch of `session` on the offsets `opened..closed` of
/// the output, the command starting at `ran`.
fn watched_run_at(session: &mut Session, ran: u64, closed: u64) {
    let now = session.now;
    let watch = session.timeline.watch.as_mut().expect("a watch");
    watch.changed();
    watch.requested(now);
    session.timeline.set_offset(ran);
    session.feed(&format!("$ make\r\n{}", start("make")));
    // The start may have removed the run before.
    let removed = session
        .timeline
        .take_cut()
        .map_or(0, |cut| cut.end - cut.start);
    session.timeline.set_offset(closed - removed);
    session.feed(&format!("built\r\n{}", end(0)));
}

fn ids(session: &Session) -> Vec<BlockId> {
    session
        .timeline
        .blocks()
        .iter()
        .map(|block| block.id)
        .collect()
}

fn ranges(session: &Session) -> Vec<(u64, u64)> {
    let blocks = session.timeline.blocks().iter();
    blocks.map(|block| (block.opened, block.closed)).collect()
}

/// [`watched`], the watched block ending at offset 100.
fn watched_at_100() -> Session {
    let mut session = Session::new(100);
    session.timeline.set_offset(100);
    session.command("make", &["ok"], 0);
    session.timeline.watch = Some(watch::State::new(
        BlockId(0),
        "make".to_owned(),
        None,
        "/work".into(),
        Status::Success,
    ));
    session
}

#[test]
fn a_watched_run_replaces_the_one_before_and_moves_the_offsets() {
    let mut session = watched_at_100();
    watched_run_at(&mut session, 150, 200);
    let evictions = session.timeline.evictions();
    assert_eq!(ids(&session), [BlockId(0), BlockId(1)]);

    watched_run_at(&mut session, 250, 310);

    assert_eq!(
        ids(&session),
        [BlockId(0), BlockId(2)],
        "the watched block stays"
    );
    assert_eq!(ranges(&session), [(0, 100), (100, 210)]);
    assert_eq!(session.timeline.current().opened, 210);
    assert_eq!(session.timeline.evictions(), evictions + 1);
    assert!(session.timeline.watches(BlockId(2)));
    assert!(!session.timeline.contains(BlockId(1)));
}

#[test]
fn a_bookmarked_run_is_not_replaced() {
    let mut session = watched_at_100();
    watched_run_at(&mut session, 150, 200);
    session.timeline.add_bookmark(BlockId(1));

    watched_run_at(&mut session, 250, 300);
    watched_run_at(&mut session, 350, 400);

    assert_eq!(ids(&session), [BlockId(0), BlockId(1), BlockId(3)]);
    assert_eq!(ranges(&session), [(0, 100), (100, 200), (200, 300)]);
    assert_eq!(session.timeline.take_keep(), Some(vec![(100, 200)]));
}

#[test]
fn a_new_run_takes_the_fold_of_the_one_it_replaces() {
    let mut session = watched_at_100();
    watched_run_at(&mut session, 150, 200);
    session.timeline.toggle_fold(BlockId(1));

    watched_run_at(&mut session, 250, 300);

    assert!(session.timeline.is_folded(BlockId(2)));
    assert!(!session.timeline.is_folded(BlockId(0)));
}

#[test]
fn a_command_which_is_not_a_run_replaces_nothing() {
    let mut session = watched_at_100();
    watched_run_at(&mut session, 150, 200);

    session.command("ls", &[], 0);

    assert_eq!(ids(&session), [BlockId(0), BlockId(1), BlockId(2)]);
    assert_eq!(session.timeline.take_cut(), None);
}

#[test]
fn the_private_stretches_move_with_the_output() {
    let mut session = watched_at_100();
    watched_run_at(&mut session, 150, 200);
    session.timeline.set_offset(200);
    session.timeline.set_private(true);

    watched_run_at(&mut session, 250, 300);

    assert_eq!(
        session.timeline.saved_private(),
        [PrivateSpan {
            from: 100,
            to: None
        }]
    );
}
