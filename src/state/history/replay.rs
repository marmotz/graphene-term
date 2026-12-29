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
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.lines
    }

    fn screen_lines(&self) -> usize {
        self.lines
    }

    fn columns(&self) -> usize {
        COLUMNS
    }
}

/// The styled lines of `text`, without the blank ones at its end.
pub fn lines(text: &str) -> Vec<Vec<Span>> {
    // Rows the text takes at most: two columns a character, escapes included.
    let rows: usize = text
        .split('\n')
        .map(|line| line.chars().count() * 2 / COLUMNS + 1)
        .sum();
    let config = Config {
        scrolling_history: rows,
        ..Config::default()
    };
    let mut term = Term::new(config, &Size { lines: 1 }, VoidListener);
    let mut parser: Processor = Processor::new();
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 {
            parser.advance(&mut term, b"\r\n");
        }
        parser.advance(&mut term, line.as_bytes());
    }
    let mut lines = styled_lines(&term, term.topmost_line(), term.bottommost_line());
    while lines.last().is_some_and(Vec::is_empty) {
        lines.pop();
    }
    lines
}

#[cfg(test)]
mod tests;
