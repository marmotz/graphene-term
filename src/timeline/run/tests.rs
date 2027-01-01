use super::*;

#[test]
fn a_command_runs_only_once_the_shell_has_put_the_line_aside() {
    let now = Instant::now();
    let mut run = LineRun::default();
    assert!(run.request("ls".to_owned(), None, now));
    assert!(!run.request("rm".to_owned(), None, now), "one at a time");
    assert_eq!(run.take(true), None);
    run.stashed(now);
    assert_eq!(run.take(false), Some(LineAction::Run("ls".to_owned())));
    assert_eq!(run.take(true), None);
}

#[test]
fn a_late_or_unasked_answer_runs_nothing() {
    let now = Instant::now();
    let mut run = LineRun::default();
    run.stashed(now);
    assert_eq!(run.take(true), None);
    run.request("ls".to_owned(), None, now);
    run.stashed(now + ANSWER_DELAY);
    assert_eq!(run.take(true), None);
    // An unanswered request does not block the next one.
    run.request("ls".to_owned(), None, now);
    assert!(run.request("pwd".to_owned(), None, now + ANSWER_DELAY));
    run.new_line(false);
    run.stashed(now + ANSWER_DELAY);
    assert_eq!(run.take(true), None, "the line it was for is gone");
}

#[test]
fn the_line_is_asked_back_once_the_line_editor_reads() {
    let mut run = LineRun::default();
    run.new_line(true);
    assert_eq!(run.take(false), None);
    assert_eq!(run.take(true), Some(LineAction::Restore));
    assert_eq!(run.take(true), None);
}

/// A command of `/tmp/a` once the shell has put the line aside.
fn entering(now: Instant) -> LineRun {
    let mut run = LineRun::default();
    assert!(run.request("ls".to_owned(), Some("/tmp/a".to_owned()), now));
    run.stashed(now);
    assert_eq!(run.take(false), None, "the path is pasted, never typed");
    assert_eq!(run.take(true), Some(LineAction::Enter("/tmp/a".to_owned())));
    run
}

#[test]
fn a_command_of_a_directory_runs_once_the_shell_is_there() {
    let now = Instant::now();
    let mut run = entering(now);
    assert_eq!(run.take(true), None);
    assert!(!run.request("rm".to_owned(), None, now), "one at a time");
    run.entered(true, now);
    assert_eq!(
        run.take(false),
        None,
        "typed as keys, it would not be the same"
    );
    assert_eq!(run.take(true), Some(LineAction::Run("ls".to_owned())));
    assert_eq!(run.take(true), None);
    assert_eq!(run.take_failure(), None);
}

#[test]
fn a_directory_not_entered_runs_nothing_and_asks_the_line_back() {
    let now = Instant::now();
    let mut run = entering(now);
    run.entered(false, now);
    assert_eq!(run.take_failure(), Some("/tmp/a".to_owned()));
    assert_eq!(run.take_failure(), None);
    assert_eq!(run.take(true), Some(LineAction::Restore));
    assert_eq!(run.take(true), None);
}

#[test]
fn a_late_or_unasked_entered_runs_nothing() {
    let now = Instant::now();
    let mut run = entering(now);
    run.entered(true, now + ANSWER_DELAY);
    assert_eq!(run.take(true), None);
    // Asked for nothing, or before the line was put aside.
    run.entered(true, now);
    run.request("ls".to_owned(), Some("/tmp/a".to_owned()), now);
    run.entered(true, now);
    assert_eq!(run.take(true), None);
    let mut run = entering(now);
    run.new_line(false);
    run.entered(true, now);
    assert_eq!(run.take(true), None);
}

#[test]
fn nothing_else_is_asked_until_the_line_is_back() {
    let now = Instant::now();
    let mut run = LineRun::default();
    assert!(run.is_idle(now));
    run.request("ls".to_owned(), None, now);
    assert!(!run.is_idle(now));
    assert!(run.is_idle(now + ANSWER_DELAY));
    run.stashed(now);
    assert!(!run.is_idle(now), "the command is not written yet");
    run.take(true);
    assert!(run.is_idle(now));
    run.new_line(true);
    assert!(!run.is_idle(now), "the line is not put back yet");
    run.take(true);
    assert!(run.is_idle(now));
}
