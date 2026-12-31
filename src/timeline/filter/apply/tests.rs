use std::sync::Arc;

use alacritty_terminal::vte::ansi::{Color, NamedColor};

use super::*;
use crate::input::line_edit::LineEdit;
use crate::timeline::testing::Session;

fn step(pattern: &str) -> TextStep {
    TextStep {
        pattern: LineEdit::new(pattern),
        ..TextStep::default()
    }
}

fn input(lines: &[&str]) -> Vec<Arc<LogicalLine>> {
    lines
        .iter()
        .map(|line| {
            let cells = line
                .chars()
                .map(|c| Cell {
                    c,
                    ..Cell::default()
                })
                .collect();
            Arc::new(LogicalLine::new(cells))
        })
        .collect()
}

fn shown(input: &[Arc<LogicalLine>], steps: &[TextStep]) -> Vec<String> {
    let steps: Vec<Step> = steps.iter().cloned().map(Step::Text).collect();
    apply(input, &steps)
        .lines
        .iter()
        .map(|line| line.text.clone())
        .collect()
}

#[test]
fn a_step_keeps_or_excludes_the_matching_lines() {
    let input = input(&["error: a", "ok", "Error: b"]);
    assert_eq!(shown(&input, &[step("error")]), ["error: a", "Error: b"]);

    let mut sensitive = step("error");
    sensitive.case = true;
    assert_eq!(shown(&input, &[sensitive]), ["error: a"]);

    let mut exclude = step("error");
    exclude.mode = Mode::Exclude;
    assert_eq!(shown(&input, &[exclude]), ["ok"]);
}

#[test]
fn a_pattern_is_literal_unless_the_step_is_a_regex() {
    let input = input(&["a.c", "abc"]);
    assert_eq!(shown(&input, &[step("a.c")]), ["a.c"]);
    let mut regex = step("a.c");
    regex.regex = true;
    assert_eq!(shown(&input, &[regex]), ["a.c", "abc"]);
}

#[test]
fn steps_are_chained() {
    let input = input(&["get /a 200", "get /b 500", "put /a 500"]);
    assert_eq!(shown(&input, &[step("get"), step("500")]), ["get /b 500"]);
}

#[test]
fn context_lines_group_like_grep() {
    let lines: Vec<String> = (1..=12).map(|n| format!("l{n}")).collect();
    let input = input(&lines.iter().map(String::as_str).collect::<Vec<_>>());
    let mut matching = step("^(l2|l4|l11)$");
    matching.regex = true;
    matching.before = LineEdit::new("1");
    // The groups of l2 and l4 touch: no separator between them.
    assert_eq!(
        shown(&input, &[matching.clone()]),
        ["l1", "l2", "l3", "l4", "--", "l10", "l11"]
    );
    matching.after = LineEdit::new("1");
    assert_eq!(
        shown(&input, &[matching.clone()]),
        ["l1", "l2", "l3", "l4", "l5", "--", "l10", "l11", "l12"]
    );
    matching.before = LineEdit::new("99999999999999999999999");
    matching.after = LineEdit::new("");
    assert_eq!(shown(&input, &[matching]).len(), 11);
}

#[test]
fn separators_are_not_counted() {
    let input = input(&["a", "x", "x", "a"]);
    let mut matching = step("a");
    matching.before = LineEdit::new("0");
    matching.after = LineEdit::new("1");
    let result = apply(&input, &[Step::Text(matching)]);
    assert_eq!(result.lines.len(), 4);
    assert_eq!((result.shown(), result.total), (3, 4));
}

#[test]
fn empty_and_invalid_steps_are_ignored() {
    let input = input(&["a", "b"]);
    let mut invalid = step("(");
    invalid.regex = true;
    let result = apply(
        &input,
        &[
            Step::Text(step("")),
            Step::Text(invalid),
            Step::Text(step("b")),
        ],
    );
    assert_eq!(result.shown(), 1);
    assert_eq!(
        result.errors,
        [None, Some("unclosed group".to_owned()), None]
    );
}

#[test]
fn wrapped_rows_are_one_line_with_its_colors() {
    let mut session = Session::new(100);
    let long = "abcdefghijklmnopqrstuvwxyz";
    session.command("run", &[long, "\x1b[31mred\x1b[0m   ", "", "a\tb"], 0);
    let output = &session.timeline.blocks()[0].output;

    let lines = logical_lines(output);

    let texts: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
    assert_eq!(texts, [long, "red", "", "a\tb"]);
    assert_eq!(lines[1].cells[0].fg, Color::Named(NamedColor::Red));
    assert!(
        lines[0]
            .cells
            .iter()
            .all(|cell| !cell.flags.contains(Flags::WRAPLINE))
    );
}
