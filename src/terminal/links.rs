//! Links of the terminal grid: OSC 8 hyperlinks set by the application, and URLs
//! detected in the text. Also the pure decisions around them: whether a link is
//! Graphene's under the pointer, whether a click opens it, whether it may be opened.
//! No window, process or system access.

use std::cell::RefCell;
use std::ops::RangeInclusive;
use std::path::PathBuf;

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Point};
use alacritty_terminal::term::Term;
use alacritty_terminal::term::cell::{Flags, Hyperlink};
use alacritty_terminal::term::search::RegexSearch;
use winit::keyboard::ModifiersState;

/// URLs detected in plain text: the four opened schemes, then every character that is
/// not a control, a blank, or a delimiter commonly put around a URL.
pub(super) const URL_PATTERN: &str =
    "(https?://|file:|mailto:)[^\u{0000}-\u{001F}\u{007F}-\u{009F}<>\"\\s{|}\\\\^⟨⟩`]+";

/// Characters trimmed from the end of a detected URL: sentence punctuation and quotes.
const TRAILING_PUNCTUATION: &[char] = &['.', ',', ';', ':', '!', '?', '\'', '"'];

thread_local! {
    /// The URL search, built once per thread: building its automata is not free.
    static URL_SEARCH: RefCell<Option<RegexSearch>> = const { RefCell::new(None) };
}

/// A link found in a grid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// Cells of the link in the grid it was found in, wrapped lines included.
    pub range: RangeInclusive<Point>,
    pub target: Target,
    /// Set by the application with OSC 8, rather than detected in the text.
    pub explicit: bool,
}

/// What a link opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Uri(String),
    /// A file shown as a path, checked to exist.
    File {
        path: PathBuf,
        line: Option<u32>,
        column: Option<u32>,
    },
}

impl Link {
    /// The URI of an OSC 8 link or a detected URL.
    pub fn uri(&self) -> Option<&str> {
        match &self.target {
            Target::Uri(uri) => Some(uri),
            Target::File { .. } => None,
        }
    }
}

/// The link covering `point` of `term`: the OSC 8 hyperlink of its cell, extended over
/// the adjacent cells with the same hyperlink; otherwise a URL detected on its logical
/// line (wrapped lines joined).
pub fn link_at<L>(term: &Term<L>, point: Point) -> Option<Link> {
    if !in_grid(term, point) {
        return None;
    }
    match hyperlink(term, point) {
        Some(link) => Some(explicit(term, point, &link)),
        None => detected(term, point),
    }
}

/// Whether `point` is a cell of `term`.
pub(super) fn in_grid<L>(term: &Term<L>, point: Point) -> bool {
    point.line >= term.topmost_line()
        && point.line <= term.bottommost_line()
        && point.column <= term.last_column()
}

/// OSC 8 hyperlink of the cell at `point`. The spacer of a wide character carries the
/// hyperlink of the character.
pub(super) fn hyperlink<L>(term: &Term<L>, point: Point) -> Option<Hyperlink> {
    let cell = &term.grid()[point];
    if cell.flags.contains(Flags::WIDE_CHAR_SPACER) && point.column.0 > 0 {
        return term.grid()[Point::new(point.line, point.column - 1)].hyperlink();
    }
    cell.hyperlink()
}

/// The cell before `point` on its logical line.
pub(super) fn previous<L>(term: &Term<L>, point: Point) -> Option<Point> {
    if point.column.0 > 0 {
        return Some(Point::new(point.line, point.column - 1));
    }
    let above = point.line - 1i32;
    let wrapped = point.line > term.topmost_line()
        && term.grid()[above][term.last_column()]
            .flags
            .contains(Flags::WRAPLINE);
    wrapped.then(|| Point::new(above, term.last_column()))
}

/// The cell after `point` on its logical line.
pub(super) fn next<L>(term: &Term<L>, point: Point) -> Option<Point> {
    if point.column < term.last_column() {
        return Some(Point::new(point.line, point.column + 1));
    }
    let wrapped = point.line < term.bottommost_line()
        && term.grid()[point.line][point.column]
            .flags
            .contains(Flags::WRAPLINE);
    wrapped.then(|| Point::new(point.line + 1i32, Column(0)))
}

/// The OSC 8 link `link` covering `point`, over every adjacent cell with the same id
/// and URI.
pub(super) fn explicit<L>(term: &Term<L>, point: Point, link: &Hyperlink) -> Link {
    let same = |p: Point| {
        hyperlink(term, p).is_some_and(|other| other.id() == link.id() && other.uri() == link.uri())
    };
    let mut start = point;
    while let Some(p) = previous(term, start).filter(|&p| same(p)) {
        start = p;
    }
    let mut end = point;
    while let Some(p) = next(term, end).filter(|&p| same(p)) {
        end = p;
    }
    Link {
        range: start..=end,
        target: Target::Uri(link.uri().to_owned()),
        explicit: true,
    }
}

/// The URL detected on the logical line of `point` that covers it, trimmed.
fn detected<L>(term: &Term<L>, point: Point) -> Option<Link> {
    let start = term.line_search_left(point);
    let end = term.line_search_right(point);
    URL_SEARCH.with(|search| {
        let mut search = search.borrow_mut();
        let search = match search.as_mut() {
            Some(search) => search,
            None => match RegexSearch::new(URL_PATTERN) {
                Ok(built) => search.insert(built),
                Err(error) => {
                    log::error!("invalid URL pattern: {error}");
                    return None;
                }
            },
        };
        let mut from = start;
        loop {
            let found = term.regex_search_right(search, from, end)?;
            if *found.start() > point {
                return None;
            }
            if *found.end() >= point {
                return trimmed(term, found).filter(|link| link.range.contains(&point));
            }
            if *found.end() >= end {
                return None;
            }
            from = next(term, *found.end())?;
        }
    })
}

/// Removes from the end of `chars` the sentence punctuation, quotes and unbalanced
/// closing brackets that commonly follow a URL or a path.
pub(super) fn trim_end<T>(chars: &mut Vec<T>, of: impl Fn(&T) -> char) {
    while let Some(last) = chars.last().map(&of) {
        let count = |wanted: char| chars.iter().filter(|item| of(item) == wanted).count();
        let unbalanced = |open: char, close: char| last == close && count(close) > count(open);
        if TRAILING_PUNCTUATION.contains(&last) || unbalanced('(', ')') || unbalanced('[', ']') {
            chars.pop();
        } else {
            break;
        }
    }
}

/// The detected URL over `range`, without its trailing punctuation and unbalanced
/// closing brackets. `None` when nothing is left after the scheme.
pub(super) fn trimmed<L>(term: &Term<L>, range: RangeInclusive<Point>) -> Option<Link> {
    // The characters of the range with their cell, wide character spacers skipped.
    let mut chars = Vec::new();
    let mut point = *range.start();
    loop {
        let cell = &term.grid()[point];
        if !cell
            .flags
            .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
        {
            chars.push((point, cell.c));
        }
        if point >= *range.end() {
            break;
        }
        point = next(term, point)?;
    }
    trim_end(&mut chars, |&(_, c)| c);
    let uri: String = chars.iter().map(|(_, c)| c).collect();
    let scheme = uri.find(':')? + 1;
    let after = uri[scheme..].trim_start_matches('/');
    if after.is_empty() {
        return None;
    }
    let first = chars.first()?.0;
    let last = chars.last()?.0;
    // A wide character ends on its spacer.
    let last = match next(term, last) {
        Some(spacer) if term.grid()[spacer].flags.contains(Flags::WIDE_CHAR_SPACER) => spacer,
        _ => last,
    };
    Some(Link {
        range: first..=last,
        target: Target::Uri(uri),
        explicit: false,
    })
}

/// Whether a link under the pointer is Graphene's (hovered, underlined, clickable):
/// always, except where the application captures the mouse (`captured`), where `Ctrl`
/// must be held.
pub fn active(captured: bool, mods: ModifiersState) -> bool {
    !captured || mods.control_key()
}

/// A left press recorded for a possible link click.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Press<C> {
    /// Cell pressed, in whatever coordinates the caller compares.
    pub cell: C,
    /// Rank of the press in a click series: 1, 2 or 3.
    pub clicks: u8,
    pub mods: ModifiersState,
    /// The application captured the mouse at the pressed cell.
    pub captured: bool,
}

/// Whether the release at `release` of the left press `press` on a link opens it.
/// `same_link` tells whether the link under the release is still the pressed one.
///
/// A simple click without movement opens; a drag, a double or triple-click, and `Shift`
/// keep selecting. Where the application captures the mouse, only a `Ctrl` + click
/// (consumed by Graphene, never reported) opens.
pub fn click_opens<C: PartialEq>(press: &Press<C>, release: &C, same_link: bool) -> bool {
    if press.cell != *release || !same_link {
        return false;
    }
    if press.captured {
        return press.mods.control_key();
    }
    press.clicks == 1 && !press.mods.shift_key()
}

/// Whether `link` may be opened, `hostname` being the local host name: detected URLs
/// only with the four detected schemes; `file` URIs only on this machine (empty host,
/// `localhost` or the local host name).
pub fn may_open(link: &Link, hostname: Option<&str>) -> bool {
    let Some(uri) = link.uri() else {
        return true;
    };
    let lower = uri.to_ascii_lowercase();
    if !link.explicit
        && !["http://", "https://", "file:", "mailto:"]
            .iter()
            .any(|scheme| lower.starts_with(scheme))
    {
        return false;
    }
    let Some(rest) = lower.strip_prefix("file://") else {
        return true;
    };
    let host = &rest[..rest.find('/').unwrap_or(rest.len())];
    host.is_empty()
        || host == "localhost"
        || hostname.is_some_and(|name| name.eq_ignore_ascii_case(host))
}

#[cfg(test)]
mod tests;
