//! State of the search bar of a pane: what is typed and toggled, the matches it finds
//! and the current one, and whether the bar has the keyboard. Pure: the pane hands it
//! its locked timeline and terminal.

use alacritty_terminal::index::Line;
use alacritty_terminal::term::Term;
use winit::keyboard::{Key, ModifiersState, NamedKey, PhysicalKey};

use crate::i18n::{self, Lang, Msg, TerminalMsg, UiText};
use crate::input::Action;
use crate::input::line_edit::{self, FieldKey, LineEdit};
use crate::input::platform::Platform;
use crate::renderer::chrome::search_bar::SearchBarView;
use crate::search::{self, Match, Matches, Query, Searcher, StatusFilter, Zone};
use crate::timeline::view::{RowSource, ViewRow};

/// What a key does while the search bar has the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarKey {
    /// `Escape`: close the bar.
    Close,
    /// `Enter`: go to the older match.
    Older,
    /// `Shift+Enter`: go to the more recent match.
    Newer,
    /// The search shortcut: select the text of the field.
    SelectAll,
    /// Copy, cut, paste or select all in the field.
    Field(FieldKey),
    /// Any other shortcut, run as usual.
    Shortcut(Action),
    /// Any other key edits the field; it never reaches the shell.
    Edit,
}

/// What [`bar_key`] needs to know besides the key.
#[derive(Debug, Clone, Copy)]
pub struct BarContext {
    /// Some of the text of the field is selected.
    pub selection: bool,
    /// The tab has one pane only: there is no other pane to focus.
    pub single_pane: bool,
    /// Which editing keys apply.
    pub platform: Platform,
}

/// What `key`, held with `mods` and bound to `action`, does in a search bar that has
/// the keyboard. A shortcut bound to a key wins over the `Ctrl` keys of the field.
pub fn bar_key(
    key: &Key,
    physical: PhysicalKey,
    mods: ModifiersState,
    action: Option<Action>,
    context: BarContext,
) -> BarKey {
    match key {
        Key::Named(NamedKey::Escape) => return BarKey::Close,
        Key::Named(NamedKey::Enter) if mods.shift_key() => return BarKey::Newer,
        Key::Named(NamedKey::Enter) => return BarKey::Older,
        _ => {}
    }
    match action {
        Some(Action::OpenSearch) => BarKey::SelectAll,
        Some(Action::Paste) => BarKey::Field(FieldKey::Paste),
        Some(Action::Copy) if context.selection => BarKey::Field(FieldKey::Copy),
        // Like at the prompt, `Ctrl+Shift+Left` and `Right` select words when there
        // is no other pane to focus. The pane focus keys of macOS are no editing keys.
        Some(Action::FocusPane(_))
            if context.single_pane && context.platform == Platform::Linux =>
        {
            BarKey::Edit
        }
        Some(action) => BarKey::Shortcut(action),
        None => match line_edit::classify(key, physical, mods, None, context.platform) {
            FieldKey::Edit => BarKey::Edit,
            op => BarKey::Field(op),
        },
    }
}

/// What the counter of the bar shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Counter {
    /// Nothing typed.
    Empty,
    /// The query is not a valid regex.
    Invalid,
    /// `current` (1 for the most recent, `None` without match) among `total`; `capped`
    /// when the search stopped at [`search::CAP`].
    Count {
        current: Option<usize>,
        total: usize,
        capped: bool,
    },
}

/// The open search bar of a pane.
pub struct SearchState {
    pub field: LineEdit,
    pub case_sensitive: bool,
    pub regex: bool,
    pub whole_word: bool,
    pub zone: Zone,
    pub status: StatusFilter,
    /// The bar has the keyboard; otherwise keys go to the shell, the bar staying open.
    pub focused: bool,
    searcher: Searcher,
    matches: Matches,
    /// Index of the current match in `matches.list`.
    current: Option<usize>,
    invalid: bool,
    /// Revision of the pane at the last search, `None` before the first one.
    seen: Option<u64>,
    /// Changes whenever the matches or the current one change, so that a frame
    /// highlighting them is captured again.
    revision: u64,
}

impl Default for SearchState {
    fn default() -> Self {
        Self::new()
    }
}

impl SearchState {
    /// A bar with an empty field, which has the keyboard.
    pub fn new() -> Self {
        Self {
            field: LineEdit::default(),
            case_sensitive: false,
            regex: false,
            whole_word: false,
            zone: Zone::default(),
            status: StatusFilter::default(),
            focused: true,
            searcher: Searcher::new(),
            matches: Matches::default(),
            current: None,
            invalid: false,
            seen: None,
            revision: 0,
        }
    }

    /// The query of the field and the toggles.
    pub fn query(&self) -> Query {
        Query {
            text: self.field.text().to_owned(),
            case_sensitive: self.case_sensitive,
            regex: self.regex,
            whole_word: self.whole_word,
            zone: self.zone,
            status: self.status,
        }
    }

    /// The matches of the last search, oldest first.
    pub fn matches(&self) -> &Matches {
        &self.matches
    }

    /// The current match.
    pub fn current_match(&self) -> Option<&Match> {
        self.current.and_then(|index| self.matches.list.get(index))
    }

    /// Changes whenever the matches or the current one change.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn counter(&self) -> Counter {
        if self.field.text().is_empty() {
            Counter::Empty
        } else if self.invalid {
            Counter::Invalid
        } else {
            let total = self.matches.list.len();
            Counter::Count {
                current: self.current.map(|index| search::number(index, total)),
                total,
                capped: self.matches.capped,
            }
        }
    }

    /// Searches `timeline` over `live` for the query as it is now, the pane being at
    /// `revision`: the current match becomes the most recent one starting above the
    /// bottom of the view `rows`, or the most recent one.
    pub fn requery<L>(
        &mut self,
        timeline: &crate::timeline::Timeline,
        live: &Term<L>,
        rows: &[ViewRow],
        revision: u64,
    ) {
        self.invalid = self.searcher.set_query(self.query()).is_err();
        self.matches = self.searcher.search(timeline, live);
        let bottom = bottom_key(rows);
        self.current = search::initial(&self.matches.list, |m| {
            bottom.is_some_and(|bottom| match_key(m, timeline, live) <= bottom)
        });
        self.seen = Some(revision);
        self.revision += 1;
    }

    /// Searches again when the pane changed since the last search (`revision`): output
    /// arrived, a block finished or the columns changed. The current match stays on
    /// its text, or the next one going to the oldest when it is gone. Returns whether
    /// it searched.
    pub fn refresh<L>(
        &mut self,
        timeline: &crate::timeline::Timeline,
        live: &Term<L>,
        revision: u64,
    ) -> bool {
        if self.seen == Some(revision) {
            return false;
        }
        self.research(timeline, live);
        self.seen = Some(revision);
        true
    }

    /// Searches again now, what is searched having changed: the view was frozen, let go,
    /// or a block reflowed. The current match stays on its text, as in [`Self::refresh`].
    pub fn research<L>(&mut self, timeline: &crate::timeline::Timeline, live: &Term<L>) {
        let old = self.current_match().cloned();
        self.invalid = self.searcher.set_query(self.query()).is_err();
        self.matches = self.searcher.search(timeline, live);
        self.current = match old {
            Some(old) => search::retain(&old, &self.matches.list),
            None => None,
        };
        self.revision += 1;
    }

    /// Searches again at the next refresh, whatever the revision: what is shown changed
    /// without new output.
    pub fn invalidate(&mut self) {
        self.seen = None;
    }

    /// Makes the next match going to the oldest (`older`) or to the most recent the
    /// current one, wrapping at the ends, and returns it. Without current match, the
    /// most recent one.
    pub fn step(&mut self, older: bool) -> Option<&Match> {
        let len = self.matches.list.len();
        if len == 0 {
            return None;
        }
        self.current = Some(match self.current {
            Some(index) if older => search::older(index, len),
            Some(index) => search::newer(index, len),
            None => len - 1,
        });
        self.revision += 1;
        self.current_match()
    }

    /// What the bar shows, in `lang`; `filters` tells whether the history is split into
    /// blocks the zone and status selectors can filter.
    pub fn view(&self, filters: bool, lang: Lang) -> SearchBarView {
        let text = |msg: Msg| i18n::text(lang, &msg);
        let counter = match self.counter() {
            Counter::Empty => UiText::default(),
            Counter::Invalid => text(Msg::Terminal(TerminalMsg::InvalidRegex)),
            Counter::Count {
                current,
                total,
                capped,
            } => {
                let current = current.map_or_else(|| "0".to_owned(), |n| n.to_string());
                let plus = if capped { "+" } else { "" };
                // Digits and signs, written the same in every language.
                UiText::user(format!("{current}/{total}{plus}"))
            }
        };
        SearchBarView {
            field: self.field.clone(),
            focused: self.focused,
            placeholder: text(Msg::Terminal(TerminalMsg::SearchPlaceholder)),
            counter,
            invalid: self.counter() == Counter::Invalid,
            case_sensitive: self.case_sensitive,
            regex: self.regex,
            whole_word: self.whole_word,
            zone: text(match self.zone {
                Zone::Both => Msg::Terminal(TerminalMsg::SearchZoneBoth),
                Zone::Command => Msg::Terminal(TerminalMsg::SearchZoneCommand),
                Zone::Output => Msg::Terminal(TerminalMsg::SearchZoneOutput),
            }),
            status: text(match self.status {
                StatusFilter::All => Msg::Terminal(TerminalMsg::SearchStatusAll),
                StatusFilter::Success => Msg::Terminal(TerminalMsg::SearchStatusSuccess),
                StatusFilter::Failure => Msg::Terminal(TerminalMsg::SearchStatusFailure),
            }),
            filters,
            zone_active: self.zone != Zone::Both,
            status_active: self.status != StatusFilter::All,
        }
    }

    /// Shows the next zone: both, commands, outputs, then both again.
    pub fn next_zone(&mut self) {
        self.zone = match self.zone {
            Zone::Both => Zone::Command,
            Zone::Command => Zone::Output,
            Zone::Output => Zone::Both,
        };
    }

    /// Shows the next status filter: all, successes, failures, then all again.
    pub fn next_status(&mut self) {
        self.status = match self.status {
            StatusFilter::All => StatusFilter::Success,
            StatusFilter::Success => StatusFilter::Failure,
            StatusFilter::Failure => StatusFilter::All,
        };
    }
}

/// The line of the live grid or of a frozen grid where `m` starts, in the lines of the
/// view rows (live history lines are negative). See [`Match::shown_range`].
pub fn start_line<L>(m: &Match, timeline: &crate::timeline::Timeline, live: &Term<L>) -> Line {
    m.shown_range(timeline, live).start().line
}

/// Order of a place in the timeline, top to bottom: block, part, line.
type Place = (crate::timeline::BlockId, u8, Line);

fn match_key<L>(m: &Match, timeline: &crate::timeline::Timeline, live: &Term<L>) -> Place {
    (m.block, part(m.source), start_line(m, timeline, live))
}

/// The place of the last row of the view, `None` without row of a block.
fn bottom_key(rows: &[ViewRow]) -> Option<Place> {
    let row = rows.iter().rev().find(|row| row.block.is_some())?;
    let block = row.block?;
    Some(match row.source {
        // A folded block's summary stands for all its output.
        // An explanation stands below it.
        RowSource::Summary(_) | RowSource::Explanation(_) => {
            (block, part(RowSource::Output(block)), Line(i32::MAX))
        }
        // A bar stands above its block's header.
        RowSource::Bar(_) => (block, part(row.source), Line(i32::MIN)),
        source => (block, part(source), row.line),
    })
}

fn part(source: RowSource) -> u8 {
    match source {
        RowSource::Bar(_) | RowSource::Header(_) => 0,
        RowSource::Output(_)
        | RowSource::Summary(_)
        | RowSource::Structured(_)
        | RowSource::Filtered(_)
        | RowSource::Explanation(_) => 1,
        RowSource::Live => 2,
    }
}

#[cfg(test)]
mod tests;
