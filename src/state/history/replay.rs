//! The stored text of a block, as [`ansi`](crate::timeline::export::ansi) wrote it,
//! replayed into a terminal to get its styled lines back.

use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::{Config, Term};
use alacritty_terminal::vte::ansi::Processor;

use crate::timeline::export::{Span, styled_lines};

/// Width of the terminal replayed into. A longer line wraps and is joined again.
const COLUMNS: usize = 200;

struct Size {
    lines: usize,
    columns: usize,
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.lines
    }

    fn screen_lines(&self) -> usize {
        self.lines
    }

    fn columns(&self) -> usize {
        self.columns
    }
}

/// The styled lines of `text`, without the blank ones at its end.
pub fn lines(text: &str) -> Vec<Vec<Span>> {
    // Rows the text takes at most: two columns a character, escapes included.
    let rows: usize = text
        .split('\n')
        .map(|line| line.chars().count() * 2 / COLUMNS + 1)
        .sum();
    let term = replay(text, 1, COLUMNS, rows);
    let mut lines = styled_lines(&term, term.topmost_line(), term.bottommost_line());
    while lines.last().is_some_and(Vec::is_empty) {
        lines.pop();
    }
    lines
}

/// A terminal of `columns` whose screen holds the whole of `text`, with no scrollback:
/// what a picture of the block is drawn from.
pub fn screen(text: &str, columns: usize) -> Term<VoidListener> {
    let columns = columns.max(2);
    // As above, for this width.
    let rows: usize = text
        .split('\n')
        .map(|line| line.chars().count() * 2 / columns + 1)
        .sum();
    // A first pass counts the rows the text really takes.
    let rows = replay(text, 1, columns, rows).total_lines();
    replay(text, rows, columns, 0)
}

fn replay(text: &str, lines: usize, columns: usize, scrollback: usize) -> Term<VoidListener> {
    let config = Config {
        scrolling_history: scrollback,
        ..Config::default()
    };
    let mut term = Term::new(config, &Size { lines, columns }, VoidListener);
    let mut parser: Processor = Processor::new();
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 {
            parser.advance(&mut term, b"\r\n");
        }
        parser.advance(&mut term, line.as_bytes());
    }
    term
}

#[cfg(test)]
mod tests;
