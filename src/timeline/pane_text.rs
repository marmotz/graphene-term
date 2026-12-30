//! Text of a pane read by a program: its screen, its whole history or the output of one
//! block, plain or with the ANSI sequences of its colors and attributes. Pure: works on
//! the [`Timeline`] and its live terminal, wherever they come from, so that a pane
//! replayed without a window reads the same.
//!
//! The rows are those of a terminal without cards: the blocks one after the other,
//! whatever is folded, scrolled or shown as a table in the window.

use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::{Term, TermMode};

use alacritty_terminal::grid::Dimensions;

use crate::search::selection::trim_copied_text;
use crate::timeline::block_actions::{self, Part};
use crate::timeline::export::{Span, ansi, styled_lines};
use crate::timeline::view::{RowSource, frozen_term, live_part};
use crate::timeline::{Block, BlockKind, Timeline};

/// What a text keeps of the cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// The characters, as copying gives them.
    Plain,
    /// The colors and attributes too, as SGR sequences. A tab is the blanks it spans.
    Ansi,
}

/// Consecutive rows of one grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rows {
    source: RowSource,
    first: Line,
    /// At least one.
    count: usize,
}

/// The last rows of the pane, as many as its screen has lines, or the screen of the
/// full-screen program. Nothing from before the last screen clear.
pub fn screen<L>(timeline: &Timeline, live: &Term<L>, style: Style) -> String {
    if live.mode().contains(TermMode::ALT_SCREEN) {
        return text(timeline, live, &[live_rows(timeline, live)], style);
    }
    let mut rows = rows(timeline, live);
    if let Some(pinned) = timeline.pinned()
        && let Some(start) = rows.iter().position(|rows| {
            matches!(rows.source, RowSource::Header(id) | RowSource::Output(id) if id == pinned)
                || (rows.source == RowSource::Live && timeline.current().id == pinned)
        })
    {
        rows.drain(..start);
    }
    let mut left = live.screen_lines();
    let mut shown = Vec::new();
    for rows in rows.into_iter().rev() {
        if left == 0 {
            break;
        }
        let count = rows.count.min(left);
        left -= count;
        shown.push(Rows {
            first: rows.first + (rows.count - count),
            count,
            ..rows
        });
    }
    shown.reverse();
    text(timeline, live, &shown, style)
}

/// Every row the pane keeps, oldest first. Under a full-screen program, its screen comes
/// after the finished blocks: the terminal does not give what the same command printed
/// before.
pub fn history<L>(timeline: &Timeline, live: &Term<L>, style: Style) -> String {
    text(timeline, live, &rows(timeline, live), style)
}

/// The finished block of rank `number` from the end, 1 being the last one.
pub fn block(timeline: &Timeline, number: usize) -> Option<&Block> {
    commands(timeline).rev().nth(number.checked_sub(1)?)
}

/// Number of finished blocks [`block`] ranks: the notes of Graphene are none of them.
pub fn block_count(timeline: &Timeline) -> usize {
    commands(timeline).count()
}

fn commands(timeline: &Timeline) -> impl DoubleEndedIterator<Item = &Block> {
    let blocks = timeline.blocks().iter();
    blocks.filter(|block| block.kind != BlockKind::Note)
}

/// The command of `block` as copying gives it, without the control characters typed in
/// it, which must not reach a terminal. `None` for an empty command line.
pub fn command(timeline: &Timeline, block: &Block) -> Option<String> {
    block_actions::text(timeline, block.id, Part::Command).map(|command| {
        command
            .chars()
            .filter(|&c| c == '\n' || c == '\t' || !c.is_control())
            .collect()
    })
}

/// The output of `block`: plain, as copying gives it, without the indentation common to
/// all its lines; with its style, at its place.
pub fn output(timeline: &Timeline, block: &Block, style: Style) -> String {
    match style {
        Style::Plain => block_actions::text(timeline, block.id, Part::Output).unwrap_or_default(),
        Style::Ansi => {
            let last = block.output.bottommost_line();
            ansi_text(styled_lines(&block.output, Line(0), last))
        }
    }
}

/// The rows of the pane, top to bottom.
fn rows<L>(timeline: &Timeline, live: &Term<L>) -> Vec<Rows> {
    let frozen = |source, term: &Term<_>| Rows {
        source,
        first: Line(0),
        count: term.screen_lines(),
    };
    let current = timeline.current();
    timeline
        .blocks()
        .iter()
        .flat_map(|block| {
            let output = (!block.output_is_empty())
                .then(|| frozen(RowSource::Output(block.id), &block.output));
            [frozen(RowSource::Header(block.id), &block.header)]
                .into_iter()
                .chain(output)
        })
        .chain(
            current
                .header
                .iter()
                .map(|header| frozen(RowSource::Header(current.id), header)),
        )
        .chain([live_rows(timeline, live)])
        .collect()
}

fn live_rows<L>(timeline: &Timeline, live: &Term<L>) -> Rows {
    let (first, count) = live_part(timeline, live);
    Rows {
        source: RowSource::Live,
        first,
        count,
    }
}

/// The text of `rows`, those cut by the width joined again, without the blanks at the
/// end of the lines nor the blank lines at the end.
fn text<L>(timeline: &Timeline, live: &Term<L>, rows: &[Rows], style: Style) -> String {
    match style {
        Style::Plain => {
            let parts: Vec<String> = rows
                .iter()
                .filter_map(|rows| match rows.source {
                    RowSource::Live => Some(plain(live, rows)),
                    source => Some(plain(frozen_term(timeline, source)?, rows)),
                })
                .collect();
            trim_copied_text(&parts.join("\n"))
        }
        Style::Ansi => {
            let lines = rows
                .iter()
                .filter_map(|rows| {
                    let last = rows.first + (rows.count - 1);
                    match rows.source {
                        RowSource::Live => Some(styled_lines(live, rows.first, last)),
                        source => {
                            let term = frozen_term(timeline, source)?;
                            Some(styled_lines(term, rows.first, last))
                        }
                    }
                })
                .flatten()
                .collect();
            ansi_text(lines)
        }
    }
}

fn plain<L>(term: &Term<L>, rows: &Rows) -> String {
    term.bounds_to_string(
        Point::new(rows.first, Column(0)),
        Point::new(rows.first + (rows.count - 1), term.last_column()),
    )
}

fn ansi_text(mut lines: Vec<Vec<Span>>) -> String {
    while lines.last().is_some_and(Vec::is_empty) {
        lines.pop();
    }
    let lines: Vec<String> = lines.iter().map(|spans| ansi::render_line(spans)).collect();
    lines.join("\n")
}

#[cfg(test)]
mod tests;
