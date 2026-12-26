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
