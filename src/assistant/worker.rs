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
mod tests;
