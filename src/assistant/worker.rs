//! The thread of a request, and the events it hands to the UI thread.

use std::io;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use winit::event_loop::EventLoopProxy;

use crate::assistant::RequestId;
use crate::assistant::provider::{Cancel, Event, Failure, Provider, Request};
use crate::terminal::{PaneId, UserEvent};

/// Texts received within this delay reach the UI thread together, which then redraws
/// once for them.
const GROUP: Duration = Duration::from_millis(30);

/// Where the events of the request `id` of `pane` go: to the UI thread.
#[expect(dead_code, reason = "used by the assistant panel (#349)")]
pub fn to_ui(
    proxy: EventLoopProxy<UserEvent>,
    pane: PaneId,
    id: RequestId,
) -> impl FnMut(Event) + Send + 'static {
    move |event| {
        #[expect(
            clippy::let_underscore_must_use,
            reason = "it only fails once the application is closing"
        )]
        let _ = proxy.send_event(UserEvent::Assistant(pane, id, event));
    }
}

/// Runs `request` on a thread of its own. `emit` receives nothing once cancelled; the
/// thread then ends at the next read of the provider.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the assistant panel (#349)")
)]
pub fn spawn(
    provider: Box<dyn Provider>,
    request: Request,
    cancel: Cancel,
    emit: impl FnMut(Event) + Send + 'static,
) -> io::Result<()> {
    thread::Builder::new()
        .name("assistant".to_owned())
        .spawn(move || run(provider, request, cancel, emit))
        .map(drop)
}

/// The provider runs on a second thread, so that a text never waits for the next one to
/// be handed over.
fn run(provider: Box<dyn Provider>, request: Request, cancel: Cancel, mut emit: impl FnMut(Event)) {
    let (sender, receiver) = mpsc::channel();
    let requested = cancel.clone();
    let reader = thread::Builder::new()
        .name("assistant-read".to_owned())
        .spawn(move || {
            provider.run(&request, &requested, &mut |event| {
                #[expect(
                    clippy::let_underscore_must_use,
                    reason = "nobody listens after the last event"
                )]
                let _ = sender.send(event);
            });
        });
    if let Err(error) = reader {
        log::warn!("cannot start the assistant thread: {error}");
    }
    relay(&receiver, &cancel, GROUP, &mut emit);
}

/// Hands the events over to `emit`, texts grouped over `group`, until the last one.
fn relay(
    receiver: &Receiver<Event>,
    cancel: &Cancel,
    group: Duration,
    emit: &mut dyn FnMut(Event),
) {
    let mut text = String::new();
    let mut deadline = Instant::now();
    let mut emit = |event| {
        if !cancel.is_cancelled() {
            emit(event);
        }
    };
    loop {
        let event = if text.is_empty() {
            receiver.recv().map_err(|_| RecvTimeoutError::Disconnected)
        } else {
            receiver.recv_timeout(deadline.saturating_duration_since(Instant::now()))
        };
        match event {
            Ok(Event::Text(more)) => {
                if text.is_empty() {
                    deadline = Instant::now() + group;
                }
                text.push_str(&more);
                if Instant::now() < deadline {
                    continue;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Ok(last) => {
                if !text.is_empty() {
                    emit(Event::Text(text));
                }
                if let Event::Failed(failure) = &last {
                    log::warn!("assistant request failed: {failure}");
                }
                return emit(last);
            }
            // The provider ended without a last event.
            Err(RecvTimeoutError::Disconnected) => {
                if !text.is_empty() {
                    emit(Event::Text(text));
                }
                return emit(Event::Failed(Failure::Interrupted));
            }
        }
        if !text.is_empty() {
            emit(Event::Text(std::mem::take(&mut text)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake(Vec<Event>);

    impl Provider for Fake {
        fn locality(&self) -> crate::assistant::provider::Locality {
            crate::assistant::provider::Locality::Local
        }

        fn run(&self, _: &Request, _: &Cancel, emit: &mut dyn FnMut(Event)) {
            self.0.iter().cloned().for_each(emit);
        }
    }

    fn text(text: &str) -> Event {
        Event::Text(text.to_owned())
    }

    /// The events `relay` hands over for `events`, all there before it starts.
    fn relayed(events: &[Event], cancel: &Cancel) -> Vec<Event> {
        let (sender, receiver) = mpsc::channel();
        for event in events {
            sender.send(event.clone()).expect("listening");
        }
        drop(sender);
        let mut relayed = Vec::new();
        relay(&receiver, cancel, Duration::from_secs(60), &mut |event| {
            relayed.push(event);
        });
        relayed
    }

    #[test]
    fn texts_close_in_time_are_handed_over_together() {
        let events = [text("a"), text("b"), Event::Done];
        assert_eq!(
            relayed(&events, &Cancel::default()),
            [text("ab"), Event::Done]
        );
    }

    #[test]
    fn a_text_does_not_wait_for_the_next_event() {
        let (sender, receiver) = mpsc::channel();
        let (seen, events) = mpsc::channel();
        let thread = thread::spawn(move || {
            relay(&receiver, &Cancel::default(), GROUP, &mut |event| {
                seen.send(event).expect("listening");
            });
        });
        sender.send(text("a")).expect("listening");
        let first = events.recv_timeout(Duration::from_secs(10));
        assert_eq!(first, Ok(text("a")));
        sender.send(Event::Done).expect("listening");
        assert_eq!(events.recv(), Ok(Event::Done));
        thread.join().expect("relay");
    }

    #[test]
    fn a_provider_without_a_last_event_is_interrupted() {
        assert_eq!(
            relayed(&[text("a")], &Cancel::default()),
            [text("a"), Event::Failed(Failure::Interrupted)]
        );
    }

    #[test]
    fn nothing_is_handed_over_once_cancelled() {
        let cancel = Cancel::default();
        cancel.cancel();
        assert_eq!(relayed(&[text("a"), Event::Done], &cancel), []);
    }

    #[test]
    fn a_request_runs_on_its_thread() {
        let (seen, events) = mpsc::channel();
        let request = Request {
            system: String::new(),
            messages: Vec::new(),
        };
        let provider = Box::new(Fake(vec![text("a"), Event::Done]));
        spawn(provider, request, Cancel::default(), move |event| {
            seen.send(event).expect("listening");
        })
        .expect("a thread");
        let events: Vec<_> = events.iter().collect();
        assert_eq!(events, [text("a"), Event::Done]);
    }
}
