use super::*;
use crate::timeline::export::redact::{Identity, Redaction, redact};
use crate::timeline::export::testing::document;
use crate::timeline::export::{Document, markdown};
use crate::timeline::testing::Session;

const TOKEN: &str = "ghp_abcdefghijklmnopqrstuvwxyz0123456789";

fn secrets() -> Redaction {
    Redaction {
        secrets: true,
        ..Redaction::default()
    }
}

fn two_blocks() -> Document {
    let mut session = Session::new(1000);
    session.command("cat token", &[&format!("é {TOKEN} end   ")], 0);
    session.command("echo done", &["done"], 0);
    document(&session)
}

fn at(line: usize, column: usize) -> Position {
    Position { line, column }
}

#[test]
fn the_markdown_sources_follow_the_rendered_lines() {
    let document = two_blocks();
    let redacted = redact(&document, &Identity::default(), &secrets());
    let rendered = markdown::render(&redacted.document);
    let sources = markdown::sources(&document, &redacted.marks);

    assert_eq!(sources.len(), rendered.lines().count());
    let traced: Vec<bool> = sources.iter().map(Option::is_some).collect();
    assert_eq!(
        traced,
        [false, true, true, false, false, false, true, true, false]
    );
    let spots: Vec<Spot> = sources[2].as_ref().unwrap().spots().collect();
    let line = rendered.lines().nth(2).unwrap();
    let shown: String = line
        .chars()
        .skip(spots[0].columns.start)
        .take(spots[0].columns.len())
        .collect();
    assert_eq!(shown, "[secret 1]");
    assert_eq!(spots[0].value, TOKEN);
    assert!(!spots[0].restored);
}

#[test]
fn a_restored_value_keeps_its_spot() {
    let document = two_blocks();
    let redaction = Redaction {
        restored: [TOKEN.to_owned()].into(),
        ..secrets()
    };
    let redacted = redact(&document, &Identity::default(), &redaction);
    let sources = colored(&document, &redacted.marks);
    let spots: Vec<Spot> = sources[1].as_ref().unwrap().spots().collect();

    assert_eq!(spots[0].columns, 2..2 + TOKEN.len());
    assert!(spots[0].restored);
}

#[test]
fn a_selection_is_read_in_the_original_text() {
    let document = two_blocks();
    let redacted = redact(&document, &Identity::default(), &secrets());
    let sources = colored(&document, &redacted.marks);
    let values = |from, to| selected_values(&document, &sources, from, to);

    // The prompt is not part of the command.
    assert_eq!(values(at(0, 0), at(0, 5)), ["cat"]);
    // After the placeholder, at the place the original has it.
    assert_eq!(values(at(1, 13), at(1, 16)), ["end"]);
    // Inside a placeholder: the whole value.
    assert_eq!(values(at(1, 4), at(1, 6)), [TOKEN]);
    assert_eq!(values(at(1, 0), at(1, 5)), [format!("é {TOKEN}")]);
    // Over two blocks: one value each, the blank line between left out.
    assert_eq!(
        values(at(1, 13), at(3, 6)),
        ["end".to_owned(), "echo".to_owned()]
    );
    assert!(values(at(1, 1), at(1, 2)).is_empty(), "a blank");
    assert!(values(at(2, 0), at(2, 0)).is_empty(), "the blank line");
}

#[test]
fn a_placeholder_over_several_lines_takes_the_lines_it_hides() {
    let mut session = Session::new(1000);
    let key = [
        "-----BEGIN PRIVATE KEY-----",
        "MIIEvQIBADANBgkqhkiG9w0BAQ",
        "-----END PRIVATE KEY-----",
    ];
    session.command("cat key", &[key[0], key[1], key[2], "after"], 0);
    let document = document(&session);
    let redacted = redact(&document, &Identity::default(), &secrets());
    let sources = colored(&document, &redacted.marks);

    let shown = redacted.document.blocks[0].lines[0][0].text.chars().count();
    assert_eq!(
        selected_values(&document, &sources, at(1, 0), at(1, shown)),
        [key.join("\n")]
    );
    let last = sources.len() - 1;
    assert_eq!(
        selected_values(&document, &sources, at(last, 0), at(last, 5)),
        ["after"]
    );
}

#[test]
fn a_command_of_several_lines_is_one_rendered_line_each() {
    let mut session = Session::new(1000);
    session.command("echo a \\\nalice", &["ok"], 0);
    let document = document(&session);
    let identity = Identity {
        users: ["alice".to_owned()].into(),
        ..Identity::default()
    };
    let redaction = Redaction {
        identity: true,
        ..Redaction::default()
    };
    let redacted = redact(&document, &identity, &redaction);
    let sources = markdown::sources(&document, &redacted.marks);

    assert_eq!(
        sources.len(),
        markdown::render(&redacted.document).lines().count()
    );
    let second = sources[2].as_ref().unwrap();
    assert_eq!(second.spots().next().unwrap().columns, 0..6);
    assert_eq!(
        selected_values(&document, &sources, at(1, 2), at(2, 6)),
        ["echo a \\\nalice"]
    );
}
