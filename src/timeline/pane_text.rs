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
use crate::timeline::{Block, Timeline};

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
    let index = timeline.blocks().len().checked_sub(number)?;
    timeline.blocks().get(index)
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
mod tests {
    use alacritty_terminal::term::cell::Cell;

    use super::*;
    use crate::timeline::Status;
    use crate::timeline::testing::{Session, end, start};

    fn screen_of(session: &Session) -> String {
        screen(&session.timeline, &session.term, Style::Plain)
    }

    fn history_of(session: &Session) -> String {
        history(&session.timeline, &session.term, Style::Plain)
    }

    /// `text` without its SGR sequences.
    fn unstyled(text: &str) -> String {
        let mut parts = text.split("\x1b[");
        let mut plain = parts.next().unwrap_or_default().to_owned();
        for part in parts {
            plain.push_str(part.split_once('m').expect("an SGR sequence").1);
        }
        plain
    }

    #[test]
    fn the_screen_is_the_last_rows_across_the_blocks() {
        let mut session = Session::sized(20, 4, 1000);
        session.feed("$ ");
        assert_eq!(screen_of(&session), "$");

        let mut session = Session::sized(20, 4, 1000);
        session.command("one", &["1a", "1b", "1c"], 0);
        session.command("two", &["2"], 0);
        session.feed("$ typed");
        assert_eq!(screen_of(&session), "1c\n$ two\n2\n$ typed");
        assert_eq!(history_of(&session), "$ one\n1a\n1b\n1c\n$ two\n2\n$ typed");
    }

    #[test]
    fn the_output_of_a_running_command_is_read() {
        let mut session = Session::sized(20, 3, 1000);
        session.feed(&format!("$ make\r\n{}a\r\nb\r\nc\r\nd", start("make")));
        assert_eq!(screen_of(&session), "b\nc\nd");
        assert_eq!(history_of(&session), "$ make\na\nb\nc\nd");
        assert!(block(&session.timeline, 1).is_none());
    }

    #[test]
    fn a_cleared_screen_starts_at_the_clear() {
        let mut session = Session::sized(20, 5, 1000);
        session.command("one", &["1"], 0);
        session.command("clear", &["\x1b[H\x1b[2J"], 0);
        session.feed("$ ");
        assert!(!screen_of(&session).contains("$ one"));
        assert!(history_of(&session).starts_with("$ one\n1\n"));
    }

    #[test]
    fn folded_blocks_are_read_whole() {
        let mut session = Session::sized(20, 10, 1000);
        session.command("one", &["1a", "1b"], 0);
        session.feed("$ ");
        let open = (screen_of(&session), history_of(&session));
        session.timeline.toggle_fold_all();
        assert!(session.timeline.blocks()[0].folded);
        assert_eq!((screen_of(&session), history_of(&session)), open);
        assert_eq!(open.1, "$ one\n1a\n1b\n$");
    }

    #[test]
    fn wrapped_lines_wide_characters_and_tabs_read_as_when_copied() {
        let mut session = Session::sized(5, 5, 1000);
        session.command("x", &["abcdefgh", "漢字漢字 e\u{301}", "", "  end  "], 0);
        let expected = "$ x\nabcdefgh\n漢字漢字 e\u{301}\n\n  end\n";
        session.feed("> ");
        assert_eq!(history_of(&session), format!("{expected}>"));
        let styled = history(&session.timeline, &session.term, Style::Ansi);
        assert_eq!(unstyled(&styled), format!("{expected}>"));

        let mut session = Session::sized(20, 5, 1000);
        session.feed("a\tb");
        assert_eq!(history_of(&session), "a\tb");
        let styled = history(&session.timeline, &session.term, Style::Ansi);
        assert_eq!(styled, "a       b");
    }

    #[test]
    fn a_full_screen_program_shows_its_screen() {
        let mut session = Session::sized(20, 4, 1000);
        session.command("one", &["1"], 0);
        session.feed(&format!("$ vim\r\n{}", start("vim")));
        session.feed("\x1b[?1049h\x1b[Htop\x1b[4;1Hbottom");
        assert_eq!(screen_of(&session), "top\n\n\nbottom");
        assert_eq!(history_of(&session), "$ one\n1\n$ vim\ntop\n\n\nbottom");
    }

    #[test]
    fn a_pane_without_blocks_reads_its_scrollback() {
        let mut session = Session::sized(20, 2, 1000);
        session.feed("a\r\nb\r\nc\r\n");
        assert_eq!(screen_of(&session), "c");
        assert_eq!(history_of(&session), "a\nb\nc");
        assert!(block(&session.timeline, 1).is_none());
        let empty = Session::new(1000);
        assert_eq!((screen_of(&empty), history_of(&empty)), Default::default());
    }

    #[test]
    fn blocks_are_counted_from_the_last_finished_one() {
        let mut session = Session::new(1000);
        session.command("one", &["  1", "    2"], 0);
        session.command("two", &[], 3);
        session.feed(&format!("$ make\r\n{}", start("make")));
        let timeline = &session.timeline;
        let last = block(timeline, 1).unwrap();
        assert_eq!(last.status, Status::Failure(3));
        assert_eq!(command(timeline, last).as_deref(), Some("two"));
        for style in [Style::Plain, Style::Ansi] {
            assert_eq!(output(timeline, last, style), "");
        }
        let one = block(timeline, 2).unwrap();
        assert_eq!(output(timeline, one, Style::Plain), "1\n  2");
        assert_eq!(output(timeline, one, Style::Ansi), "  1\n    2");
        assert!(block(timeline, 3).is_none());
        assert!(block(timeline, 0).is_none());
    }

    #[test]
    fn control_characters_of_a_command_are_dropped() {
        let mut session = Session::new(1000);
        session.command("echo \x1b[31m\ttwo", &[], 0);
        let last = block(&session.timeline, 1).unwrap();
        let command = command(&session.timeline, last);
        assert_eq!(command.as_deref(), Some("echo [31m\ttwo"));
    }

    /// The first rows of `term`, as many as `lines`.
    fn cells<L>(term: &Term<L>, lines: i32) -> Vec<Cell> {
        (0..lines)
            .flat_map(|line| {
                let row = &term.grid()[Line(line)];
                (0..term.columns()).map(|column| row[Column(column)].clone())
            })
            .collect()
    }

    #[test]
    fn the_ansi_text_draws_the_same_cells_again() {
        let printed = [
            "\x1b[1;31mbold red\x1b[0m \x1b[2;3mdim\x1b[0m",
            "\x1b[92;44mbright\x1b[0m \x1b[38;5;200mindexed\x1b[0m",
            "\x1b[48;2;1;2;3;38;2;4;5;6mtrue color  \x1b[0m",
            "\x1b[7minverse\x1b[0m \x1b[8mhidden\x1b[0m \x1b[9mstrike\x1b[0m",
            "\x1b[4ma\x1b[4:2mb\x1b[4:3mc\x1b[4:4md\x1b[4:5me\x1b[0m",
            "漢\x1b[31m字\x1b[0m e\u{301}",
        ];
        let mut session = Session::sized(30, 10, 1000);
        session.command("x", &printed, 0);
        let last = block(&session.timeline, 1).unwrap();
        let text = output(&session.timeline, last, Style::Ansi);
        assert!(text.contains("\x1b["));

        let mut again = Session::sized(30, 10, 1000);
        again.feed(&text.replace('\n', "\r\n"));
        assert_eq!(cells(&last.output, 6), cells(&again.term, 6));

        // The text around the styles is the plain one.
        let plain = output(&session.timeline, last, Style::Plain);
        let unstyled: Vec<_> = unstyled(&text)
            .lines()
            .map(|line| line.trim_end().to_owned())
            .collect();
        assert_eq!(unstyled.join("\n"), plain);
    }

    #[test]
    fn a_row_cut_by_the_top_of_the_screen_starts_there() {
        let mut session = Session::sized(4, 2, 1000);
        session.feed(&format!("$ x\r\n{}abcdefghij{}", start("x"), end(0)));
        session.feed(">");
        assert_eq!(screen_of(&session), "ij\n>");
    }
}
