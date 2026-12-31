use std::sync::Arc;

use alacritty_terminal::vte::ansi::{Color, NamedColor};

use super::*;
use crate::input::line_edit::LineEdit;
use crate::timeline::filter::JqStep;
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

fn jq_step(program: &str) -> Step {
    Step::Jq(JqStep {
        program: LineEdit::new(program),
    })
}

fn texts_of(result: &FilterResult) -> Vec<&str> {
    result.lines.iter().map(|line| line.text.as_str()).collect()
}

#[test]
fn a_jq_step_reads_what_the_steps_before_it_leave() {
    let input = input(&["# log", "{\"name\":\"a\"}", "{\"name\":\"b\"}"]);
    let steps = [
        Step::Text(step("{")),
        jq_step(".name"),
        Step::Text(step("b")),
    ];
    let result = apply(&input, &steps);
    assert_eq!(texts_of(&result), ["\"b\""]);
    assert_eq!(result.total, 3);
    assert_eq!(result.notes, [None, None, None]);
}

#[test]
fn the_context_separators_are_not_given_to_jq() {
    let input = input(&["1", "x", "x", "2"]);
    let mut digits = step("[0-9]");
    digits.regex = true;
    digits.after = LineEdit::new("0");
    digits.before = LineEdit::new("1");
    let result = apply(&input, &[Step::Text(digits), jq_step(".")]);
    // The separator is left out, the context line is not JSON.
    assert_eq!(result.notes[1], Some(Note::NotJson));
    assert_eq!(texts_of(&result), ["1", "--", "x", "2"]);
}

#[test]
fn an_empty_or_an_invalid_program_is_skipped() {
    let input = input(&["{\"a\":1}"]);
    let result = apply(&input, &[jq_step("  ")]);
    assert_eq!(texts_of(&result), ["{\"a\":1}"]);
    let result = apply(&input, &[jq_step(".["), Step::Text(step("a"))]);
    assert_eq!(texts_of(&result), ["{\"a\":1}"]);
    assert_eq!(
        result.errors,
        [Some("expected closing bracket".to_owned()), None]
    );
}

#[test]
fn a_failure_is_noted_and_skipped_when_nothing_was_written() {
    let input = input(&["[1]"]);
    let result = apply(&input, &[jq_step(".a")]);
    assert_eq!(texts_of(&result), ["[1]"]);
    assert!(matches!(result.notes[0], Some(Note::Failed(_))));
    let result = apply(&input, &[jq_step(".[0], .a")]);
    assert_eq!(texts_of(&result), ["1"]);
    assert!(matches!(result.notes[0], Some(Note::Failed(_))));
    let result = apply(&input, &[jq_step("empty")]);
    assert!(result.lines.is_empty() && result.notes == [None]);
}

#[test]
fn an_unfinished_value_waits_only_while_the_command_runs() {
    let input = input(&["[", "1,"]);
    let steps = [jq_step("."), Step::Text(step("1"))];
    let running = apply_running(&input, &steps);
    assert!(running.waiting());
    assert_eq!(running.notes, [Some(Note::Waiting), None]);
    let finished = apply(&input, &steps);
    assert_eq!(finished.notes[0], Some(Note::NotJson));
    assert_eq!(texts_of(&finished), ["1,"]);
}

#[test]
fn the_lines_jq_writes_keep_the_cells_of_wide_characters() {
    let input = input(&["\"日e\u{301}\""]);
    let result = apply(&input, &[jq_step(".")]);
    let cells = &result.lines[0].cells;
    assert!(cells[1].flags.contains(Flags::WIDE_CHAR));
    assert!(cells[2].flags.contains(Flags::WIDE_CHAR_SPACER));
    assert_eq!(result.lines[0].text, "\"日e\u{301}\"");
}
