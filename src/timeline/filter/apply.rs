//! The text steps of a filter applied to the logical lines of an output, with the
//! semantics of `grep`. Pure.

use std::sync::Arc;

use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::{Dimensions, Grid, GridCell};
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::Term;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::vte::ansi::{Color, NamedColor};
use regex::{Regex, RegexBuilder};

use crate::timeline::filter::{Mode, Step, TextStep};

/// Cells between two tab stops.
const TAB_WIDTH: usize = 8;

/// A line of an output as the command printed it: the rows the terminal wrapped are
/// joined, and the trailing blanks dropped.
#[derive(Debug, Clone, PartialEq)]
pub struct LogicalLine {
    /// The cells, with their colors.
    pub cells: Vec<Cell>,
    /// What the patterns are matched against.
    pub text: String,
    /// The `--` between two groups of lines shown with their context.
    pub separator: bool,
}

impl LogicalLine {
    pub fn new(cells: Vec<Cell>) -> Self {
        let text = text_of(&cells);
        Self {
            cells,
            text,
            separator: false,
        }
    }

    fn separator() -> Self {
        let cells = ['-', '-']
            .map(|c| Cell {
                c,
                fg: Color::Named(NamedColor::BrightBlack),
                ..Cell::default()
            })
            .to_vec();
        Self {
            separator: true,
            ..Self::new(cells)
        }
    }
}

/// What the cells of a line say: the second cell of a wide character is left out, a tab
/// is one character.
fn text_of(cells: &[Cell]) -> String {
    let spacer = Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER;
    let mut text = String::new();
    // Cells left to skip after a tab.
    let mut tab = 0;
    for (column, cell) in cells.iter().enumerate() {
        if cell.flags.intersects(spacer) {
            continue;
        }
        if tab > 0 && cell.c == ' ' {
            tab -= 1;
            continue;
        }
        tab = 0;
        text.push(cell.c);
        if cell.c == '\t' {
            tab = TAB_WIDTH - 1 - column % TAB_WIDTH;
        }
        text.extend(cell.zerowidth().into_iter().flatten());
    }
    text
}

/// The logical lines of the frozen output `output`, top to bottom.
pub fn logical_lines(output: &Term<VoidListener>) -> Vec<Arc<LogicalLine>> {
    let grid = output.grid();
    let last = Line(grid.screen_lines() as i32 - 1);
    joined(grid, Line(0), last, true)
}

/// The logical lines of the rows `first` to `last` of the live grid `grid`, the last
/// one left out when it goes on below `last`: it is still being written.
pub fn complete_lines(grid: &Grid<Cell>, first: Line, last: Line) -> Vec<Arc<LogicalLine>> {
    joined(grid, first, last, false)
}

/// The rows `first` to `last` of `grid`, the wrapped ones joined. A line going on below
/// `last` is taken as it is with `partial`, left out otherwise.
fn joined(grid: &Grid<Cell>, first: Line, last: Line, partial: bool) -> Vec<Arc<LogicalLine>> {
    let columns = grid.columns();
    let mut lines = Vec::new();
    let mut cells: Vec<Cell> = Vec::new();
    for line in first.0..=last.0 {
        let row = &grid[Line(line)];
        cells.extend((0..columns).map(|column| row[Column(column)].clone()));
        let wrapped = row[Column(columns - 1)].flags.contains(Flags::WRAPLINE);
        if let Some(end) = cells.last_mut() {
            end.flags.remove(Flags::WRAPLINE);
        }
        if wrapped && (line < last.0 || !partial) {
            continue;
        }
        while cells.last().is_some_and(GridCell::is_empty) {
            cells.pop();
        }
        lines.push(Arc::new(LogicalLine::new(std::mem::take(&mut cells))));
    }
    lines
}

/// What the steps of a filter give.
#[derive(Debug, Default, PartialEq)]
pub struct FilterResult {
    pub lines: Vec<Arc<LogicalLine>>,
    /// Lines of the output the filter started from.
    pub total: usize,
    /// Why each step is ignored, when its pattern is not valid.
    pub errors: Vec<Option<String>>,
}

impl FilterResult {
    /// Lines shown, the separators left out.
    pub fn shown(&self) -> usize {
        self.lines.iter().filter(|line| !line.separator).count()
    }
}

/// Applies `steps` one after the other to `input`. A step with an empty or an invalid
/// pattern is skipped.
pub fn apply(input: &[Arc<LogicalLine>], steps: &[Step]) -> FilterResult {
    let mut lines = input.to_vec();
    let mut errors = Vec::with_capacity(steps.len());
    for step in steps {
        let Step::Text(step) = step;
        match matcher(step) {
            Ok(Some(regex)) => {
                lines = grep(&lines, &regex, step);
                errors.push(None);
            }
            Ok(None) => errors.push(None),
            Err(error) => errors.push(Some(error)),
        }
    }
    FilterResult {
        lines,
        total: input.len(),
        errors,
    }
}

/// The regex of `step`, `None` for an empty pattern, or why it is not valid, on one
/// line.
fn matcher(step: &TextStep) -> Result<Option<Regex>, String> {
    let pattern = step.pattern.text();
    if pattern.is_empty() {
        return Ok(None);
    }
    let pattern = if step.regex {
        pattern.to_owned()
    } else {
        regex::escape(pattern)
    };
    RegexBuilder::new(&pattern)
        .case_insensitive(!step.case)
        .build()
        .map(Some)
        .map_err(|error| {
            let text = error.to_string();
            let last = text.lines().last().unwrap_or_default();
            last.strip_prefix("error: ").unwrap_or(last).to_owned()
        })
}

/// `grep`, with `-v`, `-B` and `-A` as `step` says.
fn grep(lines: &[Arc<LogicalLine>], regex: &Regex, step: &TextStep) -> Vec<Arc<LogicalLine>> {
    let (before, after) = (step.before(), step.after());
    let exclude = step.mode == Mode::Exclude;
    let context = before > 0 || after > 0;
    let mut shown = Vec::new();
    // The first line not shown yet.
    let mut next = 0;
    for (index, line) in lines.iter().enumerate() {
        if regex.is_match(&line.text) == exclude {
            continue;
        }
        let first = index.saturating_sub(before).max(next);
        let end = index
            .saturating_add(after)
            .saturating_add(1)
            .min(lines.len());
        if first >= end {
            continue;
        }
        if context && !shown.is_empty() && first > next {
            shown.push(Arc::new(LogicalLine::separator()));
        }
        shown.extend_from_slice(&lines[first..end]);
        next = end;
    }
    shown
}

#[cfg(test)]
mod tests;
