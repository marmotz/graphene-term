use super::*;

/// The text and whether it was truncated, of a program which did not fail.
fn done(program: &str, input: &str) -> (String, bool) {
    match run(program, input) {
        Outcome::Done {
            text,
            truncated,
            error: None,
        } => (text, truncated),
        outcome => panic!("{program}: {outcome:?}"),
    }
}

fn invalid(program: &str) -> String {
    match run(program, "{}") {
        Outcome::Invalid(message) => message,
        outcome => panic!("{program}: {outcome:?}"),
    }
}

#[test]
fn the_output_is_indented_like_jq() {
    let (text, truncated) = done(".items", r#"{"items":[{"a":1,"b":[]}]}"#);
    assert_eq!(text, "[\n  {\n    \"a\": 1,\n    \"b\": []\n  }\n]\n");
    assert!(!truncated);
}

#[test]
fn every_value_of_json_lines_is_read() {
    let (text, _) = done(".n", "{\"n\":1}\n{\"n\":\"two\"}\n");
    assert_eq!(text, "1\n\"two\"\n");
    assert_eq!(done(".", "").0, "");
}

#[test]
fn the_standard_filters_and_recursive_builtins_work() {
    assert_eq!(done("map(. + 1) | add", "[1,2]").0, "5\n");
    assert_eq!(
        done("[recurse(.a?) | type] | length", r#"{"a":{"a":1}}"#).0,
        "3\n"
    );
    assert_eq!(done("def double: . * 2; double", "4").0, "8\n");
    assert_eq!(done("def f(g): def h: g; h; f(. + 1)", "4").0, "5\n");
}

#[test]
fn an_unfinished_input_is_told_apart_from_another_text() {
    assert_eq!(run(".", "{\n  \"a\": [1,"), Outcome::Incomplete);
    assert_eq!(run(".", "{\"a\":1}\n{\"a\":"), Outcome::Incomplete);
    assert_eq!(run(".", "building..."), Outcome::NotJson);
    assert_eq!(run(".", "{\"a\":1}\nerror: no"), Outcome::NotJson);
}

#[test]
fn an_invalid_program_says_why() {
    assert_eq!(invalid(".a["), "expected closing bracket");
    assert_eq!(invalid("nope"), "undefined filter: nope");
    assert_eq!(invalid("$x"), "undefined variable: $x");
    assert_eq!(invalid("input"), "undefined filter: input");
    assert!(invalid("include \"a\"; .").contains("modules"));
    assert!(invalid("module {}; def f: f + 1; f").contains("modules"));
}

#[test]
fn a_definition_calling_itself_is_refused_wherever_it_is() {
    for program in [
        "def f: 1 + f; f",
        "def f: [f]; f",
        "def f(g): f(g) | 1; f(.)",
        "[def f: \"\\(f)\"; f]",
        "def a: def b: a; b; a",
        ". as $x | def f: {(.a[f]): 1}; f",
    ] {
        assert!(
            invalid(program).starts_with("recursive definition"),
            "{program}"
        );
    }
}

#[test]
fn a_failure_keeps_what_the_other_values_gave() {
    assert_eq!(
        run(".a", "{\"a\":1}\n[]\n{\"a\":2}"),
        Outcome::Done {
            text: "1\n2\n".to_owned(),
            truncated: false,
            error: Some("cannot index [] with \"a\"".to_owned()),
        }
    );
}

#[test]
fn halt_ends_the_program_and_not_the_process() {
    assert_eq!(done("1, halt, 2", "null").0, "1\n");
    assert_eq!(done("halt_error", "null").0, "");
}

#[test]
fn the_output_is_bounded() {
    let (text, truncated) = done("range(1000000000000)", "null");
    assert!(truncated);
    assert_eq!(text.lines().count(), MAX_VALUES);
    let (text, truncated) = done("repeat(\"x\" * 1000)", "null");
    assert!(truncated);
    assert!(text.len() <= MAX_BYTES && text.ends_with('\n'));
    let (text, truncated) = done("[range(100000)]", "null");
    assert!(truncated);
    assert_eq!(text.lines().count(), MAX_LINES);
}

#[test]
fn a_deeply_nested_input_is_refused() {
    let input = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
    assert_eq!(
        run(".", &input),
        Outcome::Invalid("input nested too deeply".to_owned())
    );
    // Brackets inside strings do not nest.
    let input = format!("\"\\\"{}\"", "[".repeat(1000));
    assert!(matches!(run(".", &input), Outcome::Done { .. }));
}

#[test]
fn a_long_message_is_cut() {
    let message = match run("error", &format!("\"{}\"", "x".repeat(1000))) {
        Outcome::Done {
            error: Some(message),
            ..
        } => message,
        outcome => panic!("{outcome:?}"),
    };
    assert_eq!(message.chars().count(), MAX_MESSAGE + 1);
}
