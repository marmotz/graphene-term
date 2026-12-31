use std::cell::RefCell;

use alacritty_terminal::term::cell::Cell;

use super::*;
use crate::input::line_edit::LineEdit;
use crate::timeline::filter::TextStep;

fn line(text: &str) -> Arc<LogicalLine> {
    let cells = text
        .chars()
        .map(|c| Cell {
            c,
            ..Cell::default()
        })
        .collect();
    Arc::new(LogicalLine::new(cells))
}

#[test]
fn each_request_is_answered_with_its_generation_and_its_result() {
    let (sender, receiver) = mpsc::channel();
    let step = Step::Text(TextStep {
        pattern: LineEdit::new("b"),
        ..TextStep::default()
    });
    for generation in [3, 4] {
        let request = Request {
            pane: PaneId(1),
            block: BlockId(2),
            generation,
            lines: vec![line("abc"), line("xyz")],
            steps: vec![step.clone()],
        };
        sender.send(request).expect("receiver alive");
    }
    drop(sender);
    let answers = RefCell::new(Vec::new());
    run(&receiver, |pane, block, answer| {
        answers.borrow_mut().push((pane, block, answer));
        true
    });
    let answers = answers.into_inner();
    let generations: Vec<u64> = answers
        .iter()
        .map(|(.., answer)| answer.generation)
        .collect();
    assert_eq!(generations, [3, 4]);
    let (pane, block, answer) = &answers[0];
    assert_eq!((*pane, *block), (PaneId(1), BlockId(2)));
    assert_eq!(answer.result.total, 2);
    let shown: Vec<&str> = answer
        .result
        .lines
        .iter()
        .map(|line| line.text.as_str())
        .collect();
    assert_eq!(shown, ["abc"]);
}
