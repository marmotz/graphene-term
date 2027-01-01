use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::{Color, NamedColor};

use super::*;
use crate::timeline::{BlockId, Status};

fn span(text: &str, fg: NamedColor) -> Span {
    Span {
        text: text.to_owned(),
        fg: Color::Named(fg),
        bg: Color::Named(NamedColor::Background),
        flags: Flags::empty(),
    }
}

fn plain(text: &str) -> Span {
    span(text, NamedColor::Foreground)
}

/// A document of one block per `(command, output)`, an empty command being none.
fn document(blocks: &[(&str, &[&str])]) -> Document {
    let blocks = blocks
        .iter()
        .map(|(command, lines)| ExportBlock {
            id: BlockId(1),
            command: Some((*command).to_owned()).filter(|command| !command.is_empty()),
            status: Status::Success,
            lines: lines
                .iter()
                .map(|line| {
                    Some(plain(line))
                        .filter(|span| !span.text.is_empty())
                        .into_iter()
                        .collect()
                })
                .collect(),
        })
        .collect();
    Document { blocks }
}

fn set(values: &[&str]) -> BTreeSet<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

fn secrets() -> Redaction {
    Redaction {
        secrets: true,
        ..Redaction::default()
    }
}

fn identity_on() -> Redaction {
    Redaction {
        identity: true,
        ..Redaction::default()
    }
}

fn who() -> Identity {
    Identity {
        users: set(&["alice", "root", "al"]),
        hosts: set(&["forge.example.org"]),
        homes: set(&["/home/alice/"]),
    }
}

/// The lines of each masked block, the command first.
fn texts(redacted: &Redacted) -> Vec<Vec<String>> {
    redacted
        .document
        .blocks
        .iter()
        .map(|block| {
            let lines = block.lines.iter().map(|spans| line_text(spans));
            block.command.clone().into_iter().chain(lines).collect()
        })
        .collect()
}

/// The text of one line hidden by the identity rules.
fn hidden(line: &str, identity: &Identity) -> String {
    let redacted = redact(&document(&[("", &[line])]), identity, &identity_on());
    line_text(&redacted.document.blocks[0].lines[0])
}

#[test]
fn nothing_is_masked_when_nothing_is_asked() {
    let original = document(&[("TOKEN=abcdef99", &["alice@forge.example.org"])]);
    let redacted = redact(&original, &who(), &Redaction::default());
    assert_eq!(redacted.document, original);
    assert_eq!(redacted.marks[0].command, []);
    assert_eq!(redacted.marks[0].lines, [Some(Vec::new())]);
}

#[test]
fn a_value_learned_in_a_later_block_is_masked_in_the_earlier_ones() {
    let original = document(&[
        ("echo hunter22", &["hunter22"]),
        ("PASSWORD=hunter22 run", &["token: abcdef99"]),
    ]);
    let redacted = redact(&original, &Identity::default(), &secrets());
    assert_eq!(
        texts(&redacted),
        [
            ["echo [secret 1]", "[secret 1]"],
            ["PASSWORD=[secret 1] run", "token: [secret 2]"],
        ]
    );
}

#[test]
fn a_value_of_several_lines_keeps_its_first_one() {
    let key = [
        "key: -----BEGIN PRIVATE KEY-----",
        "MIIE",
        "",
        "-----END PRIVATE KEY----- end",
        "after",
        "-----BEGIN PRIVATE KEY-----",
        "MIIF",
        "-----END PRIVATE KEY-----",
        "",
    ];
    let original = document(&[("cat key", &key)]);
    let redacted = redact(&original, &Identity::default(), &secrets());
    assert_eq!(
        texts(&redacted),
        [[
            "cat key",
            "key: [secret 1]",
            " end",
            "after",
            "[secret 2]",
            ""
        ]]
    );
    let lines = &redacted.marks[0].lines;
    assert_eq!(lines.len(), key.len());
    assert_eq!(
        lines.iter().map(Option::is_some).collect::<Vec<_>>(),
        [true, false, false, true, true, true, false, false, true]
    );
    let first = &lines[0].as_ref().expect("first line")[0];
    let last = &lines[3].as_ref().expect("last line")[0];
    assert_eq!((first.source.clone(), first.shown.clone()), (5..32, 5..15));
    assert_eq!((last.source.clone(), last.shown.clone()), (0..25, 0..0));
    assert_eq!(last.text, "");
    // Each mark holds the whole value, so that restoring it brings everything back.
    assert_eq!(first.value, last.value);
    let restored = Redaction {
        restored: BTreeSet::from([first.value.clone()]),
        ..secrets()
    };
    let redacted = redact(&original, &Identity::default(), &restored);
    assert_eq!(
        redacted.document.blocks[0].lines[..4],
        original.blocks[0].lines[..4]
    );
    let marks = redacted.marks[0].lines[1].as_ref().expect("kept line");
    assert_eq!((marks[0].text.as_str(), marks[0].restored), ("MIIE", true));
}

#[test]
fn a_value_from_the_command_to_the_output_drops_the_covered_lines() {
    let original = document(&[("echo '-----BEGIN PRIVATE KEY-----", &["MIIE"])]);
    let redacted = redact(&original, &Identity::default(), &secrets());
    assert_eq!(texts(&redacted), [["echo '[secret 1]"]]);
    assert_eq!(redacted.marks[0].lines, [None]);
}

#[test]
fn marks_count_characters_and_spans_keep_their_style() {
    let mut original = document(&[("", &[""])]);
    original.blocks[0].lines[0] = vec![
        plain("é\u{301} TOKEN="),
        span("abc", NamedColor::Red),
        span("déf x ", NamedColor::Blue),
        span("abcdéf", NamedColor::Green),
    ];
    let redacted = redact(&original, &Identity::default(), &secrets());
    assert_eq!(
        redacted.document.blocks[0].lines[0],
        [
            plain("é\u{301} TOKEN="),
            span("[secret 1]", NamedColor::Red),
            span(" x ", NamedColor::Blue),
            span("[secret 1]", NamedColor::Green),
        ]
    );
    let marks = redacted.marks[0].lines[0].as_ref().expect("a line");
    let ranges: Vec<_> = marks
        .iter()
        .map(|mark| (mark.source.clone(), mark.shown.clone()))
        .collect();
    assert_eq!(ranges, [(9..15, 9..19), (18..24, 22..32)]);
    assert!(!format!("{marks:?}").contains("abcdéf"));
}

#[test]
fn a_restored_value_is_left_everywhere_and_stays_marked() {
    let original = document(&[("TOKEN=aaaaaa SECRET=bbbbbb", &["aaaaaa"])]);
    let redaction = Redaction {
        restored: set(&["aaaaaa"]),
        ..secrets()
    };
    let redacted = redact(&original, &Identity::default(), &redaction);
    // The numbers do not move when a value is restored.
    assert_eq!(
        texts(&redacted),
        [["TOKEN=aaaaaa SECRET=[secret 2]", "aaaaaa"]]
    );
    let line = redacted.marks[0].lines[0].as_ref().expect("a line");
    assert_eq!(line.len(), 1);
    assert_eq!(
        (
            line[0].value.as_str(),
            line[0].restored,
            line[0].shown.clone()
        ),
        ("aaaaaa", true, 0..6)
    );
    assert!(redacted.marks[0].command[0].restored);
    assert!(!redacted.marks[0].command[1].restored);
}

#[test]
fn added_values_are_masked_even_with_both_boxes_off() {
    let original = document(&[("cat a", &["my nas", "a b nas"]), ("nas", &[])]);
    let redaction = Redaction {
        added: set(&["nas", "  ", ""]),
        ..Redaction::default()
    };
    let redacted = redact(&original, &Identity::default(), &redaction);
    assert_eq!(
        texts(&redacted),
        [
            vec!["cat a", "my [secret 1]", "a b [secret 1]"],
            vec!["[secret 1]"]
        ]
    );
    let restored = Redaction {
        restored: set(&["nas"]),
        ..redaction
    };
    let redacted = redact(&original, &Identity::default(), &restored);
    assert_eq!(redacted.document, original);
    assert!(redacted.marks[1].command[0].restored);
}

#[test]
fn added_values_are_numbered_after_the_detected_ones() {
    let original = document(&[("", &["manual TOKEN=aaaaaa"])]);
    let redaction = Redaction {
        added: set(&["manual"]),
        ..secrets()
    };
    let redacted = redact(&original, &Identity::default(), &redaction);
    assert_eq!(texts(&redacted), [["[secret 2] TOKEN=[secret 1]"]]);
}

#[test]
fn overlapping_values_show_no_part_of_either() {
    let original = document(&[("", &["TOKEN=abcdef99 tail"])]);
    // Across the end of the detected value.
    let redaction = Redaction {
        added: set(&["f99 tail"]),
        ..secrets()
    };
    let redacted = redact(&original, &Identity::default(), &redaction);
    assert_eq!(texts(&redacted), [["TOKEN=[secret 3]"]]);
    let mark = &redacted.marks[0].lines[0].as_ref().expect("a line")[0];
    assert_eq!(mark.value, "abcdef99 tail");
    let restored = Redaction {
        restored: set(&["abcdef99 tail"]),
        ..redaction.clone()
    };
    let redacted = redact(&original, &Identity::default(), &restored);
    assert_eq!(redacted.document, original);
    // Inside a restored value, what was added stays hidden.
    let inside = Redaction {
        added: set(&["cde"]),
        restored: set(&["abcdef99"]),
        ..secrets()
    };
    let redacted = redact(&original, &Identity::default(), &inside);
    assert_eq!(texts(&redacted), [["TOKEN=ab[secret 2]f99 tail"]]);
}

#[test]
fn the_identity_is_replaced() {
    let original = document(&[(
        "ls /home/alice",
        &["alice@forge.example.org:/home/alice/src (forge)"],
    )]);
    let redacted = redact(&original, &who(), &identity_on());
    assert_eq!(texts(&redacted), [["ls ~", "[user]@[host]:~/src ([host])"]]);
    let values: Vec<_> = redacted.marks[0].lines[0]
        .as_ref()
        .expect("a line")
        .iter()
        .map(|mark| mark.value.as_str())
        .collect();
    assert_eq!(
        values,
        ["alice", "forge.example.org", "/home/alice", "forge"]
    );
}

#[test]
fn a_home_directory_is_only_masked_as_a_whole_path() {
    let identity = Identity {
        homes: set(&["/home/bob", "/home/bob/work", "/", ""]),
        ..Identity::default()
    };
    for (line, expected) in [
        ("/home/bob", "~"),
        ("/home/bob/x", "~/x"),
        ("'/home/bob' /home/bob:", "'~' ~:"),
        ("in /home/bob.", "in ~."),
        // The longest one first.
        ("/home/bob/work/a", "~/a"),
        ("/home/bobby", "/home/bobby"),
        ("/home/bob-old", "/home/bob-old"),
        ("/home/bob.bak", "/home/bob.bak"),
        ("/home/bob_2", "/home/bob_2"),
    ] {
        assert_eq!(hidden(line, &identity), expected, "{line}");
    }
}

#[test]
fn names_are_masked_as_whole_words_of_the_same_case() {
    for (line, expected) in [
        ("alice's alice-box", "[user]'s [user]-box"),
        ("malice alices alice_1 Alice", "malice alices alice_1 Alice"),
        ("root al", "root al"),
        ("forge.example.org.", "[host]."),
        ("forge", "[host]"),
    ] {
        assert_eq!(hidden(line, &who()), expected, "{line}");
    }
    let address = Identity {
        hosts: set(&["192.168.1.10"]),
        ..Identity::default()
    };
    assert_eq!(hidden("192 at 192.168.1.10", &address), "192 at [host]");
}

#[test]
fn a_secret_holding_the_identity_wins() {
    let original = document(&[("", &["TOKEN=alice-1234"])]);
    let redaction = Redaction {
        identity: true,
        ..secrets()
    };
    let redacted = redact(&original, &who(), &redaction);
    assert_eq!(texts(&redacted), [["TOKEN=[secret 1]"]]);
}
