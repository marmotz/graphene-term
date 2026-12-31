//! Text selection over the timeline. A selection may start in one block and end in
//! another: it is kept as two ends in view sources, and split into one alacritty
//! [`Selection`] per grid it covers (whole grids in the middle), each set on its grid
//! so the frame highlights it and `selection_to_string` reads it.

use std::collections::HashMap;

use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::Term;

use crate::search::selection::{self, clean_copied_text};
use crate::timeline::view::{self, RowSource};
use crate::timeline::{BlockId, Phase, Timeline};

/// One end of a selection: a cell side in a view source. A summary row stands for the
/// whole hidden output of its block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct End {
    pub source: RowSource,
    pub point: Point,
    pub side: Side,
}

/// A text selection over the timeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineSelection {
    ty: SelectionType,
    /// Where the selection started. On the live grid, lines count from the top of its
    /// history, so the end stays on its text while new output scrolls the grid.
    start: End,
    /// Where the selection ends, same convention.
    end: End,
    /// Current block and its phase when the selection started: which content the live
    /// grid held.
    live: (BlockId, Phase),
}

impl TimelineSelection {
    /// An empty selection of kind `ty` at `at`. `live` is the session's terminal.
    pub fn new<L>(ty: SelectionType, at: End, timeline: &Timeline, live: &Term<L>) -> Self {
        let at = absolute(at, live);
        let current = timeline.current();
        TimelineSelection {
            ty,
            start: at,
            end: at,
            live: (current.id, current.phase),
        }
    }

    /// The kind of the selection.
    pub fn kind(&self) -> SelectionType {
        self.ty
    }

    /// Moves the end of the selection to `at`.
    pub fn update<L>(&mut self, at: End, live: &Term<L>) {
        self.end = absolute(at, live);
    }

    /// Whether the selection covers no cell.
    pub fn is_empty<L>(&self, timeline: &Timeline, live: &Term<L>) -> bool {
        match self.parts(timeline, live).as_slice() {
            [] => true,
            [(_, part)] => part.is_empty(),
            _ => false,
        }
    }

    /// Whether the selection reaches the live grid. The live grid is the last source,
    /// so one end is on it.
    pub fn covers_live(&self, timeline: &Timeline) -> bool {
        [self.start, self.end]
            .iter()
            .any(|end| grid_of(timeline, end.source) == RowSource::Live)
    }

    /// Whether the live grid the selection covers was detached into a block since the
    /// selection started: its live ends no longer point at the same content.
    pub fn is_stale(&self, timeline: &Timeline) -> bool {
        let current = timeline.current();
        self.covers_live(timeline) && (current.id, current.phase) != self.live
    }

    /// The selection when it lies on the live grid alone, which still holds the content
    /// it started on: its kind and its ends, upper first, in grid lines. `None`
    /// otherwise.
    pub fn live_ends<L>(
        &self,
        timeline: &Timeline,
        live: &Term<L>,
    ) -> Option<(SelectionType, End, End)> {
        if self.start.source != RowSource::Live
            || self.end.source != RowSource::Live
            || self.is_stale(timeline)
        {
            return None;
        }
        let bounds = bounds(timeline, live, RowSource::Live)?;
        let (start, end) = (
            relative(self.start, live, bounds),
            relative(self.end, live, bounds),
        );
        Some(if start.point <= end.point {
            (self.ty, start, end)
        } else {
            (self.ty, end, start)
        })
    }

    /// The selection split per grid, top to bottom: the first grid from the upper end
    /// to its last cell, the grids in between whole, the last grid from its first cell
    /// to the lower end. A block selection keeps its columns in every grid. Empty when
    /// an end is on a grid no longer shown.
    pub fn parts<L>(&self, timeline: &Timeline, live: &Term<L>) -> Vec<(RowSource, Selection)> {
        let sources = view::sources(timeline, live);
        let rank = |end: &End| {
            let grid = grid_of(timeline, end.source);
            sources.iter().position(|source| *source == grid)
        };
        let (Some(start_rank), Some(end_rank)) = (rank(&self.start), rank(&self.end)) else {
            return Vec::new();
        };
        let bounds = |source| bounds(timeline, live, source);
        let summary = |end: &End| {
            matches!(
                end.source,
                RowSource::Bar(_) | RowSource::Summary(_) | RowSource::Explanation(_)
            )
        };
        // Both ends on one bar: it holds no text, whatever the kind of selection.
        if matches!(self.start.source, RowSource::Bar(_)) && self.end.source == self.start.source {
            return Vec::new();
        }

        // Same grid, no summary: one selection oriented as the user dragged it.
        if start_rank == end_rank && !summary(&self.start) && !summary(&self.end) {
            let grid = sources[start_rank];
            let Some(grid_bounds) = bounds(grid) else {
                return Vec::new();
            };
            let (start, end) = (
                relative(self.start, live, grid_bounds),
                relative(self.end, live, grid_bounds),
            );
            let mut part = Selection::new(self.ty, start.point, start.side);
            part.update(end.point, end.side);
            return vec![(grid, part)];
        }

        let start_first = (start_rank, order(&self.start)) <= (end_rank, order(&self.end));
        let ((upper, upper_rank), (lower, lower_rank)) = if start_first {
            ((self.start, start_rank), (self.end, end_rank))
        } else {
            ((self.end, end_rank), (self.start, start_rank))
        };
        let (Some(upper_bounds), Some(lower_bounds)) =
            (bounds(sources[upper_rank]), bounds(sources[lower_rank]))
        else {
            return Vec::new();
        };
        let upper = resolve(upper, live, upper_bounds, true);
        let lower = resolve(lower, live, lower_bounds, false);

        let block = self.ty == SelectionType::Block;
        (upper_rank..=lower_rank)
            .filter_map(|rank| {
                let grid = sources[rank];
                let grid_bounds = bounds(grid)?;
                let (top, bottom, last) = grid_bounds;
                let first = if rank == upper_rank {
                    (upper.point, upper.side)
                } else if block {
                    (Point::new(top, upper.point.column), upper.side)
                } else {
                    (Point::new(top, Column(0)), Side::Left)
                };
                let final_ = if rank == lower_rank {
                    (lower.point, lower.side)
                } else if block {
                    (Point::new(bottom, lower.point.column), lower.side)
                } else {
                    (Point::new(bottom, last), Side::Right)
                };
                let mut part = Selection::new(self.ty, first.0, first.1);
                part.update(final_.0, final_.1);
                Some((grid, part))
            })
            .collect()
    }
}

/// First line, last line and last column of the grid `source`.
type Bounds = (Line, Line, Column);

fn bounds<L>(timeline: &Timeline, live: &Term<L>, source: RowSource) -> Option<Bounds> {
    match source {
        RowSource::Live => Some((
            live.topmost_line(),
            live.bottommost_line(),
            live.last_column(),
        )),
        source => view::frozen_term(timeline, source).and_then(|term| {
            // A selection in a filtered output takes its result, never its controls.
            let top = match source {
                RowSource::Filtered(id) => Line(timeline.filter_view(id)?.control_rows() as i32),
                _ => term.topmost_line(),
            };
            (top <= term.bottommost_line())
                .then(|| (top, term.bottommost_line(), term.last_column()))
        }),
    }
}

/// Where `end` stands in its grid: a bar is above every line of the header.
fn order(end: &End) -> Point {
    match end.source {
        RowSource::Bar(_) => Point::new(Line(i32::MIN), Column(0)),
        // Below every cell of its block.
        RowSource::Explanation(_) => Point::new(Line(i32::MAX), Column(0)),
        _ => end.point,
    }
}

/// Grid holding the cells of `source`: a bar stands for the start of its block's header,
/// a summary row for its block's output, the live grid for the current block; an
/// explanation row for the grid above it.
fn grid_of(timeline: &Timeline, source: RowSource) -> RowSource {
    match source {
        RowSource::Bar(id) => RowSource::Header(id),
        RowSource::Summary(id) | RowSource::Explanation(id)
            if timeline.filter_view(id).is_some() =>
        {
            RowSource::Filtered(id)
        }
        RowSource::Summary(id) => match timeline.block(id) {
            _ if timeline.structured(id).is_some_and(|s| s.view.is_some()) => {
                RowSource::Structured(id)
            }
            // A frozen view reads the current block from its copy, even once finished.
            _ if timeline.is_frozen_on(id) => RowSource::Live,
            Some(_) => RowSource::Output(id),
            None => RowSource::Live,
        },
        RowSource::Explanation(id) => match timeline.block(id) {
            Some(_) if timeline.structured(id).is_some_and(|s| s.view.is_some()) => {
                RowSource::Structured(id)
            }
            Some(block) if !block.output_is_empty() => RowSource::Output(id),
            _ => RowSource::Header(id),
        },
        source => source,
    }
}

/// `at` with a live line counted from the top of the live history.
fn absolute<L>(mut at: End, live: &Term<L>) -> End {
    if at.source == RowSource::Live {
        at.point.line += live.grid().history_size() as i32;
    }
    at
}

/// `at` back in grid lines, clamped to the grid `bounds`.
fn relative<L>(mut at: End, live: &Term<L>, (top, bottom, last): Bounds) -> End {
    if at.source == RowSource::Live {
        at.point.line -= live.grid().history_size() as i32;
    }
    at.point.line = at.point.line.clamp(top, bottom);
    at.point.column = at.point.column.min(last);
    at
}

/// `at` as the upper or lower end of a selection: on a bar, the first cell of the
/// header; on a summary row, the first or the last cell of the hidden output; on an
/// explanation row, the last cell above it.
fn resolve<L>(at: End, live: &Term<L>, bounds: Bounds, upper: bool) -> End {
    if let RowSource::Bar(_) = at.source {
        let point = Point::new(bounds.0, Column(0));
        return End {
            point,
            side: Side::Left,
            ..at
        };
    }
    if let RowSource::Explanation(_) = at.source {
        return End {
            point: Point::new(bounds.1, bounds.2),
            side: Side::Right,
            ..at
        };
    }
    if !matches!(at.source, RowSource::Summary(_)) {
        return relative(at, live, bounds);
    }
    let (top, bottom, last) = bounds;
    let (point, side) = if upper {
        (Point::new(top, Column(0)), Side::Left)
    } else {
        (Point::new(bottom, last), Side::Right)
    };
    End { point, side, ..at }
}

/// Sets the parts of `selection` on their grids, and clears every other grid's
/// selection. `term` is the session's terminal.
pub fn apply<L>(
    selection: Option<&TimelineSelection>,
    term: &mut Term<L>,
    timeline: &mut Timeline,
) {
    let mut parts: HashMap<RowSource, Selection> = selection
        .map(|selection| selection.parts(timeline, term))
        .unwrap_or_default()
        .into_iter()
        .collect();
    term.selection = parts.remove(&RowSource::Live);
    for (source, frozen) in timeline.frozen_mut() {
        frozen.selection = parts.remove(&source);
    }
}

/// Clears the selection of every grid. Returns whether one had a selection.
pub fn clear<L>(term: &mut Term<L>, timeline: &mut Timeline) -> bool {
    let mut cleared = term.selection.take().is_some();
    for (_, frozen) in timeline.frozen_mut() {
        cleared |= frozen.selection.take().is_some();
    }
    cleared
}

/// Cleaned text selected in the grids, top to bottom, the parts joined by a line
/// break. `None` without selection. A selection in the input of a shell that indents
/// the next lines of a command (fish) comes without those blanks (see
/// [`strip_continuation_indent`]).
pub fn text<L>(term: &Term<L>, timeline: &Timeline) -> Option<String> {
    let mut parts: Vec<String> = timeline
        .frozen()
        .filter_map(|(_, frozen)| frozen.selection_to_string())
        .collect();
    let live = term.selection_to_string().map(|live| {
        match (parts.is_empty(), continuation_indent(term, timeline)) {
            (true, Some(width)) => strip_continuation_indent(&live, width),
            _ => live,
        }
    });
    parts.extend(live);
    joined(&parts)
}

/// The cleaned text of the parts of a selection, one below the other. `None` without
/// part.
fn joined(parts: &[String]) -> Option<String> {
    // The text of whole lines ends with the line break which then separates the parts.
    let lines: Vec<&str> = parts
        .iter()
        .map(|part| part.strip_suffix('\n').unwrap_or(part))
        .collect();
    (!lines.is_empty()).then(|| clean_copied_text(&lines.join("\n")))
}

/// Width of the blanks the shell draws before the lines after the first one of the
/// command, when the live selection starts in the input: the column where it starts.
/// `None` when the shell draws none, or the selection starts before the input, or the
/// live grid is not at the prompt.
fn continuation_indent<L>(term: &Term<L>, timeline: &Timeline) -> Option<usize> {
    let current = timeline.current();
    if current.phase != Phase::Prompt || !current.prompt_indented() {
        return None;
    }
    let range = term.selection.as_ref()?.to_range(term)?;
    let floor = current.prompt_start(term)?;
    (!range.is_block && range.start >= floor).then_some(range.start.column.0)
}

/// `text` with, after each line break, at most `width` blanks removed. The first line
/// is left alone: the selection starts after the prompt. A wrapped line has no break in
/// `text`, so the blanks of a command typed on a long line stay.
fn strip_continuation_indent(text: &str, width: usize) -> String {
    let mut lines = text.split('\n');
    let mut stripped = lines.next().unwrap_or_default().to_owned();
    for line in lines {
        let blanks = line.chars().take(width).take_while(|c| *c == ' ').count();
        stripped.push('\n');
        stripped.push_str(&line[blanks..]);
    }
    stripped
}

/// Sets the parts of `selection` on the grids a frozen view shows, its copies among
/// them, and clears every other grid's selection.
pub fn apply_shown(selection: Option<&TimelineSelection>, timeline: &mut Timeline) {
    let parts = selection
        .zip(timeline.frozen_live())
        .map(|(selection, copy)| selection.parts(timeline, copy))
        .unwrap_or_default();
    for (_, frozen) in timeline.frozen_mut() {
        frozen.selection = None;
    }
    for copy in timeline.copies_mut() {
        copy.selection = None;
    }
    for (source, part) in parts {
        if let Some(term) = timeline.shown_term_mut(source) {
            term.selection = Some(part);
        }
    }
}

/// The grids a frozen view shows, top to bottom.
fn shown_grids(timeline: &Timeline) -> impl Iterator<Item = (RowSource, &Term<VoidListener>)> {
    let sources = timeline
        .frozen_live()
        .map(|copy| view::sources(timeline, copy))
        .unwrap_or_default();
    sources
        .into_iter()
        .filter_map(|source| Some((source, timeline.shown_term(source)?)))
}

/// [`text`] of the selection set on the grids a frozen view shows.
pub fn shown_text(timeline: &Timeline) -> Option<String> {
    let selected: Vec<(RowSource, String)> = shown_grids(timeline)
        .filter_map(|(source, term)| Some((source, term.selection_to_string()?)))
        .collect();
    // The indentation the shell draws is removed from a selection in the input, while
    // the copy still holds the block which was current.
    let indent = match (selected.as_slice(), timeline.frozen_live()) {
        ([(RowSource::Live, _)], Some(copy)) if timeline.is_frozen_on(timeline.current().id) => {
            continuation_indent(copy, timeline)
        }
        _ => None,
    };
    let parts: Vec<String> = selected
        .into_iter()
        .map(|(_, part)| match indent {
            Some(width) => strip_continuation_indent(&part, width),
            None => part,
        })
        .collect();
    joined(&parts)
}

/// [`images`] of the selection set on the grids a frozen view shows.
pub fn shown_images(timeline: &Timeline) -> Vec<(u32, u32)> {
    distinct(shown_grids(timeline).flat_map(|(_, term)| selection::selected_images(term)))
}

fn distinct(found: impl Iterator<Item = (u32, u32)>) -> Vec<(u32, u32)> {
    let mut images = Vec::new();
    for ids in found {
        if !images.contains(&ids) {
            images.push(ids);
        }
    }
    images
}

/// Distinct image placements selected in the grids, top to bottom (see
/// [`selection::selected_images`]).
pub fn images<L>(term: &Term<L>, timeline: &Timeline) -> Vec<(u32, u32)> {
    distinct(
        timeline
            .frozen()
            .flat_map(|(_, frozen)| selection::selected_images(frozen))
            .chain(selection::selected_images(term)),
    )
}

#[cfg(test)]
mod tests;
