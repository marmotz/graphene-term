use super::*;

fn state(status: Status) -> State {
    State::new(
        BlockId(0),
        "make test".to_owned(),
        Some("/work".into()),
        "/work".into(),
        status,
    )
}

/// Requests, starts in block `block` and ends the due run with `status`.
fn run(watch: &mut State, block: u64, status: Status) -> Option<bool> {
    let now = Instant::now();
    assert!(watch.due(now));
    watch.requested(now);
    watch.started(BlockId(block));
    watch.ended(status)
}

#[test]
fn the_first_run_is_due_at_once() {
    let watch = state(Status::Success);
    assert!(watch.due(Instant::now()));
    assert_eq!(watch.shown(), BlockId(0));
}

#[test]
fn changes_during_a_run_give_one_run_after_it() {
    let now = Instant::now();
    let mut watch = state(Status::Success);
    watch.requested(now);
    assert!(!watch.due(now), "nothing changed since");
    watch.started(BlockId(1));
    watch.changed();
    watch.changed();
    assert!(!watch.due(now), "the command still runs");
    watch.ended(Status::Success);
    assert!(watch.due(now));
    watch.requested(now);
    watch.started(BlockId(2));
    watch.ended(Status::Success);
    assert!(!watch.due(now), "the two changes gave one run");
}

#[test]
fn the_indicator_follows_the_runs() {
    let mut watch = state(Status::Success);
    run(&mut watch, 3, Status::Success);
    assert_eq!(watch.shown(), BlockId(3));
}

#[test]
fn a_command_the_watch_did_not_send_is_not_one_of_its_runs() {
    let mut watch = state(Status::Success);
    watch.started(BlockId(7));
    assert_eq!(watch.shown(), BlockId(0));
    assert_eq!(watch.ended(Status::Failure(1)), None);
}

#[test]
fn a_request_the_shell_never_ran_is_given_up() {
    let now = Instant::now();
    let mut watch = state(Status::Success);
    watch.requested(now);
    watch.changed();
    assert!(!watch.due(now));
    assert!(watch.due(now + START_DELAY));
}

#[test]
fn only_a_change_between_success_and_failure_is_told() {
    let mut watch = state(Status::Success);
    let mut told = Vec::new();
    for (block, status) in [
        Status::Success,
        Status::Failure(1),
        Status::Failure(2),
        Status::Unknown,
        Status::Success,
        Status::Success,
    ]
    .into_iter()
    .enumerate()
    {
        watch.changed();
        told.push(run(&mut watch, block as u64, status));
    }
    let told: Vec<bool> = told.into_iter().flatten().collect();
    assert_eq!(told, [false, true, false, false, true, false]);
}

#[test]
fn without_a_known_result_before_nothing_is_told() {
    let mut watch = state(Status::Unknown);
    assert_eq!(run(&mut watch, 1, Status::Failure(1)), Some(false));
}

#[test]
fn each_watch_has_its_own_id() {
    assert_ne!(state(Status::Success).id(), state(Status::Success).id());
}

#[test]
fn each_run_replaces_the_one_before_never_the_watched_block() {
    let now = Instant::now();
    let mut watch = state(Status::Success);
    watch.requested(now);
    assert_eq!(watch.started(BlockId(1)), None);
    watch.ended(Status::Success);
    assert_eq!(watch.started(BlockId(9)), None, "not requested");
    watch.requested(now);
    assert_eq!(watch.started(BlockId(2)), Some(BlockId(1)));
}
