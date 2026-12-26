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
mod tests;
