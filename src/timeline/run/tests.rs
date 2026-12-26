use super::*;

#[test]
fn a_command_runs_only_once_the_shell_has_put_the_line_aside() {
    let now = Instant::now();
    let mut run = LineRun::default();
    assert!(run.request("ls".to_owned(), now));
    assert!(!run.request("rm".to_owned(), now), "one at a time");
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
    run.request("ls".to_owned(), now);
    run.stashed(now + ANSWER_DELAY);
    assert_eq!(run.take(true), None);
    // An unanswered request does not block the next one.
    run.request("ls".to_owned(), now);
    assert!(run.request("pwd".to_owned(), now + ANSWER_DELAY));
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
