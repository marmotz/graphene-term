use std::sync::Arc;

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::vte::ansi::{Color, NamedColor};

use super::*;
use crate::timeline::filter::apply::Note;
use crate::timeline::filter::{JqStep, TextStep};
use crate::timeline::testing::texts;

fn step(pattern: &str) -> Step {
    Step::Text(TextStep {
        pattern: LineEdit::new(pattern),
        before: LineEdit::new("0"),
        after: LineEdit::new("0"),
        ..TextStep::default()
    })
}

fn result(lines: &[&str]) -> FilterResult {
    let lines = lines
        .iter()
        .map(|line| {
            let cells = line
                .chars()
                .map(|c| Cell {
                    c,
                    fg: Color::Named(NamedColor::Red),
                    ..Cell::default()
                })
                .collect();
            Arc::new(LogicalLine::new(cells))
        })
        .collect();
    FilterResult {
        lines,
        total: 9,
        errors: Vec::new(),
        notes: Vec::new(),
    }
}

fn shown(drawing: &Drawing) -> Vec<String> {
    texts(&drawing.grid)
        .iter()
        .map(|line| line.trim_end().to_owned())
        .collect()
}

#[test]
fn a_row_per_step_then_the_count_then_the_result() {
    let steps = [step("error"), step("")];
    let drawing = draw(
        &steps,
        None,
        &result(&["one", "two"]),
        false,
        70,
        Lang::EnUs,
    );

    let lines = shown(&drawing);
    assert_eq!(
        lines[0],
        "keep     error                 .*  Aa  before 0   after 0   ×"
    );
    assert_eq!(
        lines[1],
        "keep                           .*  Aa  before 0   after 0   ×"
    );
    assert!(lines[2].starts_with("+ text  2 / 9 lines ──"), "{lines:?}");
    assert_eq!(lines[2].chars().count(), 70);
    assert_eq!(&lines[3..], ["one", "two"]);
    assert_eq!(drawing.controls.len(), 3);
    // The result keeps its colors.
    let cell = &drawing.grid.grid()[Line(3)][Column(0)];
    assert_eq!(cell.fg, Color::Named(NamedColor::Red));
}

#[test]
fn the_controls_are_zones_and_the_field_is_underlined() {
    let steps = [step("ab")];
    let drawing = draw(&steps, None, &result(&[]), false, 70, Lang::EnUs);
    let at = |column: usize| {
        drawing.controls[0]
            .iter()
            .find(|zone| zone.columns.contains(&column))
            .map(|zone| zone.action)
    };
    let pattern = Focus {
        step: 0,
        field: Field::Pattern,
    };
    assert_eq!(at(0), Some(Action::Mode(0)));
    assert_eq!(at(9), Some(Action::Field(pattern)));
    assert_eq!(at(28), Some(Action::Field(pattern)));
    assert_eq!(at(29), None);
    assert_eq!(at(31), Some(Action::Regex(0)));
    assert_eq!(at(35), Some(Action::Case(0)));
    assert!(
        drawing.controls[0]
            .iter()
            .any(|zone| zone.action == Action::Remove(0))
    );
    let row = &drawing.grid.grid()[Line(0)];
    assert!(row[Column(28)].flags.contains(Flags::UNDERLINE));
    assert!(!row[Column(29)].flags.contains(Flags::UNDERLINE));
    assert!(
        drawing.controls[1]
            .iter()
            .any(|zone| zone.action == Action::AddText)
    );
}

#[test]
fn the_focused_field_shows_its_caret_and_a_switch_on_is_inverse() {
    let mut steps = [step("ab")];
    let Step::Text(text) = &mut steps[0] else {
        panic!("a text step");
    };
    text.regex = true;
    let focus = Focus {
        step: 0,
        field: Field::Pattern,
    };
    let drawing = draw(&steps, Some(focus), &result(&[]), false, 70, Lang::EnUs);
    let row = &drawing.grid.grid()[Line(0)];
    // The caret after "ab", which starts at column 9.
    assert!(row[Column(11)].flags.contains(Flags::INVERSE));
    assert!(!row[Column(10)].flags.contains(Flags::INVERSE));
    assert!(row[Column(31)].flags.contains(Flags::INVERSE));
    assert!(!row[Column(35)].flags.contains(Flags::INVERSE));
}

#[test]
fn an_error_shows_on_its_step_and_a_narrow_pane_wraps() {
    let mut outcome = result(&["abcdefghij"]);
    outcome.errors = vec![Some("unclosed group".to_owned())];
    let drawing = draw(&[step("(")], None, &outcome, false, 100, Lang::EnUs);
    assert!(shown(&drawing)[0].ends_with("×  unclosed group"));

    let narrow = draw(&[step("(")], None, &outcome, false, 8, Lang::EnUs);
    assert_eq!(narrow.grid.columns(), 8);
    let lines = shown(&narrow);
    assert_eq!(&lines[lines.len() - 2..], ["abcdefgh", "ij"]);
    // The wrapped result stays one line for selections and copies.
    let first = narrow.controls.len() as i32;
    let row = &narrow.grid.grid()[Line(first)];
    assert!(row[Column(7)].flags.contains(Flags::WRAPLINE));
}

fn jq_step(program: &str) -> Step {
    Step::Jq(JqStep {
        program: LineEdit::new(program),
    })
}

#[test]
fn a_jq_row_lines_its_program_up_with_the_patterns() {
    let steps = [step("error"), jq_step(".items[]")];
    let mut outcome = result(&["1"]);
    outcome.notes = vec![None, Some(Note::Waiting)];
    let drawing = draw(&steps, None, &outcome, true, 80, Lang::EnUs);

    let lines = shown(&drawing);
    assert_eq!(
        lines[1],
        "jq       .items[]                                  ×  waiting for the end of the"
    );
    assert_eq!(lines[0].find("error"), lines[1].find(".items"));
    // After a jq step, the lines are not those of the output.
    let footer = lines
        .iter()
        .find(|line| line.starts_with("+ text"))
        .expect("footer");
    assert!(footer.starts_with("+ text  + jq  1 line ─"), "{footer}");
}

#[test]
fn a_jq_row_says_what_happened() {
    for (note, message) in [
        (Note::NotJson, "the input is not JSON"),
        (Note::Truncated, "output cut: too large"),
        (Note::Failed("boom".to_owned()), "boom"),
    ] {
        let mut outcome = result(&[]);
        outcome.notes = vec![Some(note)];
        let drawing = draw(&[jq_step(".")], None, &outcome, false, 100, Lang::EnUs);
        assert!(shown(&drawing)[0].ends_with(message), "{message}");
    }
}

#[test]
fn plus_jq_is_clickable_only_when_offered() {
    let add = |offered| {
        let drawing = draw(&[step("")], None, &result(&[]), offered, 80, Lang::EnUs);
        drawing
            .controls
            .iter()
            .flatten()
            .any(|zone| zone.action == Action::AddJq)
    };
    assert!(add(true));
    assert!(!add(false));
}
