//! The `structured` thread of a window: parses the outputs away from the UI thread.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use winit::event_loop::EventLoopProxy;

use crate::terminal::{PaneId, UserEvent};
use crate::timeline::BlockId;
use crate::timeline::structured::Detection;
use crate::timeline::structured::detect::detect;

/// The output of a block to analyze.
struct Request {
    pane: PaneId,
    block: BlockId,
    text: String,
}

fn analyze(text: &str) -> Detection {
    match detect(text) {
        Some((format, data)) => Detection::Found(format, Arc::new(data), text.len()),
        None => Detection::None,
    }
}

/// Answers the requests until the handle is dropped or `send` fails.
fn run(receiver: &Receiver<Request>, send: impl Fn(PaneId, BlockId, Detection) -> bool) {
    for request in receiver {
        if !send(request.pane, request.block, analyze(&request.text)) {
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
                run(&receiver, |pane, block, detection| {
                    proxy
                        .send_event(UserEvent::Structured(pane, block, detection))
                        .is_ok()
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
        let request = Request { pane, block, text };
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
    use crate::timeline::structured::Format;
    use crate::timeline::testing::Session;

    /// Runs the thread's loop on `requests` and returns its answers.
    fn answers(requests: Vec<(BlockId, String)>) -> Vec<(PaneId, BlockId, Detection)> {
        let (sender, receiver) = mpsc::channel();
        for (block, text) in requests {
            let request = Request {
                pane: PaneId(1),
                block,
                text,
            };
            sender.send(request).expect("receiver alive");
        }
        drop(sender);
        let answers = RefCell::new(Vec::new());
        run(&receiver, |pane, block, detection| {
            answers.borrow_mut().push((pane, block, detection));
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
        assert_eq!(format(&analyze(&queued[0].1)), Some(Format::Tsv));
    }
}
