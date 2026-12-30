use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};

use super::*;
use crate::renderer::frame::Frame;
use crate::search::{Match, Query, Searcher};
use crate::theme::palette::Palette;
use crate::timeline::block_actions::Direction;
use crate::timeline::block_selection::BlockSelection;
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

fn selected(session: &mut Session, mode: &CopyMode) -> Option<String> {
    mode.apply_selection(&mut session.timeline, &session.term);
    timeline_selection::shown_text(&session.timeline)
}

fn select(session: &mut Session, mode: &mut CopyMode, kind: CopySelect) {
    mode.select(&mut session.timeline, &session.term, kind);
}

fn extend(session: &mut Session, mode: &mut CopyMode, arrows: &[CopyArrow]) {
    for &arrow in arrows {
        mode.extend(&mut session.timeline, &session.term, arrow);
    }
}

/// Three lines of a table, then a prompt.
fn table() -> Session {
    let mut session = Session::sized(20, 10, 100);
    session.command("ls", &["ab 12", "cd 34", "ef 56"], 0);
    session.feed("$ ");
    session
}

#[test]
fn nothing_is_selected_until_asked() {
    let mut session = finished();
    let mut mode = enter(&mut session, Some(FIRST));
    press(&mut session, &mut mode, &[Down, Right]);
    assert_eq!(selected(&mut session, &mode), None);
}

#[test]
fn characters_are_selected_both_ends_included_in_either_direction() {
    let mut session = table();
    let mut mode = enter(&mut session, Some(FIRST));
    press(&mut session, &mut mode, &[Down, Right]);
    select(&mut session, &mut mode, CopySelect::Chars);
    assert_eq!(selected(&mut session, &mode).as_deref(), Some("b"));
    press(&mut session, &mut mode, &[Down]);
    assert_eq!(selected(&mut session, &mode).as_deref(), Some("b 12\ncd"));
    // The cursor goes before the start.
    press(&mut session, &mut mode, &[Up, Left]);
    assert_eq!(selected(&mut session, &mode).as_deref(), Some("ab"));
}

#[test]
fn a_selection_goes_from_the_header_into_the_output() {
    let mut session = table();
    let mut mode = enter(&mut session, Some(FIRST));
    press(&mut session, &mut mode, &[Right, Right]);
    select(&mut session, &mut mode, CopySelect::Chars);
    press(&mut session, &mut mode, &[Down]);
    assert_eq!(selected(&mut session, &mode).as_deref(), Some("ls\nab"));
}

#[test]
fn lines_and_rectangles_are_selected() {
    let mut session = table();
    let mut mode = enter(&mut session, Some(FIRST));
    press(&mut session, &mut mode, &[Down, Right]);
    select(&mut session, &mut mode, CopySelect::Lines);
    press(&mut session, &mut mode, &[Down]);
    assert_eq!(
        selected(&mut session, &mode).as_deref(),
        Some("ab 12\ncd 34")
    );
    // Another kind keeps where the selection started.
    select(&mut session, &mut mode, CopySelect::Block);
    press(&mut session, &mut mode, &[Down]);
    assert_eq!(selected(&mut session, &mode).as_deref(), Some("b\nd\nf"));
    press(&mut session, &mut mode, &[Right, Right]);
    assert_eq!(
        selected(&mut session, &mode).as_deref(),
        Some("b 1\nd 3\nf 5")
    );
    // Columns left of the start, on lines below it.
    press(&mut session, &mut mode, &[Left, Left, Left]);
    assert_eq!(selected(&mut session, &mode).as_deref(), Some("ab\ncd\nef"));
}

#[test]
fn the_key_of_the_kind_in_use_drops_the_selection() {
    let mut session = table();
    let mut mode = enter(&mut session, Some(FIRST));
    select(&mut session, &mut mode, CopySelect::Lines);
    assert!(selected(&mut session, &mode).is_some());
    select(&mut session, &mut mode, CopySelect::Lines);
    assert_eq!(selected(&mut session, &mode), None);
}

#[test]
fn an_extending_arrow_starts_a_selection_or_keeps_the_kind_of_the_one_there() {
    let mut session = table();
    let mut mode = enter(&mut session, Some(FIRST));
    press(&mut session, &mut mode, &[Down]);
    extend(
        &mut session,
        &mut mode,
        &[CopyArrow::Right, CopyArrow::Right],
    );
    assert_eq!(mode.cursor(), output(0, 2));
    assert_eq!(selected(&mut session, &mode).as_deref(), Some("ab"));
    select(&mut session, &mut mode, CopySelect::Lines);
    extend(&mut session, &mut mode, &[CopyArrow::Down]);
    assert_eq!(
        selected(&mut session, &mode).as_deref(),
        Some("ab 12\ncd 34")
    );
    extend(&mut session, &mut mode, &[CopyArrow::Up, CopyArrow::Left]);
    assert_eq!(selected(&mut session, &mode).as_deref(), Some("ab 12"));
}

#[test]
fn a_summary_row_in_the_selection_stands_for_the_whole_hidden_output() {
    let mut session = table();
    session.timeline.toggle_fold(FIRST);
    let mut mode = enter(&mut session, Some(FIRST));
    press(&mut session, &mut mode, &[Down]);
    select(&mut session, &mut mode, CopySelect::Chars);
    assert_eq!(
        selected(&mut session, &mode).as_deref(),
        Some("ab 12\ncd 34\nef 56")
    );
    press(&mut session, &mut mode, &[Up]);
    assert_eq!(
        selected(&mut session, &mode).as_deref(),
        Some("$ ls\nab 12\ncd 34\nef 56")
    );
}

#[test]
fn folding_the_block_keeps_its_output_selected() {
    let mut session = table();
    let mut mode = enter(&mut session, Some(FIRST));
    press(&mut session, &mut mode, &[Down]);
    select(&mut session, &mut mode, CopySelect::Chars);
    press(&mut session, &mut mode, &[Right]);
    session.timeline.toggle_fold(FIRST);
    mode.settle(&mut session.timeline, &session.term);
    assert_eq!(
        selected(&mut session, &mode).as_deref(),
        Some("ab 12\ncd 34\nef 56")
    );
}

#[test]
fn the_selection_keeps_what_the_screen_showed_once_the_command_finished() {
    let mut session = Session::sized(20, 10, 100);
    session.feed(&format!("$ make\r\n{}one\r\ntwo\r\n", start("make")));
    let mut mode = enter(&mut session, None);
    press(&mut session, &mut mode, &[BlockEnd, Up, Up]);
    select(&mut session, &mut mode, CopySelect::Lines);
    press(&mut session, &mut mode, &[Down]);
    let before = selected(&mut session, &mode);
    assert_eq!(before.as_deref(), Some("one\ntwo"));

    session.feed("three\r\n");
    session.feed(&end(0));
    session.command("b", &["b1"], 0);
    mode.settle(&mut session.timeline, &session.term);

    assert_eq!(selected(&mut session, &mode), before);
}

#[test]
fn a_folded_running_block_copies_its_output_even_once_finished() {
    let mut session = Session::sized(20, 10, 100);
    session.feed(&format!("$ make\r\n{}one\r\ntwo\r\n", start("make")));
    let id = session.timeline.current().id;
    session.timeline.toggle_fold(id);
    let mut mode = enter(&mut session, None);
    assert_eq!(mode.cursor(), at(RowSource::Summary(id), 0, 0));
    select(&mut session, &mut mode, CopySelect::Chars);
    session.feed(&end(0));
    assert_eq!(selected(&mut session, &mode).as_deref(), Some("one\ntwo"));
}

#[test]
fn an_evicted_block_takes_its_selection_with_it() {
    let mut session = Session::sized(20, 10, 6);
    session.command("a", &["a1", "a2"], 0);
    session.command("b", &["b1"], 0);
    let mut mode = enter(&mut session, Some(FIRST));
    select(&mut session, &mut mode, CopySelect::Lines);
    session.command("c", &["c1", "c2", "c3", "c4"], 0);

    assert!(mode.settle(&mut session.timeline, &session.term));

    assert_eq!(selected(&mut session, &mode), None);
}

#[test]
fn the_selection_is_drawn_on_the_header_and_on_the_output() {
    let mut session = table();
    let mut mode = enter(&mut session, Some(FIRST));
    select(&mut session, &mut mode, CopySelect::Chars);
    press(&mut session, &mut mode, &[Down]);
    mode.apply_selection(&mut session.timeline, &session.term);
    let palette = Palette::default();
    let rows = rows(&session);
    let frame = Frame::capture(
        &session.term,
        &session.timeline,
        &rows,
        &palette,
        true,
        true,
        &BlockSelection::default(),
    );
    let selected: Vec<RowSource> = rows
        .iter()
        .zip(&frame.rows)
        .filter(|(_, cells)| cells[0].bg == palette.selection_background)
        .map(|(row, _)| row.source)
        .collect();
    assert_eq!(
        selected,
        [RowSource::Header(FIRST), RowSource::Output(FIRST)]
    );
}

fn jump(session: &mut Session, mode: &mut CopyMode, direction: Direction) {
    mode.jump(&mut session.timeline, &session.term, direction);
}

fn fold(session: &mut Session, mode: &mut CopyMode) {
    mode.toggle_fold(&mut session.timeline, &session.term);
}

/// Commands `a` and `b`, then a prompt.
fn two_commands() -> (Session, BlockId) {
    let mut session = Session::sized(20, 10, 100);
    session.command("a", &["a1", "a2"], 0);
    session.command("b", &["b1"], 0);
    session.feed("$ ");
    let second = session.timeline.blocks()[1].id;
    (session, second)
}

#[test]
fn jumps_go_to_the_first_row_of_the_neighbouring_block() {
    let (mut session, second) = two_commands();
    let prompt = session.timeline.current().id;
    let mut mode = enter(&mut session, None);

    jump(&mut session, &mut mode, Direction::Previous);
    assert_eq!(mode.block(), second);
    assert_eq!(mode.cursor(), at(RowSource::Header(second), 0, 0));
    jump(&mut session, &mut mode, Direction::Previous);
    assert_eq!(mode.cursor(), header(0, 0));
    jump(&mut session, &mut mode, Direction::Previous);
    assert_eq!(mode.cursor(), header(0, 0));
    jump(&mut session, &mut mode, Direction::Next);
    jump(&mut session, &mut mode, Direction::Next);
    assert_eq!(mode.block(), prompt);
    jump(&mut session, &mut mode, Direction::Next);
    assert_eq!(mode.cursor(), at(RowSource::Live, 0, 0));
}

#[test]
fn a_jump_drops_the_selection_and_one_without_a_neighbour_keeps_it() {
    let (mut session, _) = two_commands();
    let mut mode = enter(&mut session, Some(FIRST));
    select(&mut session, &mut mode, CopySelect::Lines);

    jump(&mut session, &mut mode, Direction::Previous);
    assert_eq!(selected(&mut session, &mode).as_deref(), Some("$ a"));
    jump(&mut session, &mut mode, Direction::Next);
    assert_eq!(selected(&mut session, &mode), None);
}

#[test]
fn a_jump_does_not_see_the_blocks_which_came_after_the_freeze() {
    let (mut session, _) = two_commands();
    let prompt = session.timeline.current().id;
    let mut mode = enter(&mut session, None);
    session.feed(&format!("{}c1\r\n{}$ ", start("c"), end(0)));

    jump(&mut session, &mut mode, Direction::Next);

    assert_eq!(mode.block(), prompt);
}

#[test]
fn there_is_no_jump_without_shell_integration_nor_on_the_alternate_screen() {
    let mut session = Session::sized(20, 3, 100);
    session.feed("one\r\ntwo");
    let mut mode = enter(&mut session, None);
    let before = mode.cursor();
    jump(&mut session, &mut mode, Direction::Previous);
    jump(&mut session, &mut mode, Direction::Next);
    assert_eq!(mode.cursor(), before);

    let (mut session, _) = two_commands();
    session.feed("\x1b[?1049h\x1b[2J\x1b[Htop");
    let mut mode = enter(&mut session, None);
    let (block, cursor) = (mode.block(), mode.cursor());
    jump(&mut session, &mut mode, Direction::Previous);
    fold(&mut session, &mut mode);
    assert_eq!((mode.block(), mode.cursor()), (block, cursor));
}

#[test]
fn the_block_of_the_cursor_folds_and_unfolds() {
    let (mut session, second) = two_commands();
    let mut mode = enter(&mut session, Some(FIRST));
    press(&mut session, &mut mode, &[Down, Down]);

    fold(&mut session, &mut mode);
    assert!(session.timeline.is_folded(FIRST));
    assert!(!session.timeline.is_folded(second));
    assert_eq!(mode.cursor(), at(RowSource::Summary(FIRST), 0, 0));

    fold(&mut session, &mut mode);
    assert!(!session.timeline.is_folded(FIRST));
    assert_eq!(mode.cursor(), output(0, 0));
}

#[test]
fn a_block_without_output_does_not_fold() {
    let (mut session, _) = two_commands();
    let prompt = session.timeline.current().id;
    let mut mode = enter(&mut session, None);

    fold(&mut session, &mut mode);

    assert!(!session.timeline.is_folded(prompt));
}

#[test]
fn unfolding_keeps_the_whole_output_selected() {
    let whole = Some("ab 12\ncd 34\nef 56");
    // Both ends on the summary row.
    let mut session = table();
    session.timeline.toggle_fold(FIRST);
    let mut mode = enter(&mut session, Some(FIRST));
    press(&mut session, &mut mode, &[Down]);
    select(&mut session, &mut mode, CopySelect::Chars);
    fold(&mut session, &mut mode);
    assert_eq!(selected(&mut session, &mode).as_deref(), whole);
    assert_eq!(mode.cursor().point.line, Line(2));

    // From the command line down to the summary row, in either direction.
    for (from, to) in [(Up, Down), (Down, Up)] {
        let mut session = table();
        session.timeline.toggle_fold(FIRST);
        let mut mode = enter(&mut session, Some(FIRST));
        if from == Down {
            press(&mut session, &mut mode, &[Down]);
        }
        select(&mut session, &mut mode, CopySelect::Chars);
        press(&mut session, &mut mode, &[to]);
        fold(&mut session, &mut mode);
        assert_eq!(
            selected(&mut session, &mode).as_deref(),
            Some("$ ls\nab 12\ncd 34\nef 56")
        );
    }
}

/// The matches of `text` in the frozen view, oldest first.
fn matches(session: &Session, text: &str) -> Vec<Match> {
    let mut searcher = Searcher::new();
    let query = Query {
        text: text.to_owned(),
        ..Query::default()
    };
    searcher.set_query(query).expect("a valid query");
    searcher.search(&session.timeline, &session.term).list
}

fn go_to(session: &mut Session, mode: &mut CopyMode, found: &Match) {
    let start = *found.shown_range(&session.timeline, &session.term).start();
    mode.go_to(
        &mut session.timeline,
        &session.term,
        found.block,
        found.source,
        start,
    );
}

#[test]
fn a_search_result_takes_the_cursor_and_drops_the_selection_of_another_block() {
    let (mut session, second) = two_commands();
    let mut mode = enter(&mut session, Some(second));
    select(&mut session, &mut mode, CopySelect::Chars);
    let found = matches(&session, "a1");
    go_to(&mut session, &mut mode, &found[0]);

    assert_eq!(mode.block(), FIRST);
    assert_eq!(mode.cursor(), output(0, 0));
    assert_eq!(selected(&mut session, &mode), None);
}

#[test]
fn a_search_result_of_the_same_block_keeps_the_selection() {
    let mut session = finished();
    let mut mode = enter(&mut session, Some(FIRST));
    select(&mut session, &mut mode, CopySelect::Chars);
    let found = matches(&session, "foo");
    go_to(&mut session, &mut mode, &found[0]);

    assert_eq!(mode.cursor(), output(0, 2));
    assert_eq!(
        selected(&mut session, &mode).as_deref(),
        Some("$ cat notes\n  f")
    );
}

#[test]
fn a_search_result_in_a_folded_output_is_on_the_summary_row() {
    let mut session = finished();
    session.timeline.toggle_fold(FIRST);
    let mut mode = enter(&mut session, None);
    let found = matches(&session, "last");
    go_to(&mut session, &mut mode, &found[0]);

    assert_eq!(mode.cursor(), at(RowSource::Summary(FIRST), 0, 0));
}

#[test]
fn a_search_result_in_the_live_grid_keeps_its_line_as_output_scrolls() {
    let mut session = Session::sized(20, 3, 100);
    session.feed("needle\r\ntwo\r\nthree\r\nfour");
    let mut mode = enter(&mut session, None);
    session.feed("\r\nfive\r\nsix");
    let found = matches(&session, "needle");
    go_to(&mut session, &mut mode, &found[0]);

    assert_eq!(mode.cursor(), at(RowSource::Live, -1, 0));
}

#[test]
fn a_full_screen_program_keeps_its_cursor_on_a_search() {
    let mut session = finished();
    session.feed("\x1b[?1049h\x1b[2J\x1b[Htop");
    let mut mode = enter(&mut session, None);
    let before = mode.cursor();
    assert!(matches(&session, "top").is_empty());
    mode.go_to(
        &mut session.timeline,
        &session.term,
        FIRST,
        RowSource::Output(FIRST),
        Point::new(Line(0), Column(0)),
    );

    assert_eq!(mode.cursor(), before);
}
