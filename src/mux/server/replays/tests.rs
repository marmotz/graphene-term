use super::super::wake::Wake;
use super::*;
use crate::mux::control::TextRange;

const A: ClientId = ClientId(1);
const B: ClientId = ClientId(2);

fn job(client: ClientId, pane: u64, action: Action, deadline: Instant) -> Job {
    Job {
        client,
        request: 1,
        pane: ServerPaneId(pane),
        uuid: Uuid::from_u128(pane.into()),
        action,
        deadline,
    }
}

fn read() -> Action {
    Action::GetText {
        range: TextRange::Screen,
        ansi: false,
    }
}

fn keys() -> Action {
    Action::SendKey {
        keys: vec!["up".into()],
    }
}

/// Waits for the thread of `running` to wake the loop up.
fn wait(wake: &Wake) {
    let mut fd = libc::pollfd {
        fd: wake.fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: `fd` is one valid entry.
    assert_eq!(unsafe { libc::poll(&mut fd, 1, 10_000) }, 1);
    wake.drain();
}

#[test]
fn a_replay_that_ends_or_panics_wakes_the_loop_and_frees_the_place() {
    let wake = Wake::new().unwrap();
    let done = Ok(Outcome::Answer(Reply::Done));
    for (expected, panics) in [(done, false), (Err(ControlError::ReplayFailed), true)] {
        let outcome = expected.clone();
        let replay = move || {
            assert!(!panics, "a replay that panics");
            outcome
        };
        let mut replays = Replays {
            running: Some(Running {
                job: Some(job(A, 1, read(), Instant::now())),
                outcome: start(wake.notifier().unwrap(), replay).unwrap(),
            }),
            ..Replays::default()
        };
        wait(&wake);
        let (ended, outcome) = replays.ended().unwrap();
        assert!(ended.is_some());
        assert_eq!(outcome, expected);
        assert!(replays.running.is_none() && replays.ended().is_none());
    }
}

#[test]
fn a_replay_given_up_keeps_its_place_until_it_ends() {
    let now = Instant::now();
    let (sender, outcome) = mpsc::channel();
    let mut replays = Replays {
        running: Some(Running {
            job: Some(job(A, 1, read(), now + REPLAY_TIMEOUT)),
            outcome,
        }),
        queue: VecDeque::from([
            job(A, 2, read(), now + REPLAY_TIMEOUT),
            job(B, 3, read(), now + REPLAY_TIMEOUT),
            job(B, 4, read(), now + REPLAY_TIMEOUT * 2),
        ]),
    };
    assert_eq!(replays.timeout(now), Some(REPLAY_TIMEOUT));
    // The client `A` left: nobody to answer.
    assert!(replays.give_up(now, |client| client == B).is_empty());
    assert!(replays.ended().is_none() && replays.running.is_some());
    assert_eq!(replays.queue.len(), 2);

    let late = replays.give_up(now + REPLAY_TIMEOUT, |_| true);
    let panes: Vec<_> = late.iter().map(|job| job.pane.0).collect();
    assert_eq!(panes, [3]);
    assert_eq!(replays.queue.len(), 1);

    sender.send(Ok(Outcome::Type(vec![1]))).unwrap();
    assert!(matches!(replays.ended(), Some((None, Ok(_)))));
    assert!(replays.running.is_none());
}

#[test]
fn a_text_waits_only_for_what_is_typed_before_it_in_its_pane() {
    let now = Instant::now();
    let mut replays = Replays {
        queue: VecDeque::from([job(A, 1, read(), now), job(A, 2, keys(), now)]),
        ..Replays::default()
    };
    assert!(!replays.types_in(ServerPaneId(1)));
    assert!(replays.types_in(ServerPaneId(2)));
    let (_sender, outcome) = mpsc::channel();
    replays.running = Some(Running {
        job: replays.queue.pop_back(),
        outcome,
    });
    assert!(replays.types_in(ServerPaneId(2)));
    assert_eq!(Replays::default().timeout(now), None);
}
