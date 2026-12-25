//! What `graphene ctl` types and reads in the panes of the detached windows.
//!
//! Nobody parses the output of a detached pane: its journal is replayed when an action
//! needs its screen, its blocks or its keyboard mode
//! ([`headless`](crate::mux::control::headless)). A replay takes a second or so for a full
//! journal, so it runs in a thread of its own, on a copy, and wakes the loop up when it
//! ends. One runs at a time, for the memory it takes; the others wait in order.

use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

use uuid::Uuid;

use super::registry::ClientId;
use super::wake::Notifier;
use super::{Server, pty_size};
use crate::mux::control::headless::{self, Outcome, Recording};
use crate::mux::control::typing::typed_text;
use crate::mux::control::{Action, ControlError, Reply, Target};
use crate::mux::layout::{Layout, PaneLayout};
use crate::mux::protocol::{PtySize, ServerPaneId};
use crate::terminal::tmux::detect::{ends_inside, starts_inside};

/// How long an action may wait for its replay, the ones before it included.
const REPLAY_TIMEOUT: Duration = Duration::from_secs(10);

/// An action on a detached pane.
struct Job {
    client: ClientId,
    request: u64,
    pane: ServerPaneId,
    /// The id of the pane, to relay the action when its window was taken back meanwhile.
    uuid: Uuid,
    action: Action,
    deadline: Instant,
}

impl Job {
    /// Whether it types in its pane, which keeps the order of what is typed.
    fn types(&self) -> bool {
        matches!(
            self.action,
            Action::SendKey { .. } | Action::SendText { .. }
        )
    }
}

/// The replay in progress.
struct Running {
    /// `None` once given up: the thread cannot be stopped, and the next replay waits for
    /// its end.
    job: Option<Job>,
    outcome: Receiver<Result<Outcome, ControlError>>,
}

/// The actions waiting for a replay, oldest first.
#[derive(Default)]
pub(super) struct Replays {
    running: Option<Running>,
    queue: VecDeque<Job>,
}

impl Replays {
    fn jobs(&self) -> impl Iterator<Item = &Job> {
        self.running
            .iter()
            .filter_map(|running| running.job.as_ref())
            .chain(&self.queue)
    }

    /// How long the loop may sleep before an action must be given up, `None` when nothing
    /// waits.
    pub(super) fn timeout(&self, now: Instant) -> Option<Duration> {
        self.jobs()
            .map(|job| job.deadline.saturating_duration_since(now))
            .min()
    }

    /// Whether something is still to be typed in `pane`.
    fn types_in(&self, pane: ServerPaneId) -> bool {
        self.jobs().any(|job| job.pane == pane && job.types())
    }

    /// Takes out the actions of the clients that left, and those whose time is up at
    /// `now`, to be refused.
    fn give_up(&mut self, now: Instant, connected: impl Fn(ClientId) -> bool) -> Vec<Job> {
        let mut late = Vec::new();
        let mut keep = |job: Job| {
            if !connected(job.client) {
                return None;
            }
            if now >= job.deadline {
                late.push(job);
                return None;
            }
            Some(job)
        };
        if let Some(running) = &mut self.running {
            running.job = running.job.take().and_then(&mut keep);
        }
        self.queue = std::mem::take(&mut self.queue)
            .into_iter()
            .filter_map(keep)
            .collect();
        late
    }

    /// The replay that ended, with its action unless it was given up. A thread that
    /// stopped without an outcome panicked.
    fn ended(&mut self) -> Option<(Option<Job>, Result<Outcome, ControlError>)> {
        let outcome = match self.running.as_ref()?.outcome.try_recv() {
            Ok(outcome) => outcome,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => {
                log::error!("the replay of a detached pane failed");
                Err(ControlError::ReplayFailed)
            }
        };
        Some((self.running.take()?.job, outcome))
    }
}

/// Wakes the loop up when dropped, at the end of the thread even if it panics, once the
/// outcome is sent or its channel closed.
struct Done {
    outcome: Option<Sender<Result<Outcome, ControlError>>>,
    notifier: Notifier,
}

impl Drop for Done {
    fn drop(&mut self) {
        self.outcome = None;
        self.notifier.replay();
    }
}

/// Does `replay` in a thread, whose end `notifier` tells.
fn start(
    notifier: Notifier,
    replay: impl FnOnce() -> Result<Outcome, ControlError> + Send + 'static,
) -> std::io::Result<Receiver<Result<Outcome, ControlError>>> {
    let (sender, receiver) = mpsc::channel();
    let done = Done {
        outcome: Some(sender),
        notifier,
    };
    std::thread::Builder::new()
        .name("mux-control-replay".into())
        .spawn(move || {
            let outcome = replay();
            if let Some(sender) = &done.outcome
                && sender.send(outcome).is_err()
            {
                log::debug!("the server no longer waits for a replay");
            }
        })?;
    Ok(receiver)
}

impl Server {
    /// Does `action` on the detached `pane` for the request numbered `request` of
    /// `client`: at once to type a text, unless keys are still to be pressed before it;
    /// else [`Server::start_replays`] does it in its turn.
    pub(super) fn act_on_detached(
        &mut self,
        client: ClientId,
        request: u64,
        pane: ServerPaneId,
        action: Action,
    ) {
        let Some(uuid) = self.panes.get(&pane).map(|pane| pane.uuid) else {
            return self.answer(client, request, Err(ControlError::NotFound));
        };
        if let Action::SendText { text } = &action
            && !self.replays.types_in(pane)
        {
            let result = self.type_in(pane, typed_text(text).as_bytes());
            return self.answer(client, request, result);
        }
        self.replays.queue.push_back(Job {
            client,
            request,
            pane,
            uuid,
            action,
            deadline: Instant::now() + REPLAY_TIMEOUT,
        });
    }

    /// Writes `bytes` to the program of `pane`, after what waits to be written. Refused while
    /// `tmux -CC` runs in it, which would read them as its commands.
    fn type_in(&mut self, pane: ServerPaneId, bytes: &[u8]) -> Result<Reply, ControlError> {
        if self.controls_tmux(pane) {
            return Err(ControlError::TmuxControl);
        }
        let pane = self.panes.get_mut(&pane).ok_or(ControlError::NotFound)?;
        pane.input.extend(bytes);
        pane.flush_input();
        Ok(Reply::Done)
    }

    /// Whether the output of `pane` ends inside the protocol of `tmux -CC`.
    fn controls_tmux(&self, id: ServerPaneId) -> bool {
        let Some(pane) = self.panes.get(&id) else {
            return false;
        };
        let journal = &pane.journal;
        let inside = journal.is_truncated()
            && self.saved(id).is_some_and(|saved| saved.tmux_control)
            && starts_inside(&journal.replay().bytes);
        let (first, second) = journal.as_slices();
        ends_inside(inside, [first, second])
    }

    /// What the layout of its window keeps of the pane `id`, `None` for a pane without window.
    fn saved(&self, id: ServerPaneId) -> Option<PaneLayout> {
        let window = self.registry.get(self.registry.window_of_pane(id)?)?;
        Some(saved_pane(&window.layout, id))
    }

    /// Goes on with the actions on detached panes: answers the one whose replay ended and
    /// those whose time is up at `now`, then starts the next.
    pub(super) fn settle_replays(&mut self, now: Instant) {
        let clients = &self.clients;
        for job in self.replays.give_up(now, |id| clients.contains_key(&id)) {
            log::warn!("gave up the replay of the pane {}", job.pane.0);
            self.answer(job.client, job.request, Err(ControlError::ReplayTimeout));
        }
        if let Some((job, outcome)) = self.replays.ended()
            && let Some(job) = job
        {
            self.finish(job, outcome);
        }
        self.start_replays();
    }

    /// Does the actions first in the queue, until one needs a replay to end.
    pub(super) fn start_replays(&mut self) {
        while self.replays.running.is_none()
            && let Some(job) = self.replays.queue.pop_front()
        {
            self.begin(job);
        }
    }

    /// Whether the window of `pane` is attached, and its client does the actions.
    fn is_attached(&self, pane: ServerPaneId) -> bool {
        self.registry.client_of_pane(pane).is_some()
    }

    /// Has the window that took back the pane of `job` do its action.
    fn relay_job(&mut self, job: Job) {
        let target = Target {
            pane: Some(job.uuid),
            ..Target::default()
        };
        self.describe_windows(job.client, job.request, Some(job.action), target);
    }

    /// Does `job`, first of the queue: a text is typed, anything else needs a replay.
    fn begin(&mut self, job: Job) {
        if self.is_attached(job.pane) {
            return self.relay_job(job);
        }
        if let Action::SendText { text } = &job.action {
            let result = self.type_in(job.pane, typed_text(text).as_bytes());
            return self.answer(job.client, job.request, result);
        }
        let Some(recording) = self.recording(job.pane) else {
            return self.answer(job.client, job.request, Err(ControlError::NotFound));
        };
        let action = job.action.clone();
        let started = self.wake.notifier().and_then(|notifier| {
            start(notifier, move || {
                let config = crate::config::load().0.term_config();
                headless::run(&recording, config, &action)
            })
        });
        match started {
            Ok(outcome) => {
                self.replays.running = Some(Running {
                    job: Some(job),
                    outcome,
                });
            }
            Err(error) => {
                log::warn!("cannot replay a detached pane: {error}");
                self.answer(job.client, job.request, Err(ControlError::ReplayFailed));
            }
        }
    }

    /// Ends `job`, whose replay gave `outcome`. The text read stays good whatever became
    /// of the pane; the keys go to the window if it was taken back, for it knows the mode
    /// of the program by now.
    fn finish(&mut self, job: Job, outcome: Result<Outcome, ControlError>) {
        if job.types() && self.is_attached(job.pane) {
            return self.relay_job(job);
        }
        let result = outcome.and_then(|outcome| match outcome {
            Outcome::Answer(reply) => Ok(reply),
            Outcome::Type(bytes) => self.type_in(job.pane, &bytes),
        });
        self.answer(job.client, job.request, result);
    }

    /// A copy of what the server keeps of `pane`, `None` when it ended.
    fn recording(&self, id: ServerPaneId) -> Option<Recording> {
        let pane = self.panes.get(&id)?;
        let saved = self.saved(id)?;
        let size = pane.pty.size().map(pty_size).unwrap_or_else(|error| {
            log::debug!("cannot read the size of pane {}: {error}", id.0);
            PtySize::default()
        });
        Some(Recording {
            kept: pane.journal.kept().cloned().collect(),
            journal: pane.journal.replay(),
            size,
            saved,
        })
    }
}

/// What the layout blob `layout` keeps of `pane`: nothing for a pane opened after it was
/// written, whose blocks are then unknown.
fn saved_pane(layout: &str, pane: ServerPaneId) -> PaneLayout {
    Layout::from_blob(layout)
        .and_then(|layout| {
            layout
                .panes
                .into_iter()
                .flatten()
                .find(|saved| saved.pane == pane)
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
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
}
