//! The trigger being edited in the settings, and the preview of what its pattern finds
//! in the output of the active pane.

use std::fmt;
use std::ops::Range;
use std::sync::{Mutex, PoisonError};

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Point};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::Term;
use alacritty_terminal::term::cell::Flags;
use serde::{Deserialize, Serialize};

use crate::config::TriggerConfig;
use crate::config::edit::triggers::TriggerOp;
use crate::i18n::Lang;
use crate::search::{Match, Query, Searcher, Zone};
use crate::theme::palette::Palette;
use crate::timeline::triggers::{HighlightMode, TriggerColor, TriggerPreset};
use crate::timeline::view::RowSource;
use crate::timeline::{Phase, Timeline};

/// Most lines shown by the preview.
pub const PREVIEW_LINES: usize = 50;
/// Most characters of a previewed line, and how many are kept before its first match.
const LINE_CHARS: usize = 300;
const LINE_LEAD: usize = 100;

/// What saving the editor does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// Appends a trigger.
    New,
    /// Writes over this entry of the file.
    Replace(Box<TriggerConfig>),
    /// Appends a copy of this built-in trigger and turns it off.
    Customize(TriggerPreset),
}

/// The fields of the trigger editor.
pub struct TriggerEditor {
    pub target: Target,
    pub name: String,
    pub pattern: String,
    pub regex: bool,
    pub case_sensitive: bool,
    pub highlight: bool,
    pub mode: HighlightMode,
    pub color: TriggerColor,
    pub notify: bool,
    pub bookmark: bool,
    enabled: bool,
    /// The last query asked of the terminal, asked again when it changes.
    asked: Option<TriggerQuery>,
    /// What the terminal answered, `None` until its first answer.
    shown: Option<Preview>,
    /// The colors of the preview, read once from the theme.
    pub palette: Option<Palette>,
}

impl fmt::Debug for TriggerEditor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TriggerEditor")
            .field("target", &self.target)
            .field("name", &self.name)
            .field("pattern", &self.pattern)
            .finish_non_exhaustive()
    }
}

impl TriggerEditor {
    fn from_config(target: Target, name: String, config: &TriggerConfig) -> Self {
        Self {
            target,
            name,
            pattern: config.pattern.clone(),
            regex: config.regex,
            case_sensitive: config.case_sensitive,
            highlight: config.highlight.is_some(),
            mode: config.highlight.unwrap_or(HighlightMode::Match),
            color: config.color,
            notify: config.notify,
            bookmark: config.bookmark,
            enabled: config.enabled,
            asked: None,
            shown: None,
            palette: None,
        }
    }

    /// A new trigger looking for `pattern`, as written.
    pub fn new(pattern: String) -> Self {
        let blank = TriggerConfig {
            preset: None,
            name: String::new(),
            pattern,
            regex: false,
            case_sensitive: false,
            highlight: None,
            color: TriggerColor::Yellow,
            notify: false,
            bookmark: false,
            enabled: true,
            index: 0,
        };
        Self::from_config(Target::New, String::new(), &blank)
    }

    /// The editor of a trigger of the user.
    pub fn edit(trigger: &TriggerConfig) -> Self {
        let target = Target::Replace(Box::new(trigger.clone()));
        Self::from_config(target, trigger.name.clone(), trigger)
    }

    /// A copy of the built-in trigger `preset`, with what `triggers` changes of it.
    pub fn customize(preset: TriggerPreset, triggers: &[TriggerConfig], lang: Lang) -> Self {
        let configured = triggers.iter().find(|t| t.preset == Some(preset));
        let config = configured.cloned().unwrap_or_else(|| preset.config());
        let mut editor = Self::from_config(Target::Customize(preset), preset.name(lang), &config);
        editor.enabled = true;
        editor
    }

    fn query(&self) -> TriggerQuery {
        TriggerQuery {
            pattern: self.pattern.clone(),
            regex: self.regex,
            case_sensitive: self.case_sensitive,
        }
    }

    /// Whether the pattern is a regular expression that does not compile.
    pub fn invalid_regex(&self) -> bool {
        crate::search::regex(&self.query().search_query()).is_err()
    }

    /// Whether the trigger can be written: a name, and a pattern that compiles.
    pub fn valid(&self) -> bool {
        !self.name.trim().is_empty() && !self.pattern.is_empty() && !self.invalid_regex()
    }

    /// The changes to `triggers.toml` that save the editor, none while it is not valid.
    pub fn save(&self) -> Vec<TriggerOp> {
        if !self.valid() {
            return Vec::new();
        }
        let trigger = Box::new(TriggerConfig {
            preset: None,
            name: self.name.trim().to_owned(),
            pattern: self.pattern.clone(),
            regex: self.regex,
            case_sensitive: self.case_sensitive,
            highlight: self.highlight.then_some(self.mode),
            color: self.color,
            notify: self.notify,
            bookmark: self.bookmark,
            enabled: self.enabled,
            index: 0,
        });
        match &self.target {
            Target::New => vec![TriggerOp::Add(trigger)],
            Target::Replace(original) => vec![TriggerOp::Replace {
                index: original.index,
                trigger,
            }],
            Target::Customize(preset) => {
                vec![TriggerOp::Add(trigger), TriggerOp::DisablePreset(*preset)]
            }
        }
    }

    /// Whether the entry edited is no longer what `triggers` holds at its place.
    pub fn outdated(&self, triggers: &[TriggerConfig]) -> bool {
        match &self.target {
            Target::Replace(original) => !triggers.contains(original),
            Target::New | Target::Customize(_) => false,
        }
    }

    /// The query to ask the terminal, `None` while the last one asked still holds.
    pub fn take_query(&mut self) -> Option<TriggerQuery> {
        let query = self.query();
        if self.asked.as_ref() == Some(&query) {
            return None;
        }
        self.asked = Some(query.clone());
        Some(query)
    }

    /// Takes the answer of the terminal.
    pub fn show_preview(&mut self, preview: Preview) {
        self.shown = Some(preview);
    }

    /// What the pattern finds in the pane, `None` until the terminal answered.
    pub fn preview(&self) -> Option<&Preview> {
        self.shown.as_ref()
    }
}

/// A line of the preview, with the bytes of its matches.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreviewLine {
    pub text: String,
    pub matches: Vec<Range<usize>>,
}

/// What a pattern finds in the output of a pane.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preview {
    /// Whether the pane has any command output.
    pub output: bool,
    /// Number of matches.
    pub total: usize,
    /// Older matches were left out of `total`.
    pub capped: bool,
    /// The lines holding them, the most recent first.
    pub lines: Vec<PreviewLine>,
}

/// The pattern of the editor, as asked of the terminal for its preview.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriggerQuery {
    pub pattern: String,
    pub regex: bool,
    pub case_sensitive: bool,
}

impl TriggerQuery {
    fn search_query(&self) -> Query {
        Query {
            text: self.pattern.clone(),
            regex: self.regex,
            case_sensitive: self.case_sensitive,
            zone: Zone::Output,
            ..Query::default()
        }
    }

    /// What the pattern finds in the terminal `term` and the blocks of `timeline`,
    /// locked in that order.
    pub fn search<L: EventListener>(
        &self,
        term: &FairMutex<Term<L>>,
        timeline: &Mutex<Timeline>,
    ) -> Preview {
        let mut searcher = Searcher::new();
        #[expect(
            clippy::let_underscore_must_use,
            reason = "an invalid regex finds nothing, the editor says why"
        )]
        let _ = searcher.set_query(self.search_query());
        let term = term.lock();
        let timeline = timeline.lock().unwrap_or_else(PoisonError::into_inner);
        preview(&mut searcher, &timeline, &term)
    }
}

/// Runs `searcher` over the output of `timeline` and `live`.
fn preview<L>(searcher: &mut Searcher, timeline: &Timeline, live: &Term<L>) -> Preview {
    let output = !timeline.blocks().is_empty() || timeline.current().phase == Phase::Running;
    let matches = searcher.search(timeline, live);
    let mut lines: Vec<PreviewLine> = Vec::new();
    let mut last = None;
    for found in matches.list.iter().rev() {
        let line = match found.source {
            RowSource::Output(id) => timeline
                .block(id)
                .and_then(|block| line_of(&block.output, found, found.range.clone())),
            RowSource::Filtered(id) => timeline
                .filter_view(id)
                .and_then(|view| line_of(&view.grid, found, found.range.clone())),
            RowSource::Live => line_of(live, found, found.grid_range(live)),
            RowSource::Structured(id) => {
                let current = timeline.current();
                let view = if current.id == id {
                    current.structured.view.as_ref()
                } else {
                    timeline
                        .block(id)
                        .and_then(|block| block.structured.view.as_ref())
                };
                view.and_then(|view| line_of(&view.grid, found, found.range.clone()))
            }
            RowSource::Bar(_)
            | RowSource::Header(_)
            | RowSource::Summary(_)
            | RowSource::Explanation(_) => None,
        };
        let Some((key, line)) = line else {
            continue;
        };
        if last == Some(key)
            && let Some(previous) = lines.last_mut()
        {
            previous.matches.extend(line.matches);
            previous.matches.sort_by_key(|range| range.start);
        } else if lines.len() == PREVIEW_LINES {
            break;
        } else {
            lines.push(line);
            last = Some(key);
        }
    }
    for line in &mut lines {
        shorten(line);
    }
    Preview {
        output,
        total: matches.list.len(),
        capped: matches.capped,
        lines,
    }
}

/// The logical line of `term` holding the match `range` of `found`, and what tells it
/// apart from the other lines.
fn line_of<L>(
    term: &Term<L>,
    found: &Match,
    range: std::ops::RangeInclusive<Point>,
) -> Option<((RowSource, i32), PreviewLine)> {
    let (from, to) = (*range.start(), *range.end());
    if from.line < term.topmost_line() || to.line > term.bottommost_line() {
        return None;
    }
    let start = term.line_search_left(Point::new(from.line, Column(0)));
    let end = term.line_search_right(Point::new(to.line, term.last_column()));
    let mut text = String::new();
    let (mut first, mut last) = (None, 0);
    let mut point = start;
    loop {
        let cell = &term.grid()[point];
        if !cell
            .flags
            .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
        {
            if point >= from && point <= to {
                first.get_or_insert(text.len());
            }
            text.push(if cell.c == '\t' { ' ' } else { cell.c });
            text.extend(cell.zerowidth().into_iter().flatten());
            if point >= from && point <= to {
                last = text.len();
            }
        }
        if point >= end {
            break;
        }
        if point.column == term.last_column() {
            point = Point::new(point.line + 1, Column(0));
        } else {
            point.column += 1;
        }
    }
    text.truncate(text.trim_end().len());
    let first = first?.min(text.len());
    let found_range = first..last.min(text.len());
    Some((
        (found.source, start.line.0),
        PreviewLine {
            text,
            matches: vec![found_range],
        },
    ))
}

/// Cuts a long line around its first match.
fn shorten(line: &mut PreviewLine) {
    let boundaries: Vec<usize> = line.text.char_indices().map(|(at, _)| at).collect();
    if boundaries.len() <= LINE_CHARS {
        return;
    }
    let first = line.matches.first().map_or(0, |range| range.start);
    let at = boundaries.partition_point(|&boundary| boundary < first);
    let skipped = at.saturating_sub(LINE_LEAD);
    let start = boundaries[skipped];
    let end = boundaries
        .get(skipped + LINE_CHARS)
        .copied()
        .unwrap_or(line.text.len());
    line.text = line.text[start..end].to_owned();
    line.matches.retain_mut(|range| {
        range.start = range.start.saturating_sub(start).min(end - start);
        range.end = range.end.saturating_sub(start).min(end - start);
        range.start < range.end
    });
}

#[cfg(test)]
mod tests;
