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
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::timeline::structured::copy::Extract;
    use crate::timeline::structured::state::ViewState;
    use crate::timeline::testing::Session;

    /// Runs the thread's loop on `requests` and returns its answers.
    fn answers(requests: Vec<(BlockId, String)>) -> Vec<(PaneId, BlockId, Detection)> {
        let (sender, receiver) = mpsc::channel();
        for (block, text) in requests {
            let request = Request::Analyze {
                pane: PaneId(1),
                block,
                text,
            };
            sender.send(request).expect("receiver alive");
        }
        drop(sender);
        let answers = RefCell::new(Vec::new());
        run(&receiver, |answer| {
            if let Answer::Detected(pane, block, detection) = answer {
                answers.borrow_mut().push((pane, block, detection));
            }
            true
        });
        answers.into_inner()
    }

    fn format(detection: &Detection) -> Option<Format> {
        match detection {
            Detection::Found(format, ..) => Some(*format),
            _ => None,
        }
    }

    #[test]
    fn a_shown_block_is_queued_once_and_gets_its_format() {
        let mut session = Session::sized(40, 10, 1000);
        session.command("cat", &["{\"a\": 1}"], 0);
        session.command("true", &[], 0);
        session.command("echo", &["plain text"], 0);
        let ids = [BlockId(0), BlockId(1), BlockId(2)];

        let queued = session.timeline.queue_detection(ids);
        let queued_ids: Vec<BlockId> = queued.iter().map(|(id, _)| *id).collect();
        assert_eq!(queued_ids, [BlockId(0), BlockId(2)]);
        assert!(session.timeline.queue_detection(ids).is_empty());

        for (pane, block, detection) in answers(queued) {
            assert_eq!(pane, PaneId(1));
            session.timeline.set_detection(block, detection);
        }
        let of = |id| {
            &session
                .timeline
                .block(id)
                .expect("block")
                .structured
                .detection
        };
        assert_eq!(format(of(BlockId(0))), Some(Format::Json));
        assert!(matches!(of(BlockId(0)), Detection::Found(_, _, 8)));
        assert_eq!(*of(BlockId(1)), Detection::None);
        assert_eq!(*of(BlockId(2)), Detection::None);
    }

    #[test]
    fn the_answer_for_an_evicted_block_is_ignored() {
        // A scrollback of 4 rows keeps the last two blocks only.
        let mut session = Session::new(4);
        session.command("a", &["1"], 0);
        let queued = session.timeline.queue_detection([BlockId(0)]);
        session.command("b", &["1"], 0);
        session.command("c", &["1"], 0);
        for (_, block, detection) in answers(queued) {
            session.timeline.set_detection(block, detection);
        }
        assert!(session.timeline.block(BlockId(0)).is_none());
    }

    #[test]
    fn the_current_block_is_analyzed_once_finished() {
        let mut session = Session::sized(40, 10, 1000);
        session.feed(&format!(
            "$ cat\r\n{}a,b\r\n1,2\r\n",
            crate::timeline::testing::start("cat")
        ));
        let id = session.timeline.current().id;
        assert!(session.timeline.queue_detection([id]).is_empty());
        assert_eq!(
            session.timeline.current().structured.detection,
            Detection::Pending
        );

        session.feed(&crate::timeline::testing::end(0));
        let queued = session.timeline.queue_detection([id]);
        assert_eq!(queued, [(id, "a,b\n1,2".to_owned())]);
    }

    /// The grid keeps tabs: the copied text of a tab separated output is still one.
    #[test]
    fn a_tab_separated_output_is_detected() {
        let mut session = Session::sized(40, 10, 1000);
        session.command("cat", &["name\tage", "ada\t36"], 0);
        let queued = session.timeline.queue_detection([BlockId(0)]);
        assert_eq!(queued[0].1, "name\tage\nada\t36");
        assert_eq!(
            format(&detection(&queued[0].1, detect(&queued[0].1))),
            Some(Format::Tsv)
        );
    }

    #[test]
    fn the_running_command_is_answered_apart() {
        let (sender, receiver) = mpsc::channel();
        let request = Request::AnalyzeLive {
            pane: PaneId(1),
            block: BlockId(0),
            text: "a,b\n1,2".to_owned(),
            known: None,
        };
        sender.send(request).expect("receiver alive");
        drop(sender);
        let found = RefCell::new(None);
        run(&receiver, |answer| {
            if let Answer::Live(.., detection) = answer {
                *found.borrow_mut() = format(&detection);
            }
            true
        });
        assert_eq!(found.into_inner(), Some(Format::Csv));
    }

    #[test]
    fn a_large_copy_is_made_by_the_thread() {
        let text = "a,b\n1,2".to_owned();
        let (format, data) = detect(&text).expect("table");
        let job = Job {
            state: ViewState::new(&data),
            data: Arc::new(data),
            format,
            what: Extract::Cell { row: 0, column: 1 },
            text,
        };
        let (sender, receiver) = mpsc::channel();
        sender
            .send(Request::Copy(Box::new(job)))
            .expect("receiver alive");
        drop(sender);
        let copied = RefCell::new(None);
        run(&receiver, |answer| {
            if let Answer::Copied(text) = answer {
                *copied.borrow_mut() = Some(text);
            }
            true
        });
        assert_eq!(copied.into_inner().as_deref(), Some("2"));
    }
}
