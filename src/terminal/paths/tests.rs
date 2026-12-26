use super::*;
use crate::timeline::testing::Session;

fn term(columns: usize, bytes: &str) -> Session {
    let mut session = Session::sized(columns, 4, 100);
    session.feed(bytes);
    session
}

fn p(line: i32, column: usize) -> Point {
    Point::new(Line(line), Column(column))
}

/// The candidates over the first character of `needle` in `text`.
fn found(text: &str, needle: &str) -> Vec<(String, Option<u32>, Option<u32>)> {
    let s = term(100, text);
    let column = text[..text.find(needle).expect("needle")].chars().count();
    candidates_at(&s.term, p(0, column))
        .into_iter()
        .map(|c| (c.path, c.line, c.column))
        .collect()
}

fn has(text: &str, needle: &str, path: &str, line: Option<u32>, column: Option<u32>) {
    let candidates = found(text, needle);
    assert!(
        candidates.contains(&(path.to_owned(), line, column)),
        "{text:?}: {candidates:?}"
    );
}

#[test]
fn a_path_alone_with_a_line_or_with_a_column() {
    has("see src/a.rs now", "a.rs", "src/a.rs", None, None);
    has("src/a.rs:12", "a.rs", "src/a.rs", Some(12), None);
    has("--> src/a.rs:12:5", "a.rs", "src/a.rs", Some(12), Some(5));
}

#[test]
fn grep_and_compiler_outputs() {
    has("src/a.rs:12:5:", "src", "src/a.rs", Some(12), Some(5));
    has("src/a.rs:12:let x = 1;", "src", "src/a.rs", Some(12), None);
    has("src/a.rs:12:5: error", "src", "src/a.rs", Some(12), Some(5));
}

#[test]
fn the_longest_candidate_comes_first() {
    let candidates = found("src/a.rs:12:5:", "src");
    assert_eq!(candidates[0].0, "src/a.rs:12:5:");
    assert_eq!(candidates.last().map(|c| c.0.as_str()), Some("src/a.rs"));
}

#[test]
fn only_candidates_covering_the_cell_are_returned() {
    let candidates = found("src/a.rs:12:let", "let");
    assert_eq!(candidates, [("src/a.rs:12:let".to_owned(), None, None)]);
}

#[test]
fn surrounding_punctuation_and_brackets_are_left_out() {
    for text in [
        "(src/a.rs:3)",
        "[src/a.rs:3],",
        "<src/a.rs:3>.",
        "'src/a.rs:3':",
        "in src/a.rs:3).",
        "(src/a.rs:3",
    ] {
        has(text, "src", "src/a.rs", Some(3), None);
    }
    has("see a(1).txt.", "a(1)", "a(1).txt", None, None);
}

#[test]
fn quoted_paths_keep_their_spaces() {
    for text in [r#"open "my dir/a b.txt" now"#, "open 'my dir/a b.txt' now"] {
        has(text, "a b", "my dir/a b.txt", None, None);
        has(text, "my", "my dir/a b.txt", None, None);
    }
    has(
        r#""my file.rs":7:2"#,
        "file",
        "my file.rs",
        Some(7),
        Some(2),
    );
    has(r#""my file.rs":7:2"#, "7", "my file.rs", Some(7), Some(2));
}

#[test]
fn an_apostrophe_opens_no_quote() {
    let candidates = found("can't open a.rs, won't", "a.rs");
    assert!(
        candidates.iter().all(|c| !c.0.contains(' ')),
        "{candidates:?}"
    );
    has("can't open a.rs, won't", "a.rs", "a.rs", None, None);
}

#[test]
fn escaped_spaces_stay_in_the_path() {
    has(
        r"cat my\ dir/a\ b.txt:4",
        "dir",
        "my dir/a b.txt",
        Some(4),
        None,
    );
}

#[test]
fn a_blank_ends_an_unquoted_path() {
    has("my file.txt", "file", "file.txt", None, None);
    assert!(found("a b", " ").is_empty());
}

#[test]
fn zero_and_non_numbers_are_no_position() {
    has("a.rs:0", "a.rs", "a.rs", None, None);
    has("a.rs:0:4", "a.rs", "a.rs", None, None);
    has("a.rs:3:0", "a.rs", "a.rs", Some(3), None);
    assert!(found("a.css:12px", "a.css").iter().all(|c| c.1.is_none()));
}

#[test]
fn a_wrapped_path_is_joined() {
    let s = term(10, "x src/long/name.rs:12 y");
    let candidates = candidates_at(&s.term, p(1, 3));
    let found = candidates
        .iter()
        .find(|c| c.path == "src/long/name.rs" && c.line == Some(12))
        .expect("candidate");
    assert_eq!(found.range, p(0, 2)..=p(2, 0));
}

#[test]
fn wide_characters_include_their_spacer() {
    let s = term(20, "a 日本");
    let candidates = candidates_at(&s.term, p(0, 5));
    assert_eq!(candidates[0].path, "日本");
    assert_eq!(candidates[0].range, p(0, 2)..=p(0, 5));
}

#[test]
fn a_point_outside_the_grid_has_no_candidate() {
    let s = term(20, "a.rs");
    assert!(candidates_at(&s.term, p(4, 0)).is_empty());
    assert!(candidates_at(&s.term, p(0, 20)).is_empty());
}

#[test]
fn at_most_eight_candidates() {
    assert_eq!(found("(a:1:2:3:4:5:6:7:8:9:10:11)", "a").len(), 8);
}

#[test]
fn remote_commands_are_recognised() {
    for command in [
        "ssh host",
        "mosh user@host",
        "autossh -M 0 host",
        "sshpass -p x ssh host",
        "/usr/bin/ssh host",
        "LANG=C TERM=xterm ssh host",
        "sudo -u me ssh host",
        "env -u HOME A=1 ssh host",
        "exec ssh host",
        "command ssh host",
        "cd /tmp && ssh host ls",
        "make; ssh host",
        "echo x | ssh host cat",
        "(ssh host)",
    ] {
        assert!(runs_remote_session(command), "{command}");
    }
}

#[test]
fn neighbouring_commands_are_not_remote() {
    for command in [
        "ssh-keygen -t ed25519",
        "cat ~/.ssh/config",
        "echo ssh",
        "git commit -m 'fix; ssh host'",
        "grep ssh src",
        "scp a host:b",
        "sudo -u ssh ls",
        "",
    ] {
        assert!(!runs_remote_session(command), "{command}");
    }
}

fn words(session: &Session, first: i32, last: i32) -> Vec<Vec<String>> {
    candidates_in(&session.term, Line(first), Line(last))
        .into_iter()
        .map(|word| word.into_iter().map(|candidate| candidate.path).collect())
        .collect()
}

#[test]
fn each_word_of_the_lines_has_its_candidates() {
    let session = term(40, "in a.rs:3 \"my file\"\r\nb\r\nc\r\n");
    assert_eq!(
        words(&session, 0, 1),
        [
            vec!["my file"],
            vec!["in"],
            // Without and with its line.
            vec!["a.rs:3", "a.rs", "a.rs"],
            vec!["\"my", "my"],
            vec!["file\"", "file"],
            vec!["b"],
        ]
    );
}

#[test]
fn a_wrapped_line_is_read_whole_for_the_lines_it_shows_on() {
    // "abcd/efg.rs" wraps over three lines of 4 cells.
    let session = term(4, "abcd/efg.rs\r\n");
    assert_eq!(words(&session, 1, 1), [["abcd/efg.rs"]]);
    assert_eq!(words(&session, 3, 3), Vec::<Vec<String>>::new());
}
