//! The frame of a pane and the texts around it with their secrets drawn as bullets, as
//! wide as what they hide: nothing wraps or moves differently. The terminals are left
//! alone, so a copy still gives the real text. Pure. Detection cannot find everything.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::ops::Range;

use alacritty_terminal::grid::{Dimensions, Grid};
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::Term;
use alacritty_terminal::term::cell::{Cell, Flags};
use unicode_width::UnicodeWidthChar;

use crate::renderer::frame::{BookmarkMark, ExplanationContent, Frame, FrameCell};
use crate::renderer::graphics::placeholder::PLACEHOLDER;
use crate::timeline::Timeline;
use crate::timeline::secrets::Masker;
use crate::timeline::view::{self, RowSource, ViewRow};

/// What replaces each column of a secret.
const BULLET: char = '•';

/// Lines read above the first shown one of a grid: a private key spans many.
const LINES_ABOVE: i32 = 100;
/// Most lines read further, above or below, to complete a wrapped line.
const WRAPPED_LINES: i32 = 100;

/// A character of a [`SourceText`] and the cell showing it.
#[derive(Debug, Clone, Copy)]
struct TextCell {
    /// Byte of the text it starts at.
    offset: usize,
    line: Line,
    column: usize,
    wide: bool,
}

/// What is read of the grid of one source: its logical lines, the wrapped ones joined.
#[derive(Clone)]
struct SourceText {
    source: RowSource,
    text: String,
    cells: Vec<TextCell>,
}

/// The text of the grids a frame is captured from, with the cell of each character. It
/// borrows nothing: the hint mode reads it along with its frozen frame, whose terminal
/// moves on.
///
/// Its `Debug` shows nothing: the text must not reach the logs.
#[derive(Clone)]
pub struct FrameText {
    view: Vec<ViewRow>,
    sources: Vec<SourceText>,
}

impl fmt::Debug for FrameText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FrameText").finish_non_exhaustive()
    }
}

impl FrameText {
    /// Reads what the rows `view` show, as [`Frame::capture`] does with the same
    /// arguments, and the lines around them a secret may start or end on.
    pub fn read<L>(view: &[ViewRow], timeline: &Timeline, live: &Term<L>) -> Self {
        // First and last shown line of each source, in the order they are met.
        let mut shown: Vec<(RowSource, Line, Line)> = Vec::new();
        for row in view {
            match shown.iter_mut().find(|(source, ..)| *source == row.source) {
                Some((_, first, last)) => {
                    *first = (*first).min(row.line);
                    *last = (*last).max(row.line);
                }
                None => shown.push((row.source, row.line, row.line)),
            }
        }
        let sources = shown
            .into_iter()
            .filter_map(|(source, first, last)| {
                let grid = match source {
                    RowSource::Live => timeline.frozen_live().map_or(live.grid(), Term::grid),
                    source => view::frozen_term(timeline, source)?.grid(),
                };
                Some(read_lines(source, grid, first, last))
            })
            .collect();
        Self {
            view: view.to_vec(),
            sources,
        }
    }
}

fn wraps(grid: &Grid<Cell>, line: Line) -> bool {
    let row = &grid[line];
    grid.columns()
        .checked_sub(1)
        .is_some_and(|last| row[Column(last)].flags.contains(Flags::WRAPLINE))
}

/// The text of `grid` around its lines `first` to `last`.
fn read_lines(source: RowSource, grid: &Grid<Cell>, first: Line, last: Line) -> SourceText {
    let top = grid.topmost_line();
    let bottom = grid.bottommost_line();
    let mut start = Line(first.0 - LINES_ABOVE).max(top);
    let limit = Line(start.0 - WRAPPED_LINES).max(top);
    while start > limit && wraps(grid, Line(start.0 - 1)) {
        start -= 1;
    }
    let mut end = last.min(bottom);
    let limit = Line(end.0 + WRAPPED_LINES).min(bottom);
    while end < limit && wraps(grid, end) {
        end += 1;
    }

    let mut text = String::new();
    let mut cells = Vec::new();
    for line in (start.0..=end.0).map(Line) {
        let row = &grid[line];
        let wrapped = wraps(grid, line);
        // Length of the line once its trailing blanks are cut.
        let (mut kept, mut kept_cells) = (text.len(), cells.len());
        for column in 0..grid.columns() {
            let cell = &row[Column(column)];
            if cell
                .flags
                .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            {
                continue;
            }
            let c = match cell.c {
                '\t' | '\0' | PLACEHOLDER => ' ',
                c => c,
            };
            cells.push(TextCell {
                offset: text.len(),
                line,
                column,
                wide: cell.flags.contains(Flags::WIDE_CHAR),
            });
            text.push(c);
            if wrapped || c != ' ' {
                (kept, kept_cells) = (text.len(), cells.len());
            }
        }
        text.truncate(kept);
        cells.truncate(kept_cells);
        if !wrapped {
            text.push('\n');
        }
    }
    SourceText {
        source,
        text,
        cells,
    }
}

/// Masks what a window shows. It lives as long as the masking: a value recognised once
/// is masked wherever it shows next, with the rules in use when it was created.
///
/// Not `Debug`: it holds the secrets.
#[derive(Default)]
pub struct Redactor {
    masker: Masker,
}

impl Redactor {
    /// Number of secrets recognised so far. It only grows: a frame masked with fewer
    /// may show one recognised since.
    pub fn known(&self) -> usize {
        self.masker.known()
    }

    /// `text` with a bullet per column of its secrets: a title, an entry of the palette,
    /// a tooltip.
    pub fn text<'a>(&mut self, text: &'a str) -> Cow<'a, str> {
        let spans = self.masker.ranges(text);
        if spans.is_empty() {
            return Cow::Borrowed(text);
        }
        let mut masked = String::with_capacity(text.len());
        let mut copied = 0;
        for (span, _) in spans {
            masked.push_str(&text[copied..span.start]);
            for c in text[span.clone()].chars() {
                match c {
                    '\n' => masked.push(c),
                    c => masked.extend(std::iter::repeat_n(BULLET, c.width().unwrap_or(0))),
                }
            }
            copied = span.end;
        }
        masked.push_str(&text[copied..]);
        Cow::Owned(masked)
    }

    /// Masks the secrets of `frame`, whose grids `read` was read from: its cells, its
    /// bookmark names and its explanations. To be called on the frame as captured:
    /// [`Frame::with_preedit`] moves cells.
    pub fn frame(&mut self, frame: &mut Frame, read: &FrameText) {
        for (source, cells) in read.sources.iter().zip(self.spans(&read.sources)) {
            if cells.is_empty() {
                continue;
            }
            let rows = frame.rows.iter_mut().zip(&read.view);
            for (row, view_row) in rows.filter(|(_, row)| row.source == source.source) {
                for &(column, wide) in cells.get(&view_row.line.0).into_iter().flatten() {
                    mask_cell(row, column, wide);
                }
            }
        }
        for card in &mut frame.cards {
            if let Some(BookmarkMark::Set { name: Some(name) }) = &mut card.bookmark
                && let Cow::Owned(masked) = self.text(name)
            {
                *name = masked.into();
            }
        }
        for row in &mut frame.explanations {
            let text = match &mut row.content {
                ExplanationContent::Text(text) => text,
                ExplanationContent::Command { command, .. } => &mut command.shown,
            };
            if let Cow::Owned(masked) = self.text(text) {
                *text = masked;
            }
        }
    }

    /// The cells to mask in each of `sources`, by line: their column, and whether they
    /// hold a wide character.
    fn spans(&mut self, sources: &[SourceText]) -> Vec<HashMap<i32, Vec<(usize, bool)>>> {
        let found: Vec<(Vec<Range<usize>>, usize)> = sources
            .iter()
            .map(|source| {
                let spans = self.masker.ranges(&source.text);
                let spans = spans.into_iter().map(|(span, _)| span).collect();
                (spans, self.masker.known())
            })
            .collect();
        sources
            .iter()
            .zip(found)
            .map(|(source, (mut spans, known))| {
                // A value met further down may also show in this source.
                if known < self.masker.known() {
                    spans = self.masker.spans(&source.text);
                }
                let mut lines: HashMap<i32, Vec<(usize, bool)>> = HashMap::new();
                for span in spans {
                    let first = source
                        .cells
                        .partition_point(|cell| cell.offset < span.start);
                    for cell in source.cells[first..]
                        .iter()
                        .take_while(|cell| cell.offset < span.end)
                    {
                        lines
                            .entry(cell.line.0)
                            .or_default()
                            .push((cell.column, cell.wide));
                    }
                }
                lines
            })
            .collect()
    }
}

/// The masking of what a window shows outside its grids, off without a [`Redactor`].
#[derive(Clone, Copy, Default)]
pub struct ScreenMask<'a>(Option<&'a RefCell<Redactor>>);

impl<'a> ScreenMask<'a> {
    pub fn new(redactor: Option<&'a RefCell<Redactor>>) -> Self {
        Self(redactor)
    }

    /// Number of secrets recognised so far (see [`Redactor::known`]), `None` while off.
    pub fn known(self) -> Option<usize> {
        self.0.map(|redactor| redactor.borrow().known())
    }

    /// `text` as it may be shown (see [`Redactor::text`]).
    pub fn text<'t>(self, text: &'t str) -> Cow<'t, str> {
        match self.0 {
            Some(redactor) => redactor.borrow_mut().text(text),
            None => Cow::Borrowed(text),
        }
    }
}

/// Where the bytes `range` of `original` are in `masked`, what [`Redactor::text`] made
/// of it: each secret character there took a bullet per column.
pub fn masked_range(original: &str, masked: &str, range: &Range<usize>) -> Range<usize> {
    let mut shown = masked.chars();
    let (mut at, mut start, mut end) = (0, None, None);
    for (index, c) in original.char_indices() {
        if index >= range.start {
            start.get_or_insert(at);
        }
        if index >= range.end {
            end.get_or_insert(at);
        }
        let taken = if shown.clone().next() == Some(c) {
            1
        } else {
            c.width().unwrap_or(0)
        };
        at += shown
            .by_ref()
            .take(taken)
            .map(char::len_utf8)
            .sum::<usize>();
    }
    start.unwrap_or(at)..end.unwrap_or(at)
}

/// Draws a bullet in the cell `column` of `row`, two for a wide character.
fn mask_cell(row: &mut [FrameCell], column: usize, wide: bool) {
    // A frozen grid may be wider than the frame.
    let Some(cell) = row.get_mut(column).filter(|cell| cell.image.is_none()) else {
        return;
    };
    cell.c = BULLET;
    let head = *cell;
    if wide && let Some(next) = row.get_mut(column + 1) {
        // The background stays: the cursor or the selection may cover this half only.
        *next = FrameCell {
            bg: next.bg,
            ..head
        };
    }
}

#[cfg(test)]
mod tests;
