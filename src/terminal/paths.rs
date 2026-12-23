//! File paths shown in the terminal grid: the candidates covering a cell, with the
//! line and column that follow them, and the recognition of commands that open a remote
//! session, whose paths are not local. Pure: whether a candidate exists is checked
//! elsewhere.

use std::ops::RangeInclusive;

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::Term;
use alacritty_terminal::term::cell::Flags;

use super::links;

/// Most candidates returned for a cell.
const MAX_CANDIDATES: usize = 8;

/// Most cells read on each side of the point, so that a huge wrapped line stays cheap.
const MAX_REACH: usize = 4096;

/// A possible file path covering a cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathCandidate {
    /// Cells of the path and its position, wrapped lines included.
    pub range: RangeInclusive<Point>,
    /// The path as shown, escaped spaces unescaped.
    pub path: String,
    /// Line after the path, from 1.
    pub line: Option<u32>,
    /// Column after the line, from 1.
    pub column: Option<u32>,
}

/// A character of the logical line and the cell it is in.
#[derive(Debug, Clone, Copy)]
struct Glyph {
    point: Point,
    c: char,
}

/// The paths that may cover `point` of `term`, the longest first, at most
/// [`MAX_CANDIDATES`]: the quoted text around it, then the blank-delimited word, whole,
/// without its surrounding punctuation, and cut before its line and column.
pub fn candidates_at<L>(term: &Term<L>, point: Point) -> Vec<PathCandidate> {
    if !links::in_grid(term, point) {
        return Vec::new();
    }
    let (line, at) = logical_line(term, point);
    let mut found = Vec::new();
    for (open, close) in quoted_spans(&line) {
        if (open..=close + position_after(&line, close).1).contains(&at) {
            quoted_candidate(&mut found, term, &line, open, close);
        }
    }
    if let Some((start, end)) = word(&line, at) {
        word_candidates(&mut found, term, &line, start, end);
    }
    found.retain(|candidate: &PathCandidate| candidate.range.contains(&point));
    ordered(term, found)
}

/// The words of the lines `first..=last` of `term` that may be paths: each quoted text
/// and each blank-delimited word, with the candidates [`candidates_at`] would give it.
/// A wrapped line is read whole, but only candidates showing on those lines are kept.
pub fn candidates_in<L>(term: &Term<L>, first: Line, last: Line) -> Vec<Vec<PathCandidate>> {
    let mut words = Vec::new();
    if first < term.topmost_line() || last > term.bottommost_line() {
        return words;
    }
    let mut add = |found: Vec<PathCandidate>| {
        let mut found = ordered(term, found);
        found.retain(|candidate| {
            candidate.range.end().line >= first && candidate.range.start().line <= last
        });
        if !found.is_empty() {
            words.push(found);
        }
    };
    let mut current = first;
    while current <= last {
        let (line, _) = logical_line(term, Point::new(current, Column(0)));
        for (open, close) in quoted_spans(&line) {
            let mut found = Vec::new();
            quoted_candidate(&mut found, term, &line, open, close);
            add(found);
        }
        let mut at = 0;
        while at < line.len() {
            let Some((start, end)) = word(&line, at) else {
                at += 1;
                continue;
            };
            let mut found = Vec::new();
            word_candidates(&mut found, term, &line, start, end);
            add(found);
            at = end + 1;
        }
        current = term
            .line_search_right(Point::new(current, term.last_column()))
            .line
            + 1i32;
    }
    words
}

/// The `:line:column` following the closing quote at `close`, and its length.
fn position_after(line: &[Glyph], close: usize) -> (Position, usize) {
    position(&line[close + 1..]).unwrap_or(((None, None), 0))
}

/// Adds the candidate of the text quoted from `open` to `close`. Its position may follow
/// the closing quote: `"my file":12`.
fn quoted_candidate<L>(
    found: &mut Vec<PathCandidate>,
    term: &Term<L>,
    line: &[Glyph],
    open: usize,
    close: usize,
) {
    let (position, length) = position_after(line, close);
    let end = if length > 0 {
        close + length
    } else {
        close - 1
    };
    let text = &line[open + 1..close];
    push(found, term, line, (open + 1, end), text, position);
}

/// The longest first, without duplicates, at most [`MAX_CANDIDATES`].
fn ordered<L>(term: &Term<L>, mut found: Vec<PathCandidate>) -> Vec<PathCandidate> {
    found.sort_by_key(|candidate| std::cmp::Reverse(cells(term, &candidate.range)));
    let mut unique: Vec<PathCandidate> = Vec::new();
    for candidate in found {
        if !unique.iter().any(|other| {
            other.path == candidate.path
                && other.line == candidate.line
                && other.column == candidate.column
        }) {
            unique.push(candidate);
        }
    }
    unique.truncate(MAX_CANDIDATES);
    unique
}

/// Cells covered by `range`.
fn cells<L>(term: &Term<L>, range: &RangeInclusive<Point>) -> i64 {
    let index =
        |point: &Point| i64::from(point.line.0) * term.columns() as i64 + point.column.0 as i64;
    index(range.end()) - index(range.start()) + 1
}

/// The characters of the logical line of `point`, wide character spacers skipped, and
/// the index of the character covering `point`.
fn logical_line<L>(term: &Term<L>, point: Point) -> (Vec<Glyph>, usize) {
    let mut start = point;
    for _ in 0..MAX_REACH {
        match links::previous(term, start) {
            Some(previous) => start = previous,
            None => break,
        }
    }
    let mut glyphs: Vec<Glyph> = Vec::new();
    let mut at = 0;
    let mut current = Some(start);
    let mut after = 0;
    while let Some(here) = current {
        let cell = &term.grid()[here];
        if !cell
            .flags
            .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
        {
            glyphs.push(Glyph {
                point: here,
                c: cell.c,
            });
        }
        if here <= point {
            at = glyphs.len().saturating_sub(1);
        } else {
            after += 1;
            if after >= MAX_REACH {
                break;
            }
        }
        current = links::next(term, here);
    }
    (glyphs, at)
}

/// Indices of the opening and closing quotes of each quoted text of `line`. A quote
/// opens only at the start of a word, so that an apostrophe does not.
fn quoted_spans(line: &[Glyph]) -> Vec<(usize, usize)> {
    let opens = |index: usize| {
        index == 0 || {
            let before = line[index - 1].c;
            before.is_whitespace() || matches!(before, '(' | '[' | '{' | '<' | '=' | ':')
        }
    };
    let mut spans = Vec::new();
    let mut index = 0;
    while index < line.len() {
        let quote = line[index].c;
        if matches!(quote, '\'' | '"') && opens(index) {
            let close = (index + 1..line.len()).find(|&end| {
                line[end].c == quote
                    && line
                        .get(end + 1)
                        .is_none_or(|next| !next.c.is_alphanumeric())
            });
            if let Some(close) = close.filter(|&close| close > index + 1) {
                spans.push((index, close));
                index = close;
            }
        }
        index += 1;
    }
    spans
}

/// First and last indices of the word covering `at`: blanks end it, except a space
/// escaped by a backslash.
fn word(line: &[Glyph], at: usize) -> Option<(usize, usize)> {
    let ends = |index: usize| {
        let c = line[index].c;
        c.is_whitespace() && !(c == ' ' && index > 0 && line[index - 1].c == '\\')
    };
    if at >= line.len() || ends(at) {
        return None;
    }
    let mut start = at;
    while start > 0 && !ends(start - 1) {
        start -= 1;
    }
    let mut end = at;
    while end + 1 < line.len() && !ends(end + 1) {
        end += 1;
    }
    Some((start, end))
}

/// The candidates of the word from `start` to `end`.
fn word_candidates<L>(
    found: &mut Vec<PathCandidate>,
    term: &Term<L>,
    line: &[Glyph],
    start: usize,
    end: usize,
) {
    let none = (None, None);
    push(found, term, line, (start, end), &line[start..=end], none);

    let mut trimmed: Vec<(usize, char)> = (start..=end).map(|i| (i, line[i].c)).collect();
    loop {
        let length = trimmed.len();
        links::trim_end(&mut trimmed, |&(_, c)| c);
        let (Some(&(_, first)), Some(&(_, last))) = (trimmed.first(), trimmed.last()) else {
            return;
        };
        let count = |wanted: char| trimmed.iter().filter(|&&(_, c)| c == wanted).count();
        let pair = |open: char, close: char| first == open && last == close;
        if pair('(', ')') || pair('[', ']') || pair('{', '}') || pair('<', '>') {
            trimmed.pop();
            trimmed.remove(0);
        } else if matches!(first, '\'' | '"')
            || (first == '(' && count('(') > count(')'))
            || (first == '[' && count('[') > count(']'))
            || matches!(first, '{' | '<')
        {
            trimmed.remove(0);
        } else if length == trimmed.len() {
            break;
        }
    }
    let (Some(&(start, _)), Some(&(end, _))) = (trimmed.first(), trimmed.last()) else {
        return;
    };
    let text = &line[start..=end];
    push(found, term, line, (start, end), text, none);

    let colons: Vec<usize> = (0..text.len()).filter(|&i| text[i].c == ':').collect();
    for &colon in &colons {
        if let Some((numbers, length)) = position(&text[colon..]) {
            let last = start + colon + length - 1;
            push(found, term, line, (start, last), &text[..colon], numbers);
        }
    }
    if let Some(&colon) = colons.first().filter(|&&colon| colon > 0) {
        push(
            found,
            term,
            line,
            (start, start + colon - 1),
            &text[..colon],
            none,
        );
    }
}

/// Line and column.
type Position = (Option<u32>, Option<u32>);

/// The `:line` or `:line:column` at the start of `text`, and its length in characters.
/// A zero number is left out, and the column of a missing line with it.
fn position(text: &[Glyph]) -> Option<(Position, usize)> {
    let number = |from: usize| -> Option<(Option<u32>, usize)> {
        if text.get(from)?.c != ':' {
            return None;
        }
        let digits: String = text[from + 1..]
            .iter()
            .map(|glyph| glyph.c)
            .take_while(char::is_ascii_digit)
            .collect();
        let end = from + 1 + digits.len();
        // `:12px` is not a position.
        if digits.is_empty() || text.get(end).is_some_and(|next| next.c.is_alphanumeric()) {
            return None;
        }
        Some((digits.parse().ok().filter(|&n| n > 0), end))
    };
    let (line, end) = number(0)?;
    match number(end) {
        Some((column, end)) => Some(((line, column.filter(|_| line.is_some())), end)),
        None => Some(((line, None), end)),
    }
}

/// Adds the candidate of the cells from `range.0` to `range.1`, whose path is `text`.
fn push<L>(
    found: &mut Vec<PathCandidate>,
    term: &Term<L>,
    line: &[Glyph],
    range: (usize, usize),
    text: &[Glyph],
    (number, column): Position,
) {
    let path: String = text.iter().map(|glyph| glyph.c).collect();
    let path = path.replace("\\ ", " ");
    if path.trim().is_empty() {
        return;
    }
    let (Some(first), Some(last)) = (line.get(range.0), line.get(range.1)) else {
        return;
    };
    // A wide character ends on its spacer.
    let end = match links::next(term, last.point) {
        Some(spacer) if term.grid()[spacer].flags.contains(Flags::WIDE_CHAR_SPACER) => spacer,
        _ => last.point,
    };
    found.push(PathCandidate {
        range: first.point..=end,
        path,
        line: number,
        column,
    });
}

/// Programs that open a session on another machine.
const REMOTE_PROGRAMS: &[&str] = &["ssh", "mosh", "autossh", "sshpass"];

/// Words that run the command following them, and their options taking a value.
const PREFIXES: &[(&str, &[&str])] = &[
    (
        "sudo",
        &["-u", "-g", "-h", "-p", "-C", "-D", "-r", "-t", "-T", "-U"],
    ),
    ("env", &["-u", "-C", "--unset", "--chdir"]),
    ("exec", &["-a"]),
    ("command", &[]),
];

/// Whether `program`, a name or a path, opens a remote session.
pub fn is_remote_program(program: &str) -> bool {
    let name = program.rsplit('/').next().unwrap_or(program);
    REMOTE_PROGRAMS.contains(&name)
}

/// Whether one of the commands chained in `command` opens a remote session.
pub fn runs_remote_session(command: &str) -> bool {
    commands(command).iter().any(|words| {
        let mut words = words.iter().map(String::as_str).peekable();
        let mut valued: &[&str] = &[];
        while let Some(word) = words.next() {
            if let Some(&(_, options)) = PREFIXES
                .iter()
                .find(|(prefix, _)| word.rsplit('/').next() == Some(prefix))
            {
                valued = options;
            } else if word.starts_with('-') {
                if valued.contains(&word) {
                    words.next();
                }
            } else if !is_assignment(word) {
                return is_remote_program(word);
            }
        }
        false
    })
}

/// Whether `word` sets a variable: `NAME=value`.
fn is_assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        !name.is_empty()
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            && !name.starts_with(|c: char| c.is_ascii_digit())
    })
}

/// The words of each command of a command line, split on `;`, `|`, `&`, parentheses
/// and newlines outside quotes.
fn commands(line: &str) -> Vec<Vec<String>> {
    let mut commands = vec![Vec::new()];
    let mut word = String::new();
    let mut quote = None;
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match quote {
            Some(open) if c == open => quote = None,
            Some(_) => word.push(c),
            None if matches!(c, '\'' | '"') => quote = Some(c),
            None if c == '\\' => word.extend(chars.next().filter(|&next| next != '\n')),
            None if matches!(c, ';' | '|' | '&' | '(' | ')' | '\n') => {
                end_word(&mut commands, &mut word);
                commands.push(Vec::new());
            }
            None if c.is_whitespace() => end_word(&mut commands, &mut word),
            None => word.push(c),
        }
    }
    end_word(&mut commands, &mut word);
    commands
}

fn end_word(commands: &mut [Vec<String>], word: &mut String) {
    if !word.is_empty()
        && let Some(command) = commands.last_mut()
    {
        command.push(std::mem::take(word));
    }
}

#[cfg(test)]
mod tests {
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
}
