use super::*;
use crate::input::line_edit::LineEdit;
use crate::timeline::filter::JqStep;

fn step(pattern: &str) -> TextStep {
    TextStep {
        pattern: LineEdit::new(pattern),
        before: LineEdit::new("0"),
        after: LineEdit::new("0"),
        ..TextStep::default()
    }
}

fn written(command: &str, steps: Vec<TextStep>, shell: Shell) -> Option<String> {
    let steps: Vec<Step> = steps.into_iter().map(Step::Text).collect();
    equivalent(command, &steps, &[], shell)
}

fn posix(command: &str, step: TextStep) -> String {
    written(command, vec![step], Shell::Posix).expect("command")
}

#[test]
fn the_shell_is_read_from_its_program_name() {
    assert_eq!(Shell::of(Some("fish")), Shell::Fish);
    for name in [Some("bash"), Some("zsh"), Some("nu"), None] {
        assert_eq!(Shell::of(name), Shell::Posix, "{name:?}");
    }
}

#[test]
fn a_step_gives_the_options_of_grep() {
    assert_eq!(posix("make", step("error")), "make 2>&1 | grep -F -i error");
    let exact = TextStep {
        regex: true,
        case: true,
        mode: Mode::Exclude,
        before: LineEdit::new("2"),
        after: LineEdit::new("3"),
        ..step("a|b")
    };
    assert_eq!(
        posix("make", exact),
        "make 2>&1 | grep -E -v -B 2 -A 3 'a|b'"
    );
}

#[test]
fn a_number_of_context_lines_grep_refuses_is_capped() {
    let all = TextStep {
        after: LineEdit::new("99999999999999999999999999"),
        ..step("x")
    };
    assert_eq!(
        posix("make", all),
        format!("make 2>&1 | grep -F -i -A {MAX_CONTEXT} x")
    );
}

#[test]
fn the_steps_are_chained_and_the_ignored_ones_left_out() {
    let steps = [step("one"), step(""), step("("), step("two")].map(Step::Text);
    let errors = [None, None, Some("unclosed group".to_owned()), None];
    assert_eq!(
        equivalent("make", &steps, &errors, Shell::Posix).as_deref(),
        Some("make 2>&1 | grep -F -i one | grep -F -i two")
    );
}

#[test]
fn without_a_step_the_command_is_left_as_it_is() {
    assert_eq!(
        written("make; make test", vec![step("")], Shell::Posix).as_deref(),
        Some("make; make test")
    );
}

#[test]
fn an_unknown_command_has_no_equivalent() {
    assert_eq!(written("", vec![step("x")], Shell::Posix), None);
    assert_eq!(written("  ", vec![step("x")], Shell::Posix), None);
}

#[test]
fn a_pattern_is_one_argument_of_a_posix_shell() {
    for pattern in [
        "two words",
        "it's",
        r#"say "no""#,
        r"a\.b",
        "$HOME `x` !",
        "*",
        "-v",
        "#x",
    ] {
        let line = posix("make", step(pattern));
        let words = shlex::split(&line).expect("words");
        assert_eq!(words.last().map(String::as_str), Some(pattern), "{line}");
    }
    assert_eq!(posix("make", step("-v")), "make 2>&1 | grep -F -i -e -v");
}

#[test]
fn a_pattern_is_quoted_for_fish() {
    let fish = |pattern| written("make", vec![step(pattern)], Shell::Fish).expect("command");
    assert_eq!(fish("plain"), "make 2>&1 | grep -F -i plain");
    assert_eq!(fish(r"a\\b"), r"make 2>&1 | grep -F -i 'a\\\\b'");
    assert_eq!(fish("it's $x"), r"make 2>&1 | grep -F -i 'it\'s $x'");
}

#[test]
fn several_commands_are_grouped_before_the_pipe() {
    for (command, grouped) in [
        ("a; b", "{ a; b; }"),
        ("a; b;", "{ a; b; }"),
        ("a && b", "{ a && b; }"),
        ("a || b", "{ a || b; }"),
        ("a & b", "{ a & b; }"),
        ("a &", "{\na &\n}"),
        ("a\nb", "{\na\nb\n}"),
        ("a # note", "{\na # note\n}"),
    ] {
        assert_eq!(
            posix(command, step("x")),
            format!("{grouped} 2>&1 | grep -F -i x"),
            "{command:?}"
        );
    }
}

#[test]
fn fish_groups_with_begin_and_end() {
    for (command, grouped) in [
        ("a; b", "begin a; b; end"),
        ("a\nb", "begin\na\nb\nend"),
        (r"echo 'x\';y'", r"echo 'x\';y'"),
    ] {
        assert_eq!(
            written(command, vec![step("x")], Shell::Fish),
            Some(format!("{grouped} 2>&1 | grep -F -i x")),
            "{command:?}"
        );
    }
}

#[test]
fn one_command_is_not_grouped() {
    for command in [
        "make",
        "cat log | sort",
        "make 2>&1",
        "make &> log",
        "make >&2",
        "make |& less",
        "echo 'a; b && c'",
        r#"echo "a || b \" ;""#,
        r"find . -exec rm {} \;",
        "echo a#b",
    ] {
        assert_eq!(
            posix(command, step("x")),
            format!("{command} 2>&1 | grep -F -i x"),
            "{command:?}"
        );
    }
}

fn jq_step(program: &str) -> Step {
    Step::Jq(JqStep {
        program: LineEdit::new(program),
    })
}

#[test]
fn a_jq_step_is_a_jq_in_the_pipe() {
    let steps = [
        Step::Text(step("a")),
        jq_step(".items[] | .name"),
        jq_step("  "),
    ];
    assert_eq!(
        equivalent("make", &steps, &[], Shell::Posix).as_deref(),
        Some("make 2>&1 | grep -F -i a | jq '.items[] | .name'")
    );
}

#[test]
fn a_program_is_one_argument_of_the_shell_and_no_option() {
    for (program, argument) in [
        (r#".a["it's"]"#, r#".a["it's"]"#),
        ("-.a", "(-.a)"),
        (r#""$x \(.a)""#, r#""$x \(.a)""#),
    ] {
        let line = equivalent("make", &[jq_step(program)], &[], Shell::Posix).expect("command");
        let words = shlex::split(&line).expect("words");
        assert_eq!(words.last().map(String::as_str), Some(argument), "{line}");
    }
    assert_eq!(
        equivalent("make", &[jq_step(r#".a | "it's""#)], &[], Shell::Fish).as_deref(),
        Some(r#"make 2>&1 | jq '.a | "it\'s"'"#)
    );
}

#[test]
fn an_invalid_program_is_left_out() {
    let errors = [Some("expected [".to_owned())];
    assert_eq!(
        equivalent("make", &[jq_step(".[")], &errors, Shell::Posix).as_deref(),
        Some("make")
    );
}
