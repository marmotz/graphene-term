//! Targets of the hint mode: the URLs, identifiers, numbers and user patterns shown on
//! screen, each of which gets a label.
//!
//! Pure: it reads the timeline and the live grid, never changes them. Only the lines the
//! view shows are scanned, a line wrapped over the edge of the view being taken whole.

use std::cell::RefCell;
use std::collections::HashSet;
use std::net::Ipv6Addr;
use std::ops::RangeInclusive;
use std::path::PathBuf;

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::Term;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::search::RegexSearch;

use crate::config::HintPattern;
use crate::search::{find_in, is_whole_word};
use crate::terminal::links;
use crate::timeline::Timeline;
use crate::timeline::view::{RowSource, ViewRow, frozen_term};

/// Most targets collected: past it only the lowest ones are kept.
pub const CAP: usize = 500;

// Hexadecimal digits are matched in the case written: without the flag, a pattern with no
// upper case letter ignores the case.
const UUID_PATTERN: &str =
    "[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}";
const IPV4_PATTERN: &str = r"([0-9]{1,3}\.){3}[0-9]{1,3}(:[0-9]{1,5})?";
const IPV6_PATTERN: &str = r"[0-9a-fA-F]{0,4}:[0-9a-fA-F:]+(\.[0-9]{1,3}){0,3}";
const HASH_PATTERN: &str = "(?-i)[0-9a-f]{7,40}";
const NUMBER_PATTERN: &str = "[0-9]{4,}";

/// What a target is, which decides what can be done with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// An OSC 8 hyperlink: the text shown may differ from the URI it opens.
    Explicit {
        uri: String,
    },
    /// A URL written in the text.
    Url,
    /// A file shown as a path.
    #[expect(dead_code, reason = "paths are not detected yet")]
    Path {
        path: PathBuf,
        line: Option<u32>,
        column: Option<u32>,
    },
    /// A match of the `[hints]` pattern of this name.
    Pattern(String),
    Uuid,
    Ip,
    Hash,
    Number,
}

/// Something on screen that a label can be put on.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "read by the hint mode once it lands")
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// The grid the target is in; never [`RowSource::Summary`].
    pub source: RowSource,
    /// First and last cells in that grid, history lines of the live grid negative.
    pub range: RangeInclusive<Point>,
    /// The text shown, read at detection: the grid may change afterwards.
    pub text: String,
    pub kind: Kind,
}

/// A target before the overlaps are resolved.
struct Candidate {
    target: Target,
    /// Index of the source in the view, top to bottom.
    order: usize,
    /// Number of cells.
    length: usize,
    /// Columns of the grid.
    columns: usize,
    /// The lowest wins between candidates of the same length.
    rank: (u8, usize),
}

/// The built-in searches, built once per thread: building their automata is not free.
struct Builtins {
    url: RegexSearch,
    uuid: RegexSearch,
    ipv4: RegexSearch,
    ipv6: RegexSearch,
    hash: RegexSearch,
    number: RegexSearch,
}

thread_local! {
    static BUILTINS: RefCell<Option<Builtins>> = const { RefCell::new(None) };
}

impl Builtins {
    fn new() -> Option<Self> {
        let build = |pattern: &str| {
            RegexSearch::new(pattern)
                .inspect_err(|error| log::error!("invalid hint pattern {pattern}: {error}"))
                .ok()
        };
        Some(Self {
            url: build(links::URL_PATTERN)?,
            uuid: build(UUID_PATTERN)?,
            ipv4: build(IPV4_PATTERN)?,
            ipv6: build(IPV6_PATTERN)?,
            hash: build(HASH_PATTERN)?,
            number: build(NUMBER_PATTERN)?,
        })
    }
}

/// The lines of one grid the view shows.
struct Span {
    source: RowSource,
    first: Line,
    last: Line,
}

/// The targets on the view rows `rows` of `timeline` and `live`, the session's terminal,
/// top to bottom then left to right. No two share a cell: the longest wins, then OSC 8,
/// URL, path, the `patterns` in their order, UUID, IP, hash and number.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "called by the hint mode once it lands")
)]
pub fn targets<L>(
    timeline: &Timeline,
    live: &Term<L>,
    rows: &[ViewRow],
    patterns: &[HintPattern],
) -> Vec<Target> {
    let mut user: Vec<(&str, RegexSearch)> = patterns
        .iter()
        .filter_map(|pattern| {
            let regex = RegexSearch::new(&pattern.regex)
                .inspect_err(|error| log::warn!("hint pattern {}: {error}", pattern.name))
                .ok()?;
            Some((pattern.name.as_str(), regex))
        })
        .collect();

    BUILTINS.with(|builtins| {
        let mut builtins = builtins.borrow_mut();
        if builtins.is_none() {
            *builtins = Builtins::new();
        }
        let Some(builtins) = builtins.as_mut() else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for (order, span) in spans(rows).iter().enumerate() {
            if span.source == RowSource::Live {
                scan(live, span, order, builtins, &mut user, &mut found);
            } else if let Some(term) = frozen_term(timeline, span.source) {
                scan(term, span, order, builtins, &mut user, &mut found);
            }
        }
        resolve(found)
    })
}

/// The visible lines of each grid of `rows`, top to bottom. Summary rows show no grid.
fn spans(rows: &[ViewRow]) -> Vec<Span> {
    let mut spans: Vec<Span> = Vec::new();
    for row in rows {
        if matches!(row.source, RowSource::Summary(_)) {
            continue;
        }
        match spans.last_mut() {
            Some(span) if span.source == row.source => span.last = row.line,
            _ => spans.push(Span {
                source: row.source,
                first: row.line,
                last: row.line,
            }),
        }
    }
    spans
}

/// Adds to `found` the candidates of the grid `term` on the lines of `span`.
fn scan<L>(
    term: &Term<L>,
    span: &Span,
    order: usize,
    builtins: &mut Builtins,
    user: &mut [(&str, RegexSearch)],
    found: &mut Vec<Candidate>,
) {
    if span.first < term.topmost_line() || span.last > term.bottommost_line() {
        return;
    }
    let start = term.line_search_left(Point::new(span.first, Column(0)));
    let end = term.line_search_right(Point::new(span.last, term.last_column()));
    let mut push = |range: RangeInclusive<Point>, text: String, kind: Kind, rank| {
        // A wrapped line taken whole may hold targets the view does not show at all.
        if range.end().line < span.first || range.start().line > span.last {
            return;
        }
        let lines = (range.end().line.0 - range.start().line.0) as usize;
        let columns = term.columns();
        let length = lines * columns + range.end().column.0 + 1 - range.start().column.0;
        found.push(Candidate {
            target: Target {
                source: span.source,
                range,
                text,
                kind,
            },
            order,
            length,
            columns,
            rank,
        });
    };

    // OSC 8 hyperlinks.
    let mut point = Some(start);
    while let Some(at) = point.filter(|&at| at.line <= end.line) {
        let last = match links::hyperlink(term, at) {
            Some(hyperlink) => {
                let link = links::explicit(term, at, &hyperlink);
                let last = *link.range.end();
                if let Some(uri) = link.uri() {
                    let kind = Kind::Explicit {
                        uri: uri.to_owned(),
                    };
                    let text = text(term, &link.range);
                    push(link.range.clone(), text, kind, (0, 0));
                }
                last
            }
            None => at,
        };
        point = after(term, last);
    }

    for range in find_in(term, &mut builtins.url, start, end) {
        if let Some(link) = links::trimmed(term, range) {
            let text = text(term, &link.range);
            push(link.range, text, Kind::Url, (1, 0));
        }
    }

    for (index, (name, regex)) in user.iter_mut().enumerate() {
        for range in find_in(term, regex, start, end) {
            let text = text(term, &range);
            push(range, text, Kind::Pattern((*name).to_owned()), (3, index));
        }
    }

    let words = |regex: &mut RegexSearch| {
        find_in(term, regex, start, end)
            .into_iter()
            .filter(|range| is_whole_word(term, range))
            .map(|range| (text(term, &range), range))
            .collect::<Vec<_>>()
    };
    for (text, range) in words(&mut builtins.uuid) {
        push(range, text, Kind::Uuid, (4, 0));
    }
    for (text, range) in words(&mut builtins.ipv4) {
        if is_ipv4(&text) {
            push(range, text, Kind::Ip, (5, 0));
        }
    }
    for (mut text, mut range) in words(&mut builtins.ipv6) {
        // The colon of a message following the address, as in "::1: refused".
        if text.ends_with(':') && !text.ends_with("::") {
            text.pop();
            let end = *range.end();
            range = *range.start()..=links::previous(term, end).unwrap_or(end);
        }
        // "::" alone is more often punctuation than an address.
        if text.contains(|c: char| c.is_ascii_hexdigit()) && text.parse::<Ipv6Addr>().is_ok() {
            push(range, text, Kind::Ip, (5, 0));
        }
    }
    for (text, range) in words(&mut builtins.hash) {
        if text.contains(|c: char| c.is_ascii_alphabetic()) {
            push(range, text, Kind::Hash, (6, 0));
        }
    }
    for (text, range) in words(&mut builtins.number) {
        push(range, text, Kind::Number, (7, 0));
    }
}

/// The cell following `point`, onto the next line wrapped or not.
fn after<L>(term: &Term<L>, point: Point) -> Option<Point> {
    if point.column < term.last_column() {
        Some(Point::new(point.line, point.column + 1))
    } else {
        (point.line < term.bottommost_line()).then(|| Point::new(point.line + 1i32, Column(0)))
    }
}

/// The text of the cells of `range`, a range within one logical line.
fn text<L>(term: &Term<L>, range: &RangeInclusive<Point>) -> String {
    let mut text = String::new();
    let mut point = Some(*range.start());
    while let Some(at) = point.filter(|at| at <= range.end()) {
        let cell = &term.grid()[at];
        if !cell
            .flags
            .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
        {
            text.push(cell.c);
            text.extend(cell.zerowidth().into_iter().flatten());
        }
        point = links::next(term, at);
    }
    text
}

/// Whether the four numbers of `text`, before its port, are bytes.
fn is_ipv4(text: &str) -> bool {
    let address = text.split(':').next().unwrap_or(text);
    address.split('.').all(|part| part.parse::<u8>().is_ok())
}

/// The targets kept among `found`: no shared cell, at most [`CAP`], in view order.
fn resolve(mut found: Vec<Candidate>) -> Vec<Target> {
    found.sort_by_key(|c| {
        (
            std::cmp::Reverse(c.length),
            c.rank,
            c.order,
            *c.target.range.start(),
        )
    });
    let mut taken: HashSet<(usize, usize)> = HashSet::new();
    found.retain(|candidate| {
        // Cells numbered from the line 0 of their grid, history ones included.
        let start = *candidate.target.range.start();
        let first = i64::from(start.line.0) * candidate.columns as i64 + start.column.0 as i64;
        let cells =
            (first..first + candidate.length as i64).map(|cell| (candidate.order, cell as usize));
        let free = !cells.clone().any(|cell| taken.contains(&cell));
        if free {
            taken.extend(cells);
        }
        free
    });
    found.sort_by_key(|c| (c.order, *c.target.range.start()));
    found.drain(..found.len().saturating_sub(CAP));
    found.into_iter().map(|c| c.target).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::testing::{Session, start};
    use crate::timeline::view;

    const LINES: usize = 20;

    fn session(columns: usize) -> Session {
        Session::sized(columns, LINES, 1000)
    }

    fn found_with(session: &Session, lines: usize, patterns: &[HintPattern]) -> Vec<Target> {
        let rows = view::rows(&session.timeline, &session.term, lines);
        targets(&session.timeline, &session.term, &rows, patterns)
    }

    fn found(session: &Session) -> Vec<Target> {
        found_with(session, LINES, &[])
    }

    fn texts(targets: &[Target]) -> Vec<&str> {
        targets.iter().map(|t| t.text.as_str()).collect()
    }

    /// Text and kind of the targets of one line of output.
    fn line(text: &str) -> Vec<(String, Kind)> {
        let mut session = session(120);
        session.feed(&format!("{text}\r\n"));
        found(&session)
            .into_iter()
            .map(|t| (t.text, t.kind))
            .collect()
    }

    fn one(text: &str, kind: Kind) -> Vec<(String, Kind)> {
        vec![(text.to_owned(), kind)]
    }

    fn pattern(name: &str, regex: &str) -> HintPattern {
        HintPattern {
            name: name.to_owned(),
            regex: regex.to_owned(),
        }
    }

    #[test]
    fn urls_are_trimmed_like_links() {
        assert_eq!(
            line("see (https://example.com/a)."),
            one("https://example.com/a", Kind::Url)
        );
        assert_eq!(line("see https://."), []);
    }

    #[test]
    fn osc8_links_keep_their_uri_and_shown_text() {
        let kind = Kind::Explicit {
            uri: "https://example.com".to_owned(),
        };
        assert_eq!(
            line("a \x1b]8;;https://example.com\x1b\\the docs\x1b]8;;\x1b\\ b"),
            one("the docs", kind.clone())
        );
        // Over a URL of the same length, the OSC 8 link wins.
        assert_eq!(
            line("\x1b]8;;https://example.com\x1b\\http://x.io\x1b]8;;\x1b\\"),
            one("http://x.io", kind)
        );
    }

    #[test]
    fn identifiers_and_numbers_are_whole_words() {
        let uuid = "123e4567-E89B-12d3-a456-426614174000";
        assert_eq!(line(uuid), one(uuid, Kind::Uuid));
        assert_eq!(line("commit 1a2b3c4."), one("1a2b3c4", Kind::Hash));
        assert_eq!(line("pid 4242,"), one("4242", Kind::Number));
        assert_eq!(line("xyz4242 x1a2b3c4 1a2b3c4_ 123 1A2B3C4"), []);
        // Longer than a hash: none of its pieces is one.
        assert_eq!(line(&"a1".repeat(25)), []);
    }

    #[test]
    fn a_hash_needs_a_letter() {
        assert_eq!(line("1234567"), one("1234567", Kind::Number));
        assert_eq!(line("defaced"), one("defaced", Kind::Hash));
    }

    #[test]
    fn ipv4_numbers_are_bytes() {
        assert_eq!(line("at 192.168.0.1."), one("192.168.0.1", Kind::Ip));
        assert_eq!(line("10.0.0.255:8080"), one("10.0.0.255:8080", Kind::Ip));
        assert_eq!(line("10.0.0.256"), []);
    }

    #[test]
    fn ipv6_addresses_are_parsed() {
        for address in ["::1", "fe80::1", "2001:db8::", "::ffff:10.0.0.1"] {
            assert_eq!(line(&format!("at {address} up")), one(address, Kind::Ip));
        }
        assert_eq!(line("::1: refused"), one("::1", Kind::Ip));
        assert_eq!(line("12:30:45 aa:bb:cc:dd:ee:ff std::vector a :: b"), []);
    }

    #[test]
    fn user_patterns_win_over_the_identifiers_in_their_order() {
        let mut session = session(80);
        session.feed("JIRA-1234 deadbeef1\r\n");
        let patterns = [
            pattern("ticket", "[A-Z]+-[0-9]+"),
            pattern("other", "[A-Z]+-[0-9]+"),
            pattern("dead", "deadbeef1"),
        ];
        let kinds: Vec<Kind> = found_with(&session, LINES, &patterns)
            .into_iter()
            .map(|t| t.kind)
            .collect();
        assert_eq!(
            kinds,
            [
                Kind::Pattern("ticket".to_owned()),
                Kind::Pattern("dead".to_owned())
            ]
        );
    }

    #[test]
    fn the_longest_of_overlapping_targets_wins() {
        assert_eq!(
            line("http://10.0.0.1/1234567a"),
            one("http://10.0.0.1/1234567a", Kind::Url)
        );
        let mut session = session(80);
        session.feed("id-4242\r\n");
        let patterns = [pattern("short", "id-4")];
        assert_eq!(texts(&found_with(&session, LINES, &patterns)), ["id-4"]);
        let patterns = [pattern("long", "id-[0-9]+")];
        assert_eq!(texts(&found_with(&session, LINES, &patterns)), ["id-4242"]);
    }

    #[test]
    fn frozen_blocks_and_the_live_grid_are_scanned() {
        let mut session = session(40);
        session.command("echo 1111", &["2222"], 0);
        session.feed(&format!("$ tail 3333\r\n{}4444\r\n", start("tail 3333")));
        let targets = found(&session);
        assert_eq!(texts(&targets), ["1111", "2222", "3333", "4444"]);
        assert!(matches!(targets[0].source, RowSource::Header(_)));
        assert!(matches!(targets[1].source, RowSource::Output(_)));
        assert_eq!(targets[3].source, RowSource::Live);
    }

    #[test]
    fn only_the_visible_lines_are_scanned() {
        let mut session = session(40);
        for number in 1000..1040 {
            session.feed(&format!("{number}\r\n"));
        }
        let targets = found_with(&session, 5, &[]);
        let rows = view::rows(&session.timeline, &session.term, 5);
        assert!(!targets.is_empty());
        assert!(targets.len() <= 5);
        for target in &targets {
            assert!(rows.iter().any(|row| row.line == target.range.start().line));
        }
    }

    #[test]
    fn a_line_wrapped_over_the_view_edge_is_taken_whole() {
        let mut session = session(10);
        session.feed("http://example.com/path 1234\r\n");
        let mut rows = view::rows(&session.timeline, &session.term, LINES);
        // Only the second line of the three the output wraps on.
        rows.retain(|row| row.line == Line(1));
        let targets = targets(&session.timeline, &session.term, &rows, &[]);
        assert_eq!(texts(&targets), ["http://example.com/path"]);
        assert_eq!(*targets[0].range.start(), Point::new(Line(0), Column(0)));
    }

    #[test]
    fn past_the_cap_the_lowest_targets_are_kept() {
        let mut session = Session::sized(100, 60, 1000);
        for line in 0..55 {
            let numbers: Vec<String> = (0..10)
                .map(|n| (10_000 + line * 10 + n).to_string())
                .collect();
            session.feed(&format!("{}\r\n", numbers.join(" ")));
        }
        let targets = found_with(&session, 60, &[]);
        assert_eq!(targets.len(), CAP);
        assert_eq!(targets[0].text, "10050");
        assert_eq!(targets[CAP - 1].text, "10549");
    }
}
