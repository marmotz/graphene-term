//! The text the highlighting triggers color in the rows shown, computed as they are
//! drawn: a reloaded `triggers.toml` also applies to the history.

use std::mem;
use std::ops::RangeInclusive;

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::Term;

use super::{HighlightMode, Trigger, TriggerColor};
use crate::search;
use crate::timeline::view;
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
                    RowSource::Filtered(id) => {
                        timeline
                            .filtered_grid(id)
                            .map_or_else(Vec::new, |(grid, controls)| {
                                // Never the controls.
                                let first = first.max(Line(controls as i32));
                                if first > last {
                                    return Vec::new();
                                }
                                search_lines(grid, &mut highlighting, first, last)
                            })
                    }
                    RowSource::Live
                        if timeline.shown_phase() == Phase::Running
                            && !view::alternate(timeline, live) =>
                    {
                        match timeline.frozen_live() {
                            Some(frozen) => search_lines(frozen, &mut highlighting, first, last),
                            None => search_lines(live, &mut highlighting, first, last),
                        }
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
        if !matches!(
            row.source,
            RowSource::Output(_) | RowSource::Filtered(_) | RowSource::Live
        ) {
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
mod tests;
