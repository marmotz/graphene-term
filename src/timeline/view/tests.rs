use super::*;
use crate::config::BlocksConfig;
use crate::timeline::structured::Detection;
use crate::timeline::structured::copy::Extract;
use crate::timeline::structured::detect::{detect, detect_live};
use crate::timeline::structured::live::INTERVAL;
use crate::timeline::structured::state::PathStep;
use crate::timeline::testing::{LINES, Session, end, start, texts};
use alacritty_terminal::event::VoidListener;
use std::sync::Arc;
use std::time::Instant;

/// Text of each view row: `[s] n hidden` for a summary row.
fn view(session: &Session, rows: &[ViewRow]) -> Vec<String> {
    rows.iter()
        .map(|row| {
            let text = |term: &Term<VoidListener>| {
                let top = -(term.grid().history_size() as i32);
                texts(term)[(row.line.0 - top) as usize].clone()
            };
            let timeline = &session.timeline;
            match row.source {
                RowSource::Live => text(&session.term),
                RowSource::Header(id) => match timeline.block(id) {
                    Some(block) => text(&block.header),
                    None => text(timeline.current().header.as_ref().expect("header")),
                },
                RowSource::Output(id) => text(&timeline.block(id).expect("block").output),
                RowSource::Bar(_) => "[bar]".to_owned(),
                RowSource::Summary(_) => format!("[s] {}", row.hidden),
                RowSource::Explanation(_) => "[why]".to_owned(),
                RowSource::Structured(_) => text(frozen_term(timeline, row.source).expect("view")),
            }
        })
        .collect()
}

fn tops(rows: &[ViewRow]) -> Vec<(u32, bool)> {
    rows.iter().map(|row| (row.top, row.gap_before)).collect()
}

fn numbered(name: &str, count: usize) -> Vec<String> {
    (1..=count).map(|row| format!("{name}{row}")).collect()
}

fn run(session: &mut Session, name: &str, output: usize) {
    let output = numbered(name, output);
    let output: Vec<&str> = output.iter().map(String::as_str).collect();
    session.command(name, &output, 0);
}

/// A session with a 5-line window and the prompt `$ ` after the commands.
fn session(commands: &[(&str, usize)]) -> Session {
    let mut session = Session::new(1000);
    for (name, output) in commands {
        run(&mut session, name, *output);
    }
    session.feed("$ ");
    session
}

fn rows_of(session: &Session, lines: usize) -> Vec<ViewRow> {
    rows(&session.timeline, &session.term, lines)
}

/// Rows of the view scrolled to the top of the timeline.
fn top_rows(session: &mut Session, lines: usize) -> Vec<ViewRow> {
    let max = max_timeline_scroll(&session.timeline, &session.term, lines);
    scroll_timeline(&mut session.timeline, &session.term, lines, max as isize);
    rows_of(session, lines)
}

#[test]
fn cards_start_at_the_top_when_they_fit() {
    let session = session(&[("a", 1)]);
    let rows = rows_of(&session, 8);
    assert_eq!(view(&session, &rows), ["$ a", "a1", "$"]);
    assert_eq!(tops(&rows), [(0, false), (2, false), (5, true)]);
    assert_eq!(rows[0].source, RowSource::Header(BlockId(0)));
    assert_eq!(rows[1].source, RowSource::Output(BlockId(0)));
    assert_eq!(rows[2].source, RowSource::Live);
    assert_eq!(rows[2].block, Some(BlockId(1)));
}

#[test]
fn the_prompt_shows_without_its_leading_blank_rows() {
    let mut session = Session::new(1000);
    run(&mut session, "a", 1);
    session.feed("\r\n\r\n$ b");
    let rows = rows_of(&session, 8);
    assert_eq!(view(&session, &rows), ["$ a", "a1", "$ b"]);

    // Once the command runs, its output shows from its first row, blank or not.
    session.feed(&format!("\r\n{}\r\nb1", start("b")));
    let rows = rows_of(&session, 8);
    assert_eq!(view(&session, &rows), ["$ a", "a1", "$ b", "", "b1"]);
}

#[test]
fn a_blank_prompt_keeps_the_cursor_row() {
    let mut session = Session::new(1000);
    run(&mut session, "a", 1);
    session.feed("\r\n\r\n");
    let (first, count) = live_part(&session.timeline, &session.term);
    assert_eq!(count, 1);
    assert_eq!(first, session.term.grid().cursor.point.line);
}

#[test]
fn a_tall_timeline_is_anchored_at_the_bottom_with_gaps() {
    let session = session(&[("a", 1), ("b", 1), ("c", 1)]);
    // 8 lines: 16 half-lines. From the bottom: "$" (2), gap, "$ c" "c1" (4), gap,
    // "$ b" "b1" (4), gap: 13; "a1" takes 2 more, "$ a" does not fit.
    let rows = rows_of(&session, 8);
    assert_eq!(view(&session, &rows), ["a1", "$ b", "b1", "$ c", "c1", "$"]);
    assert_eq!(
        tops(&rows),
        [
            (1, false),
            (4, true),
            (6, false),
            (9, true),
            (11, false),
            (14, true)
        ]
    );
}

#[test]
fn a_tall_block_shows_its_header_and_the_last_output_rows() {
    let mut session = session(&[("a", 10)]);
    // 5 lines: cap 4, the header then the last three output rows. At rest the view
    // is anchored at the bottom and the header is cut: scrolled to the top here.
    let rows = top_rows(&mut session, 5);
    assert_eq!(view(&session, &rows), ["$ a", "a8", "a9", "a10"]);
    assert_eq!(cap(5), 4);
    assert!(can_scroll(&session.timeline, &session.term, BlockId(0), 5));
    assert_eq!(
        max_block_scroll(&session.timeline, &session.term, BlockId(0), 5),
        7
    );
}

#[test]
fn a_header_taller_than_the_cap_keeps_its_last_rows() {
    let mut session = Session::new(1000);
    session.feed(&format!("p1\r\np2\r\np3\r\np4\r\n$ a\r\n{}", start("a")));
    session.feed("a1\r\na2\r\n");
    session.feed(&end(0));
    session.feed("$ ");
    let rows = top_rows(&mut session, 5);
    // Header of five rows under a cap of 4: its last three, then one output row.
    assert_eq!(view(&session, &rows), ["p3", "p4", "$ a", "a2"]);
}

#[test]
fn block_scroll_shifts_the_output_and_stops_at_its_ends() {
    let mut session = session(&[("a", 10)]);
    let id = BlockId(0);
    let (timeline, live) = (&mut session.timeline, &session.term);
    assert_eq!(scroll_block(timeline, live, id, 5, 2), 2);
    assert_eq!(scroll_block(timeline, live, id, 5, 10), 5);
    assert_eq!(timeline.block(id).unwrap().scroll, 7);
    let rows = rows_of(&session, 5);
    assert_eq!(view(&session, &rows), ["$ a", "a1", "a2", "a3"]);
    let (timeline, live) = (&mut session.timeline, &session.term);
    assert_eq!(scroll_block(timeline, live, id, 5, -20), -7);
    assert_eq!(scroll_block(timeline, live, id, 5, -1), 0);
    // A short block cannot scroll.
    let mut session = self::session(&[("a", 2)]);
    let (timeline, live) = (&mut session.timeline, &session.term);
    assert!(!can_scroll(timeline, live, BlockId(0), 5));
    assert_eq!(scroll_block(timeline, live, BlockId(0), 5, 1), 0);
}

#[test]
fn scrolling_a_capped_block_reveals_its_header() {
    let mut session = session(&[("a", 10)]);
    let id = BlockId(0);
    // At rest the prompt card below pushes the capped block up: its header is cut.
    let rows = rows_of(&session, 5);
    assert!(!rows.iter().any(|row| row.source == RowSource::Header(id)));
    // At the top end of its output, a wheel step up still brings the command back.
    let (timeline, live) = (&mut session.timeline, &session.term);
    scroll_block(timeline, live, id, 5, 7);
    assert_eq!(scroll_block(timeline, live, id, 5, 1), 0);
    timeline.scroll = 0;
    scroll_block(timeline, live, id, 5, 1);
    let rows = rows_of(&session, 5);
    assert_eq!(view(&session, &rows), ["$ a", "a1", "a2", "a3"]);
    // Scrolling down as well: the header stays in sight.
    let (timeline, live) = (&mut session.timeline, &session.term);
    scroll_block(timeline, live, id, 5, -3);
    let rows = rows_of(&session, 5);
    assert_eq!(view(&session, &rows), ["$ a", "a4", "a5", "a6"]);
    // At the bottom end of its output, scrolling down goes back to the prompt.
    let (timeline, live) = (&mut session.timeline, &session.term);
    scroll_block(timeline, live, id, 5, -4);
    assert_eq!(timeline.block(id).unwrap().scroll, 0);
    assert!(timeline.scroll > 0);
    scroll_block(timeline, live, id, 5, -10);
    assert_eq!(timeline.scroll, 0);
    let rows = rows_of(&session, 5);
    assert_eq!(view(&session, &rows).last().map(String::as_str), Some("$"));
}

#[test]
fn scrolling_past_the_top_of_a_block_moves_the_timeline() {
    let mut session = session(&[("p", 3), ("a", 10)]);
    let id = BlockId(1);
    let (timeline, live) = (&mut session.timeline, &session.term);
    assert_eq!(scroll_block(timeline, live, id, 5, 20), 7);
    let at_top = timeline.scroll;
    assert_eq!(scroll_block(timeline, live, id, 5, 3), 0);
    assert_eq!(timeline.scroll, at_top + 3 * ROW_UNITS);
    assert_eq!(timeline.block(id).unwrap().scroll, 7);
    // The wheel goes on up to the previous command.
    scroll_block(timeline, live, id, 5, 100);
    let rows = rows_of(&session, 5);
    assert_eq!(
        view(&session, &rows).first().map(String::as_str),
        Some("$ p")
    );
}

#[test]
fn folded_block_shows_its_header_and_a_summary() {
    let mut session = session(&[("a", 10), ("b", 1)]);
    session.timeline.toggle_fold(BlockId(0));
    let rows = rows_of(&session, 8);
    assert_eq!(view(&session, &rows), ["$ a", "[s] 10", "$ b", "b1", "$"]);
    assert_eq!(rows[1].source, RowSource::Summary(BlockId(0)));
    assert!(!can_scroll(&session.timeline, &session.term, BlockId(0), 8));
}

#[test]
fn timeline_scroll_moves_the_view_and_stops_at_the_top() {
    let mut session = session(&[("a", 1), ("b", 1), ("c", 1)]);
    // Total: "$ a" "a1" "$ b" "b1" "$ c" "c1" "$" = 14 + 3 gaps = 17 half-lines.
    let max = max_timeline_scroll(&session.timeline, &session.term, 8);
    assert_eq!(max, 1);
    let (timeline, live) = (&mut session.timeline, &session.term);
    assert_eq!(scroll_timeline(timeline, live, 8, 5), 1);
    let rows = rows_of(&session, 8);
    assert_eq!(
        view(&session, &rows),
        ["$ a", "a1", "$ b", "b1", "$ c", "c1"]
    );
    assert_eq!(rows[0].top, 0);
    let (timeline, live) = (&mut session.timeline, &session.term);
    assert_eq!(scroll_timeline(timeline, live, 8, -5), -1);
}

#[test]
fn the_view_stays_still_while_output_arrives_when_scrolled_up() {
    let mut session = Session::new(1000);
    for name in ["a", "b", "c", "d"] {
        run(&mut session, name, 1);
    }
    session.feed(&format!("$ e\r\n{}", start("e")));
    let mut anchor = Anchor::default();
    follow(&mut session.timeline, &session.term, 8, &mut anchor);
    scroll_timeline(&mut session.timeline, &session.term, 8, 6);
    let before = view(&session, &rows_of(&session, 8));

    session.feed("e1\r\ne2\r\n");
    follow(&mut session.timeline, &session.term, 8, &mut anchor);
    assert_eq!(view(&session, &rows_of(&session, 8)), before);

    // The block ends and a new prompt comes: still in place.
    session.feed(&end(0));
    session.feed("$ ");
    follow(&mut session.timeline, &session.term, 8, &mut anchor);
    assert_eq!(view(&session, &rows_of(&session, 8)), before);
}

#[test]
fn the_view_follows_the_bottom_at_rest() {
    let mut session = Session::new(1000);
    run(&mut session, "a", 3);
    session.feed(&format!("$ b\r\n{}", start("b")));
    let mut anchor = Anchor::default();
    follow(&mut session.timeline, &session.term, 5, &mut anchor);
    session.feed("b1\r\nb2\r\nb3\r\n");
    follow(&mut session.timeline, &session.term, 5, &mut anchor);
    assert_eq!(session.timeline.scroll, 0);
    let rows = rows_of(&session, 5);
    assert_eq!(view(&session, &rows).last().unwrap(), "");
    assert_eq!(view(&session, &rows)[rows.len() - 2], "b3");
}

#[test]
fn the_current_block_follows_its_output_unless_scrolled() {
    let mut session = Session::new(1000);
    session.feed(&format!("$ a\r\n{}", start("a")));
    session.feed(&numbered("a", 6).join("\r\n"));
    let mut anchor = Anchor::default();
    follow(&mut session.timeline, &session.term, 5, &mut anchor);
    // Cap 4: header and the last three live rows.
    assert_eq!(
        view(&session, &rows_of(&session, 5)),
        ["$ a", "a4", "a5", "a6"]
    );

    let id = session.timeline.current().id;
    scroll_block(&mut session.timeline, &session.term, id, 5, 2);
    assert_eq!(
        view(&session, &rows_of(&session, 5)),
        ["$ a", "a2", "a3", "a4"]
    );
    session.feed("\r\na7\r\na8");
    follow(&mut session.timeline, &session.term, 5, &mut anchor);
    assert_eq!(session.timeline.current().scroll, 4);
    assert_eq!(
        view(&session, &rows_of(&session, 5)),
        ["$ a", "a2", "a3", "a4"]
    );

    // Back at the bottom, it follows again.
    scroll_block(&mut session.timeline, &session.term, id, 5, -10);
    session.feed("\r\na9");
    follow(&mut session.timeline, &session.term, 5, &mut anchor);
    assert_eq!(
        view(&session, &rows_of(&session, 5)),
        ["$ a", "a7", "a8", "a9"]
    );
}

#[test]
fn a_pinned_block_starts_the_view_with_blank_rows_below() {
    let mut session = session(&[("a", 2), ("b", 2)]);
    // Ctrl+L at the prompt: the shell clears the screen and redraws its prompt.
    session.feed("\x1b[H\x1b[2J$ ");
    assert_eq!(
        session.timeline.pinned(),
        Some(session.timeline.current().id)
    );
    let rows = rows_of(&session, 5);
    assert_eq!(view(&session, &rows), ["$"]);
    assert_eq!(tops(&rows), [(0, false)]);
    // The blocks above are still there, by scrolling up.
    let max = max_timeline_scroll(&session.timeline, &session.term, 5);
    assert!(max > 0);
    scroll_timeline(&mut session.timeline, &session.term, 5, max as isize);
    assert_eq!(view(&session, &rows_of(&session, 5))[0], "$ a");
}

#[test]
fn scrolling_one_line_moves_the_view_by_one_row() {
    let mut session = session(&[("a", 8), ("b", 8)]);
    let before = view(&session, &rows_of(&session, 5));
    scroll_timeline(&mut session.timeline, &session.term, 5, ROW_UNITS as isize);
    let after = view(&session, &rows_of(&session, 5));
    assert_eq!(after[1..], before[..before.len() - 1]);
}

#[test]
fn a_pinned_block_taller_than_the_view_is_anchored_at_the_bottom() {
    let mut session = Session::new(1000);
    run(&mut session, "a", 1);
    session.feed(&format!("$ b\r\n{}", start("b")));
    session.feed("\x1b[H\x1b[2J");
    for line in numbered("b", 3) {
        session.feed(&format!("{line}\r\n"));
    }
    session.feed(&end(0));
    session.feed("$ ");
    assert_eq!(session.timeline.pinned(), Some(BlockId(1)));
    // "$ b" and its three rows, then "$": 8 + 1 + 2 = 11 half-lines out of 10.
    let rows = rows_of(&session, 5);
    assert_eq!(view(&session, &rows), ["b1", "b2", "b3", "$"]);
}

#[test]
fn alternate_screen_is_the_live_screen_without_cards() {
    let mut session = session(&[("a", 1)]);
    session.feed("\x1b[?1049h\x1b[Hfull");
    let rows = rows_of(&session, 5);
    assert_eq!(rows.len(), session.term.screen_lines());
    assert!(
        rows.iter()
            .all(|row| row.block.is_none() && !row.gap_before)
    );
    assert!(rows.iter().all(|row| row.source == RowSource::Live));
    assert_eq!(tops(&rows)[..2], [(0, false), (2, false)]);
    assert_eq!(view(&session, &rows)[0], "full");
    assert_eq!(max_timeline_scroll(&session.timeline, &session.term, 5), 0);
}

#[test]
fn without_signals_the_live_grid_is_one_scrollable_card() {
    let mut session = Session::new(1000);
    session.feed(&numbered("l", 8).join("\r\n"));
    let rows = rows_of(&session, 5);
    assert_eq!(view(&session, &rows), ["l5", "l6", "l7", "l8"]);
    assert!(rows.iter().all(|row| row.block == Some(BlockId(0))));
    let id = session.timeline.current().id;
    assert!(can_scroll(&session.timeline, &session.term, id, 5));
    scroll_block(&mut session.timeline, &session.term, id, 5, 4);
    assert_eq!(
        view(&session, &rows_of(&session, 5)),
        ["l1", "l2", "l3", "l4"]
    );
}

#[test]
fn point_maps_a_view_row_to_its_source() {
    let session = session(&[("a", 1)]);
    let rows = rows_of(&session, 8);
    assert_eq!(
        point(&rows, 1, 3),
        Some((
            RowSource::Output(BlockId(0)),
            Point::new(Line(0), Column(3))
        ))
    );
    // Clamped to the last row.
    assert_eq!(
        point(&rows, 9, 0),
        Some((RowSource::Live, Point::new(Line(0), Column(0))))
    );
    assert_eq!(point(&[], 0, 0), None);
}

#[test]
fn prepare_reflows_only_the_blocks_it_shows() {
    let mut session = session(&[("a", 1), ("b", 1), ("c", 1), ("d", 1)]);
    session
        .term
        .resize(alacritty_terminal::term::test::TermSize::new(10, 5));
    let mut anchor = Anchor::default();
    let rows = prepare(&mut session.timeline, &session.term, 5, &mut anchor);
    let columns = |id: u64| {
        let block = session.timeline.block(BlockId(id)).unwrap();
        (block.header.columns(), block.output.columns())
    };
    // Shown: "d1", then the prompt, with "$ d" above and "c1" before it.
    assert_eq!(view(&session, &rows), ["c1", "$ d", "d1", "$"]);
    assert_eq!(columns(0), (20, 20));
    assert_eq!(columns(2), (10, 10));
    assert_eq!(columns(3), (10, 10));
}

#[test]
fn reveal_scrolls_the_least_to_show_a_block() {
    let mut session = session(&[("a", 1), ("b", 1), ("c", 1), ("d", 1)]);
    let (timeline, live) = (&mut session.timeline, &session.term);
    reveal(timeline, live, 5, BlockId(0));
    let rows = rows_of(&session, 5);
    assert_eq!(rows[0].source, RowSource::Header(BlockId(0)));
    assert_eq!(rows[0].line, Line(0));

    // Block 1 is already in view: nothing moves.
    let scroll = session.timeline.scroll;
    reveal(&mut session.timeline, &session.term, 5, BlockId(1));
    assert_eq!(session.timeline.scroll, scroll);

    // Down to block 3, shown whole at the bottom of the view.
    reveal(&mut session.timeline, &session.term, 5, BlockId(3));
    let rows = rows_of(&session, 5);
    assert_eq!(view(&session, &rows)[rows.len() - 2..], ["$ d", "d1"]);
    // An unknown block changes nothing.
    let scroll = session.timeline.scroll;
    reveal(&mut session.timeline, &session.term, 5, BlockId(42));
    assert_eq!(session.timeline.scroll, scroll);
}

fn shown(session: &Session, lines: usize) -> Vec<String> {
    view(session, &rows_of(session, lines))
}

#[test]
fn reveal_line_unfolds_a_block_for_a_line_of_its_output() {
    let mut session = session(&[("a", 3), ("b", 1), ("c", 1), ("d", 1)]);
    session.timeline.toggle_fold(BlockId(0));

    // A header line shows without unfolding the block.
    let (timeline, live) = (&mut session.timeline, &session.term);
    reveal_line(timeline, live, 5, RowSource::Header(BlockId(0)), Line(0));
    assert!(session.timeline.block(BlockId(0)).expect("block").folded);
    assert_eq!(shown(&session, 5)[..2], ["$ a", "[s] 3"]);

    let (timeline, live) = (&mut session.timeline, &session.term);
    reveal_line(timeline, live, 5, RowSource::Output(BlockId(0)), Line(1));
    assert!(!session.timeline.block(BlockId(0)).expect("block").folded);
    assert!(shown(&session, 5).contains(&"a2".to_string()));
}

#[test]
fn reveal_line_scrolls_the_output_of_a_block_taller_than_the_view() {
    let mut session = session(&[("a", 10), ("b", 1)]);
    let a = BlockId(0);
    let reveal = |session: &mut Session, index: i32| {
        let (timeline, live) = (&mut session.timeline, &session.term);
        reveal_line(timeline, live, 5, RowSource::Output(a), Line(index));
        session.timeline.block(a).expect("block").scroll
    };

    // The first output row: the output scrolls to its top, and the timeline up to it.
    assert_eq!(reveal(&mut session, 0), 7);
    assert_eq!(shown(&session, 5), ["$ a", "a1", "a2", "a3"]);
    // A row below the ones shown becomes the last one shown.
    assert_eq!(reveal(&mut session, 4), 5);
    assert_eq!(shown(&session, 5)[1..], ["a3", "a4", "a5"]);
    // A row already shown moves nothing.
    assert_eq!(reveal(&mut session, 3), 5);
    // The last row: back to the bottom of the output.
    assert_eq!(reveal(&mut session, 9), 0);
    assert!(shown(&session, 5).contains(&"a10".to_string()));
    // A line out of the output changes nothing.
    assert_eq!(reveal(&mut session, 10), 0);
    assert_eq!(reveal(&mut session, -1), 0);
}

#[test]
fn reveal_line_scrolls_the_live_grid_of_a_running_command() {
    let mut session = session(&[("a", 1)]);
    session.feed(&format!("b\r\n{}", start("b")));
    let output = numbered("b", 12).join("\r\n");
    session.feed(&output);
    assert_eq!(shown(&session, 5).last().map(String::as_str), Some("b12"));

    let grid = session.term.grid();
    let top = -(grid.history_size() as i32);
    let index = session.live().iter().position(|text| text == "b1");
    let line = Line(top + index.expect("b1 in the live grid") as i32);
    let (timeline, live) = (&mut session.timeline, &session.term);
    reveal_line(timeline, live, 5, RowSource::Live, line);
    assert!(session.timeline.current().scroll > 0);
    let rows = shown(&session, 5);
    assert!(rows.contains(&"b1".to_string()), "{rows:?}");
    assert!(rows.contains(&"$ b".to_string()), "{rows:?}");
}

#[test]
fn reveal_line_changes_nothing_on_the_alternate_screen_or_for_an_unknown_block() {
    let mut session = session(&[("a", 10), ("b", 1)]);
    let (timeline, live) = (&mut session.timeline, &session.term);
    reveal_line(timeline, live, 5, RowSource::Summary(BlockId(42)), Line(0));
    reveal_line(timeline, live, 5, RowSource::Output(BlockId(42)), Line(0));
    assert_eq!(
        (
            session.timeline.scroll,
            session.timeline.block(BlockId(0)).expect("block").scroll
        ),
        (0, 0)
    );

    session.feed("\x1b[?1049h");
    let (timeline, live) = (&mut session.timeline, &session.term);
    reveal_line(timeline, live, 5, RowSource::Output(BlockId(0)), Line(0));
    assert_eq!(session.timeline.block(BlockId(0)).expect("block").scroll, 0);
}

/// A block printing `text`, its format found.
fn detected(session: &mut Session, text: &str) -> BlockId {
    let id = session.timeline.current().id;
    session.command("cat", &[text], 0);
    let queued = session.timeline.queue_detection([id]);
    let (format, data) = detect(&queued[0].1).expect("structured");
    session.timeline.set_detection(
        id,
        Detection::Found(format, std::sync::Arc::new(data), queued[0].1.len()),
    );
    id
}

#[test]
fn an_open_structured_view_is_the_body_of_its_block() {
    let mut session = Session::sized(20, 24, 1000);
    session.timeline.set_filter_label("Filter:");
    let id = detected(&mut session, r#"{"a":1,"b":[2,3]}"#);
    assert!(session.timeline.toggle_structured(id, 20));

    let rows = prepare(
        &mut session.timeline,
        &session.term,
        24,
        &mut Anchor::default(),
    );
    let sources: Vec<RowSource> = rows.iter().map(|row| row.source).collect();
    assert!(sources.contains(&RowSource::Structured(id)));
    assert!(!sources.contains(&RowSource::Output(id)));
    assert_eq!(view(&session, &rows)[1..4], ["Filter:", "▾", "    a: 1"]);
    assert_eq!(source_block(&session.timeline, rows[1].source), Some(id));

    session.timeline.toggle_fold(id);
    let shown = rows_of(&session, 24);
    assert!(shown.iter().any(|row| row.source == RowSource::Summary(id)));

    // Closing gives the text back.
    assert!(session.timeline.toggle_structured(id, 20));
    session.timeline.toggle_fold(id);
    let shown = rows_of(&session, 24);
    assert!(shown.iter().any(|row| row.source == RowSource::Output(id)));
    assert!(frozen_term(&session.timeline, RowSource::Structured(id)).is_none());
}

#[test]
fn a_tall_structured_view_opens_on_its_top_under_the_cap() {
    let mut session = Session::sized(20, 6, 1000);
    session.timeline.set_filter_label("Filter:");
    let id = detected(&mut session, "[1,2,3,4,5,6,7,8]");
    assert!(session.timeline.toggle_structured(id, 20));
    let rows = rows_of(&session, 6);
    let lines: Vec<Line> = rows
        .iter()
        .filter(|row| row.source == RowSource::Structured(id))
        .map(|row| row.line)
        .collect();
    assert_eq!(lines.first(), Some(&Line(0)));
    assert!(lines.len() < 10);
}

/// The text of line `line` of the open view of block `id`.
fn view_line(session: &Session, id: BlockId, line: usize) -> String {
    let view = session.timeline.shown_view(id).expect("view");
    texts(&view.grid)[line].clone()
}

#[test]
fn clicks_in_a_view_fold_sort_and_place_the_filter_caret() {
    let mut session = Session::sized(20, 24, 1000);
    session.timeline.set_filter_label("Filter:");
    let tree = detected(&mut session, "{\"a\": {\"b\": 1}}");
    assert!(session.timeline.toggle_structured(tree, 20));
    let click = |session: &mut Session, id, line, column| {
        session
            .timeline
            .change_view(id, 20, |view| view.click(line, column))
            .expect("view")
    };
    assert_eq!(view_line(&session, tree, 3), "      b: 1");
    assert!(click(&mut session, tree, 2, 2).is_some());
    assert_eq!(view_line(&session, tree, 2), "  ▸ a: {1}");
    assert_eq!(click(&mut session, tree, 2, 19), None);

    let table = detected(&mut session, "name,size\r\nb,1\r\na,2\r\n");
    assert!(session.timeline.toggle_structured(table, 20));
    assert!(click(&mut session, table, 1, 0).is_some());
    assert_eq!(view_line(&session, table, 1), "name ▲  size");
    assert_eq!(
        view_line(&session, table, 2).split_whitespace().next(),
        Some("a")
    );

    session.timeline.change_view(table, 20, |view| {
        view.set_focused(true);
        view.state.filter.insert("ab");
    });
    assert_eq!(view_line(&session, table, 0), "Filter: ab");
    // The cell of the `b` of the field.
    click(&mut session, table, 0, 9);
    let view = session.timeline.shown_view(table).expect("view");
    assert_eq!(view.state.filter.caret(), 1);
}

#[test]
fn a_scrolled_view_stays_on_its_rows_when_it_grows() {
    let mut session = Session::sized(20, 24, 1000);
    let id = detected(&mut session, "{\"a\": {\"b\": {\"c\": 1, \"d\": 2}}}");
    assert!(session.timeline.toggle_structured(id, 20));
    let path = vec![PathStep::Key("a".to_owned()), PathStep::Key("b".to_owned())];
    let before = session.timeline.block(id).expect("block").scroll;
    session
        .timeline
        .change_view(id, 20, |view| view.state.toggle(&path));
    let after = session.timeline.block(id).expect("block").scroll;
    assert_eq!(after, before.saturating_add(2));
}

#[test]
fn a_folded_or_closed_view_is_not_shown() {
    let mut session = Session::sized(20, 24, 1000);
    let id = detected(&mut session, "name,size\nalpha,1\n");
    assert!(session.timeline.shown_view(id).is_none());
    assert!(session.timeline.toggle_structured(id, 20));
    assert!(session.timeline.shown_view(id).is_some());
    session.timeline.toggle_fold(id);
    assert!(session.timeline.shown_view(id).is_none());
}

#[test]
fn a_block_without_format_has_no_structured_view() {
    let mut session = Session::sized(20, 24, 1000);
    session.command("cat", &["plain"], 0);
    assert!(!session.timeline.toggle_structured(BlockId(0), 20));
    assert!(
        !session
            .timeline
            .toggle_structured(session.timeline.current().id, 20)
    );
}

#[test]
fn an_open_view_follows_the_pane_width() {
    let mut session = Session::sized(20, 24, 1000);
    session.timeline.set_filter_label("Filter:");
    let id = detected(&mut session, "name,size\nalpha,1\n");
    assert!(session.timeline.toggle_structured(id, 20));
    assert!(session.timeline.reflow(id, 12));
    let width = |session: &Session| {
        frozen_term(&session.timeline, RowSource::Structured(id)).map(Dimensions::columns)
    };
    assert_eq!(width(&session), Some(12));
    session.timeline.set_filter_label("Filtre :");
    assert!(session.timeline.reflow(id, 12));
    assert!(!session.timeline.reflow(id, 12));
}

/// A command still running that printed `output`.
fn running(output: &str) -> Session {
    let mut session = Session::sized(40, 10, 1000);
    session.feed(&format!(
        "$ cat\r\n{}{output}",
        crate::timeline::testing::start("cat")
    ));
    session
}

/// Feeds `output` then analyzes the running command as the `structured` thread
/// does, at `now`. Returns whether an open view was drawn again.
fn analyze_live(session: &mut Session, output: &str, now: Instant) -> bool {
    session.feed(output);
    let Some((id, text, known)) = session.timeline.queue_live(&session.term, now) else {
        return false;
    };
    let detection = match detect_live(&text, known) {
        Some((format, data)) => Detection::Found(format, Arc::new(data), text.len()),
        None => Detection::None,
    };
    session.timeline.set_live_detection(id, detection, 40)
}

/// The text of the view of the running command, or of the finished block `id`.
fn view_text(session: &Session, id: BlockId) -> String {
    let view = session.timeline.shown_view(id).expect("view");
    crate::timeline::testing::texts(&view.grid).join("\n")
}

#[test]
fn the_view_of_a_running_command_follows_its_output() {
    let start = Instant::now();
    let mut session = running("");
    let id = session.timeline.current().id;
    analyze_live(&mut session, "name,age\r\nada,36\r\n", start);
    assert!(session.timeline.toggle_structured(id, 40));
    let rows = rows(&session.timeline, &session.term, 10);
    assert!(
        rows.iter()
            .any(|row| row.source == RowSource::Structured(id))
    );
    assert!(!rows.iter().any(|row| row.source == RowSource::Live));
    assert!(view_text(&session, id).contains("ada"));

    // Too soon: read later, the line still being written left out.
    assert!(!analyze_live(&mut session, "bob,41\r\ncy", start));
    assert_eq!(session.timeline.live_due(), Some(start + INTERVAL));
    assert!(analyze_live(&mut session, "", start + INTERVAL));
    let text = view_text(&session, id);
    assert!(text.contains("bob") && !text.contains("cy"), "{text}");

    // A line that breaks the table keeps the last data.
    assert!(!analyze_live(
        &mut session,
        ",1,2,3\r\n",
        start + 2 * INTERVAL
    ));
    assert!(view_text(&session, id).contains("bob"));
    let job = session
        .timeline
        .view_copy(id, Extract::Line(1))
        .expect("job");
    assert_eq!(job.run().as_deref(), Some("bob,41"));
}

#[test]
fn documents_are_not_offered_while_the_command_runs() {
    let mut session = running("");
    analyze_live(&mut session, "name: ada\r\nage: 36\r\n", Instant::now());
    let structured = &session.timeline.current().structured;
    assert_eq!(structured.detection, Detection::Pending);
    let id = session.timeline.current().id;
    assert!(!session.timeline.toggle_structured(id, 40));
}

/// Ends the running command and analyzes its frozen output.
fn finish_and_analyze(session: &mut Session, id: BlockId) {
    session.feed(&crate::timeline::testing::end(0));
    for (id, text) in session.timeline.queue_detection([id]) {
        let detection = match detect(&text) {
            Some((format, data)) => Detection::Found(format, Arc::new(data), text.len()),
            None => Detection::None,
        };
        session.timeline.set_detection(id, detection);
    }
}

#[test]
fn an_open_view_stays_when_the_finished_output_has_the_same_format() {
    let mut session = running("");
    let id = session.timeline.current().id;
    analyze_live(&mut session, "name,age\r\nada,36\r\n", Instant::now());
    assert!(session.timeline.toggle_structured(id, 40));
    session.timeline.change_view(id, 40, |view| {
        view.state.cycle_sort(1);
    });
    finish_and_analyze(&mut session, id);
    let view = session.timeline.shown_view(id).expect("still open");
    assert!(view.state.sort.is_some());
}

#[test]
fn an_open_view_closes_when_the_finished_output_has_another_format() {
    let mut session = running("");
    let id = session.timeline.current().id;
    analyze_live(&mut session, "{\"a\": 1}\r\n{\"a\": 2}\r\n", Instant::now());
    assert!(session.timeline.toggle_structured(id, 40));
    session.feed("done\r\n");
    finish_and_analyze(&mut session, id);
    assert!(session.timeline.shown_view(id).is_none());
}

#[test]
fn a_late_live_answer_is_ignored_once_the_command_ended() {
    let mut session = running("a,b\r\n1,2\r\n");
    let (id, text, _) = session
        .timeline
        .queue_live(&session.term, Instant::now())
        .expect("queued");
    session.feed(&crate::timeline::testing::end(0));
    let (format, data) = detect(&text).expect("table");
    let found = Detection::Found(format, Arc::new(data), text.len());
    assert!(!session.timeline.set_live_detection(id, found, 40));
    let block = session.timeline.block(id).expect("block");
    assert_eq!(block.structured.detection, Detection::Pending);
}

#[test]
fn frozen_terms_of_headers_and_outputs() {
    let mut session = session(&[("a", 1)]);
    session.feed(&format!("b\r\n{}", start("b")));
    let timeline = &mut session.timeline;
    let current = timeline.current().id;
    assert!(frozen_term(timeline, RowSource::Header(BlockId(0))).is_some());
    assert!(frozen_term(timeline, RowSource::Output(BlockId(0))).is_some());
    assert!(frozen_term(timeline, RowSource::Header(current)).is_some());
    assert!(frozen_term(timeline, RowSource::Output(current)).is_none());
    assert!(frozen_term(timeline, RowSource::Live).is_none());
    assert!(frozen_term(timeline, RowSource::Summary(BlockId(0))).is_none());
    assert!(frozen_term(timeline, RowSource::Header(BlockId(42))).is_none());
}

#[test]
fn sources_list_the_shown_grids_top_to_bottom() {
    let mut session = session(&[("a", 1), ("b", 0)]);
    let (a, b) = (BlockId(0), BlockId(1));
    assert_eq!(
        sources(&session.timeline, &session.term),
        vec![
            RowSource::Header(a),
            RowSource::Output(a),
            // An empty output shows no row.
            RowSource::Header(b),
            RowSource::Live,
        ]
    );
    // A running command: its frozen header, then the live grid.
    session.feed(&format!("c\r\n{}", start("c")));
    let c = session.timeline.current().id;
    assert_eq!(
        sources(&session.timeline, &session.term)[3..],
        [RowSource::Header(c), RowSource::Live]
    );
    // The alternate screen shows the live grid only.
    session.feed("\x1b[?1049h");
    assert_eq!(
        sources(&session.timeline, &session.term),
        vec![RowSource::Live]
    );
}

#[test]
fn page_keys_scroll_the_selected_block_when_it_can_scroll() {
    let scrollable = |id: BlockId| id == BlockId(2);
    assert_eq!(
        page_target(Some(BlockId(2)), scrollable),
        ScrollTarget::Block(BlockId(2))
    );
    assert_eq!(
        page_target(Some(BlockId(1)), scrollable),
        ScrollTarget::Timeline
    );
    assert_eq!(page_target(None, scrollable), ScrollTarget::Timeline);
}

/// The command shown by the top row of a view of `lines` lines.
fn top_command(session: &mut Session, lines: usize, anchor: &mut Anchor) -> String {
    let rows = prepare(&mut session.timeline, &session.term, lines, anchor);
    let id = rows[0].block.expect("a card");
    session
        .timeline
        .block(id)
        .expect("finished")
        .command
        .clone()
}

#[test]
fn view_stays_on_an_old_bookmarked_block_when_blocks_below_it_are_evicted() {
    let mut session = Session::new(12);
    // "older" keeps the view below the top of the timeline, where the scroll would
    // be held by its clamp.
    for (id, name) in ["older", "keep"].into_iter().enumerate() {
        session.command(name, &["1"], 0);
        session.timeline.add_bookmark(BlockId(id as u64));
    }
    for name in ["a", "b", "c", "d", "e", "f"] {
        session.command(name, &["1"], 0);
    }
    let mut anchor = Anchor::default();
    reveal(&mut session.timeline, &session.term, LINES, BlockId(1));
    assert_eq!(top_command(&mut session, LINES, &mut anchor), "keep");
    for name in ["g", "h", "i"] {
        session.command(name, &["1"], 0);
        assert_eq!(top_command(&mut session, LINES, &mut anchor), "keep");
    }
}

/// Header bars showing every element.
const BARS: BlocksConfig = BlocksConfig {
    show_duration: true,
    show_exit_code: true,
    show_start_time: false,
    copy_command_button: false,
    copy_output_button: false,
    menu_button: false,
    failure_dashes: false,
    failure_symbol: false,
};

fn with_bars(mut session: Session) -> Session {
    session.timeline.set_bar(BARS);
    session
}

#[test]
fn a_finished_command_starts_its_card_with_a_header_bar() {
    let session = with_bars(session(&[("a", 1), ("b", 0)]));
    let rows = rows_of(&session, 12);
    // The prompt has no bar.
    assert_eq!(
        view(&session, &rows),
        ["[bar]", "$ a", "a1", "[bar]", "$ b", "$"]
    );
    assert_eq!(
        tops(&rows),
        [
            (0, false),
            (2, false),
            (4, false),
            (7, true),
            (9, false),
            (12, true)
        ]
    );
}

#[test]
fn the_running_command_has_a_bar_and_the_alternate_screen_none() {
    let mut session = with_bars(Session::new(1000));
    session.feed(&format!("$ run\r\n{}one", start("run")));
    assert_eq!(
        view(&session, &rows_of(&session, 8)),
        ["[bar]", "$ run", "one"]
    );
    session.feed("\x1b[?1049h");
    assert!(
        rows_of(&session, 8)
            .iter()
            .all(|row| row.source == RowSource::Live)
    );
}

#[test]
fn empty_and_cancelled_lines_have_no_bar() {
    let mut session = with_bars(Session::new(1000));
    let prompt = crate::timeline::testing::prompt();
    session.feed(&format!("{prompt}$ \r\n{prompt}$ x^C"));
    session.feed(&format!(
        "\x1b]6973;{};cancel\x07\r\n",
        crate::timeline::testing::TOKEN
    ));
    session.feed(&format!("{prompt}$ "));
    assert_eq!(session.timeline.blocks().len(), 2);
    assert_eq!(view(&session, &rows_of(&session, 8)), ["$", "$ x^C", "$"]);
}

#[test]
fn no_element_shown_means_no_bar() {
    let mut session = with_bars(session(&[("a", 1)]));
    session.timeline.set_bar(BlocksConfig::default());
    assert_eq!(view(&session, &rows_of(&session, 8)), ["$ a", "a1", "$"]);
}

#[test]
fn the_start_time_alone_keeps_the_bar() {
    let mut session = with_bars(session(&[("a", 1)]));
    session.timeline.set_bar(BlocksConfig {
        show_start_time: true,
        ..BlocksConfig::default()
    });
    assert_eq!(
        view(&session, &rows_of(&session, 8)),
        ["[bar]", "$ a", "a1", "$"]
    );
}

#[test]
fn a_folded_block_keeps_its_bar() {
    let mut session = with_bars(session(&[("a", 2)]));
    let id = session.timeline.blocks()[0].id;
    session.timeline.toggle_fold(id);
    assert_eq!(
        view(&session, &rows_of(&session, 8)),
        ["[bar]", "$ a", "[s] 2", "$"]
    );
}

#[test]
fn a_capped_block_keeps_its_bar_and_its_command_above_the_output() {
    let mut session = with_bars(session(&[("a", 9)]));
    let id = session.timeline.blocks()[0].id;
    // Four rows under the cap: the bar, the command and the last two output rows.
    let rows = top_rows(&mut session, 5);
    assert_eq!(view(&session, &rows), ["[bar]", "$ a", "a8", "a9"]);
    assert_eq!(max_block_scroll(&session.timeline, &session.term, id, 5), 7);
    assert!(bar_shown(&session.timeline, &session.term, id, 5));
}

#[test]
fn a_cap_of_two_rows_drops_the_bar_rather_than_the_command() {
    let mut session = with_bars(session(&[("a", 3)]));
    let id = session.timeline.blocks()[0].id;
    let rows = top_rows(&mut session, 3);
    assert_eq!(view(&session, &rows), ["$ a", "a3"]);
    assert!(!bar_shown(&session.timeline, &session.term, id, 3));
}
