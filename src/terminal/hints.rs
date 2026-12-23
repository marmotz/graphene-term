//! Targets of the hint mode: the URLs, identifiers, numbers and user patterns shown on
//! screen, each of which gets a label.
//!
//! Pure: it reads the timeline and the live grid, never changes them. Only the lines the
//! view shows are scanned, a line wrapped over the edge of the view being taken whole.

use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::{BTreeSet, HashSet};
use std::net::Ipv6Addr;
use std::ops::RangeInclusive;
use std::path::PathBuf;
use std::time::Instant;

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::Term;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::search::RegexSearch;

use crate::config::HintPattern;
use crate::renderer::frame::Frame;
use crate::search::{find_in, is_whole_word};
use crate::terminal::links;
use crate::terminal::path_lookup::{FoundPath, PathWord};
use crate::timeline::BlockId;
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
#[derive(Clone)]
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

/// What is read from the screen on entering the mode: the targets found at once, and the
/// words that may be paths, their texts read before the grid changes.
pub struct Detection {
    found: Vec<Candidate>,
    words: Vec<PathWord>,
    /// The candidates of `words` as targets, each waiting to be told that it is a file.
    paths: Vec<Candidate>,
}

impl Detection {
    /// The words to look up on disk.
    pub fn words(&self) -> &[PathWord] {
        &self.words
    }

    /// The targets, `files` being the words that are files, top to bottom then left to
    /// right. No two share a cell: the longest wins, then OSC 8, URL, path, the user
    /// patterns in their order, UUID, IP, hash and number.
    pub fn targets(&self, files: &[(RowSource, FoundPath)]) -> Vec<Target> {
        let mut found = self.found.clone();
        for (source, file) in files {
            let path = self.paths.iter().find(|candidate| {
                candidate.target.source == *source && candidate.target.range == file.range
            });
            if let Some(candidate) = path {
                let mut candidate = candidate.clone();
                candidate.target.kind = Kind::Path {
                    path: file.path.clone(),
                    line: file.line,
                    column: file.column,
                };
                found.push(candidate);
            }
        }
        resolve(found)
    }
}

impl Detection {
    /// Drops what is on a prompt: only the typed command of a header keeps its targets,
    /// and the prompt being edited none. Without shell integration there is no prompt
    /// to know of, and everything stays.
    fn keep_typed<L>(&mut self, timeline: &Timeline, live: &Term<L>) {
        let current = timeline.current();
        let prompt = (current.phase == crate::timeline::Phase::Prompt)
            .then(|| current.prompt_start(live))
            .flatten();
        let mut typed: HashMap<BlockId, Vec<RangeInclusive<Point>>> = HashMap::new();
        let mut allowed = |target: &Target| match target.source {
            RowSource::Live => prompt.is_none_or(|start| *target.range.start() < start),
            RowSource::Header(id) => typed
                .entry(id)
                .or_insert_with(|| {
                    let command = match timeline.block(id) {
                        Some(block) => &block.command,
                        None => &current.command,
                    };
                    frozen_term(timeline, target.source)
                        .map_or_else(Vec::new, |term| command_ranges(term, command))
                })
                .iter()
                .any(|range| {
                    range.contains(target.range.start()) && range.contains(target.range.end())
                }),
            RowSource::Output(_) | RowSource::Structured(_) | RowSource::Summary(_) => true,
        };
        self.found.retain(|candidate| allowed(&candidate.target));
        self.paths.retain(|candidate| allowed(&candidate.target));
    }
}

/// Where the lines of `command` are written in the grid `term` of a header, each one
/// after the one before; the last writing of the first line, after the prompt. Empty when
/// the command is unknown or not found.
fn command_ranges<L>(term: &Term<L>, command: &str) -> Vec<RangeInclusive<Point>> {
    // The characters of the grid and their points, wrapped rows joined.
    let mut text: Vec<(char, Point)> = Vec::new();
    let mut line = term.topmost_line();
    while line <= term.bottommost_line() {
        let row = &term.grid()[line];
        for column in 0..term.columns() {
            let cell = &row[Column(column)];
            if !cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
                text.push((cell.c, Point::new(line, Column(column))));
            }
        }
        if !row[term.last_column()].flags.contains(Flags::WRAPLINE) {
            text.push(('\n', Point::new(line, term.last_column())));
        }
        line += 1;
    }
    let mut ranges = Vec::new();
    let mut from = 0;
    for (index, wanted) in command.lines().map(str::trim).enumerate() {
        let wanted: Vec<char> = wanted.chars().collect();
        if wanted.is_empty() {
            continue;
        }
        let matches = |at: &usize| {
            text.get(*at..*at + wanted.len())
                .is_some_and(|cells| cells.iter().map(|&(c, _)| c).eq(wanted.iter().copied()))
        };
        let mut starts = from..text.len();
        let found = if index == 0 {
            starts.rev().find(matches)
        } else {
            starts.find(matches)
        };
        let Some(start) = found else {
            break;
        };
        from = start + wanted.len();
        ranges.push(text[start].1..=text[from - 1].1);
    }
    ranges
}

/// Reads the view rows `rows` of `timeline` and `live`, the session's terminal. `words`
/// gives the words that may be paths on the lines of one grid.
pub fn detect<L>(
    timeline: &Timeline,
    live: &Term<L>,
    rows: &[ViewRow],
    patterns: &[HintPattern],
    mut words: impl FnMut(RowSource, (Line, Line)) -> Vec<PathWord>,
) -> Detection {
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
        let mut detection = Detection {
            found: Vec::new(),
            words: Vec::new(),
            paths: Vec::new(),
        };
        let Some(builtins) = builtins.as_mut() else {
            return detection;
        };
        for (order, span) in spans(rows).iter().enumerate() {
            let words = words(span.source, (span.first, span.last));
            if span.source == RowSource::Live {
                scan(live, span, order, builtins, &mut user, &mut detection.found);
                path_candidates(live, order, &words, &mut detection.paths);
            } else if let Some(term) = frozen_term(timeline, span.source) {
                scan(term, span, order, builtins, &mut user, &mut detection.found);
                path_candidates(term, order, &words, &mut detection.paths);
            }
            detection.words.extend(words);
        }
        detection.keep_typed(timeline, live);
        detection
    })
}

/// The targets the candidates of `words` would be if their files exist.
fn path_candidates<L>(
    term: &Term<L>,
    order: usize,
    words: &[PathWord],
    paths: &mut Vec<Candidate>,
) {
    for word in words {
        for path in &word.candidates {
            let target = Target {
                source: word.source,
                range: path.range.clone(),
                text: text(term, &path.range),
                // Replaced by the file found.
                kind: Kind::Path {
                    path: PathBuf::new(),
                    line: None,
                    column: None,
                },
            };
            paths.push(candidate(term, order, target, (2, 0)));
        }
    }
}

fn candidate<L>(term: &Term<L>, order: usize, target: Target, rank: (u8, usize)) -> Candidate {
    let (start, end) = (*target.range.start(), *target.range.end());
    let columns = term.columns();
    let lines = (end.line.0 - start.line.0) as usize;
    let length = lines * columns + end.column.0 + 1 - start.column.0;
    Candidate {
        target,
        order,
        length,
        columns,
        rank,
    }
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
        let target = Target {
            source: span.source,
            range,
            text,
            kind,
        };
        found.push(candidate(term, order, target, rank));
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

/// Letters of the labels, in the order the targets get them.
const ALPHABET: &str = "abcdefghijklmnopqrstuvwxyz";

/// Labels for `count` targets, in alphabetical order. None is the prefix of another:
/// the last letters open the longer labels, as many as needed, and the first ones stay
/// single.
pub fn labels(count: usize) -> Vec<String> {
    labels_of(count, ALPHABET)
}

fn labels_of(count: usize, alphabet: &str) -> Vec<String> {
    let letters: Vec<char> = alphabet.chars().collect();
    // Leaves of the tree of labels, as letter indices, one list per length.
    let mut short: Vec<Vec<usize>> = (0..letters.len()).map(|letter| vec![letter]).collect();
    let mut long: Vec<Vec<usize>> = Vec::new();
    while short.len() + long.len() < count {
        if short.is_empty() {
            short = std::mem::take(&mut long);
            short.sort();
        }
        let Some(prefix) = short.pop() else {
            break;
        };
        long.extend((0..letters.len()).map(|letter| {
            let mut label = prefix.clone();
            label.push(letter);
            label
        }));
    }
    long.sort();
    short
        .into_iter()
        .chain(long)
        .take(count)
        .map(|label| label.into_iter().map(|letter| letters[letter]).collect())
        .collect()
}

/// A key press, as the hint mode reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HintKey {
    Char(char),
    Space,
    Backspace,
    Enter,
    Escape,
}

/// What a key asks of the application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HintOutcome {
    /// Nothing to do beyond drawing the new [`HintMode::revision`].
    None,
    /// Open the action menu for these targets, top to bottom.
    OpenMenu(Vec<Target>),
    /// Close the action menu: the mode is back to the labels.
    CloseMenu,
    /// Leave the mode without acting.
    Close,
}

/// Where the mode is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// The paths on screen are being checked: no label is shown yet, keys are kept.
    Waiting {
        deadline: Instant,
    },
    Labels,
    /// The action menu is open.
    Menu,
}

/// What the frame draws for one target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HintLabel {
    pub source: RowSource,
    pub range: RangeInclusive<Point>,
    /// `None` on a checked target whose label the typed letters ruled out.
    pub label: Option<String>,
    /// Letters of `label` already typed.
    pub typed: usize,
    /// Taken by the next action: checked, or the one the open menu follows.
    pub checked: bool,
    /// Carries the check mark: checked, or typed with others checked.
    pub marked: bool,
}

/// What the frame draws of the mode. Targets ruled out and not checked are not listed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HintView {
    pub labels: Vec<HintLabel>,
}

/// The hint mode of a pane, over a screen frozen as it was on entry.
#[derive(Debug, Clone)]
pub struct HintMode {
    /// The frame captured on entry, drawn under the labels.
    pub base: Frame,
    /// The view rows of `base`.
    pub rows: Vec<ViewRow>,
    targets: Vec<Target>,
    /// The label of each target, in the order of `targets`.
    labels: Vec<String>,
    typed: String,
    checked: BTreeSet<usize>,
    /// The target whose label opened the menu, which a space then checks.
    chosen: Option<usize>,
    phase: Phase,
    /// Keys pressed while waiting.
    pending: Vec<HintKey>,
    revision: u64,
}

impl HintMode {
    /// A mode showing its labels at once. `targets` come from [`targets`].
    pub fn new(base: Frame, rows: Vec<ViewRow>, targets: Vec<Target>) -> Self {
        let mut mode = Self {
            base,
            rows,
            targets: Vec::new(),
            labels: Vec::new(),
            typed: String::new(),
            checked: BTreeSet::new(),
            chosen: None,
            phase: Phase::Labels,
            pending: Vec::new(),
            revision: 0,
        };
        mode.label(targets);
        mode
    }

    /// A mode showing no label until [`Self::resolve`], due at `deadline`.
    pub fn waiting(
        base: Frame,
        rows: Vec<ViewRow>,
        targets: Vec<Target>,
        deadline: Instant,
    ) -> Self {
        let mut mode = Self::new(base, rows, targets);
        mode.phase = Phase::Waiting { deadline };
        mode
    }

    /// Ends the wait with the final `targets`, in view order, then replays the keys
    /// pressed meanwhile. Does nothing once the labels are shown: they never move.
    pub fn resolve(&mut self, targets: Vec<Target>) -> HintOutcome {
        if !matches!(self.phase, Phase::Waiting { .. }) {
            return HintOutcome::None;
        }
        self.label(targets);
        self.phase = Phase::Labels;
        self.revision += 1;
        if self.targets.is_empty() {
            return HintOutcome::Close;
        }
        let mut outcome = HintOutcome::None;
        for key in std::mem::take(&mut self.pending) {
            match self.key(key) {
                HintOutcome::None => {}
                HintOutcome::Close => return HintOutcome::Close,
                next => outcome = next,
            }
        }
        outcome
    }

    /// Labels the targets in reading order: `a` for the topmost.
    fn label(&mut self, targets: Vec<Target>) {
        self.labels = labels(targets.len());
        self.targets = targets;
    }

    #[cfg(test)]
    fn targets(&self) -> &[Target] {
        &self.targets
    }

    /// The target of the label the open menu follows.
    pub fn chosen(&self) -> Option<&Target> {
        self.targets.get(self.chosen?)
    }

    /// Whether the open menu follows a label, whose target `Space` checks.
    pub fn can_check(&self) -> bool {
        self.chosen.is_some()
    }

    /// How many targets are checked.
    pub fn checked(&self) -> usize {
        self.checked.len()
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// Changes each time what the frame shows of the mode does.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn key(&mut self, key: HintKey) -> HintOutcome {
        match self.phase {
            Phase::Waiting { .. } if key == HintKey::Escape => HintOutcome::Close,
            Phase::Waiting { .. } => {
                self.pending.push(key);
                HintOutcome::None
            }
            Phase::Labels => self.label_key(key),
            Phase::Menu => match key {
                HintKey::Space => self.check_chosen(),
                HintKey::Escape => {
                    self.back();
                    HintOutcome::CloseMenu
                }
                _ => HintOutcome::None,
            },
        }
    }

    /// Back from the menu to the labels, the checked targets kept.
    pub fn back(&mut self) {
        if self.phase == Phase::Menu {
            self.phase = Phase::Labels;
            self.typed.clear();
            self.chosen = None;
            self.revision += 1;
        }
    }

    fn label_key(&mut self, key: HintKey) -> HintOutcome {
        match key {
            HintKey::Char(letter) => self.letter(letter),
            HintKey::Backspace => {
                if self.typed.pop().is_some() {
                    self.revision += 1;
                }
                HintOutcome::None
            }
            HintKey::Enter if self.typed.is_empty() && !self.checked.is_empty() => {
                self.open_menu(None)
            }
            HintKey::Escape => HintOutcome::Close,
            HintKey::Space | HintKey::Enter => HintOutcome::None,
        }
    }

    /// Types `letter`, ignored when no label goes on with it. A label typed in full
    /// opens the menu.
    fn letter(&mut self, letter: char) -> HintOutcome {
        let lower = |c: char| c.to_lowercase().next();
        let Some(letter) = ALPHABET.chars().find(|&c| lower(c) == lower(letter)) else {
            return HintOutcome::None;
        };
        let mut typed = self.typed.clone();
        typed.push(letter);
        if !self.labels.iter().any(|label| label.starts_with(&typed)) {
            return HintOutcome::None;
        }
        self.typed = typed;
        self.revision += 1;
        match self.labels.iter().position(|label| *label == self.typed) {
            Some(index) => self.open_menu(Some(index)),
            None => HintOutcome::None,
        }
    }

    /// Opens the menu for the checked targets and `chosen`.
    fn open_menu(&mut self, chosen: Option<usize>) -> HintOutcome {
        let mut indices = self.checked.clone();
        indices.extend(chosen);
        self.chosen = chosen;
        self.phase = Phase::Menu;
        self.revision += 1;
        HintOutcome::OpenMenu(
            indices
                .into_iter()
                .filter_map(|index| self.targets.get(index).cloned())
                .collect(),
        )
    }

    /// A space after a label: checks or unchecks its target instead of acting.
    fn check_chosen(&mut self) -> HintOutcome {
        let Some(index) = self.chosen else {
            return HintOutcome::None;
        };
        if !self.checked.remove(&index) {
            self.checked.insert(index);
        }
        self.back();
        HintOutcome::CloseMenu
    }

    /// What the frame draws; nothing while waiting.
    pub fn view(&self) -> HintView {
        if matches!(self.phase, Phase::Waiting { .. }) {
            return HintView::default();
        }
        let labels = self
            .targets
            .iter()
            .zip(&self.labels)
            .enumerate()
            .filter_map(|(index, (target, label))| {
                let remaining = label.starts_with(&self.typed);
                let kept = self.checked.contains(&index);
                let chosen = self.phase == Phase::Menu && self.chosen == Some(index);
                let checked = kept || chosen;
                let marked = kept || (chosen && !self.checked.is_empty());
                (remaining || checked).then(|| HintLabel {
                    source: target.source,
                    range: target.range.clone(),
                    label: remaining.then(|| label.clone()),
                    typed: if remaining {
                        self.typed.chars().count()
                    } else {
                        0
                    },
                    checked,
                    marked,
                })
            })
            .collect();
        HintView { labels }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::palette::Palette;
    use crate::timeline::block_selection::BlockSelection;
    use crate::timeline::testing::{Session, start};
    use crate::timeline::view;

    const LINES: usize = 20;

    fn session(columns: usize) -> Session {
        Session::sized(columns, LINES, 1000)
    }

    /// The targets without the paths.
    fn targets<L>(
        timeline: &Timeline,
        live: &Term<L>,
        rows: &[ViewRow],
        patterns: &[HintPattern],
    ) -> Vec<Target> {
        detect(timeline, live, rows, patterns, |_, _| Vec::new()).targets(&[])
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

    /// Three targets, `111111` at the top: labels `a`, `b`, `c` in reading order.
    fn mode_of(output: &str) -> HintMode {
        let mut session = session(80);
        session.feed(output);
        let rows = view::rows(&session.timeline, &session.term, LINES);
        let frame = Frame::capture(
            &session.term,
            &session.timeline,
            &rows,
            &Palette::default(),
            true,
            true,
            &BlockSelection::default(),
        );
        let targets = targets(&session.timeline, &session.term, &rows, &[]);
        HintMode::new(frame, rows, targets)
    }

    fn mode() -> HintMode {
        mode_of("111111\r\n222222 333333\r\n")
    }

    fn typed(mode: &mut HintMode, letters: &str) -> HintOutcome {
        letters
            .chars()
            .map(|c| mode.key(HintKey::Char(c)))
            .last()
            .unwrap_or(HintOutcome::None)
    }

    fn opened(outcome: HintOutcome) -> Vec<String> {
        match outcome {
            HintOutcome::OpenMenu(targets) => targets.into_iter().map(|t| t.text).collect(),
            other => panic!("no menu: {other:?}"),
        }
    }

    /// Label, typed letters and checked state of each target drawn.
    fn drawn(mode: &HintMode) -> Vec<(Option<String>, usize, bool)> {
        mode.view()
            .labels
            .into_iter()
            .map(|l| (l.label, l.typed, l.checked))
            .collect()
    }

    fn shown(label: &str, typed: usize, checked: bool) -> (Option<String>, usize, bool) {
        (Some(label.to_owned()), typed, checked)
    }

    #[test]
    fn labels_are_single_letters_while_there_are_enough() {
        assert_eq!(labels_of(0, "asdf"), Vec::<String>::new());
        assert_eq!(labels_of(1, "asdf"), ["a"]);
        assert_eq!(labels_of(4, "asdf"), ["a", "s", "d", "f"]);
    }

    #[test]
    fn the_last_letters_open_two_then_three_letter_labels() {
        assert_eq!(labels_of(5, "asdf"), ["a", "s", "d", "fa", "fs"]);
        let sixteen = labels_of(16, "asdf");
        assert!(sixteen.iter().all(|label| label.len() == 2));
        let seventeen = labels_of(17, "asdf");
        assert_eq!(seventeen.iter().filter(|l| l.len() == 3).count(), 2);
        for count in [1, 4, 5, 17, 100, CAP] {
            for alphabet in ["as", "asdf", ALPHABET] {
                let labels = labels_of(count, alphabet);
                assert_eq!(labels.len(), count);
                if alphabet == ALPHABET {
                    assert!(labels.is_sorted());
                }
                for (i, a) in labels.iter().enumerate() {
                    for (j, b) in labels.iter().enumerate() {
                        assert!(i == j || !b.starts_with(a.as_str()), "{a} opens {b}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_targets_get_their_labels_in_reading_order() {
        let mode = mode();
        assert_eq!(
            drawn(&mode),
            [
                shown("a", 0, false),
                shown("b", 0, false),
                shown("c", 0, false)
            ]
        );
        assert_eq!(texts(mode.targets()), ["111111", "222222", "333333"]);
    }

    #[test]
    fn a_full_label_opens_the_menu_and_escape_returns() {
        let mut mode = mode();
        assert_eq!(opened(mode.key(HintKey::Char('C'))), ["333333"]);
        assert_eq!(mode.phase(), Phase::Menu);
        assert_eq!(mode.key(HintKey::Char('s')), HintOutcome::None);
        assert_eq!(mode.key(HintKey::Escape), HintOutcome::CloseMenu);
        assert_eq!(mode.phase(), Phase::Labels);
        assert_eq!(drawn(&mode).len(), 3);
        assert_eq!(mode.key(HintKey::Escape), HintOutcome::Close);
    }

    #[test]
    fn a_space_checks_the_labelled_target() {
        let mut mode = mode();
        assert_eq!(mode.key(HintKey::Enter), HintOutcome::None);
        assert_eq!(mode.key(HintKey::Space), HintOutcome::None);
        typed(&mut mode, "c");
        assert_eq!(mode.key(HintKey::Space), HintOutcome::CloseMenu);
        assert_eq!(drawn(&mode)[2], shown("c", 0, true));
        // A label typed with others checked acts on all of them, top to bottom.
        assert_eq!(opened(typed(&mut mode, "a")), ["111111", "333333"]);
        mode.back();
        assert_eq!(opened(mode.key(HintKey::Enter)), ["333333"]);
        mode.back();
        typed(&mut mode, "c");
        mode.key(HintKey::Space);
        assert_eq!(mode.key(HintKey::Enter), HintOutcome::None);
    }

    #[test]
    fn a_typed_target_is_taken_at_once_and_marked_with_others_checked() {
        let mut mode = mode();
        let states = |mode: &HintMode| {
            mode.view()
                .labels
                .iter()
                .map(|l| (l.checked, l.marked))
                .collect::<Vec<_>>()
        };
        typed(&mut mode, "c");
        assert_eq!(states(&mode), [(true, false)]);
        assert_eq!(mode.chosen().map(|t| t.text.as_str()), Some("333333"));
        mode.key(HintKey::Space);
        typed(&mut mode, "b");
        assert_eq!(states(&mode), [(true, true), (true, true)]);
        assert_eq!(mode.chosen().map(|t| t.text.as_str()), Some("222222"));
    }

    #[test]
    fn typing_narrows_the_labels_and_backspace_widens_them() {
        // Three targets over two letters: "a", "sa" and "ss".
        let mut mode = mode();
        mode.labels = labels_of(3, "as");
        typed(&mut mode, "a");
        mode.key(HintKey::Space);
        let revision = mode.revision();
        assert_eq!(typed(&mut mode, "x"), HintOutcome::None);
        assert_eq!(mode.revision(), revision);
        assert_eq!(typed(&mut mode, "s"), HintOutcome::None);
        assert_eq!(
            drawn(&mode),
            [
                (None, 0, true),
                shown("sa", 1, false),
                shown("ss", 1, false)
            ]
        );
        assert_eq!(mode.key(HintKey::Enter), HintOutcome::None);
        assert!(mode.revision() > revision);
        mode.key(HintKey::Backspace);
        assert_eq!(drawn(&mode)[0], shown("a", 0, true));
    }

    #[test]
    fn keys_pressed_while_waiting_are_replayed() {
        let ready = mode();
        let targets = ready.targets().to_vec();
        let deadline = Instant::now();
        let waiting =
            || HintMode::waiting(ready.base.clone(), ready.rows.clone(), Vec::new(), deadline);

        let mut mode = waiting();
        assert_eq!(mode.phase(), Phase::Waiting { deadline });
        assert_eq!(typed(&mut mode, "c"), HintOutcome::None);
        assert_eq!(mode.key(HintKey::Space), HintOutcome::None);
        assert_eq!(typed(&mut mode, "b"), HintOutcome::None);
        assert_eq!(mode.view(), HintView::default());
        assert_eq!(opened(mode.resolve(targets.clone())), ["222222", "333333"]);
        // A late answer changes nothing.
        assert_eq!(mode.resolve(Vec::new()), HintOutcome::None);
        assert_eq!(mode.targets().len(), 3);

        assert_eq!(waiting().key(HintKey::Escape), HintOutcome::Close);
        assert_eq!(waiting().resolve(Vec::new()), HintOutcome::Close);
    }

    #[test]
    fn a_header_keeps_only_the_targets_of_its_typed_command() {
        let mut session = session(80);
        session.feed(&crate::timeline::testing::prompt());
        session.feed("~/a 5489 at 12:00 $ echo 1234");
        session.feed(&start("echo 1234"));
        session.feed("\r\n5678\r\n");
        assert_eq!(texts(&found(&session)), ["1234", "5678"]);
    }

    #[test]
    fn a_right_prompt_is_left_out_of_the_command_line() {
        let mut session = session(80);
        session.feed(&crate::timeline::testing::prompt());
        session.feed("$ echo 1234      at 5489");
        session.feed(&start("echo 1234"));
        session.feed("\r\n");
        assert_eq!(texts(&found(&session)), ["1234"]);
    }

    #[test]
    fn the_prompt_being_edited_has_no_target() {
        let mut session = session(80);
        session.feed("5678\r\n");
        session.feed(&crate::timeline::testing::prompt());
        session.feed("~/a 5489 $ echo 1234");
        assert_eq!(texts(&found(&session)), ["5678"]);
    }

    #[test]
    fn existing_paths_become_targets_ranked_after_urls() {
        let mut session = session(80);
        session.feed("src/main.rs:12 1234 http://a.io/x\r\n");
        let rows = view::rows(&session.timeline, &session.term, LINES);
        let detection = detect(
            &session.timeline,
            &session.term,
            &rows,
            &[],
            |source, (first, last)| {
                crate::terminal::paths::candidates_in(&session.term, first, last)
                    .into_iter()
                    .map(|candidates| PathWord {
                        source,
                        candidates,
                        directories: Vec::new(),
                    })
                    .collect()
            },
        );
        // Every word answered as a file, its longest candidate.
        let files: Vec<(RowSource, FoundPath)> = detection
            .words()
            .iter()
            .map(|word| {
                let candidate = &word.candidates[0];
                let found = FoundPath {
                    range: candidate.range.clone(),
                    path: PathBuf::from("/work").join(&candidate.path),
                    line: candidate.line,
                    column: candidate.column,
                };
                (word.source, found)
            })
            .collect();
        let without: Vec<Kind> = detection.targets(&[]).into_iter().map(|t| t.kind).collect();
        assert_eq!(without, [Kind::Number, Kind::Url]);

        let targets = detection.targets(&files);
        assert_eq!(texts(&targets), ["src/main.rs:12", "1234", "http://a.io/x"]);
        assert!(matches!(&targets[0].kind, Kind::Path { .. }));
        // A file named like a number wins over it, not over a URL.
        assert!(matches!(&targets[1].kind, Kind::Path { .. }));
        assert_eq!(targets[2].kind, Kind::Url);
    }
}
