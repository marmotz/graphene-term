use super::*;
use crate::search::timeline_selection::{End, TimelineSelection};
use crate::terminal::layout::{CellSize, Rect};
use crate::timeline::BlockId;
use crate::timeline::structured::copy::{Scope, Spot};
use crate::timeline::testing::{Session as TimelineSession, TOKEN, start};
use crate::timeline::view::RowSource;
use alacritty_terminal::index::{Line, Side};
use alacritty_terminal::selection::SelectionType;

#[test]
fn a_command_is_only_inserted_while_the_shell_reads_its_line() {
    let mode = TermMode::BRACKETED_PASTE;
    let mut session = TimelineSession::sized(40, 10, 1000);
    // No signal yet: a shell without the integration.
    assert!(!prompt_state(&session.timeline, mode).editing);
    session.feed(&format!("\x1b]6973;{TOKEN};prompt\x07$ "));
    let state = prompt_state(&session.timeline, mode);
    assert!(state.editing && state.bracketed);
    assert!(!prompt_state(&session.timeline, TermMode::empty()).bracketed);
    session.feed(&start("sleep 1"));
    assert!(!prompt_state(&session.timeline, mode).editing);
}

#[test]
fn a_trigger_pattern_is_the_first_line_of_the_selection_trimmed() {
    assert_eq!(first_line("  a b  \nc"), Some("a b".to_owned()));
    assert_eq!(first_line("\nc"), None);
    assert_eq!(first_line("   "), None);
    assert_eq!(first_line(""), None);
}

#[test]
fn the_block_menu_tells_the_found_format_and_whether_the_view_is_open() {
    let mut session = TimelineSession::sized(40, 10, 1000);
    session.command("cat", &["{\"a\": 1}"], 0);
    session.command("echo", &["plain"], 0);
    let queued = session.timeline.queue_detection([BlockId(0)]);
    let (format, data) =
        crate::timeline::structured::detect::detect(&queued[0].1).expect("structured");
    session.timeline.set_detection(
        BlockId(0),
        Detection::Found(format, std::sync::Arc::new(data), queued[0].1.len()),
    );
    let selection = BlockSelection::default();
    let state = |timeline: &Timeline, id| {
        let prompt = prompt_state(timeline, TermMode::BRACKETED_PASTE);
        block_menu_state(timeline, &selection, id, prompt).and_then(|state| state.structured)
    };
    assert_eq!(state(&session.timeline, BlockId(0)), Some((format, false)));
    assert_eq!(state(&session.timeline, BlockId(1)), None);
    assert!(session.timeline.toggle_structured(BlockId(0), 40));
    assert_eq!(state(&session.timeline, BlockId(0)), Some((format, true)));
    // The open view tells what a right click on it can copy, from the output text.
    let menu = session.timeline.view_menu(BlockId(0), 1, 0).expect("menu");
    assert!(matches!(menu.spot, Spot::Node { .. }));
    let job = session
        .timeline
        .view_copy(BlockId(0), Extract::Whole(Scope::All))
        .expect("job");
    assert_eq!(job.run(), Some(queued[0].1.clone()));
    assert!(session.timeline.view_menu(BlockId(1), 0, 0).is_none());
    session.timeline.toggle_fold(BlockId(0));
    assert!(session.timeline.view_menu(BlockId(0), 1, 0).is_none());
}

fn layout(width: u32, height: u32) -> GridLayout {
    let cell = CellSize {
        width: 10.0,
        height: 20.0,
    };
    GridLayout::new(Rect::from_size(width, height), cell, 8.0)
}

#[test]
fn the_context_is_read_shortly_after_output_and_not_too_often() {
    let now = Instant::now();
    assert_eq!(context_due(None, now), now + CONTEXT_DELAY);
    assert_eq!(context_due(Some(now), now), now + TITLE_REFRESH);
    let later = now + TITLE_REFRESH * 2;
    assert_eq!(context_due(Some(now), later), later + CONTEXT_DELAY);
}

#[test]
fn fallback_title_is_read_at_most_once_per_refresh_interval() {
    let now = Instant::now();
    assert!(refresh_due(None, now));
    assert!(!refresh_due(Some(now), now + TITLE_REFRESH / 2));
    assert!(refresh_due(Some(now), now + TITLE_REFRESH));
    // A clock going backwards never makes it due early.
    assert!(!refresh_due(Some(now + TITLE_REFRESH), now));
}

#[test]
fn the_shell_is_resized_only_when_the_cells_change() {
    let base = layout(800, 600);
    // A few pixels more than the cell width do not add a column.
    assert!(!cells_changed(&base, &layout(801, 605)));
    // Other cell count.
    assert!(cells_changed(&base, &layout(900, 600)));
    assert!(cells_changed(&base, &layout(800, 700)));
    // Other cell size.
    let bigger = GridLayout::new(
        Rect::from_size(800, 600),
        CellSize {
            width: 12.0,
            height: 24.0,
        },
        8.0,
    );
    assert!(cells_changed(&base, &bigger));
    // Moved, with the same size.
    let moved = GridLayout::new(
        Rect {
            x: 400.0,
            y: 30.0,
            width: 800.0,
            height: 600.0,
        },
        base.cell,
        8.0,
    );
    assert!(!cells_changed(&base, &moved));
}

#[test]
fn pane_font_size_adds_the_offset_within_the_allowed_sizes() {
    assert_eq!(pane_font_size(14.0, 0.0), 14.0);
    assert_eq!(pane_font_size(14.0, 3.0), 17.0);
    assert_eq!(pane_font_size(14.0, -2.0), 12.0);
    assert_eq!(pane_font_size(70.0, 5.0), MAX_FONT_SIZE);
    assert_eq!(pane_font_size(8.0, -5.0), MIN_FONT_SIZE);
}

#[test]
fn a_step_moves_the_offset_within_the_bounds() {
    assert_eq!(stepped_font_offset(14.0, 0.0, 1.0), 1.0);
    assert_eq!(stepped_font_offset(14.0, 1.0, -1.0), 0.0);
    assert_eq!(stepped_font_offset(14.0, 0.0, -3.0), -3.0);
    // At the largest size, a larger step changes nothing.
    assert_eq!(stepped_font_offset(70.0, 2.0, 1.0), 2.0);
    assert_eq!(stepped_font_offset(MAX_FONT_SIZE, 0.0, 1.0), 0.0);
    assert_eq!(stepped_font_offset(7.0, -1.0, -1.0), -1.0);
}

fn finished_block() -> TimelineSession {
    let mut session = TimelineSession::new(100);
    session.command("echo hello", &["hello"], 0);
    session
}

#[test]
fn block_at_accepts_finished_blocks_and_the_running_command_for_each_hit_kind() {
    let session = finished_block();
    let id = BlockId(0);
    let current_id = session.timeline.current().id;
    let rows = [ViewRow {
        source: RowSource::Header(id),
        block: Some(id),
        line: Line(0),
        hidden: 0,
        top: 0,
        gap_before: false,
    }];
    assert_eq!(
        block_for_hit(
            &Hit::Cell {
                column: 0,
                row: 0,
                side: Side::Left,
                source: RowSource::Header(id),
                line: Line(0),
                block: Some(id),
            },
            &rows,
            &session.timeline,
        ),
        Some(id)
    );
    for hit in [
        Hit::Margin { row: 0 },
        Hit::Chevron { row: 0 },
        Hit::Bookmark { row: 0 },
    ] {
        assert_eq!(block_for_hit(&hit, &rows, &session.timeline), Some(id));
    }
    for hit in [
        Hit::Gap,
        Hit::Blank,
        Hit::Cell {
            column: 0,
            row: 0,
            side: Side::Left,
            source: RowSource::Live,
            line: Line(0),
            block: Some(current_id),
        },
        Hit::Cell {
            column: 0,
            row: 0,
            side: Side::Left,
            source: RowSource::Live,
            line: Line(0),
            block: None,
        },
        Hit::Margin { row: 1 },
        Hit::Chevron { row: 1 },
    ] {
        assert_eq!(block_for_hit(&hit, &rows, &session.timeline), None);
    }
}

#[test]
fn the_menu_of_the_running_command_only_marks_it() {
    let mut session = finished_block();
    let current = session.timeline.current().id;
    let selection = BlockSelection::default();
    assert!(block_menu_state(&session.timeline, &selection, current, IDLE).is_none());
    session.feed(&format!("$ make\r\n{}", start("make")));
    let rows = [ViewRow {
        source: RowSource::Header(current),
        block: Some(current),
        line: Line(0),
        hidden: 0,
        top: 0,
        gap_before: false,
    }];
    let hit = Hit::Margin { row: 0 };
    assert_eq!(block_for_hit(&hit, &rows, &session.timeline), Some(current));
    let state = block_menu_state(&session.timeline, &selection, current, IDLE).unwrap();
    assert!(!state.finished && state.bookmarkable && !state.bookmarked);
    session.timeline.add_bookmark(current);
    let state = block_menu_state(&session.timeline, &selection, current, IDLE).unwrap();
    assert!(state.bookmarked);
}

#[test]
fn the_menu_offers_the_copies_of_a_shown_filter() {
    let mut session = TimelineSession::new(100);
    session.command("echo lines", &["one", "two"], 0);
    let selection = BlockSelection::default();
    let state = |timeline: &Timeline| {
        block_menu_state(timeline, &selection, BlockId(0), IDLE).and_then(|state| state.filter)
    };
    assert_eq!(state(&session.timeline), Some(FilterMenu::Closed));
    assert!(
        session
            .timeline
            .toggle_filter(BlockId(0), &session.term, 40)
    );
    let open = FilterMenu::Open {
        result: true,
        command: true,
    };
    assert_eq!(state(&session.timeline), Some(open));
    session.timeline.toggle_fold(BlockId(0));
    assert_eq!(state(&session.timeline), Some(FilterMenu::Closed));
}

#[test]
fn the_menu_offers_the_filter_of_a_running_command() {
    let mut session = TimelineSession::new(100);
    let current = session.timeline.current().id;
    let selection = BlockSelection::default();
    let state = |timeline: &Timeline| {
        block_menu_state(timeline, &selection, current, IDLE).and_then(|state| state.filter)
    };
    session.feed(&format!("$ tail\r\n{}", start("tail")));
    assert_eq!(state(&session.timeline), None, "nothing printed");
    session.feed("one\r\n");
    assert_eq!(state(&session.timeline), Some(FilterMenu::Closed));
    assert!(session.timeline.toggle_filter(current, &session.term, 40));
    let open = FilterMenu::Open {
        result: true,
        command: true,
    };
    assert_eq!(state(&session.timeline), Some(open));
}

#[test]
fn the_menu_names_the_clicked_block_of_a_selection() {
    let mut session = finished_block();
    session.command("echo two", &["two"], 0);
    let mut selection = BlockSelection::single(BlockId(0));
    selection.press(&session.timeline, BlockId(1), true, false);
    let state = block_menu_state(&session.timeline, &selection, BlockId(0), IDLE).unwrap();
    assert_eq!(state.target, BlockTarget::Selection);
    assert_eq!(state.clicked, BlockId(0));
    assert!(state.nameable);
}

#[test]
fn block_copy_and_fold_operations_leave_text_selection_unchanged() {
    let mut session = finished_block();
    let selection = TimelineSelection::new(
        SelectionType::Simple,
        End {
            source: RowSource::Live,
            point: Point::new(Line(0), Column(0)),
            side: Side::Left,
        },
        &session.timeline,
        &session.term,
    );
    let before = selection.clone();
    assert_eq!(
        block_text_of(&session.timeline, BlockId(0), Part::Command),
        Some("echo hello".to_owned())
    );
    assert_eq!(selection, before);
    assert!(toggle_fold_of(&mut session.timeline, BlockId(0)));
    assert!(session.timeline.is_folded(BlockId(0)));
    assert_eq!(selection, before);
}

#[test]
fn menu_targets_the_selection_only_from_one_of_its_blocks() {
    let mut session = TimelineSession::sized(40, 10, 1000);
    session.command("a", &["1"], 0);
    session.command("b", &[], 0);
    session.command("c", &["3"], 0);
    let mut selection = BlockSelection::single(BlockId(0));
    selection.press(&session.timeline, BlockId(1), false, true);
    session.timeline.toggle_fold(BlockId(0));

    let state = block_menu_state(&session.timeline, &selection, BlockId(1), IDLE).unwrap();
    assert_eq!(state.target, BlockTarget::Selection);
    // One block of the two printed something, one of the two is unfolded.
    assert!(state.command_copyable && state.output_copyable && !state.folded);

    let other = block_menu_state(&session.timeline, &selection, BlockId(2), IDLE).unwrap();
    assert_eq!(other.target, BlockTarget::One(BlockId(2)));
    assert!(block_menu_state(&session.timeline, &selection, BlockId(42), IDLE).is_none());
}

#[test]
fn the_selection_bar_counts_the_blocks_and_exports_finished_commands_only() {
    let mut session = finished_block();
    let current = session.timeline.current().id;
    assert_eq!(
        selection_bar_state(&session.timeline, &BlockSelection::default()),
        None
    );
    session.feed(&format!("$ make\r\n{}", start("make")));
    let running = BlockSelection::single(current);
    assert_eq!(
        selection_bar_state(&session.timeline, &running),
        Some((1, false))
    );
    let mut both = BlockSelection::single(BlockId(0));
    both.press(&session.timeline, current, false, true);
    assert_eq!(
        selection_bar_state(&session.timeline, &both),
        Some((2, true))
    );
    // A block gone from the timeline is not counted.
    assert_eq!(
        selection_bar_state(&session.timeline, &BlockSelection::single(BlockId(42))),
        None
    );
}

#[test]
fn folding_several_blocks_folds_all_then_unfolds_all() {
    let mut session = TimelineSession::sized(40, 10, 1000);
    session.command("a", &["1"], 0);
    session.command("b", &["2"], 0);
    let ids = [BlockId(0), BlockId(1)];
    session.timeline.toggle_fold(BlockId(0));
    session.timeline.toggle_fold_blocks(&ids);
    assert!(ids.iter().all(|id| session.timeline.is_folded(*id)));
    session.timeline.toggle_fold_blocks(&ids);
    assert!(ids.iter().all(|id| !session.timeline.is_folded(*id)));
}

fn exit_term() -> Term<alacritty_terminal::event::VoidListener> {
    use alacritty_terminal::term::test::TermSize;
    Term::new(
        term::Config::default(),
        &TermSize::new(40, 5),
        alacritty_terminal::event::VoidListener,
    )
}

fn line_text(term: &Term<alacritty_terminal::event::VoidListener>, line: i32) -> String {
    let row = &term.grid()[Line(line)];
    (0..term.columns())
        .map(|column| row[Column(column)].c)
        .collect::<String>()
        .trim_end()
        .to_owned()
}

#[test]
fn exit_message_goes_on_the_next_line_in_reverse_video_with_the_cursor_hidden() {
    use alacritty_terminal::term::cell::Flags;
    let mut term = exit_term();
    // Output left mid-line, in bold red.
    crate::terminal::pty::feed(&mut Processor::new(), &mut term, b"\x1b[1;31mtotal 0");
    write_exit(&mut term, "Done");
    assert_eq!(line_text(&term, 0), "total 0");
    assert_eq!(line_text(&term, 1), "Done");
    let cell = &term.grid()[Line(1)][Column(0)];
    assert!(cell.flags.contains(Flags::INVERSE));
    // The program's attributes are reset first.
    assert!(!cell.flags.contains(Flags::BOLD));
    assert_eq!(
        cell.fg,
        alacritty_terminal::vte::ansi::Color::Named(
            alacritty_terminal::vte::ansi::NamedColor::Foreground
        )
    );
    assert!(!term.mode().contains(TermMode::SHOW_CURSOR));
    // Attributes are reset after the message too.
    assert!(!term.grid().cursor.template.flags.contains(Flags::INVERSE));
}

#[test]
fn exit_message_stays_on_the_cursor_line_at_column_zero() {
    let mut term = exit_term();
    crate::terminal::pty::feed(&mut Processor::new(), &mut term, b"done\r\n");
    write_exit(&mut term, "Ended");
    assert_eq!(line_text(&term, 0), "done");
    assert_eq!(line_text(&term, 1), "Ended");
    assert_eq!(line_text(&term, 2), "");
}

#[test]
fn a_held_pane_shows_the_message_once_and_another_closes() {
    let mut hold = Hold::Off;
    assert_eq!(hold.program_ended(), HoldStep::Close);
    assert_eq!(hold, Hold::Off);

    let mut hold = Hold::Armed;
    // `ChildExit`, then the `Exit` that always follows.
    assert_eq!(hold.program_ended(), HoldStep::ShowExit);
    assert_eq!(hold, Hold::Waiting);
    assert_eq!(hold.program_ended(), HoldStep::Nothing);
    assert_eq!(hold, Hold::Waiting);
}

#[test]
fn the_last_directory_read_stands_for_a_shell_that_ended() {
    let last = RefCell::default();
    assert_eq!(remember_dir(&last, None), None);
    let dir = Some(PathBuf::from("/work"));
    assert_eq!(remember_dir(&last, dir.clone()), dir);
    assert_eq!(remember_dir(&last, None), dir);
    let other = Some(PathBuf::from("/tmp"));
    assert_eq!(remember_dir(&last, other.clone()), other);
}

#[test]
fn a_click_on_a_block_selects_extends_and_toggles() {
    let mut session = finished_block();
    session.command("echo two", &["two"], 0);
    session.command("echo three", &["three"], 0);
    let command = if Platform::current() == Platform::Mac {
        ModifiersState::SUPER
    } else {
        ModifiersState::CONTROL
    };
    let press = |selection: &BlockSelection, id, modifiers| {
        press_blocks(&session.timeline, selection, BlockId(id), modifiers).expect("block")
    };
    let none = BlockSelection::default();
    let (alone, text) = press(&none, 0, ModifiersState::empty());
    assert_eq!(alone, BlockSelection::single(BlockId(0)));
    assert!(text.expect("text").contains("echo hello"));
    let (range, _) = press(&alone, 2, ModifiersState::SHIFT);
    assert_eq!(range.len(), 3);
    let (toggled, _) = press(&range, 1, command);
    assert!(!toggled.contains(BlockId(1)) && toggled.len() == 2);
    let (again, _) = press(&range, 1, ModifiersState::empty());
    assert_eq!(again, BlockSelection::single(BlockId(1)));
    assert!(press_blocks(&session.timeline, &none, BlockId(99), command).is_none());
}

#[test]
fn only_the_margin_of_a_block_is_its_status_bar() {
    let session = finished_block();
    let id = BlockId(0);
    let rows = [ViewRow {
        source: RowSource::Header(id),
        block: Some(id),
        line: Line(0),
        hidden: 0,
        top: 0,
        gap_before: false,
    }];
    let at = |hit| status_bar_block(&hit, &rows, &session.timeline);
    assert_eq!(at(Hit::Margin { row: 0 }), Some(id));
    assert_eq!(at(Hit::Margin { row: 1 }), None);
    assert_eq!(at(Hit::Chevron { row: 0 }), None);
    assert_eq!(at(Hit::Gap), None);
}

#[test]
fn the_block_menu_can_extend_a_selection_which_has_an_anchor() {
    let mut session = finished_block();
    session.command("echo two", &["two"], 0);
    let timeline = &session.timeline;
    let state = |selection: &BlockSelection| {
        block_menu_state(timeline, selection, BlockId(1), IDLE).expect("block")
    };
    let none = BlockSelection::default();
    assert!(!state(&none).extendable);
    let (added, _) = changed_blocks(timeline, &none, BlockId(0), false, true).expect("block");
    assert!(state(&added).extendable);
    let (range, text) = changed_blocks(timeline, &added, BlockId(1), true, false).expect("block");
    assert_eq!(range.len(), 2);
    assert!(text.expect("text").contains("echo two"));
    assert_eq!(state(&range).target, BlockTarget::Selection);
}

#[test]
fn the_block_menu_reruns_the_last_of_its_targets() {
    let mut session = TimelineSession::sized(40, 10, 1000);
    session.command("one", &["1"], 0);
    session.command("two", &["2"], 0);
    session.feed("$ ");
    let ready = Prompt {
        editing: true,
        bracketed: true,
        runnable: true,
    };
    let mut selection = BlockSelection::default();
    selection.press(&session.timeline, BlockId(1), false, true);
    selection.press(&session.timeline, BlockId(0), false, true);
    let state = block_menu_state(&session.timeline, &selection, BlockId(0), ready).unwrap();
    assert_eq!(state.rerun_target, BlockId(1));
    assert_eq!(state.rerun_unavailable, None);
    // Outside the selection, the clicked block alone.
    let state = block_menu_state(
        &session.timeline,
        &BlockSelection::default(),
        BlockId(0),
        IDLE,
    )
    .unwrap();
    assert_eq!(state.rerun_target, BlockId(0));
    assert!(state.rerun_unavailable.is_some());
}

/// A shell which reads nothing.
const IDLE: Prompt = Prompt {
    editing: false,
    bracketed: false,
    runnable: false,
};
