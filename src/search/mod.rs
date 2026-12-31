//! Text search in the history of a pane: the query, its regex, the matches found in
//! the grids of the timeline, and the current match.
//!
//! Pure: it reads the timeline and the live grid, never changes them. The grids are
//! searched top to bottom: each finished block's header then output, the current
//! block's header, then the live grid unless it holds the command line being edited.
//! While the view is frozen, only what it shows is searched, the current block being
//! read from its copy.
//! Matches are kept oldest first; they are numbered from the bottom, 1 being the most
//! recent.

pub mod pane_search;
pub mod selection;
pub mod timeline_selection;

use std::cmp::Ordering;
use std::collections::HashMap;
use std::ops::RangeInclusive;

use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Direction, Line, Point};
use alacritty_terminal::term::Term;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::search::{RegexIter, RegexSearch};

use crate::timeline::view::{self, RowSource};
use crate::timeline::{BlockId, Phase, Status, Timeline, content_rows};

/// Most matches collected: past it the collection stops, keeping the most recent ones.
pub const CAP: usize = 10_000;

/// Which part of the blocks is searched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Zone {
    /// Headers, outputs and the live grid.
    #[default]
    Both,
    /// The command text of the headers, without the prompt.
    Command,
    /// The outputs, and the live grid while a command runs.
    Output,
}

/// Which blocks are searched, by how their command ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StatusFilter {
    /// Every block, the current one included.
    #[default]
    All,
    /// Only the finished blocks whose command exited with 0.
    Success,
    /// Only the finished blocks whose command exited with a non-zero code.
    Failure,
}

impl StatusFilter {
    fn accepts(self, status: Status) -> bool {
        match self {
            StatusFilter::All => true,
            StatusFilter::Success => status == Status::Success,
            StatusFilter::Failure => matches!(status, Status::Failure(_)),
        }
    }
}

/// What to search for.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Query {
    pub text: String,
    /// Upper and lower case differ. Off: the case is ignored, whatever the text holds.
    pub case_sensitive: bool,
    /// The text is a regular expression. Off: it is matched literally.
    pub regex: bool,
    /// Only matches standing between non-word characters (or line ends).
    pub whole_word: bool,
    pub zone: Zone,
    pub status: StatusFilter,
}

/// The query text is not a valid regular expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidRegex;

/// The regex searching for `query`: `None` for an empty text, which finds nothing.
pub fn regex(query: &Query) -> Result<Option<RegexSearch>, InvalidRegex> {
    if query.text.is_empty() {
        return Ok(None);
    }
    let pattern = if query.regex {
        query.text.clone()
    } else {
        escape(&query.text)
    };
    // An inline flag wins over the "smart case" of `RegexSearch::new`, which ignores
    // the case unless the pattern holds an upper case letter.
    let case = if query.case_sensitive {
        "(?-i)"
    } else {
        "(?i)"
    };
    RegexSearch::new(&format!("{case}{pattern}"))
        .map(Some)
        .map_err(|_| InvalidRegex)
}

/// `text` with the regex metacharacters escaped, so that it matches literally.
pub fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        if r"\.+*?()|[]{}^$#&-~".contains(c) {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped
}

/// Which frozen grid of a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Part {
    Header,
    Output,
}

/// A match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    /// The block the match is in; the current block for the live grid.
    pub block: BlockId,
    /// [`RowSource::Header`], [`RowSource::Output`] or [`RowSource::Live`].
    pub source: RowSource,
    /// First and last cells, lines counted from the top of the grid's history, so that
    /// a match in the live grid stays on its text while the screen scrolls. Frozen
    /// grids have no history: their lines are the grid lines. See
    /// [`Match::grid_range`].
    pub range: RangeInclusive<Point>,
}

impl Match {
    /// [`Match::range`] in the lines of `term`, the grid it was found in: history lines
    /// are negative.
    pub fn grid_range<L>(&self, term: &Term<L>) -> RangeInclusive<Point> {
        let history = term.grid().history_size() as i32;
        let shift = |point: Point| Point::new(Line(point.line.0 - history), point.column);
        shift(*self.range.start())..=shift(*self.range.end())
    }

    /// [`Match::range`] in the lines of the view rows over `timeline`, whose current
    /// block lives in `live`: a live match is read from the copy while the view is
    /// frozen.
    pub fn shown_range<L>(&self, timeline: &Timeline, live: &Term<L>) -> RangeInclusive<Point> {
        match (self.source, timeline.frozen_live()) {
            (RowSource::Live, Some(copy)) => self.grid_range(copy),
            (RowSource::Live, None) => self.grid_range(live),
            _ => self.range.clone(),
        }
    }

    /// Order of the matches in the timeline, top to bottom.
    fn key(&self) -> (BlockId, u8, Point) {
        let part = match self.source {
            RowSource::Bar(_) | RowSource::Header(_) | RowSource::Summary(_) => 0,
            RowSource::Output(_)
            | RowSource::Structured(_)
            | RowSource::Filtered(_)
            | RowSource::Explanation(_) => 1,
            RowSource::Live => 2,
        };
        (self.block, part, *self.range.start())
    }
}

/// The matches of a search.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Matches {
    /// Oldest first.
    pub list: Vec<Match>,
    /// The collection stopped at [`CAP`]: older matches were left out.
    pub capped: bool,
}

/// The matches found in a frozen grid, for the columns it had.
struct Entry {
    columns: usize,
    matches: Vec<Match>,
}

/// Searches a timeline for a query. A finished block never changes but at a reflow,
/// so the matches of each frozen grid are kept until the query or its columns change:
/// only the live grid is searched again when output arrives.
pub struct Searcher {
    query: Query,
    regex: Option<RegexSearch>,
    /// The query is not a valid regex.
    invalid: bool,
    cache: HashMap<(BlockId, Part), Entry>,
}

impl Default for Searcher {
    fn default() -> Self {
        Self::new()
    }
}

impl Searcher {
    /// A searcher with an empty query, which finds nothing.
    pub fn new() -> Self {
        Searcher {
            query: Query::default(),
            regex: None,
            invalid: false,
            cache: HashMap::new(),
        }
    }

    pub fn query(&self) -> &Query {
        &self.query
    }

    /// Searches for `query` from now on. When it is not a valid regex, the searcher
    /// keeps it but finds nothing.
    pub fn set_query(&mut self, query: Query) -> Result<(), InvalidRegex> {
        if query != self.query {
            self.cache.clear();
            let regex = regex(&query);
            self.query = query;
            self.invalid = regex.is_err();
            self.regex = regex.ok().flatten();
        }
        if self.invalid {
            Err(InvalidRegex)
        } else {
            Ok(())
        }
    }

    /// The matches of the query in `timeline` and `live`, the session's terminal, or in
    /// what the view shows while it is frozen. Nothing on the alternate screen, whose
    /// screen is not part of the history.
    pub fn search<L>(&mut self, timeline: &Timeline, live: &Term<L>) -> Matches {
        self.cache.retain(|(id, _), _| known_block(timeline, *id));
        if self.regex.is_none() || view::alternate(timeline, live) {
            return Matches::default();
        }
        match timeline.frozen_live() {
            Some(copy) => self.collect(timeline, copy),
            None => self.collect(timeline, live),
        }
    }

    /// The matches of the blocks of the view, `live` being the grid of its live rows.
    fn collect<L>(&mut self, timeline: &Timeline, live: &Term<L>) -> Matches {
        let query = self.query.clone();
        let current = timeline.shown_current();
        let status_on = query.status != StatusFilter::All;
        // Grids bottom to top, so that the cap keeps the most recent matches.
        let mut collector = Collector::default();

        let live_searched = !(current.phase == Phase::Prompt && current.editing)
            && !status_on
            && match query.zone {
                Zone::Both => true,
                Zone::Command => false,
                Zone::Output => current.phase == Phase::Running,
            };
        // An open filter or structured view shows in place of the live output.
        if let Some((grid, controls)) = current.filtered {
            if !status_on
                && query.zone != Zone::Command
                && collector.push(self.found_filtered(current.id, grid, controls))
            {
                return collector.finish();
            }
        } else if let Some(grid) = current.structured {
            if !status_on
                && query.zone != Zone::Command
                && collector.push(self.found(current.id, grid))
            {
                return collector.finish();
            }
        } else if live_searched && let Some(regex) = self.regex.as_mut() {
            let matches = find(live, regex, query.whole_word, None)
                .into_iter()
                .map(|range| live_match(live, current.id, range))
                .collect();
            if collector.push(matches) {
                return collector.finish();
            }
        }

        if let Some(header) = current.header
            && !status_on
            && query.zone != Zone::Output
        {
            let matches = self.cached(current.id, Part::Header, header, current.command);
            if collector.push(matches) {
                return collector.finish();
            }
        }

        // A frozen view stops at the block which was current.
        let blocks = timeline.blocks().iter().rev();
        for block in blocks.skip_while(|block| block.id >= current.id) {
            if !query.status.accepts(block.status) {
                continue;
            }
            if query.zone != Zone::Command {
                // An open structured view or filter shows in place of the output. Not
                // cached: it is redrawn as the user folds, sorts or filters it.
                let matches = match (&block.filter.view, &block.structured.view) {
                    (Some(view), _) => {
                        self.found_filtered(block.id, &view.grid, view.control_rows())
                    }
                    (None, Some(view)) => self.found(block.id, &view.grid),
                    (None, None) => self.cached(block.id, Part::Output, &block.output, ""),
                };
                if collector.push(matches) {
                    return collector.finish();
                }
            }
            if query.zone != Zone::Output {
                let matches = self.cached(block.id, Part::Header, &block.header, &block.command);
                if collector.push(matches) {
                    return collector.finish();
                }
            }
        }
        collector.finish()
    }

    /// The matches of the structured view `term` of block `id`.
    fn found<L>(&mut self, id: BlockId, term: &Term<L>) -> Vec<Match> {
        let Some(regex) = self.regex.as_mut() else {
            return Vec::new();
        };
        find(term, regex, self.query.whole_word, None)
            .into_iter()
            .map(|range| Match {
                block: id,
                source: RowSource::Structured(id),
                range,
            })
            .collect()
    }

    /// The matches in the result of the filter of block `id`: its controls are not
    /// part of the history.
    fn found_filtered(
        &mut self,
        id: BlockId,
        grid: &Term<VoidListener>,
        controls: usize,
    ) -> Vec<Match> {
        let first = Line(controls as i32);
        let mut matches = self.found(id, grid);
        matches.retain(|found| found.range.start().line >= first);
        for found in &mut matches {
            found.source = RowSource::Filtered(id);
        }
        matches
    }

    /// The matches of the frozen grid `term`, part `part` of block `id`, from the cache
    /// when it was searched with the same columns. `command` is the block's command,
    /// to find the command part of a header.
    fn cached<L>(&mut self, id: BlockId, part: Part, term: &Term<L>, command: &str) -> Vec<Match> {
        let columns = term.columns();
        if let Some(entry) = self.cache.get(&(id, part))
            && entry.columns == columns
        {
            return entry.matches.clone();
        }
        let Some(regex) = self.regex.as_mut() else {
            return Vec::new();
        };
        let from = match (part, self.query.zone) {
            (Part::Header, Zone::Command) => Some(command_start(term, command)),
            _ => None,
        };
        let source = match part {
            Part::Header => RowSource::Header(id),
            Part::Output => RowSource::Output(id),
        };
        let matches: Vec<Match> = find(term, regex, self.query.whole_word, from)
            .into_iter()
            .map(|range| Match {
                block: id,
                source,
                range,
            })
            .collect();
        self.cache.insert(
            (id, part),
            Entry {
                columns,
                matches: matches.clone(),
            },
        );
        matches
    }
}

/// Whether the search filters by zone and status make sense: the shell integration
/// split the history into blocks.
pub fn filters_available(timeline: &Timeline) -> bool {
    !timeline.blocks().is_empty() || timeline.current().header.is_some()
}

/// Index of the match after `index` going to the oldest, wrapping to the most recent.
pub fn older(index: usize, len: usize) -> usize {
    if index == 0 {
        len.saturating_sub(1)
    } else {
        index - 1
    }
}

/// Index of the match after `index` going to the most recent, wrapping to the oldest.
pub fn newer(index: usize, len: usize) -> usize {
    if index + 1 >= len { 0 } else { index + 1 }
}

/// Number shown for the match at `index` among `len`: 1 for the most recent.
pub fn number(index: usize, len: usize) -> usize {
    len - index
}

/// The match current once the query is typed: the most recent one starting above the
/// bottom of the view (`above_bottom`), the most recent one when none does.
pub fn initial(matches: &[Match], above_bottom: impl Fn(&Match) -> bool) -> Option<usize> {
    if matches.is_empty() {
        return None;
    }
    matches
        .iter()
        .rposition(above_bottom)
        .or(Some(matches.len() - 1))
}

/// The index in `matches`, a new search, of `old`, the current match of the previous
/// one: the same source and start, or the next one going to the oldest when it is
/// gone (the most recent when none is older).
pub fn retain(old: &Match, matches: &[Match]) -> Option<usize> {
    if matches.is_empty() {
        return None;
    }
    let key = old.key();
    let mut older = None;
    for (index, candidate) in matches.iter().enumerate() {
        match candidate.key().cmp(&key) {
            Ordering::Equal => return Some(index),
            Ordering::Less => older = Some(index),
            Ordering::Greater => break,
        }
    }
    older.or(Some(matches.len() - 1))
}

fn known_block(timeline: &Timeline, id: BlockId) -> bool {
    timeline.contains(id)
}

/// Matches gathered grid by grid, bottom to top, up to [`CAP`].
#[derive(Default)]
struct Collector {
    groups: Vec<Vec<Match>>,
    total: usize,
    capped: bool,
}

impl Collector {
    /// Adds the matches of the grid above the last one, the most recent ones when they
    /// overflow the cap. Returns whether they did: the collection stops.
    fn push(&mut self, mut matches: Vec<Match>) -> bool {
        let room = CAP - self.total;
        if matches.len() > room {
            self.capped = true;
            matches.drain(..matches.len() - room);
        }
        self.total += matches.len();
        self.groups.push(matches);
        self.capped
    }

    /// Every match, oldest first.
    fn finish(self) -> Matches {
        Matches {
            list: self.groups.into_iter().rev().flatten().collect(),
            capped: self.capped,
        }
    }
}

fn live_match<L>(term: &Term<L>, block: BlockId, range: RangeInclusive<Point>) -> Match {
    let history = term.grid().history_size() as i32;
    let shift = |point: Point| Point::new(Line(point.line.0 + history), point.column);
    Match {
        block,
        source: RowSource::Live,
        range: shift(*range.start())..=shift(*range.end()),
    }
}

/// The matches of `regex` in the content rows of `term`, top to bottom, in grid lines.
/// `whole_word` keeps those standing between non-word characters; `from` keeps those
/// starting at it or after.
fn find<L>(
    term: &Term<L>,
    regex: &mut RegexSearch,
    whole_word: bool,
    from: Option<Point>,
) -> Vec<RangeInclusive<Point>> {
    let grid = term.grid();
    let rows = content_rows(grid);
    if rows == 0 {
        return Vec::new();
    }
    let history = grid.history_size() as i32;
    let top = Point::new(Line(-history), Column(0));
    let start = from.map_or(top, |from| from.max(top));
    let end = Point::new(Line(rows as i32 - history - 1), Column(grid.columns() - 1));
    let mut matches = find_in(term, regex, start, end);
    matches.retain(|range| !whole_word || is_whole_word(term, range));
    matches
}

/// The first match of [`find_in`], without searching the lines after it.
pub(crate) fn find_first<L>(
    term: &Term<L>,
    regex: &mut RegexSearch,
    start: Point,
    end: Point,
) -> Option<RangeInclusive<Point>> {
    let mut from = start;
    while from <= end {
        let to = term.line_search_right(from).min(end);
        if let Some(found) = find_in(term, regex, from, to).into_iter().next() {
            return Some(found);
        }
        from = Point::new(to.line + 1, Column(0));
    }
    None
}

/// The matches of `regex` between `start` and `end`, both included, left to right and
/// top to bottom. Nothing when `start` is after `end`.
///
/// Logical lines (a line and those it wraps into) are searched one at a time: a match
/// cannot span two of them, and a regex anchored with `^` would otherwise stop the
/// search at the first line it does not match.
pub(crate) fn find_in<L>(
    term: &Term<L>,
    regex: &mut RegexSearch,
    start: Point,
    end: Point,
) -> Vec<RangeInclusive<Point>> {
    let mut matches = Vec::new();
    let mut from = start;
    while from <= end {
        let to = term.line_search_right(from).min(end);
        // `RegexIter` wraps around the whole grid once its origin passes `to`, which
        // happens after a wide character: stop at the first match going back.
        let mut last = None;
        matches.extend(
            RegexIter::new(from, to, Direction::Right, term, regex).take_while(|range| {
                let onward = *range.start() >= from
                    && *range.end() <= to
                    && last.is_none_or(|last| *range.start() > last);
                last = Some(*range.end());
                onward
            }),
        );
        from = Point::new(to.line + 1, Column(0));
    }
    matches
}

/// Whether the characters just before and after `range` (across wrapped lines) are not
/// word characters.
pub(crate) fn is_whole_word<L>(term: &Term<L>, range: &RangeInclusive<Point>) -> bool {
    let before = char_before(term, *range.start());
    let after = char_after(term, *range.end());
    !before.is_some_and(is_word) && !after.is_some_and(is_word)
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The character before `point` on its line, or at the end of the line above when it
/// wraps into this one.
fn char_before<L>(term: &Term<L>, point: Point) -> Option<char> {
    let grid = term.grid();
    let last = Column(grid.columns() - 1);
    let mut point = if point.column > Column(0) {
        Point::new(point.line, point.column - 1)
    } else {
        let above = Line(point.line.0 - 1);
        if above < grid.topmost_line() || !grid[above][last].flags.contains(Flags::WRAPLINE) {
            return None;
        }
        Point::new(above, last)
    };
    let flags = grid[point].flags;
    if flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
        if point.column == Column(0) {
            return None;
        }
        point.column -= 1;
    }
    Some(grid[point].c)
}

/// The character after `point` on its line, or at the start of the line below when
/// this one wraps into it.
fn char_after<L>(term: &Term<L>, point: Point) -> Option<char> {
    let grid = term.grid();
    let last = Column(grid.columns() - 1);
    let mut point = point;
    if grid[point].flags.contains(Flags::WIDE_CHAR) && point.column < last {
        point.column += 1;
    }
    if point.column < last {
        let next = Point::new(point.line, point.column + 1);
        if grid[next].flags.contains(Flags::LEADING_WIDE_CHAR_SPACER) {
            return wrapped_next(term, next);
        }
        return Some(grid[next].c);
    }
    wrapped_next(term, point)
}

/// The first character of the line below `point`, on the last column, when its line
/// wraps.
fn wrapped_next<L>(term: &Term<L>, point: Point) -> Option<char> {
    let grid = term.grid();
    let last = Column(grid.columns() - 1);
    let below = Line(point.line.0 + 1);
    if below > grid.bottommost_line() || !grid[point.line][last].flags.contains(Flags::WRAPLINE) {
        return None;
    }
    Some(grid[below][Column(0)].c)
}

/// Start of the command part of a header: where the first line of `command` last
/// appears in it. The top of the header when the command is empty or not found.
fn command_start<L>(term: &Term<L>, command: &str) -> Point {
    let grid = term.grid();
    let top = Point::new(grid.topmost_line(), Column(0));
    let first = command.lines().next().unwrap_or("").trim_end();
    if first.trim().is_empty() {
        return top;
    }
    let Ok(mut regex) = RegexSearch::new(&format!("(?-i){}", escape(first))) else {
        return top;
    };
    let rows = content_rows(grid);
    if rows == 0 {
        return top;
    }
    let history = grid.history_size() as i32;
    let end = Point::new(Line(rows as i32 - history - 1), Column(grid.columns() - 1));
    term.regex_search_left(&mut regex, end, top)
        .map_or(top, |range| *range.start())
}

#[cfg(test)]
mod tests;
