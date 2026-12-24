//! The built-in triggers: their patterns come from Graphene, so that they follow its
//! versions; `triggers.toml` only turns them on and may change their actions.

use super::{HighlightMode, TriggerColor};
use crate::config::TriggerConfig;
use crate::i18n::{self, Lang, Msg};

/// A built-in trigger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TriggerPreset {
    Errors,
    Warnings,
    BuildFinished,
    Password,
}

/// What a built-in trigger looks for and does, unless its entry says otherwise. All the
/// patterns are regular expressions.
pub struct Definition {
    pub pattern: &'static str,
    pub case_sensitive: bool,
    pub highlight: Option<HighlightMode>,
    pub color: TriggerColor,
    pub notify: bool,
}

// `\b` is the ASCII one: the regex search has no Unicode word boundary. Each pattern keeps
// an alternative not anchored by `^`: with anchored ones only, the search of a grid
// stops at the first line that does not match.
const ERRORS: &str = concat!(
    r"(?-u:\b)(error|ERROR|Error)(\[[A-Za-z0-9_]+\])?:",
    r"|(?-u:\b)panicked at(?-u:\b)",
    r"|^Traceback \(most recent call last\)",
    r"|^\s*FAIL(ED)?(?-u:\b)",
    r"|^npm (error|ERR!)",
    r"|^make(\[[0-9]+\])?: \*\*\*",
);
const WARNINGS: &str = concat!(
    r"(?-u:\b)(warning|WARNING|Warning|WARN)(\[[A-Za-z0-9_]+\])?:",
    r"|^npm (warn|WARN)(?-u:\b)",
);
const BUILD_FINISHED: &str = concat!(
    r"^test result:",
    r"|^Tests?:\s+[0-9]+",
    r"|(?-u:\b)BUILD (SUCCESSFUL|FAILED)(?-u:\b)",
    r"|^\s*Finished .* target\(s\) in",
    r"|^=+ .*(passed|failed|error).* in [0-9.]+s",
    r"|^ℹ tests [0-9]+",
);
const PASSWORD: &str = r"(password|passphrase|mot de passe)[^:]*:\s*$";

impl TriggerPreset {
    /// Every built-in trigger, in the order they are listed.
    pub const ALL: [TriggerPreset; 4] = [
        Self::Errors,
        Self::Warnings,
        Self::BuildFinished,
        Self::Password,
    ];

    /// The name written in `triggers.toml`.
    pub fn id(self) -> &'static str {
        match self {
            Self::Errors => "errors",
            Self::Warnings => "warnings",
            Self::BuildFinished => "build-finished",
            Self::Password => "password",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|preset| preset.id() == id)
    }

    /// The trigger as `triggers.toml` turns it on, without any change.
    pub fn config(self) -> TriggerConfig {
        let definition = self.definition();
        TriggerConfig {
            preset: Some(self),
            name: String::new(),
            pattern: definition.pattern.to_owned(),
            regex: true,
            case_sensitive: definition.case_sensitive,
            highlight: definition.highlight,
            color: definition.color,
            notify: definition.notify,
            bookmark: false,
            enabled: true,
            index: 0,
        }
    }

    /// The name shown, in `lang`.
    pub fn name(self, lang: Lang) -> String {
        i18n::text(lang, &Msg::TriggerPreset(self)).to_string()
    }

    pub fn definition(self) -> Definition {
        let (pattern, case_sensitive, highlight, color, notify) = match self {
            Self::Errors => (
                ERRORS,
                true,
                Some(HighlightMode::Line),
                TriggerColor::Red,
                false,
            ),
            Self::Warnings => (
                WARNINGS,
                true,
                Some(HighlightMode::Line),
                TriggerColor::Yellow,
                false,
            ),
            Self::BuildFinished => (BUILD_FINISHED, true, None, TriggerColor::Yellow, true),
            Self::Password => (PASSWORD, false, None, TriggerColor::Yellow, true),
        };
        Definition {
            pattern,
            case_sensitive,
            highlight,
            color,
            notify,
        }
    }
}

#[cfg(test)]
mod tests {
    use alacritty_terminal::event::VoidListener;
    use alacritty_terminal::index::{Column, Direction, Line, Point};
    use alacritty_terminal::term::search::RegexIter;
    use alacritty_terminal::term::test::TermSize;
    use alacritty_terminal::term::{Config, Term};
    use alacritty_terminal::vte::ansi::Processor;

    use super::*;

    const CARGO: &str = include_str!("fixtures/cargo.txt");
    const GCC_MAKE: &str = include_str!("fixtures/gcc_make.txt");
    const NPM: &str = include_str!("fixtures/npm.txt");
    const PYTHON: &str = include_str!("fixtures/python.txt");
    const PROMPTS: &str = include_str!("fixtures/prompts.txt");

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
}
