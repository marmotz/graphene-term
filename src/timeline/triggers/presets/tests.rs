use alacritty_terminal::event::VoidListener;
use alacritty_terminal::index::{Column, Direction, Line, Point};
use alacritty_terminal::term::search::RegexIter;
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::term::{Config, Term};
use alacritty_terminal::vte::ansi::Processor;

use super::*;

const CARGO: &str = include_str!("../fixtures/cargo.txt");
const GCC_MAKE: &str = include_str!("../fixtures/gcc_make.txt");
const NPM: &str = include_str!("../fixtures/npm.txt");
const PYTHON: &str = include_str!("../fixtures/python.txt");
const PROMPTS: &str = include_str!("../fixtures/prompts.txt");

/// The lines of `output` matched by `preset`, searched in a grid as the application
/// does, wide enough for no line to wrap.
fn matched(preset: TriggerPreset, output: &str) -> Vec<&str> {
    let lines: Vec<&str> = output.lines().collect();
    let size = TermSize::new(160, lines.len() + 1);
    let mut term = Term::new(Config::default(), &size, VoidListener);
    let mut parser: Processor = Processor::new();
    parser.advance(&mut term, lines.join("\r\n").as_bytes());
    let definition = preset.definition();
    let mut regex = crate::search::regex(&crate::search::Query {
        text: definition.pattern.to_owned(),
        regex: true,
        case_sensitive: definition.case_sensitive,
        ..Default::default()
    })
    .unwrap()
    .unwrap();
    let start = Point::new(Line(0), Column(0));
    let end = Point::new(Line(lines.len() as i32), Column(159));
    let mut found: Vec<usize> = RegexIter::new(start, end, Direction::Right, &term, &mut regex)
        .map(|range| range.start().line.0 as usize)
        .collect();
    found.dedup();
    found.into_iter().map(|line| lines[line]).collect()
}

#[test]
fn errors_match_the_failures_of_real_outputs() {
    assert_eq!(
        matched(TriggerPreset::Errors, CARGO),
        [
            "thread 'main' (19380) panicked at src/main.rs:1:69:",
            "error: test failed, to rerun pass `--bin demo`",
            "error[E0308]: mismatched types",
            "error: could not compile `demo` (bin \"demo\") due to 1 previous error",
        ]
    );
    assert_eq!(
        matched(TriggerPreset::Errors, GCC_MAKE),
        [
            "a.c:2:36: error: 'undefined_thing' undeclared (first use in this function)",
            "make: *** [Makefile:2: all] Error 1",
        ]
    );
    assert_eq!(
        matched(TriggerPreset::Errors, NPM),
        ["npm error Missing script: \"nope\""]
    );
    assert_eq!(
        matched(TriggerPreset::Errors, PYTHON),
        [
            "Traceback (most recent call last):",
            "FAILED test_demo.py::test_fails - assert 1 == 2",
        ]
    );
}

#[test]
fn warnings_match_the_warnings_of_real_outputs() {
    assert_eq!(
        matched(TriggerPreset::Warnings, CARGO),
        ["warning: unused variable: `x`"]
    );
    assert_eq!(
        matched(TriggerPreset::Warnings, GCC_MAKE),
        ["a.c:2:21: warning: unused variable 'unused' [-Wunused-variable]"]
    );
    assert_eq!(
        matched(TriggerPreset::Warnings, NPM),
        ["npm warn deprecated inflight@1.0.6: This module is not supported"]
    );
    assert_eq!(matched(TriggerPreset::Warnings, PYTHON), Vec::<&str>::new());
}

#[test]
fn build_finished_matches_the_summaries() {
    let preset = TriggerPreset::BuildFinished;
    assert_eq!(
        matched(preset, CARGO),
        [
            "    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.21s",
            "test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s",
        ]
    );
    assert_eq!(
        matched(preset, NPM),
        ["ℹ tests 2", "Tests:       1 failed, 1 passed, 2 total"]
    );
    assert_eq!(
        matched(preset, PYTHON),
        ["========================= 1 failed, 1 passed in 0.03s =========================="]
    );
    assert_eq!(
        matched(preset, "a\nBUILD SUCCESSFUL in 3s"),
        ["BUILD SUCCESSFUL in 3s"]
    );
    assert_eq!(matched(preset, GCC_MAKE), Vec::<&str>::new());
}

#[test]
fn password_matches_the_prompts_only() {
    let prompts: Vec<&str> = PROMPTS.lines().take(5).collect();
    assert_eq!(matched(TriggerPreset::Password, PROMPTS), prompts);
    assert_eq!(matched(TriggerPreset::Password, CARGO), Vec::<&str>::new());
}

#[test]
fn every_preset_is_found_by_its_id() {
    for preset in TriggerPreset::ALL {
        assert_eq!(TriggerPreset::from_id(preset.id()), Some(preset));
    }
    assert_eq!(TriggerPreset::from_id("nope"), None);
}
