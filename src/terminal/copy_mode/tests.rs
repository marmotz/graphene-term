use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};

use super::*;
use crate::timeline::testing::{Session, end, start};

use CopyMotion::{
    BlockEnd, BlockStart, Down, FirstNonBlank, Left, LineEnd, LineStart, PageDown, PageUp, Right,
    Up, WordEnd, WordNext, WordPrevious,
};

const FIRST: BlockId = BlockId(0);

fn rows(session: &Session) -> Vec<ViewRow> {
    view::rows(
        &session.timeline,
        &session.term,
        session.term.screen_lines(),
    )
}

/// Freezes the view of `session` and enters the copy mode, `selected` being the
/// selected block.
fn enter(session: &mut Session, selected: Option<BlockId>) -> CopyMode {
    let rows = rows(session);
    session.timeline.freeze_view(&session.term);
    CopyMode::start(&mut session.timeline, &session.term, &rows, selected).expect("a cursor")
}

fn press(session: &mut Session, mode: &mut CopyMode, motions: &[CopyMotion]) {
    for &motion in motions {
        mode.motion(&mut session.timeline, &session.term, motion);
    }
}

fn at(source: RowSource, line: i32, column: usize) -> CopyCursor {
    CopyCursor {
        source,
        point: Point::new(Line(line), Column(column)),
    }
}

fn header(line: i32, column: usize) -> CopyCursor {
    at(RowSource::Header(FIRST), line, column)
}

fn output(line: i32, column: usize) -> CopyCursor {
    at(RowSource::Output(FIRST), line, column)
}

/// One finished command, `$ cat notes`, then a prompt.
fn finished() -> Session {
    let mut session = Session::sized(20, 10, 100);
    session.command("cat notes", &["  foo bar.rs, x", "", "last one"], 0);
    session.feed("$ ");
    session
}

#[test]
fn the_cursor_starts_on_the_last_visible_row() {
    let mut session = finished();
    let mode = enter(&mut session, None);
    assert_eq!(mode.cursor(), at(RowSource::Live, 0, 0));
    assert_eq!(mode.block(), session.timeline.current().id);
}

#[test]
fn the_cursor_starts_on_the_selected_block() {
    let mut session = finished();
    let mode = enter(&mut session, Some(FIRST));
    assert_eq!(mode.cursor(), header(0, 0));
    assert_eq!(mode.block(), FIRST);
}

#[test]
fn the_cursor_goes_through_the_header_and_the_output_of_its_block_only() {
    let mut session = finished();
    let mut mode = enter(&mut session, Some(FIRST));
    press(&mut session, &mut mode, &[Up]);
    assert_eq!(mode.cursor(), header(0, 0));
    press(&mut session, &mut mode, &[Right, Right, Down]);
    assert_eq!(mode.cursor(), output(0, 2));
    press(&mut session, &mut mode, &[Down, Down, Down, Down]);
    assert_eq!(mode.cursor(), output(2, 2));
    press(&mut session, &mut mode, &[Up, Up, Up, Left]);
    assert_eq!(mode.cursor(), header(0, 1));
}

#[test]
fn left_and_right_stop_at_the_ends_of_a_line_and_cross_a_wrap() {
    let mut session = Session::sized(5, 6, 100);
    session.command("x", &["abcdefg"], 0);
    let mut mode = enter(&mut session, Some(FIRST));
    press(&mut session, &mut mode, &[Down, Left]);
    assert_eq!(mode.cursor(), output(0, 0));
    press(
        &mut session,
        &mut mode,
        &[Right, Right, Right, Right, Right],
    );
    assert_eq!(mode.cursor(), output(1, 0));
    press(&mut session, &mut mode, &[Left]);
    assert_eq!(mode.cursor(), output(0, 4));
}

#[test]
fn a_wide_character_is_one_step() {
    let mut session = Session::sized(20, 6, 100);
    session.command("x", &["a\u{4e16}b"], 0);
    let mut mode = enter(&mut session, Some(FIRST));
    press(&mut session, &mut mode, &[Down, Right, Right]);
    assert_eq!(mode.cursor(), output(0, 3));
    press(&mut session, &mut mode, &[Left]);
    assert_eq!(mode.cursor(), output(0, 1));
}

#[test]
fn line_movements_find_the_start_the_text_and_the_end() {
    let mut session = finished();
    let mut mode = enter(&mut session, Some(FIRST));
    press(&mut session, &mut mode, &[Down, FirstNonBlank]);
    assert_eq!(mode.cursor(), output(0, 2));
    press(&mut session, &mut mode, &[LineStart]);
    assert_eq!(mode.cursor(), output(0, 0));
    press(&mut session, &mut mode, &[LineEnd]);
    assert_eq!(mode.cursor(), output(0, 14));
    // A blank line has its first column only.
    press(&mut session, &mut mode, &[Down, LineEnd]);
    assert_eq!(mode.cursor(), output(1, 0));
    press(&mut session, &mut mode, &[FirstNonBlank]);
    assert_eq!(mode.cursor(), output(1, 0));
}

#[test]
fn words_are_crossed_from_the_header_to_the_end_of_the_output() {
    let mut session = finished();
    let mut mode = enter(&mut session, Some(FIRST));
    let mut forward = Vec::new();
    for _ in 0..9 {
        press(&mut session, &mut mode, &[WordNext]);
        forward.push(mode.cursor());
    }
    // `bar.rs` is one word, and the `,` after it another: `.` does not separate.
    assert_eq!(
        forward,
        [
            header(0, 2),
            header(0, 6),
            output(0, 2),
            output(0, 6),
            output(0, 12),
            output(0, 14),
            output(2, 0),
            output(2, 5),
            output(2, 5),
        ]
    );
    let mut back = Vec::new();
    for _ in 0..9 {
        press(&mut session, &mut mode, &[WordPrevious]);
        back.push(mode.cursor());
    }
    assert_eq!(
        back,
        [
            output(2, 0),
            output(0, 14),
            output(0, 12),
            output(0, 6),
            output(0, 2),
            header(0, 6),
            header(0, 2),
            header(0, 0),
            header(0, 0),
        ]
    );
}

#[test]
fn word_ends_cross_from_the_header_to_the_output() {
    let mut session = finished();
    let mut mode = enter(&mut session, Some(FIRST));
    let mut ends = Vec::new();
    for _ in 0..4 {
        press(&mut session, &mut mode, &[WordEnd]);
        ends.push(mode.cursor());
    }
    assert_eq!(
        ends,
        [header(0, 4), header(0, 10), output(0, 4), output(0, 11)]
    );
}

#[test]
fn pages_and_block_ends_stop_inside_the_block() {
    let mut session = Session::sized(20, 6, 100);
    let lines: Vec<String> = (0..20).map(|n| format!(" line {n}")).collect();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    session.command("seq", &lines, 0);
    let mut mode = enter(&mut session, Some(FIRST));
    press(&mut session, &mut mode, &[PageDown]);
    assert_eq!(mode.cursor(), output(5, 0));
    press(&mut session, &mut mode, &[BlockEnd]);
    assert_eq!(mode.cursor(), output(19, 1));
    press(&mut session, &mut mode, &[PageDown]);
    assert_eq!(mode.cursor(), output(19, 1));
    press(&mut session, &mut mode, &[PageUp]);
    assert_eq!(mode.cursor(), output(13, 1));
    press(&mut session, &mut mode, &[BlockStart]);
    assert_eq!(mode.cursor(), header(0, 0));
}

#[test]
fn the_summary_row_of_a_folded_block_stands_for_its_output() {
    let mut session = finished();
    session.timeline.toggle_fold(FIRST);
    let mut mode = enter(&mut session, Some(FIRST));
    let summary = at(RowSource::Summary(FIRST), 0, 0);
    press(&mut session, &mut mode, &[Right, Down]);
    assert_eq!(mode.cursor(), summary);
    press(
        &mut session,
        &mut mode,
        &[Down, Right, LineEnd, FirstNonBlank],
    );
    assert_eq!(mode.cursor(), summary);
    press(&mut session, &mut mode, &[WordPrevious]);
    assert_eq!(mode.cursor(), header(0, 6));
    press(&mut session, &mut mode, &[WordNext]);
    assert_eq!(mode.cursor(), summary);
}

#[test]
fn folding_the_block_of_the_cursor_moves_it_to_the_summary() {
    let mut session = finished();
    let mut mode = enter(&mut session, Some(FIRST));
    press(&mut session, &mut mode, &[Down, Down]);
    session.timeline.toggle_fold(FIRST);
    assert!(!mode.settle(&mut session.timeline, &session.term));
    assert_eq!(mode.cursor(), at(RowSource::Summary(FIRST), 0, 0));
}

#[test]
fn without_shell_integration_the_cursor_goes_over_the_whole_history() {
    let mut session = Session::sized(20, 3, 100);
    session.feed("one\r\ntwo\r\nthree\r\nfour\r\nfive");
    let mut mode = enter(&mut session, None);
    assert_eq!(mode.cursor(), at(RowSource::Live, 2, 0));
    press(&mut session, &mut mode, &[BlockStart]);
    assert_eq!(mode.cursor(), at(RowSource::Live, -2, 0));
    press(&mut session, &mut mode, &[WordNext]);
    assert_eq!(mode.cursor(), at(RowSource::Live, -1, 0));
    press(&mut session, &mut mode, &[BlockEnd]);
    assert_eq!(mode.cursor(), at(RowSource::Live, 2, 0));
}

#[test]
fn a_full_screen_program_only_offers_its_screen() {
    let mut session = finished();
    session.feed("\x1b[?1049h\x1b[2J\x1b[Htop\r\nmiddle");
    let mut mode = enter(&mut session, Some(FIRST));
    // The history is not shown, the selected block neither.
    assert_eq!(mode.cursor(), at(RowSource::Live, 9, 0));
    press(&mut session, &mut mode, &[BlockStart]);
    assert_eq!(mode.cursor(), at(RowSource::Live, 0, 0));
    press(&mut session, &mut mode, &[PageDown, PageDown]);
    assert_eq!(mode.cursor(), at(RowSource::Live, 9, 0));
}

#[test]
fn output_arriving_does_not_move_the_cursor_nor_its_rows() {
    let mut session = Session::sized(20, 10, 100);
    session.feed(&format!("$ make\r\n{}one\r\n", start("make")));
    let id = session.timeline.current().id;
    let mut mode = enter(&mut session, None);
    press(&mut session, &mut mode, &[BlockEnd]);
    let before = mode.cursor();

    session.feed("two\r\n");
    session.feed(&end(0));
    session.command("b", &["b1"], 0);
    press(&mut session, &mut mode, &[Down, BlockEnd]);

    assert_eq!(mode.cursor(), before);
    assert_eq!(mode.block(), id);
}

#[test]
fn a_block_evicted_under_the_cursor_gives_it_to_the_oldest_left() {
    let mut session = Session::sized(20, 10, 6);
    session.command("a", &["a1", "a2"], 0);
    session.command("b", &["b1"], 0);
    let mut mode = enter(&mut session, Some(FIRST));
    session.command("c", &["c1", "c2", "c3", "c4"], 0);
    assert!(!session.timeline.contains(FIRST), "the block is evicted");

    assert!(mode.settle(&mut session.timeline, &session.term));

    assert_ne!(mode.block(), FIRST);
    let oldest = view::block_ids(&session.timeline, &session.term)[0];
    assert_eq!(mode.block(), oldest);
}
