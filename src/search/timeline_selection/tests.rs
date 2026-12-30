use super::*;
use crate::config::BlocksConfig;
use crate::timeline::testing::Session;

/// Two finished blocks ("one" printing two rows, "two" printing one), then the prompt
/// `$ ` in the live grid. Columns are 20 wide.
fn two_blocks() -> Session {
    let mut session = Session::sized(20, 10, 1000);
    session.command("one", &["1a", "1b"], 0);
    session.command("two", &["2a"], 0);
    session.feed("$ ");
    session
}

fn at(source: RowSource, line: i32, column: usize, side: Side) -> End {
    End {
        source,
        point: Point::new(Line(line), Column(column)),
        side,
    }
}

fn select(session: &mut Session, from: End, to: End) -> TimelineSelection {
    let mut selection = TimelineSelection::new(
        SelectionType::Simple,
        from,
        &session.timeline,
        &session.term,
    );
    selection.update(to, &session.term);
    apply(Some(&selection), &mut session.term, &mut session.timeline);
    selection
}

fn copied(session: &Session) -> Option<String> {
    text(&session.term, &session.timeline)
}

/// A three line command typed at the prompt `> `, as the shell draws it: the lines
/// after the first one are indented by the width of the prompt (`\r\n` plus two
/// blanks, then four more blanks for the block) when `indent` is set, plain
/// otherwise. `signal` is the `prompt` signal the shell sends.
fn typed_command(signal: &str, indent: &str) -> Session {
    let mut session = Session::sized(30, 10, 1000);
    session.feed(signal);
    session.feed(&format!("> if true\r\n{indent}    echo a\r\n{indent}end"));
    session
}

/// Selects the whole command, from the cell after the prompt to the end of the
/// last line.
fn select_command(session: &mut Session, last_column: usize) {
    select(
        session,
        at(RowSource::Live, 0, 2, Side::Left),
        at(RowSource::Live, 2, last_column, Side::Right),
    );
}

#[test]
fn fish_continuation_indent_is_not_copied() {
    let mut session = typed_command(&crate::timeline::testing::prompt_indented(), "  ");
    select_command(&mut session, 4);
    // The two blanks of the prompt width go, the four of the block stay.
    assert_eq!(
        copied(&session).as_deref(),
        Some("if true\n    echo a\nend")
    );
}

#[test]
fn typed_spaces_are_kept_without_the_continuation_indent() {
    // zsh and bash: the shell indents nothing, the blanks are the user's.
    let mut session = typed_command(&crate::timeline::testing::prompt(), "  ");
    select_command(&mut session, 4);
    assert_eq!(
        copied(&session).as_deref(),
        Some("if true\n      echo a\n  end")
    );
}

#[test]
fn continuation_indent_is_only_dropped_in_the_input() {
    let mut session = typed_command(&crate::timeline::testing::prompt_indented(), "  ");
    // A selection starting before the prompt is not a selection in the input.
    select(
        &mut session,
        at(RowSource::Live, 0, 0, Side::Left),
        at(RowSource::Live, 2, 4, Side::Right),
    );
    assert_eq!(
        copied(&session).as_deref(),
        Some("> if true\n      echo a\n  end")
    );
}

/// Whole lines from the command of the first block into its output, on the frozen
/// grids too when `frozen`.
fn lines_over_two_grids(session: &mut Session, frozen: bool) {
    if frozen {
        session.timeline.freeze_view(&session.term);
    }
    let mut selection = TimelineSelection::new(
        SelectionType::Lines,
        at(RowSource::Header(ONE), 0, 2, Side::Left),
        &session.timeline,
        &session.term,
    );
    selection.update(at(RowSource::Output(ONE), 1, 0, Side::Right), &session.term);
    if frozen {
        apply_shown(Some(&selection), &mut session.timeline);
    } else {
        apply(Some(&selection), &mut session.term, &mut session.timeline);
    }
}

#[test]
fn whole_lines_over_two_grids_have_no_blank_line_between_them() {
    let mut session = two_blocks();
    lines_over_two_grids(&mut session, false);
    assert_eq!(copied(&session).as_deref(), Some("$ one\n1a\n1b"));
}

#[test]
fn whole_lines_over_two_frozen_grids_have_no_blank_line_between_them() {
    let mut session = two_blocks();
    lines_over_two_grids(&mut session, true);
    assert_eq!(
        shown_text(&session.timeline).as_deref(),
        Some("$ one\n1a\n1b")
    );
}

#[test]
fn a_blank_line_inside_the_output_is_kept() {
    let mut session = Session::sized(20, 10, 1000);
    session.command("one", &["1a", "", "1b"], 0);
    session.command("two", &["2a"], 0);
    let mut selection = TimelineSelection::new(
        SelectionType::Lines,
        at(RowSource::Output(ONE), 0, 0, Side::Left),
        &session.timeline,
        &session.term,
    );
    selection.update(at(RowSource::Header(TWO), 0, 0, Side::Right), &session.term);
    apply(Some(&selection), &mut session.term, &mut session.timeline);
    assert_eq!(copied(&session).as_deref(), Some("1a\n\n1b\n$ two"));
}

const ONE: BlockId = BlockId(0);
const TWO: BlockId = BlockId(1);

#[test]
fn selection_in_one_grid_is_one_part() {
    let mut session = two_blocks();
    let output = RowSource::Output(ONE);
    let selection = select(
        &mut session,
        at(output, 0, 1, Side::Left),
        at(output, 1, 0, Side::Right),
    );
    let parts = selection.parts(&session.timeline, &session.term);
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0].0, output);
    assert_eq!(copied(&session).as_deref(), Some("a\n1"));
}

#[test]
fn selection_over_two_grids_is_split() {
    let mut session = two_blocks();
    let selection = select(
        &mut session,
        at(RowSource::Header(ONE), 0, 2, Side::Left),
        at(RowSource::Output(ONE), 0, 1, Side::Right),
    );
    let sources: Vec<RowSource> = selection
        .parts(&session.timeline, &session.term)
        .into_iter()
        .map(|(source, _)| source)
        .collect();
    assert_eq!(sources, [RowSource::Header(ONE), RowSource::Output(ONE)]);
    assert_eq!(copied(&session).as_deref(), Some("one\n1a"));
}

#[test]
fn selection_over_three_blocks_takes_the_middle_grids_whole() {
    let mut session = two_blocks();
    let selection = select(
        &mut session,
        at(RowSource::Output(ONE), 1, 0, Side::Left),
        at(RowSource::Live, 0, 0, Side::Right),
    );
    let sources: Vec<RowSource> = selection
        .parts(&session.timeline, &session.term)
        .into_iter()
        .map(|(source, _)| source)
        .collect();
    assert_eq!(
        sources,
        [
            RowSource::Output(ONE),
            RowSource::Header(TWO),
            RowSource::Output(TWO),
            RowSource::Live,
        ]
    );
    assert_eq!(copied(&session).as_deref(), Some("1b\n$ two\n2a\n$"));
    // Every part is set on its grid, for the highlight.
    assert!(session.term.selection.is_some());
    assert!(
        session
            .timeline
            .block(TWO)
            .unwrap()
            .header
            .selection
            .is_some()
    );
    assert!(
        session
            .timeline
            .block(ONE)
            .unwrap()
            .header
            .selection
            .is_none()
    );
}

#[test]
fn upward_drag_selects_the_same_text() {
    let mut session = two_blocks();
    select(
        &mut session,
        at(RowSource::Output(TWO), 0, 1, Side::Right),
        at(RowSource::Output(ONE), 1, 0, Side::Left),
    );
    assert_eq!(copied(&session).as_deref(), Some("1b\n$ two\n2a"));
}

#[test]
fn summary_end_takes_the_whole_hidden_output() {
    let mut session = two_blocks();
    let summary = RowSource::Summary(ONE);
    // From above: down to the summary selects the output to its end.
    select(
        &mut session,
        at(RowSource::Header(ONE), 0, 2, Side::Left),
        at(summary, 0, 0, Side::Left),
    );
    assert_eq!(copied(&session).as_deref(), Some("one\n1a\n1b"));
    // From below: up to the summary selects the output from its start.
    select(
        &mut session,
        at(RowSource::Header(TWO), 0, 4, Side::Right),
        at(summary, 0, 5, Side::Right),
    );
    assert_eq!(copied(&session).as_deref(), Some("1a\n1b\n$ two"));
}

#[test]
fn block_selection_keeps_its_columns_in_every_grid() {
    let mut session = two_blocks();
    let mut selection = TimelineSelection::new(
        SelectionType::Block,
        at(RowSource::Header(ONE), 0, 1, Side::Left),
        &session.timeline,
        &session.term,
    );
    selection.update(at(RowSource::Output(ONE), 1, 3, Side::Right), &session.term);
    apply(Some(&selection), &mut session.term, &mut session.timeline);
    // Columns 1 to 3 of "$ one", "1a" and "1b".
    assert_eq!(copied(&session).as_deref(), Some(" on\na\nb"));
}

#[test]
fn apply_clears_the_grids_left_by_the_selection() {
    let mut session = two_blocks();
    select(
        &mut session,
        at(RowSource::Header(ONE), 0, 0, Side::Left),
        at(RowSource::Live, 0, 1, Side::Right),
    );
    let output = RowSource::Output(TWO);
    select(
        &mut session,
        at(output, 0, 0, Side::Left),
        at(output, 0, 1, Side::Right),
    );
    assert!(session.term.selection.is_none());
    assert!(
        session
            .timeline
            .block(ONE)
            .unwrap()
            .output
            .selection
            .is_none()
    );
    assert_eq!(copied(&session).as_deref(), Some("2a"));
    assert!(clear(&mut session.term, &mut session.timeline));
    assert_eq!(copied(&session), None);
    assert!(!clear(&mut session.term, &mut session.timeline));
}

#[test]
fn emptiness() {
    let mut session = two_blocks();
    let output = RowSource::Output(ONE);
    let click = at(output, 0, 1, Side::Left);
    let selection = TimelineSelection::new(
        SelectionType::Simple,
        click,
        &session.timeline,
        &session.term,
    );
    assert!(selection.is_empty(&session.timeline, &session.term));
    let selection = select(
        &mut session,
        click,
        at(RowSource::Header(TWO), 0, 0, Side::Left),
    );
    assert!(!selection.is_empty(&session.timeline, &session.term));
    // An end on an evicted block: nothing is selected.
    let gone = at(RowSource::Output(BlockId(42)), 0, 0, Side::Left);
    let selection = TimelineSelection::new(
        SelectionType::Simple,
        gone,
        &session.timeline,
        &session.term,
    );
    assert!(selection.parts(&session.timeline, &session.term).is_empty());
    assert!(selection.is_empty(&session.timeline, &session.term));
}

#[test]
fn live_end_follows_its_text_when_output_scrolls() {
    let mut session = Session::sized(20, 3, 1000);
    session.feed("x\r\ny\r\nz");
    let live = RowSource::Live;
    let mut selection = TimelineSelection::new(
        SelectionType::Simple,
        at(live, 1, 0, Side::Left),
        &session.timeline,
        &session.term,
    );
    selection.update(at(live, 1, 0, Side::Right), &session.term);
    // Two new rows push "y" into the history.
    session.feed("\r\nw\r\nv");
    apply(Some(&selection), &mut session.term, &mut session.timeline);
    assert_eq!(copied(&session).as_deref(), Some("y"));
}

#[test]
fn live_selection_goes_stale_when_its_grid_is_detached() {
    let mut session = two_blocks();
    let selection = select(
        &mut session,
        at(RowSource::Live, 0, 0, Side::Left),
        at(RowSource::Live, 0, 1, Side::Right),
    );
    let frozen = select(
        &mut session,
        at(RowSource::Output(ONE), 0, 0, Side::Left),
        at(RowSource::Output(ONE), 0, 1, Side::Right),
    );
    assert!(selection.covers_live(&session.timeline));
    assert!(!selection.is_stale(&session.timeline));
    session.feed(&crate::timeline::testing::start("ls"));
    assert!(selection.is_stale(&session.timeline));
    assert!(!frozen.covers_live(&session.timeline));
    assert!(!frozen.is_stale(&session.timeline));
}

#[test]
fn live_ends_only_for_a_fresh_selection_on_the_live_grid() {
    let mut session = two_blocks();
    // Dragged upward: the ends come back upper first.
    let selection = select(
        &mut session,
        at(RowSource::Live, 0, 2, Side::Left),
        at(RowSource::Live, 0, 0, Side::Right),
    );
    assert_eq!(
        selection.live_ends(&session.timeline, &session.term),
        Some((
            SelectionType::Simple,
            at(RowSource::Live, 0, 0, Side::Right),
            at(RowSource::Live, 0, 2, Side::Left),
        ))
    );

    // Reaching a frozen block: not on the live grid alone.
    let across = select(
        &mut session,
        at(RowSource::Output(ONE), 0, 0, Side::Left),
        at(RowSource::Live, 0, 1, Side::Right),
    );
    assert_eq!(across.live_ends(&session.timeline, &session.term), None);

    // The live grid detached into a block since: stale.
    session.feed(&crate::timeline::testing::start("ls"));
    assert_eq!(selection.live_ends(&session.timeline, &session.term), None);
}

/// Placeholder cell of image `image` (low 24 bits) at row 0, column `col`.
fn image_cell(image: u8, col: char) -> String {
    format!("\x1b[38;5;{image}m\u{10EEEE}\u{305}{col}\x1b[m")
}

#[test]
fn images_are_found_across_grids_once_each() {
    let mut session = Session::sized(20, 10, 1000);
    let first = image_cell(7, '\u{305}') + &image_cell(7, '\u{30d}');
    session.command("one", &[&first], 0);
    session.feed(&format!("$ {}", image_cell(9, '\u{305}')));
    select(
        &mut session,
        at(RowSource::Header(ONE), 0, 0, Side::Left),
        at(RowSource::Live, 0, 5, Side::Right),
    );
    assert_eq!(
        images(&session.term, &session.timeline),
        vec![(7, 0), (9, 0)]
    );
    let text = copied(&session).unwrap();
    assert!(!text.contains('\u{10EEEE}'), "{text:?}");
}

#[test]
fn a_selection_from_a_header_bar_copies_nothing_of_it() {
    let mut session = two_blocks();
    session.timeline.set_bar(BlocksConfig {
        show_duration: true,
        show_exit_code: true,
        show_start_time: false,
        copy_command_button: false,
        copy_output_button: false,
        menu_button: false,
        failure_dashes: false,
        failure_symbol: false,
    });
    let id = session.timeline.blocks()[1].id;
    let bar = |column| at(RowSource::Bar(id), 0, column, Side::Right);
    // From the bar down into the header: from the first cell of the command.
    select(
        &mut session,
        bar(12),
        at(RowSource::Header(id), 0, 2, Side::Right),
    );
    assert_eq!(copied(&session).as_deref(), Some("$ t"));
    // On the bar alone, a word selection holds nothing.
    let selection = TimelineSelection::new(
        SelectionType::Semantic,
        bar(0),
        &session.timeline,
        &session.term,
    );
    apply(Some(&selection), &mut session.term, &mut session.timeline);
    assert_eq!(copied(&session), None);
    // From the previous block up to the bar: its output, nothing of the next one.
    let first = session.timeline.blocks()[0].id;
    select(
        &mut session,
        at(RowSource::Output(first), 0, 0, Side::Left),
        bar(5),
    );
    assert_eq!(copied(&session).as_deref(), Some("1a\n1b"));
}

#[test]
fn an_end_on_an_explanation_row_stops_at_the_output_above_it() {
    let mut session = two_blocks();
    let explanation = RowSource::Explanation(ONE);
    select(
        &mut session,
        at(RowSource::Header(ONE), 0, 2, Side::Left),
        at(explanation, 1, 0, Side::Left),
    );
    assert_eq!(copied(&session).as_deref(), Some("one\n1a\n1b"));
    // From below: nothing of the explained block's own text.
    select(
        &mut session,
        at(RowSource::Header(TWO), 0, 4, Side::Right),
        at(explanation, 0, 5, Side::Right),
    );
    assert_eq!(copied(&session).as_deref(), Some("$ two"));
}
