//! The `structured` thread of a window: parses the outputs away from the UI thread.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use winit::event_loop::EventLoopProxy;

use crate::terminal::{PaneId, UserEvent};
use crate::timeline::BlockId;
use crate::timeline::structured::copy::Job;
use crate::timeline::structured::detect::{detect, detect_live};
use crate::timeline::structured::{Data, Detection, Format};

/// What the thread is asked for.
enum Request {
    /// The output of a block to analyze.
    Analyze {
        pane: PaneId,
        block: BlockId,
        text: String,
    },
    /// The output of a running command, read line by line.
    AnalyzeLive {
        pane: PaneId,
        block: BlockId,
        text: String,
        known: Option<Format>,
    },
    /// A copy too large to be made on the UI thread.
    Copy(Box<Job>),
}

/// What it answers.
enum Answer {
    Detected(PaneId, BlockId, Detection),
    Live(PaneId, BlockId, Detection),
    /// The text of a copy, for the clipboard.
    Copied(String),
}

fn detection(text: &str, found: Option<(Format, Data)>) -> Detection {
    match found {
        Some((format, data)) => Detection::Found(format, Arc::new(data), text.len()),
        None => Detection::None,
    }
}

/// Answers the requests until the handle is dropped or `send` fails.
fn run(receiver: &Receiver<Request>, send: impl Fn(Answer) -> bool) {
    for request in receiver {
        let answer = match request {
            Request::Analyze { pane, block, text } => {
                Answer::Detected(pane, block, detection(&text, detect(&text)))
            }
            Request::AnalyzeLive {
                pane,
                block,
                text,
                known,
            } => Answer::Live(pane, block, detection(&text, detect_live(&text, known))),
            Request::Copy(job) => match job.run() {
                Some(text) => Answer::Copied(text),
                None => {
                    log::warn!("nothing to copy: {:?}", job.what);
                    continue;
                }
            },
        };
        if !send(answer) {
            return;
        }
    }
}

/// The handle of the `structured` thread of a window; the thread ends with it.
pub struct StructuredWorker {
    sender: Option<Sender<Request>>,
}

impl StructuredWorker {
    /// Starts the thread; without it, formats are not detected and it is only logged.
    pub fn spawn(proxy: EventLoopProxy<UserEvent>) -> Self {
        let (sender, receiver) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("structured".to_owned())
            .spawn(move || {
                run(&receiver, |answer| {
                    let event = match answer {
                        Answer::Detected(pane, block, detection) => {
                            UserEvent::Structured(pane, block, detection)
                        }
                        Answer::Live(pane, block, detection) => {
                            UserEvent::StructuredLive(pane, block, detection)
                        }
                        Answer::Copied(text) => UserEvent::StructuredCopy(text),
                    };
                    proxy.send_event(event).is_ok()
                });
            });
        if let Err(error) = &spawned {
            log::warn!("cannot start the structured thread: {error}");
        }
        StructuredWorker {
            sender: spawned.ok().map(|_| sender),
        }
    }

    /// Analyzes `text`; the answer is a [`UserEvent::Structured`].
    pub fn analyze(&self, pane: PaneId, block: BlockId, text: String) {
        self.send(Request::Analyze { pane, block, text });
    }

    /// Analyzes the output of a running command; the answer is a
    /// [`UserEvent::StructuredLive`].
    pub fn analyze_live(&self, pane: PaneId, block: BlockId, text: String, known: Option<Format>) {
        self.send(Request::AnalyzeLive {
            pane,
            block,
            text,
            known,
        });
    }

    /// Makes the copy of `job`; the answer is a [`UserEvent::StructuredCopy`].
    pub fn copy(&self, job: Job) {
        self.send(Request::Copy(Box::new(job)));
    }

    fn send(&self, request: Request) {
        if let Some(sender) = &self.sender
            && sender.send(request).is_err()
        {
            log::warn!("the structured thread is gone");
        }
    }
}

#[cfg(test)]
mod tests;
