//! The `filter` thread of a window: applies the steps of the filters away from the UI
//! thread. It is not the `structured` thread, so that a slow filter never delays the
//! detection of the formats.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use winit::event_loop::EventLoopProxy;

use crate::terminal::{PaneId, UserEvent};
use crate::timeline::BlockId;
use crate::timeline::filter::Step;
use crate::timeline::filter::apply::{self, FilterResult, LogicalLine};

/// The stack of the thread.
const STACK_SIZE: usize = 32 << 20;

/// The lines of an output to filter.
pub struct Request {
    pub pane: PaneId,
    pub block: BlockId,
    /// The generation of the steps, given back with the answer.
    pub generation: u64,
    pub lines: Vec<Arc<LogicalLine>>,
    pub steps: Vec<Step>,
    /// The command is still running: its output may end in the middle of a value.
    pub running: bool,
}

/// What the steps of a [`Request`] give.
#[derive(Debug)]
pub struct Answer {
    pub generation: u64,
    pub result: FilterResult,
}

/// Answers the requests until the handle is dropped or `send` fails.
fn run(receiver: &Receiver<Request>, send: impl Fn(PaneId, BlockId, Answer) -> bool) {
    for request in receiver {
        let answer = Answer {
            generation: request.generation,
            result: if request.running {
                apply::apply_running(&request.lines, &request.steps)
            } else {
                apply::apply(&request.lines, &request.steps)
            },
        };
        if !send(request.pane, request.block, answer) {
            return;
        }
    }
}

/// The handle of the `filter` thread of a window; the thread ends with it.
pub struct FilterWorker {
    sender: Option<Sender<Request>>,
}

impl FilterWorker {
    /// Starts the thread; without it, the filters of running commands keep their first
    /// result and it is only logged.
    pub fn spawn(proxy: EventLoopProxy<UserEvent>) -> Self {
        let (sender, receiver) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("filter".to_owned())
            // `jaq` reads, compares and drops nested values by recursion.
            .stack_size(STACK_SIZE)
            .spawn(move || {
                run(&receiver, |pane, block, answer| {
                    proxy
                        .send_event(UserEvent::Filtered(pane, block, answer))
                        .is_ok()
                });
            });
        if let Err(error) = &spawned {
            log::warn!("cannot start the filter thread: {error}");
        }
        FilterWorker {
            sender: spawned.ok().map(|_| sender),
        }
    }

    /// Filters the lines of `request`; the answer is a [`UserEvent::Filtered`].
    pub fn filter(&self, request: Request) {
        if let Some(sender) = &self.sender
            && sender.send(request).is_err()
        {
            log::warn!("the filter thread is gone");
        }
    }
}

#[cfg(test)]
mod tests;
