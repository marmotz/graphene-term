//! The text the highlighting triggers color in the rows shown, computed as they are
//! drawn: a reloaded `triggers.toml` also applies to the history.

use std::mem;
use std::ops::RangeInclusive;

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::{Term, TermMode};

use super::{HighlightMode, Trigger, TriggerColor};
use crate::search;
use crate::timeline::view::{RowSource, ViewRow};
use crate::timeline::{Phase, Timeline};

/// Cells a trigger colors, in the lines of the rows of `source`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Highlight {
    pub source: RowSource,
    pub range: RangeInclusive<Point>,
    pub color: TriggerColor,
}

/// The highlights of the outputs shown by `view`, in the order of the triggers: where
/// two cover a cell, the last one wins. The header of a block, the prompt and the
/// alternate screen are never highlighted.
pub fn highlights<L>(timeline: &mut Timeline, view: &[ViewRow], live: &Term<L>) -> Vec<Highlight> {
    // Taken out to search, which needs the triggers mutably, while the blocks are read.
    let mut triggers = mem::take(&mut timeline.triggers);
    let mut found = Vec::new();
    let mut highlighting: Vec<&mut Trigger> = triggers
        .list
        .iter_mut()
        .filter(|trigger| trigger.highlight.is_some())
        .collect();
    if !highlighting.is_empty() {
        let shown: Vec<_> = shown_lines(view)
            .into_iter()
            .map(|(source, first, last)| {
                let spans = match source {
                    RowSource::Output(id) => timeline.block(id).map_or_else(Vec::new, |block| {
                        search_lines(&block.output, &mut highlighting, first, last)
                    }),
                    RowSource::Live
                        if timeline.current().phase == Phase::Running
                            && !live.mode().contains(TermMode::ALT_SCREEN) =>
                    {
                        search_lines(live, &mut highlighting, first, last)
                    }
                    _ => Vec::new(),
                };
                (source, spans)
            })
            .collect();
        // Trigger by trigger across the sources, to keep the order of the file.
        for (index, trigger) in highlighting.iter().enumerate() {
            for (source, spans) in &shown {
                found.extend(spans.iter().filter(|(owner, _)| *owner == index).map(
                    |(_, range)| Highlight {
                        source: *source,
                        range: range.clone(),
                        color: trigger.color,
                    },
                ));
            }
        }
    }
    timeline.triggers = triggers;
    found
}

/// The first and last lines of each output source of `view`.
fn shown_lines(view: &[ViewRow]) -> Vec<(RowSource, Line, Line)> {
    let mut sources: Vec<(RowSource, Line, Line)> = Vec::new();
    for row in view {
        if !matches!(row.source, RowSource::Output(_) | RowSource::Live) {
            continue;
        }
        match sources
            .iter_mut()
            .find(|(source, ..)| *source == row.source)
        {
            Some((_, first, last)) => {
                *first = (*first).min(row.line);
                *last = (*last).max(row.line);
            }
            None => sources.push((row.source, row.line, row.line)),
        }
    }
    sources
}

/// What each trigger colors in the logical lines of `term` shown from `first` to
/// `last`, with its place in `triggers`.
fn search_lines<L>(
    term: &Term<L>,
    triggers: &mut [&mut Trigger],
    first: Line,
    last: Line,
) -> Vec<(usize, RangeInclusive<Point>)> {
    if first < term.topmost_line() || last > term.bottommost_line() {
        return Vec::new();
    }
    let start = term.line_search_left(Point::new(first, Column(0)));
    let end = term.line_search_right(Point::new(last, term.last_column()));
    let mut spans = Vec::new();
    for (index, trigger) in triggers.iter_mut().enumerate() {
        for range in search::find_in(term, &mut trigger.search, start, end) {
            let range = match trigger.highlight {
                Some(HighlightMode::Line) => {
                    term.line_search_left(*range.start())..=term.line_search_right(*range.end())
                }
                _ => range,
            };
            spans.push((index, range));
        }
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Lang;
    use crate::timeline::BlockId;
    use crate::timeline::testing::*;
    use crate::timeline::triggers::Triggers;
    use crate::timeline::view;

    fn triggers(text: &str) -> Triggers {
        let (configs, errors) = crate::config::parse_triggers(text);
        assert_eq!(errors, Vec::new());
        Triggers::default().updated(&configs, Lang::EnUs)
    }

    const LINE: &str = "[[trigger]]\nname = \"l\"\npattern = \"err\"\nhighlight = \"line\"\n";
    const MATCH: &str =
        "[[trigger]]\nname = \"m\"\npattern = \"err\"\nhighlight = \"match\"\ncolor = \"green\"\n";

    fn rows(session: &Session) -> Vec<ViewRow> {
        view::rows(
            &session.timeline,
            &session.term,
            session.term.screen_lines(),
        )
    }

    /// Source, first and last (line, column), and color of a highlight.
    type Span = (RowSource, (i32, usize), (i32, usize), TriggerColor);

    fn spans(session: &mut Session, view: &[ViewRow]) -> Vec<Span> {
        highlights(&mut session.timeline, view, &session.term)
            .into_iter()
            .map(|h| {
                let cell = |p: &Point| (p.line.0, p.column.0);
                (
                    h.source,
                    cell(h.range.start()),
                    cell(h.range.end()),
                    h.color,
                )
            })
            .collect()
    }

    #[test]
    fn a_wrapped_line_starting_above_the_view_is_searched_whole() {
        let mut session = Session::sized(10, 20, 100);
        session.command("x", &["say err 345678901234"], 0);
        session
            .timeline
            .set_triggers(triggers(&format!("{LINE}{MATCH}")));
        let output = RowSource::Output(BlockId(0));
        // Only the second row of the wrapped line is shown.
        let mut view = rows(&session);
        view.retain(|row| row.source == output && row.line == Line(1));
        assert_eq!(view.len(), 1);
        assert_eq!(
            spans(&mut session, &view),
            [
                (output, (0, 0), (1, 9), TriggerColor::Yellow),
                (output, (0, 4), (0, 6), TriggerColor::Green),
            ]
        );
    }

    #[test]
    fn a_header_is_never_highlighted() {
        let mut session = Session::new(100);
        session.command("err", &["fine"], 0);
        session.timeline.set_triggers(triggers(LINE));
        let view = rows(&session);
        assert_eq!(spans(&mut session, &view), []);
    }

    #[test]
    fn the_live_grid_is_searched_only_while_a_command_runs() {
        let mut session = Session::new(100);
        session.feed("$ err");
        session.timeline.set_triggers(triggers(MATCH));
        let view = rows(&session);
        assert_eq!(spans(&mut session, &view), []);

        session.feed(&format!("\r\n{}an err\r\n", start("err")));
        let view = rows(&session);
        assert_eq!(
            spans(&mut session, &view),
            [(RowSource::Live, (0, 3), (0, 5), TriggerColor::Green)]
        );

        // The alternate screen.
        session.feed("\x1b[?1049herr");
        let view = rows(&session);
        assert_eq!(spans(&mut session, &view), []);
    }

    #[test]
    fn a_pattern_anchored_at_the_start_matches_below_the_first_line() {
        let mut session = Session::new(100);
        session.command("x", &["building", "Deployed"], 0);
        session.timeline.set_triggers(triggers(
            "[[trigger]]\nname = \"d\"\npattern = \"^Deployed\"\nregex = true\nhighlight = \"match\"\n",
        ));
        let view = rows(&session);
        assert_eq!(
            spans(&mut session, &view),
            [(
                RowSource::Output(BlockId(0)),
                (1, 0),
                (1, 7),
                TriggerColor::Yellow
            )]
        );
    }
}
