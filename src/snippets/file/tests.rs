use super::*;

fn read(text: &str) -> Parsed {
    parse(text, "exec", &Origin::Global)
}

#[test]
fn root_form_takes_the_file_name() {
    let parsed = read("command = \"ls\"\n");
    assert_eq!(parsed.problems, []);
    assert_eq!(parsed.snippets.len(), 1);
    assert_eq!(parsed.snippets[0].name, "exec");
    assert_eq!(parsed.snippets[0].command, "ls");
    assert_eq!(parsed.snippets[0].origin, Origin::Global);
}

#[test]
fn root_form_name_overrides_the_file_name() {
    let parsed = read("name = \"shell\"\ncommand = \"ls\"\n");
    assert_eq!(parsed.snippets[0].name, "shell");
}

#[test]
fn all_keys_are_read() {
    let parsed = read(
        r#"
description = "Shell in a container"
tags = ["docker", "ops"]
command = "docker exec -it {{container}} {{shell}}"
author = "Jane"
url = "https://example.com"
mail = "jane@example.com"
updated = 2026-12-05

[params.shell]
default = "sh"
description = "Shell to start"
"#,
    );
    assert_eq!(parsed.problems, []);
    let snippet = &parsed.snippets[0];
    assert_eq!(snippet.description, "Shell in a container");
    assert_eq!(snippet.tags, ["docker", "ops"]);
    assert_eq!(snippet.author.as_deref(), Some("Jane"));
    assert_eq!(snippet.url.as_deref(), Some("https://example.com"));
    assert_eq!(snippet.mail.as_deref(), Some("jane@example.com"));
    assert_eq!(
        snippet.updated.map(|d| d.to_string()).as_deref(),
        Some("2026-12-05")
    );
    assert_eq!(
        snippet.params,
        [Param {
            name: "shell".to_owned(),
            default: "sh".to_owned(),
            description: "Shell to start".to_owned(),
        }]
    );
}

#[test]
fn fields_merge_the_command_and_the_declarations() {
    let parsed = read("command = \"{{b}} {{a}}\"\n[params.a]\ndefault = \"x\"\n");
    let fields = parsed.snippets[0].fields();
    let names: Vec<_> = fields.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["b", "a"]);
    assert_eq!(fields[0].default, "");
    assert_eq!(fields[1].default, "x");
}

#[test]
fn multi_line_command_is_kept() {
    let parsed = read("command = \"\"\"\nline one\nline two\n\"\"\"\n");
    assert_eq!(parsed.snippets[0].command, "line one\nline two\n");
}

#[test]
fn several_snippets_need_a_name_each() {
    let parsed = read(
        "[[snippets]]\nname = \"a\"\ncommand = \"1\"\n\n[[snippets]]\ncommand = \"2\"\n\n[[snippets]]\nname = \"c\"\ncommand = \"3\"\n[snippets.params.n]\ndefault = \"3\"\n",
    );
    let names: Vec<_> = parsed.snippets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["a", "c"]);
    assert_eq!(parsed.problems, [Problem::MissingName { index: 1 }]);
    assert_eq!(parsed.snippets[1].params[0].default, "3");
}

#[test]
fn a_lone_snippets_entry_without_a_name_is_ignored() {
    let parsed = read("[[snippets]]\ncommand = \"1\"\n");
    assert_eq!(parsed.snippets, []);
    assert_eq!(parsed.problems, [Problem::MissingName { index: 0 }]);
}

#[test]
fn a_mixed_file_is_invalid_as_a_whole() {
    let parsed = read("command = \"x\"\n[[snippets]]\nname = \"a\"\ncommand = \"1\"\n");
    assert_eq!(parsed.snippets, []);
    assert_eq!(parsed.problems, [Problem::Mixed]);
    assert!(parsed.problems[0].is_error());
}

#[test]
fn snippets_must_be_an_array_of_tables() {
    assert_eq!(read("snippets = 3\n").problems, [Problem::NotATableArray]);
    assert_eq!(read("snippets = [1]\n").problems, [Problem::NotATableArray]);
}

#[test]
fn a_missing_command_ignores_the_snippet() {
    let parsed = read("description = \"x\"\n");
    assert_eq!(parsed.snippets, []);
    assert_eq!(
        parsed.problems,
        [Problem::MissingCommand {
            snippet: "exec".to_owned()
        }]
    );
    assert!(read("command = 3\n").snippets.is_empty());
}

#[test]
fn a_syntax_error_drops_the_file() {
    let parsed = read("command = \n");
    assert_eq!(parsed.snippets, []);
    assert!(matches!(parsed.problems[..], [Problem::Syntax(_)]));
}

#[test]
fn unknown_keys_are_warnings() {
    let parsed = read("command = \"x\"\ncolor = \"red\"\n[params.a]\nunit = \"s\"\n");
    assert_eq!(parsed.snippets.len(), 1);
    assert_eq!(
        parsed.problems,
        [
            Problem::UnknownKey {
                snippet: "exec".to_owned(),
                key: "color".to_owned()
            },
            Problem::UnknownKey {
                snippet: "exec".to_owned(),
                key: "params.a.unit".to_owned()
            },
        ]
    );
    assert!(!parsed.problems[0].is_error());
}

#[test]
fn wrong_types_are_ignored_with_a_warning() {
    let parsed = read(
        "command = \"x\"\ndescription = 3\ntags = \"a\"\nupdated = \"yesterday\"\nparams = 1\n",
    );
    assert_eq!(parsed.snippets.len(), 1);
    assert_eq!(parsed.snippets[0].description, "");
    assert!(parsed.snippets[0].tags.is_empty());
    assert_eq!(parsed.snippets[0].updated, None);
    assert_eq!(parsed.problems.len(), 4);
    assert!(parsed.problems.iter().all(|p| !p.is_error()));
}

#[test]
fn an_invalid_parameter_name_is_ignored() {
    let parsed = read("command = \"x\"\n[params.\"a b\"]\ndefault = \"1\"\n");
    assert!(parsed.snippets[0].params.is_empty());
    assert_eq!(parsed.problems.len(), 1);
}

#[test]
fn problems_display_in_english() {
    let text = Problem::MissingName { index: 1 }.to_string();
    assert_eq!(text, "snippet #2 has no `name`: ignored");
}
