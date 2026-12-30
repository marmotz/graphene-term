//! Copy mode: a keyboard cursor over the history, its movements and where it starts.
//! It moves within its block, whose rows are its header, then its output (or the summary
//! row which stands for the hidden output of a folded block), and jumps to the
//! neighbouring block on demand. The selection goes from the
//! cell where it started to the cursor, both in that block.
//!
//! The view must be frozen ([`Timeline::freeze_view`]): live rows are read from the
//! copy, and the blocks which came after it are not seen.

use alacritty_terminal::grid::{Dimensions, Grid, Scroll};
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::SelectionType;
use alacritty_terminal::term::Term;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::vi_mode::{ViModeCursor, ViMotion};

use crate::search::timeline_selection::{self, End, TimelineSelection};
use crate::timeline::block_actions::Direction;
use crate::timeline::view::{self, RowSource, Span, ViewRow};
use crate::timeline::{BlockId, Timeline};

/// A movement of the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyMotion {
    Left,
    Right,
    Up,
    Down,
    WordNext,
    WordPrevious,
    WordEnd,
    LineStart,
    LineEnd,
    FirstNonBlank,
    PageUp,
    PageDown,
    BlockStart,
    BlockEnd,
}

/// What a selection takes between the cell where it started and the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopySelect {
    /// The characters in reading order.
    Chars,
    /// Whole lines.
    Lines,
    /// A rectangle.
    Block,
}

/// A movement of the cursor which selects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyArrow {
    Left,
    Right,
    Up,
    Down,
}

impl From<CopyArrow> for CopyMotion {
    fn from(arrow: CopyArrow) -> Self {
        match arrow {
            CopyArrow::Left => CopyMotion::Left,
            CopyArrow::Right => CopyMotion::Right,
            CopyArrow::Up => CopyMotion::Up,
            CopyArrow::Down => CopyMotion::Down,
        }
    }
}

/// Where the selection started, and its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Anchor {
    kind: CopySelect,
    at: CopyCursor,
}

/// Where the cursor is: a cell of the grid shown by `source`. On a summary row, which
/// has no grid, the point is the first cell of line 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CopyCursor {
    pub source: RowSource,
    pub point: Point,
}

/// The copy mode of a pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CopyMode {
    /// The block the cursor is in.
    block: BlockId,
    cursor: CopyCursor,
    /// `None` without selection. In the same block as the cursor.
    anchor: Option<Anchor>,
}

impl CopyMode {
    /// The cursor on the first row of the block `selected` (not on the alternate screen,
    /// which shows no block), or else on the last of the
    /// view rows `rows` holding text or a summary. `None` when there is no such row.
    pub fn start<L>(
        timeline: &mut Timeline,
        live: &Term<L>,
        rows: &[ViewRow],
        selected: Option<BlockId>,
    ) -> Option<Self> {
        let blocks = view::block_ids(timeline, live);
        let selected =
            selected.filter(|id| blocks.contains(id) && !view::alternate(timeline, live));
        if let Some(id) = selected {
            timeline.reflow(id, live.columns());
            if let Some(cursor) = start_of(&view::block_spans(timeline, live, id)) {
                return Some(Self {
                    block: id,
                    cursor,
                    anchor: None,
                });
            }
        }
        let row = rows
            .iter()
            .rev()
            .find(|row| !matches!(row.source, RowSource::Bar(_) | RowSource::Explanation(_)))?;
        let line = match row.source {
            RowSource::Summary(_) => Line(0),
            _ => row.line,
        };
        // The alternate screen has no card: its rows are of the current block.
        let block = row.block.or_else(|| blocks.last().copied())?;
        let mut mode = Self {
            block,
            cursor: CopyCursor {
                source: row.source,
                point: Point::new(line, Column(0)),
            },
            anchor: None,
        };
        mode.settle(timeline, live);
        Some(mode)
    }

    pub fn cursor(&self) -> CopyCursor {
        self.cursor
    }

    /// The block the cursor is in.
    #[cfg(test)]
    pub fn block(&self) -> BlockId {
        self.block
    }

    /// Puts the cursor on the first row of the neighbouring block in `direction`, which
    /// drops the selection. Nothing changes without such a block, nor on the alternate
    /// screen, which shows no block.
    pub fn jump<L>(&mut self, timeline: &mut Timeline, live: &Term<L>, direction: Direction) {
        self.settle(timeline, live);
        if view::alternate(timeline, live) {
            return;
        }
        let mut blocks = view::block_ids(timeline, live);
        if direction == Direction::Previous {
            blocks.reverse();
        }
        for id in blocks
            .into_iter()
            .skip_while(|&id| id != self.block)
            .skip(1)
        {
            timeline.reflow(id, live.columns());
            if let Some(cursor) = start_of(&view::block_spans(timeline, live, id)) {
                self.block = id;
                self.cursor = cursor;
                self.anchor = None;
                return;
            }
        }
    }

    /// Puts the cursor on `point` of the grid `source` of block `id`, a search result: on
    /// the summary row when the output holding it is folded. Another block drops the
    /// selection. Nothing changes without such a block, nor on the alternate screen.
    pub fn go_to<L>(
        &mut self,
        timeline: &mut Timeline,
        live: &Term<L>,
        id: BlockId,
        source: RowSource,
        point: Point,
    ) {
        self.settle(timeline, live);
        if view::alternate(timeline, live) {
            return;
        }
        let spans = view::block_spans(timeline, live, id);
        let Some(cursor) = kept(timeline, &spans, CopyCursor { source, point }) else {
            return;
        };
        if id != self.block {
            self.block = id;
            self.anchor = None;
        }
        self.cursor = cursor;
    }

    /// Folds the block of the cursor, or unfolds it; nothing for a block without output
    /// to hide. The selection is kept: an end on the summary row, which stands for the
    /// whole output, goes back to the matching end of that output.
    pub fn toggle_fold<L>(&mut self, timeline: &mut Timeline, live: &Term<L>) {
        self.settle(timeline, live);
        if view::alternate(timeline, live) || !view::can_fold(timeline, live, self.block) {
            return;
        }
        let summary = RowSource::Summary(self.block);
        let cursor_on_summary = self.cursor.source == summary;
        let anchor_on_summary = self.anchor.is_some_and(|a| a.at.source == summary);
        timeline.toggle_fold(self.block);
        self.settle(timeline, live);
        let spans = view::block_spans(timeline, live, self.block);
        let (Some(anchor), Some(&output)) = (&mut self.anchor, spans.last()) else {
            return;
        };
        // Both ends were on the summary row: the anchor is at the start of the output.
        let end = || at(timeline, output, output.last(), Column(usize::MAX));
        if cursor_on_summary {
            self.cursor = end();
        } else if anchor_on_summary {
            anchor.at = end();
        }
    }

    /// Starts a selection of kind `kind` at the cursor. A selection of another kind
    /// takes this one and keeps where it started; one of the same kind is dropped.
    pub fn select<L>(&mut self, timeline: &mut Timeline, live: &Term<L>, kind: CopySelect) {
        self.settle(timeline, live);
        self.anchor = match self.anchor {
            Some(anchor) if anchor.kind == kind => None,
            Some(anchor) => Some(Anchor { kind, ..anchor }),
            None => Some(Anchor {
                kind,
                at: self.cursor,
            }),
        };
    }

    /// Moves the cursor by `arrow`, starting a selection of characters without one.
    pub fn extend<L>(&mut self, timeline: &mut Timeline, live: &Term<L>, arrow: CopyArrow) {
        self.settle(timeline, live);
        self.anchor.get_or_insert(Anchor {
            kind: CopySelect::Chars,
            at: self.cursor,
        });
        self.motion(timeline, live, arrow.into());
    }

    /// The selection over the grids of the frozen view, both ends included.
    fn selection<L>(&self, timeline: &Timeline, live: &Term<L>) -> Option<TimelineSelection> {
        let anchor = self.anchor?;
        let copy = timeline.frozen_live()?;
        let spans = view::block_spans(timeline, live, self.block);
        let rank = |at: CopyCursor| {
            let span = spans.iter().position(|span| span.source == at.source);
            (span, at.point)
        };
        let anchor_first = rank(anchor.at) <= rank(self.cursor);
        // A rectangle is oriented by its columns: the side of an end must not depend on
        // its line, unless both are in the same column.
        let anchor_left = match anchor.kind {
            CopySelect::Block if anchor.at.point.column != self.cursor.point.column => {
                anchor.at.point.column < self.cursor.point.column
            }
            _ => anchor_first,
        };
        let side = |left: bool| if left { Side::Left } else { Side::Right };
        let end = |at: CopyCursor, left: bool| End {
            source: at.source,
            point: at.point,
            side: side(left),
        };
        let ty = match anchor.kind {
            CopySelect::Chars => SelectionType::Simple,
            CopySelect::Lines => SelectionType::Lines,
            CopySelect::Block => SelectionType::Block,
        };
        let mut selection = TimelineSelection::new(ty, end(anchor.at, anchor_left), timeline, copy);
        selection.update(end(self.cursor, !anchor_left), copy);
        Some(selection)
    }

    /// Sets the selection on the grids of the frozen view, to be drawn and copied.
    pub fn apply_selection<L>(&self, timeline: &mut Timeline, live: &Term<L>) {
        let selection = self.selection(timeline, live);
        timeline_selection::apply_shown(selection.as_ref(), timeline);
    }

    /// Puts the cursor back on a row of its block after the rows changed, or on the
    /// oldest block left once its own was evicted, which drops the selection. Returns
    /// whether it changed block.
    pub fn settle<L>(&mut self, timeline: &mut Timeline, live: &Term<L>) -> bool {
        let blocks = view::block_ids(timeline, live);
        if !blocks.contains(&self.block) {
            let Some(&oldest) = blocks.first() else {
                return false;
            };
            timeline.reflow(oldest, live.columns());
            if let Some(cursor) = start_of(&view::block_spans(timeline, live, oldest)) {
                self.block = oldest;
                self.cursor = cursor;
                self.anchor = None;
            }
            return true;
        }
        let spans = view::block_spans(timeline, live, self.block);
        if let Some(cursor) = kept(timeline, &spans, self.cursor) {
            self.cursor = cursor;
        }
        self.anchor = self.anchor.and_then(|anchor| {
            let at = kept(timeline, &spans, anchor.at)?;
            Some(Anchor { at, ..anchor })
        });
        false
    }

    /// Moves the cursor by `motion`, within its block.
    pub fn motion<L>(&mut self, timeline: &mut Timeline, live: &Term<L>, motion: CopyMotion) {
        self.settle(timeline, live);
        let spans = view::block_spans(timeline, live, self.block);
        let Some(index) = spans.iter().position(|s| s.source == self.cursor.source) else {
            return;
        };
        let mut block = Block {
            timeline,
            spans: &spans,
        };
        let page = live.screen_lines() as isize;
        let here = Place {
            span: index,
            point: self.cursor.point,
        };
        let place = match motion {
            CopyMotion::Up => block.vertical(here, -1),
            CopyMotion::Down => block.vertical(here, 1),
            CopyMotion::PageUp => block.vertical(here, -page),
            CopyMotion::PageDown => block.vertical(here, page),
            CopyMotion::Left => block.within(here, ViMotion::Left),
            CopyMotion::Right => block.within(here, ViMotion::Right),
            CopyMotion::LineStart => block.line_end(here, ViMotion::First),
            CopyMotion::LineEnd => block.line_end(here, ViMotion::Last),
            CopyMotion::FirstNonBlank => block.line_end(here, ViMotion::FirstOccupied),
            CopyMotion::WordNext => block.next_word(here),
            CopyMotion::WordPrevious => block.previous_word(here),
            CopyMotion::WordEnd => block.word_end(here),
            CopyMotion::BlockStart => block.first_occupied(0, spans[0].first),
            CopyMotion::BlockEnd => {
                let last = spans.len() - 1;
                block.first_occupied(last, spans[last].last())
            }
        };
        if let Some(&span) = spans.get(place.span) {
            self.cursor = at(timeline, span, place.point.line, place.point.column);
        }
    }
}

/// `cursor` back on a row of `spans`, those of its block.
fn kept(timeline: &Timeline, spans: &[Span], cursor: CopyCursor) -> Option<CopyCursor> {
    let span = spans
        .iter()
        .find(|span| span.source == cursor.source)
        // The output was folded, or replaced by its structured view.
        .or_else(|| spans.last())?;
    let line = if span.source == cursor.source {
        cursor.point.line.clamp(span.first, span.last())
    } else {
        span.first
    };
    Some(at(timeline, *span, line, cursor.point.column))
}

/// The first cell of the first row of `spans`.
fn start_of(spans: &[Span]) -> Option<CopyCursor> {
    spans.first().map(|span| CopyCursor {
        source: span.source,
        point: Point::new(span.first, Column(0)),
    })
}

/// The grid shown by `source`, `None` for a summary row.
fn grid(timeline: &Timeline, source: RowSource) -> Option<&Grid<Cell>> {
    timeline.shown_term(source).map(Term::grid)
}

/// The cursor on `line` of `span`, the column kept inside its grid and out of the second
/// half of a wide character.
fn at(timeline: &Timeline, span: Span, line: Line, column: Column) -> CopyCursor {
    let column = grid(timeline, span.source).map_or(Column(0), |grid| {
        let mut column = column.min(Column(grid.columns().saturating_sub(1)));
        while column.0 > 0 && grid[line][column].flags.contains(Flags::WIDE_CHAR_SPACER) {
            column -= 1;
        }
        column
    });
    CopyCursor {
        source: span.source,
        point: Point::new(line, column),
    }
}

fn is_blank(cell: &Cell) -> bool {
    matches!(cell.c, ' ' | '\t')
        && !cell
            .flags
            .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
}

/// A cell of the block: a point of one of its spans.
#[derive(Debug, Clone, Copy)]
struct Place {
    span: usize,
    point: Point,
}

/// The block the cursor moves in.
struct Block<'a> {
    timeline: &'a mut Timeline,
    spans: &'a [Span],
}

impl Block<'_> {
    /// `delta` rows down, stopping at the ends of the block.
    fn vertical(&self, from: Place, delta: isize) -> Place {
        let before: usize = self.spans.iter().take(from.span).map(|s| s.rows).sum();
        let offset = (from.point.line.0 - self.spans[from.span].first.0).max(0) as usize;
        let total: usize = self.spans.iter().map(|s| s.rows).sum();
        let mut row = (before + offset)
            .saturating_add_signed(delta)
            .min(total.saturating_sub(1));
        for (index, span) in self.spans.iter().enumerate() {
            if row < span.rows {
                return Place {
                    span: index,
                    point: Point::new(Line(span.first.0 + row as i32), from.point.column),
                };
            }
            row -= span.rows;
        }
        from
    }

    /// Where `motion` of vi takes `from` in its grid, `None` on a summary row or when it
    /// leaves the rows of its span.
    fn vi(&mut self, from: Place, motion: ViMotion) -> Option<Place> {
        let span = self.spans[from.span];
        let term = self.timeline.shown_term_mut(span.source)?;
        let point = ViModeCursor::new(from.point).motion(term, motion).point;
        // The motion scrolls the grid to its cursor; the rows are read from the bottom.
        term.scroll_display(Scroll::Bottom);
        (span.first..=span.last())
            .contains(&point.line)
            .then_some(Place { point, ..from })
    }

    fn within(&mut self, from: Place, motion: ViMotion) -> Place {
        self.vi(from, motion).unwrap_or(from)
    }

    /// The start, the first character or the end of the line, the column 0 of a blank
    /// one.
    fn line_end(&mut self, from: Place, motion: ViMotion) -> Place {
        if self.occupied(from.span, from.point.line).next().is_none() {
            return Place {
                point: Point::new(from.point.line, Column(0)),
                ..from
            };
        }
        // A wrapped line may start above the rows shown.
        self.vi(from, motion).unwrap_or(Place {
            point: Point::new(self.spans[from.span].first, Column(0)),
            ..from
        })
    }

    /// The columns of `line` of span `index` holding a character.
    fn occupied(&self, index: usize, line: Line) -> impl DoubleEndedIterator<Item = usize> {
        let cells = grid(self.timeline, self.spans[index].source).map(|grid| &grid[line]);
        let columns = cells.map_or(0, |row| row.len());
        (0..columns).filter(move |&column| cells.is_some_and(|row| !is_blank(&row[Column(column)])))
    }

    fn blank_at(&self, place: Place) -> bool {
        grid(self.timeline, self.spans[place.span].source)
            .is_some_and(|grid| is_blank(&grid[place.point]))
    }

    /// The first character of `line` of span `index`, or its first column.
    fn first_occupied(&self, index: usize, line: Line) -> Place {
        let column = self.occupied(index, line).next().unwrap_or(0);
        Place {
            span: index,
            point: Point::new(line, Column(column)),
        }
    }

    /// The first character of the spans from `index` on; a summary row counts as one.
    fn first_of_spans(&self, index: usize) -> Option<Place> {
        (index..self.spans.len()).find_map(|index| {
            let span = self.spans[index];
            if matches!(span.source, RowSource::Summary(_)) {
                return Some(Place {
                    span: index,
                    point: Point::new(span.first, Column(0)),
                });
            }
            (span.first.0..=span.last().0).find_map(|line| {
                let column = self.occupied(index, Line(line)).next()?;
                Some(Place {
                    span: index,
                    point: Point::new(Line(line), Column(column)),
                })
            })
        })
    }

    /// The last character of the spans before `index`; a summary row counts as one.
    fn last_of_spans(&self, index: usize) -> Option<Place> {
        (0..index).rev().find_map(|index| {
            let span = self.spans[index];
            if matches!(span.source, RowSource::Summary(_)) {
                return Some(Place {
                    span: index,
                    point: Point::new(span.first, Column(0)),
                });
            }
            (span.first.0..=span.last().0).rev().find_map(|line| {
                let column = self.occupied(index, Line(line)).next_back()?;
                Some(Place {
                    span: index,
                    point: Point::new(Line(line), Column(column)),
                })
            })
        })
    }

    /// Where `motion` takes `from`, when it lands on a character further on (`forward`)
    /// or back.
    fn word(&mut self, from: Place, motion: ViMotion, forward: bool) -> Option<Place> {
        let to = self.vi(from, motion)?;
        let moved = if forward {
            to.point > from.point
        } else {
            to.point < from.point
        };
        (moved && !self.blank_at(to)).then_some(to)
    }

    fn next_word(&mut self, from: Place) -> Place {
        self.word(from, ViMotion::SemanticRight, true)
            .or_else(|| self.first_of_spans(from.span + 1))
            .unwrap_or(from)
    }

    fn previous_word(&mut self, from: Place) -> Place {
        if let Some(to) = self.word(from, ViMotion::SemanticLeft, false) {
            return to;
        }
        let Some(last) = self.last_of_spans(from.span) else {
            return from;
        };
        // The start of the word holding that last character, unless it is alone.
        match self.word(last, ViMotion::SemanticLeft, false) {
            Some(start) if self.same_word(start, last) => start,
            _ => last,
        }
    }

    fn word_end(&mut self, from: Place) -> Place {
        if let Some(to) = self.word(from, ViMotion::SemanticRightEnd, true) {
            return to;
        }
        let Some(first) = self.first_of_spans(from.span + 1) else {
            return from;
        };
        match self.word(first, ViMotion::SemanticRightEnd, true) {
            Some(end) if self.same_word(first, end) => end,
            _ => first,
        }
    }

    /// Whether no blank lies between `start` and `end` on their line.
    fn same_word(&self, start: Place, end: Place) -> bool {
        start.point.line == end.point.line
            && grid(self.timeline, self.spans[start.span].source).is_some_and(|grid| {
                let row = &grid[start.point.line];
                (start.point.column.0..=end.point.column.0)
                    .all(|column| !is_blank(&row[Column(column)]))
            })
    }
}

#[cfg(test)]
mod tests;
