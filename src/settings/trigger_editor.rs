//! The trigger being edited in the settings, and the preview of what its pattern finds
//! in the output of the active pane.

use std::fmt;
use std::ops::Range;
use std::sync::{Arc, Mutex, PoisonError};

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Point};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::Term;
use alacritty_terminal::term::cell::Flags;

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
    searcher: Searcher,
    /// The query of `shown`, searched again when it changes.
    searched: Option<Query>,
    shown: Preview,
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
            searcher: Searcher::new(),
            searched: None,
            shown: Preview::default(),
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

    fn query(&self) -> Query {
        Query {
            text: self.pattern.clone(),
            regex: self.regex,
            case_sensitive: self.case_sensitive,
            zone: Zone::Output,
            ..Query::default()
        }
    }

    /// Whether the pattern is a regular expression that does not compile.
    pub fn invalid_regex(&self) -> bool {
        crate::search::regex(&self.query()).is_err()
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

    /// What the pattern finds in `source`, searched again when the query changed.
    pub fn preview(&mut self, source: &PreviewSource) -> &Preview {
        let query = self.query();
        if self.searched.as_ref() != Some(&query) {
            #[expect(
                clippy::let_underscore_must_use,
                reason = "an invalid regex finds nothing, the editor says why"
            )]
            let _ = self.searcher.set_query(query.clone());
            self.shown = (source.0)(&mut self.searcher);
            self.searched = Some(query);
        }
        &self.shown
    }
}

/// A line of the preview, with the bytes of its matches.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PreviewLine {
    pub text: String,
    pub matches: Vec<Range<usize>>,
}

/// What a pattern finds in the output of a pane.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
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

/// The output of the pane the preview searches.
#[derive(Clone)]
pub struct PreviewSource(Arc<dyn Fn(&mut Searcher) -> Preview>);

impl fmt::Debug for PreviewSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PreviewSource")
    }
}

impl PreviewSource {
    /// Searches the terminal `term` and the blocks of `timeline`, locked in that order.
    pub fn new<L: EventListener + 'static>(
        term: Arc<FairMutex<Term<L>>>,
        timeline: Arc<Mutex<Timeline>>,
    ) -> Self {
        Self(Arc::new(move |searcher| {
            let term = term.lock();
            let timeline = timeline.lock().unwrap_or_else(PoisonError::into_inner);
            preview(searcher, &timeline, &term)
        }))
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
            RowSource::Header(_) | RowSource::Summary(_) => None,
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
mod tests {
    use super::*;
    use crate::timeline::testing::*;

    fn run(session: &Session, editor: &mut TriggerEditor) -> Preview {
        let _ = editor.searcher.set_query(editor.query());
        preview(&mut editor.searcher, &session.timeline, &session.term)
    }

    fn texts(preview: &Preview) -> Vec<(&str, Vec<&str>)> {
        preview
            .lines
            .iter()
            .map(|line| {
                let found = line.matches.iter().map(|r| &line.text[r.clone()]).collect();
                (line.text.as_str(), found)
            })
            .collect()
    }

    #[test]
    fn the_preview_lists_the_matching_lines_the_most_recent_first() {
        let mut session = Session::new(100);
        session.command("x", &["err one err", "fine"], 0);
        session.command("y", &["err two"], 0);
        let preview = run(&session, &mut TriggerEditor::new("err".to_owned()));
        assert!(preview.output);
        assert_eq!(preview.total, 3);
        assert_eq!(
            texts(&preview),
            [
                ("err two", vec!["err"]),
                ("err one err", vec!["err", "err"])
            ]
        );
    }

    #[test]
    fn a_header_is_not_searched_and_a_pane_without_output_says_so() {
        let session = Session::new(100);
        let preview = run(&session, &mut TriggerEditor::new("x".to_owned()));
        assert!(!preview.output);

        let mut session = Session::new(100);
        session.command("needle", &["hay"], 0);
        let preview = run(&session, &mut TriggerEditor::new("needle".to_owned()));
        assert!(preview.output);
        assert_eq!((preview.total, preview.lines.len()), (0, 0));
    }

    #[test]
    fn the_preview_keeps_fifty_lines_and_counts_every_match() {
        let mut session = Session::new(1000);
        let lines: Vec<String> = (0..60).map(|i| format!("err {i}")).collect();
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        session.command("x", &lines, 0);
        let preview = run(&session, &mut TriggerEditor::new("err".to_owned()));
        assert_eq!((preview.total, preview.lines.len()), (60, PREVIEW_LINES));
        assert_eq!(preview.lines[0].text, "err 59");
    }

    #[test]
    fn a_long_line_is_cut_around_its_match() {
        let text = format!("{}needle{}", "a".repeat(500), "b".repeat(500));
        let mut line = PreviewLine {
            text,
            matches: std::iter::once(500..506).collect(),
        };
        shorten(&mut line);
        assert_eq!(line.text.len(), LINE_CHARS);
        assert_eq!(&line.text[line.matches[0].clone()], "needle");
    }

    #[test]
    fn saving_needs_a_name_and_a_valid_pattern() {
        let mut editor = TriggerEditor::new("a(".to_owned());
        assert!(editor.save().is_empty(), "no name");
        editor.name = " Deploy ".to_owned();
        editor.regex = true;
        assert!(editor.invalid_regex());
        assert!(editor.save().is_empty());
        editor.regex = false;
        let ops = editor.save();
        let [TriggerOp::Add(trigger)] = &ops[..] else {
            panic!("an addition: {ops:?}");
        };
        assert_eq!((trigger.name.as_str(), trigger.highlight), ("Deploy", None));
    }

    #[test]
    fn customizing_copies_the_built_in_trigger_and_turns_it_off() {
        let preset = TriggerPreset::Errors;
        let (triggers, errors) =
            crate::config::parse_triggers("[[trigger]]\npreset = \"errors\"\nnotify = true\n");
        assert!(errors.is_empty());
        let editor = TriggerEditor::customize(preset, &triggers, Lang::EnUs);
        assert!(editor.notify && editor.highlight && editor.regex);
        let ops = editor.save();
        assert!(matches!(&ops[0], TriggerOp::Add(t) if t.name == "Errors" && t.preset.is_none()));
        assert_eq!(ops[1], TriggerOp::DisablePreset(preset));
    }

    #[test]
    fn editing_replaces_the_entry_until_it_changes_in_the_file() {
        let (triggers, _) = crate::config::parse_triggers(
            "[[trigger]]\nname = \"a\"\npattern = \"x\"\nenabled = false\n",
        );
        let editor = TriggerEditor::edit(&triggers[0]);
        assert!(matches!(
            &editor.save()[..],
            [TriggerOp::Replace { index: 0, trigger }] if !trigger.enabled
        ));
        assert!(!editor.outdated(&triggers));
        assert!(editor.outdated(&[]));
    }
}
