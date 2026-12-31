use std::time::Instant;

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::SelectionType;

use super::*;
use crate::i18n::Lang;
use crate::renderer::frame;
use crate::search::timeline_selection::{self, End, TimelineSelection};
use crate::search::{Query, Searcher};
use crate::terminal::PaneId;
use crate::timeline::filter::command::Shell;
use crate::timeline::live_scan::INTERVAL;
use crate::timeline::structured::copy::Extract;
use crate::timeline::structured::copy::Scope;
use crate::timeline::structured::export::Target;
use crate::timeline::structured::tree::Node;
use crate::timeline::structured::{Data, Detection, Format};
use crate::timeline::testing::{Session, texts};
use crate::timeline::view::{self, RowSource};

const WIDTH: usize = 70;
const HEIGHT: usize = 12;

fn session(output: &[&str]) -> (Session, BlockId) {
    let mut session = Session::sized(WIDTH, HEIGHT, 1000);
    session.command("run", output, 0);
    let id = session.timeline.blocks()[0].id;
    (session, id)
}

fn open(output: &[&str]) -> (Session, BlockId) {
    let (mut session, id) = session(output);
    assert!(session.timeline.toggle_filter(id, &session.term, WIDTH));
    (session, id)
}

fn result(session: &Session, id: BlockId) -> Vec<String> {
    let view = session.timeline.filter_view(id).expect("open");
    view.result
        .lines
        .iter()
        .map(|line| line.text.clone())
        .collect()
}

fn type_text(session: &mut Session, id: BlockId, text: &str) {
    session
        .timeline
        .change_filter(id, WIDTH, |filter| filter.edit(|field| field.insert(text)))
        .expect("open");
}

/// The column of the control `action` on the row `line`.
fn column(session: &Session, id: BlockId, line: usize, action: Action) -> usize {
    session.timeline.filter_view(id).expect("open").controls[line]
        .iter()
        .find(|zone| zone.action == action)
        .expect("control")
        .columns
        .start
}

fn click(session: &mut Session, id: BlockId, line: usize, action: Action) {
    let column = column(session, id, line, action);
    session
        .timeline
        .change_filter(id, WIDTH, |filter| filter.click(line, column))
        .expect("open");
}

/// The source of every view row of the block, with the line it shows.
fn rows(session: &Session, lines: usize) -> Vec<(RowSource, i32)> {
    view::rows(&session.timeline, &session.term, lines)
        .iter()
        .filter(|row| row.block == Some(session.timeline.blocks()[0].id))
        .map(|row| (row.source, row.line.0))
        .collect()
}

#[test]
fn opening_shows_the_output_under_one_empty_step_with_the_keyboard() {
    let (session, id) = open(&["alpha", "beta"]);
    let filter = session.timeline.filter(id).expect("block");
    assert_eq!(filter.steps.len(), 1);
    assert_eq!(
        filter.focus,
        Some(Focus {
            step: 0,
            field: Field::Pattern
        })
    );
    assert_eq!(result(&session, id), ["alpha", "beta"]);
}

#[test]
fn typing_filters_and_the_output_stays_intact() {
    let (mut session, id) = open(&["alpha", "beta"]);
    type_text(&mut session, id, "bet");
    assert_eq!(result(&session, id), ["beta"]);
    let block = &session.timeline.blocks()[0];
    assert_eq!(texts(&block.output).len(), 2);
}

#[test]
fn closing_keeps_the_steps_for_the_next_opening() {
    let (mut session, id) = open(&["alpha", "beta"]);
    type_text(&mut session, id, "bet");
    assert!(session.timeline.toggle_filter(id, &session.term, WIDTH));
    assert!(session.timeline.filter_view(id).is_none());
    assert!(session.timeline.toggle_filter(id, &session.term, WIDTH));
    assert_eq!(result(&session, id), ["beta"]);
}

#[test]
fn only_a_finished_command_with_output_can_be_filtered() {
    let (mut session, id) = session(&[]);
    assert!(!session.timeline.filterable(id));
    assert!(!session.timeline.toggle_filter(id, &session.term, WIDTH));
}

#[test]
fn the_filter_and_the_structured_view_replace_each_other() {
    let (mut session, id) = session(&["[1, 2]", "x"]);
    session.timeline.queue_detection([id]);
    let data = std::sync::Arc::new(crate::timeline::structured::Data::Tree(
        crate::timeline::structured::tree::Node::Null,
    ));
    session.timeline.set_detection(
        id,
        Detection::Found(crate::timeline::structured::Format::Json, data, 8),
    );
    assert!(session.timeline.toggle_structured(id, WIDTH));
    assert!(session.timeline.toggle_filter(id, &session.term, WIDTH));
    assert!(session.timeline.blocks()[0].structured.view.is_none());
    assert!(session.timeline.toggle_structured(id, WIDTH));
    assert!(session.timeline.filter_view(id).is_none());
    assert!(!session.timeline.blocks()[0].filter.steps.is_empty());
}

#[test]
fn switches_change_the_result_and_add_and_remove_steps() {
    let (mut session, id) = open(&["Error", "error", "ok"]);
    type_text(&mut session, id, "error");
    assert_eq!(result(&session, id), ["Error", "error"]);
    click(&mut session, id, 0, Action::Case(0));
    assert_eq!(result(&session, id), ["error"]);
    click(&mut session, id, 0, Action::Mode(0));
    assert_eq!(result(&session, id), ["Error", "ok"]);

    click(&mut session, id, 1, Action::AddText);
    type_text(&mut session, id, "ok");
    assert_eq!(result(&session, id), ["ok"]);
    click(&mut session, id, 0, Action::Remove(0));
    let filter = session.timeline.filter(id).expect("block");
    assert_eq!(filter.steps.len(), 1);
    assert_eq!(filter.focus.map(|focus| focus.step), Some(0));
    assert_eq!(result(&session, id), ["ok"]);
    click(&mut session, id, 0, Action::Remove(0));
    assert_eq!(session.timeline.filter(id).expect("block").focus, None);
    assert_eq!(result(&session, id).len(), 3);
}

#[test]
fn a_click_places_the_caret_and_tab_goes_through_the_fields() {
    let (mut session, id) = open(&["a1", "a2"]);
    type_text(&mut session, id, "a2");
    let pattern = Focus {
        step: 0,
        field: Field::Pattern,
    };
    let start = column(&session, id, 0, Action::Field(pattern));
    session
        .timeline
        .change_filter(id, WIDTH, |filter| filter.click(0, start + 1))
        .expect("open");
    type_text(&mut session, id, "x");
    let filter = session.timeline.filter(id).expect("block");
    assert_eq!(filter.focused().map(LineEdit::text), Some("ax2"));

    let next = |session: &mut Session, back| {
        session
            .timeline
            .change_filter(id, WIDTH, |filter| {
                filter.next_field(back);
                filter.focus
            })
            .flatten()
            .map(|focus| focus.field)
    };
    assert_eq!(next(&mut session, false), Some(Field::Before));
    // A number is typed over, and takes digits only.
    type_text(&mut session, id, "3");
    type_text(&mut session, id, "z");
    let filter = session.timeline.filter(id).expect("block");
    assert_eq!(filter.focused().map(LineEdit::text), Some("3"));
    assert_eq!(next(&mut session, false), Some(Field::After));
    assert_eq!(next(&mut session, false), Some(Field::Pattern));
    assert_eq!(next(&mut session, true), Some(Field::After));
}

#[test]
fn the_controls_stay_above_the_rows_of_a_tall_result_which_scrolls() {
    let lines: Vec<String> = (1..=30).map(|n| format!("row {n}")).collect();
    let (mut session, id) = open(&lines.iter().map(String::as_str).collect::<Vec<_>>());
    let controls = [(RowSource::Filtered(id), 0), (RowSource::Filtered(id), 1)];
    view::reveal(&mut session.timeline, &session.term, HEIGHT, id);

    let shown = rows(&session, HEIGHT);
    assert_eq!(&shown[1..3], controls);
    // Opened on its top.
    assert_eq!(shown[3], (RowSource::Filtered(id), 2));

    view::scroll_block(&mut session.timeline, &session.term, id, HEIGHT, -5);
    let shown = rows(&session, HEIGHT);
    assert_eq!(&shown[1..3], controls);
    assert_eq!(shown[3], (RowSource::Filtered(id), 7));

    let spans = view::block_spans(&session.timeline, &session.term, id);
    assert_eq!((spans[1].first.0, spans[1].rows), (0, 2));
    assert_eq!((spans[2].first.0, spans[2].rows), (2, 30));
}

#[test]
fn an_empty_result_shows_the_controls_alone_and_a_fold_hides_them() {
    let (mut session, id) = open(&["a", "b"]);
    type_text(&mut session, id, "zzz");
    assert_eq!(
        rows(&session, HEIGHT)[1..],
        [(RowSource::Filtered(id), 0), (RowSource::Filtered(id), 1)]
    );
    session.timeline.toggle_fold(id);
    assert_eq!(rows(&session, HEIGHT)[1..], [(RowSource::Summary(id), 0)]);
    assert!(session.timeline.shown_filter(id).is_none());
}

#[test]
fn search_finds_the_result_shown_and_not_the_controls() {
    let (mut session, id) = open(&["keep me", "drop me"]);
    type_text(&mut session, id, "keep");
    let mut searcher = Searcher::new();
    let mut find = |session: &Session, text: &str| {
        let query = Query {
            text: text.to_owned(),
            ..Query::default()
        };
        searcher.set_query(query).expect("regex");
        searcher.search(&session.timeline, &session.term).list
    };
    let found = find(&session, "me");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].source, RowSource::Filtered(id));
    assert_eq!(found[0].range.start().line, Line(2));
    assert!(find(&session, "before").is_empty());
}

#[test]
fn a_selection_over_a_filtered_block_takes_its_result_only() {
    let (mut session, id) = open(&["keep me", "drop me"]);
    type_text(&mut session, id, "keep");
    let end = |line, column| End {
        source: RowSource::Filtered(id),
        point: Point::new(Line(line), Column(column)),
        side: Side::Left,
    };
    // Dragged from the controls to the last cell.
    let mut selection = TimelineSelection::new(
        SelectionType::Simple,
        end(0, 0),
        &session.timeline,
        &session.term,
    );
    selection.update(
        End {
            side: Side::Right,
            ..end(2, WIDTH - 1)
        },
        &session.term,
    );
    timeline_selection::apply(Some(&selection), &mut session.term, &mut session.timeline);
    let grid = &session.timeline.filter_view(id).expect("open").grid;
    assert_eq!(grid.selection_to_string().as_deref(), Some("keep me"));
}

#[test]
fn a_new_width_draws_the_filter_again() {
    let (mut session, id) = open(&["abc"]);
    assert!(session.timeline.reflow(id, 40));
    let view = session.timeline.filter_view(id).expect("open");
    assert_eq!(view.grid.columns(), 40);
    assert!(!session.timeline.reflow(id, 40));
    session.timeline.set_filter_lang(Lang::Fr);
    assert!(session.timeline.reflow(id, 40));
}

#[test]
fn a_click_on_a_switch_or_a_removal_keeps_the_keyboard_in_the_filter() {
    let (mut session, id) = open(&["a"]);
    let focus = |session: &mut Session, action| {
        session
            .timeline
            .change_filter(id, WIDTH, |filter| {
                // As a press does, which first takes the keyboard from every field.
                filter.focus = None;
                filter.focus_after(action);
                filter.focus.map(|focus| focus.step)
            })
            .expect("open")
    };
    assert_eq!(focus(&mut session, Action::Case(0)), Some(0));
    assert_eq!(focus(&mut session, Action::Remove(3)), Some(0));
    assert_eq!(focus(&mut session, Action::AddText), None);
}

#[test]
fn an_open_filter_copies_the_lines_shown() {
    let (mut session, id) = open(&["one", "two", "three"]);
    assert_eq!(
        session
            .timeline
            .filter_copy(id, FilterCopy::Result, Shell::Posix)
            .as_deref(),
        Some("one\ntwo\nthree")
    );
    type_text(&mut session, id, "t");
    assert_eq!(
        session
            .timeline
            .filter_copy(id, FilterCopy::Result, Shell::Posix)
            .as_deref(),
        Some("two\nthree")
    );
    type_text(&mut session, id, "zzz");
    assert_eq!(
        session
            .timeline
            .filter_copy(id, FilterCopy::Result, Shell::Posix),
        None
    );
}

#[test]
fn an_open_filter_copies_the_equivalent_command() {
    let (mut session, id) = open(&["one", "two"]);
    type_text(&mut session, id, "o w");
    let copy =
        |session: &Session, shell| session.timeline.filter_copy(id, FilterCopy::Command, shell);
    assert_eq!(
        copy(&session, Shell::Posix).as_deref(),
        Some("run 2>&1 | grep -F -i 'o w'")
    );
    assert_eq!(
        copy(&session, Shell::Fish).as_deref(),
        Some("run 2>&1 | grep -F -i 'o w'")
    );
}

#[test]
fn a_closed_filter_copies_nothing() {
    let (session, id) = session(&["one", "two"]);
    for what in [FilterCopy::Result, FilterCopy::Command] {
        assert_eq!(
            session.timeline.filter_copy(id, what, Shell::Posix),
            None,
            "{what:?}"
        );
    }
}

/// A command still running that printed `output`.
fn running(output: &str) -> (Session, BlockId) {
    let mut session = Session::sized(WIDTH, HEIGHT, 1000);
    session.feed(&format!(
        "$ tail\r\n{}{output}",
        crate::timeline::testing::start("tail")
    ));
    let id = session.timeline.current().id;
    (session, id)
}

fn opened(output: &str) -> (Session, BlockId) {
    let (mut session, id) = running(output);
    assert!(session.timeline.toggle_filter(id, &session.term, WIDTH));
    (session, id)
}

/// The requests due at `now`.
fn requests(session: &mut Session, now: Instant) -> Vec<Request> {
    session
        .timeline
        .queue_filters(PaneId(1), &session.term, now)
}

/// What the `filter` thread answers to `request`.
fn answer(request: &Request) -> Answer {
    Answer {
        generation: request.generation,
        result: if request.running {
            apply::apply_running(&request.lines, &request.steps)
        } else {
            apply::apply(&request.lines, &request.steps)
        },
    }
}

/// Runs the requests due at `now` as the thread does. Returns whether the lines shown
/// changed.
fn filtered(session: &mut Session, now: Instant) -> bool {
    let mut changed = false;
    for request in requests(session, now) {
        changed |= session
            .timeline
            .set_filtered(request.block, answer(&request), WIDTH);
    }
    changed
}

fn numbered(range: std::ops::Range<usize>) -> String {
    range.map(|line| format!("line {line}\r\n")).collect()
}

#[test]
fn a_running_command_is_filtered_over_its_complete_lines_only() {
    let (session, id) = opened("alpha\r\nbeta\r\ngam");
    assert_eq!(result(&session, id), ["alpha", "beta"]);
    assert_eq!(session.timeline.current().scroll, 0, "follows the output");
    let shown: Vec<RowSource> = view::rows(&session.timeline, &session.term, HEIGHT)
        .iter()
        .filter(|row| row.block == Some(id))
        .map(|row| row.source)
        .collect();
    assert!(shown.contains(&RowSource::Filtered(id)));
    assert!(!shown.contains(&RowSource::Live));
}

#[test]
fn a_wrapped_line_still_being_written_is_left_out() {
    let (session, id) = opened(&format!("done\r\n{}", "x".repeat(WIDTH + 5)));
    assert_eq!(result(&session, id), ["done"]);
}

#[test]
fn only_a_running_command_with_a_complete_line_can_be_filtered() {
    let mut session = Session::sized(WIDTH, HEIGHT, 1000);
    let id = session.timeline.current().id;
    session.feed("$ tail");
    assert!(!session.timeline.filterable(id), "at the prompt");
    let (mut session, id) = running("part");
    assert!(!session.timeline.filterable(id), "no complete line");
    assert!(!session.timeline.toggle_filter(id, &session.term, WIDTH));
    session.feed("ial\r\n");
    assert!(session.timeline.filterable(id));
}

#[test]
fn new_lines_are_filtered_at_most_every_interval_one_request_at_a_time() {
    let start = Instant::now();
    let (mut session, id) = opened("error 1\r\n");
    type_text(&mut session, id, "error");
    let request = requests(&mut session, start).pop().expect("steps changed");
    session.feed("ok\r\nerror 2\r\n");
    assert!(
        requests(&mut session, start + INTERVAL).is_empty(),
        "in flight"
    );
    assert!(!session.timeline.set_filtered(id, answer(&request), WIDTH));
    assert!(requests(&mut session, start).is_empty(), "too soon");
    assert_eq!(session.timeline.filter_due(), Some(start + INTERVAL));
    assert!(filtered(&mut session, start + INTERVAL));
    assert_eq!(result(&session, id), ["error 1", "error 2"]);
    assert_eq!(session.timeline.filter_due(), None);
    // Nothing new: nothing sent.
    assert!(requests(&mut session, start + 2 * INTERVAL).is_empty());
}

#[test]
fn a_change_of_the_steps_is_applied_by_the_thread_and_outdates_its_answers() {
    let start = Instant::now();
    let (mut session, id) = opened("alpha\r\nbeta\r\n");
    type_text(&mut session, id, "a");
    assert_eq!(
        result(&session, id),
        ["alpha", "beta"],
        "kept until answered"
    );
    let outdated = requests(&mut session, start).pop().expect("sent");
    type_text(&mut session, id, "l");
    assert!(!session.timeline.set_filtered(id, answer(&outdated), WIDTH));
    assert_eq!(result(&session, id), ["alpha", "beta"]);
    // Sent at once, without waiting for the interval.
    assert!(filtered(&mut session, start));
    assert_eq!(result(&session, id), ["alpha"]);
    // Moving the caret or the keyboard sends nothing.
    session
        .timeline
        .change_filter(id, WIDTH, |filter| filter.next_field(false));
    assert!(requests(&mut session, start + INTERVAL).is_empty());
}

#[test]
fn an_answer_for_a_filter_closed_since_is_ignored() {
    let (mut session, id) = opened("alpha\r\nbeta\r\n");
    type_text(&mut session, id, "bet");
    let request = requests(&mut session, Instant::now()).pop().expect("sent");
    assert!(session.timeline.toggle_filter(id, &session.term, WIDTH));
    assert!(!session.timeline.set_filtered(id, answer(&request), WIDTH));
    assert!(session.timeline.toggle_filter(id, &session.term, WIDTH));
    assert_eq!(result(&session, id), ["beta"], "the steps stayed");
    let stale = Answer {
        generation: request.generation,
        result: FilterResult::default(),
    };
    assert!(!session.timeline.set_filtered(id, stale, WIDTH));
    assert_eq!(result(&session, id), ["beta"]);
}

#[test]
fn a_block_at_its_bottom_follows_the_output_and_a_scrolled_one_stays() {
    let start = Instant::now();
    let (mut session, id) = opened(&numbered(0..40));
    session.feed(&numbered(40..42));
    assert!(filtered(&mut session, start));
    assert_eq!(session.timeline.current().scroll, 0);
    session.timeline.current_mut().scroll = 5;
    session.feed(&numbered(42..45));
    assert!(filtered(&mut session, start + INTERVAL));
    assert_eq!(session.timeline.current().scroll, 8);
    // A change of the steps goes back to the end.
    type_text(&mut session, id, "line");
    type_text(&mut session, id, " 1");
    assert!(filtered(&mut session, start + 2 * INTERVAL));
    assert_eq!(session.timeline.current().scroll, 0);
}

#[test]
fn the_alternate_screen_suspends_the_filter_of_a_running_command() {
    let (mut session, id) = opened("alpha\r\n");
    session.feed("\x1b[?1049hfull screen\r\n");
    assert!(!session.timeline.filterable(id));
    assert!(session.timeline.shown_filter(id).is_none());
    assert!(requests(&mut session, Instant::now()).is_empty());
    session.feed("\x1b[?1049l");
    assert!(session.timeline.shown_filter(id).is_some());
}

#[test]
fn the_filter_goes_on_over_the_whole_output_once_the_command_ends() {
    let start = Instant::now();
    let (mut session, id) = opened("alpha\r\n");
    type_text(&mut session, id, "a");
    assert!(filtered(&mut session, start) || result(&session, id) == ["alpha"]);
    session.feed("beta\r\nlast a");
    session.feed(&crate::timeline::testing::end(0));
    assert!(session.timeline.filter_view(id).is_some());
    assert!(session.timeline.current().filter.view.is_none());
    // Sent again at once, the last line included.
    assert!(filtered(&mut session, start));
    assert_eq!(result(&session, id), ["alpha", "beta", "last a"]);
    assert!(requests(&mut session, start + INTERVAL).is_empty());
    // A finished block applies its steps at once.
    type_text(&mut session, id, "l");
    assert_eq!(result(&session, id), ["alpha"]);
}

#[test]
fn a_running_command_copies_its_result_and_the_equivalent_command() {
    let start = Instant::now();
    let (mut session, id) = opened("alpha\r\nbeta\r\n");
    type_text(&mut session, id, "bet");
    assert!(filtered(&mut session, start));
    let copy = |what| session.timeline.filter_copy(id, what, Shell::Posix);
    assert_eq!(copy(FilterCopy::Result).as_deref(), Some("beta"));
    assert_eq!(
        copy(FilterCopy::Command).as_deref(),
        Some("tail 2>&1 | grep -F -i bet")
    );
}

#[test]
fn search_reads_the_filtered_lines_of_a_running_command() {
    let start = Instant::now();
    let (mut session, id) = opened("alpha\r\nbeta\r\n");
    type_text(&mut session, id, "bet");
    assert!(filtered(&mut session, start));
    let mut searcher = Searcher::default();
    let mut search = |text: &str| {
        searcher
            .set_query(Query {
                text: text.to_owned(),
                ..Query::default()
            })
            .expect("valid");
        searcher.search(&session.timeline, &session.term).list
    };
    assert!(search("alpha").is_empty());
    let found = search("beta");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].source, RowSource::Filtered(id));
}

#[test]
fn a_frozen_view_keeps_the_filtered_lines_it_showed() {
    let start = Instant::now();
    let (mut session, id) = opened("alpha\r\n");
    session.timeline.freeze_view(&session.term);
    let rows = |session: &Session| {
        view::frozen_term(&session.timeline, RowSource::Filtered(id))
            .expect("shown")
            .screen_lines()
    };
    let before = rows(&session);
    session.feed("beta\r\n");
    assert!(filtered(&mut session, start));
    assert_eq!(rows(&session), before);
    session.timeline.unfreeze_view();
    assert_eq!(rows(&session), before + 1);
}

#[test]
fn a_running_block_shows_its_filter_or_its_structured_view_and_reflows() {
    let (mut session, id) = opened("a,b\r\n1,2\r\n");
    let data = std::sync::Arc::new(crate::timeline::structured::Data::Tree(
        crate::timeline::structured::tree::Node::Null,
    ));
    let found = Detection::Found(crate::timeline::structured::Format::Json, data, 8);
    session.timeline.current_mut().structured.detection = found;
    assert!(session.timeline.toggle_structured(id, WIDTH));
    assert!(session.timeline.filter_view(id).is_none());
    assert!(session.timeline.toggle_filter(id, &session.term, WIDTH));
    assert!(session.timeline.current().structured.view.is_none());
    assert!(session.timeline.reflow(id, WIDTH - 10));
    let view = session.timeline.filter_view(id).expect("open");
    assert_eq!(view.grid.columns(), WIDTH - 10);
}

/// [`filtered`], telling whether there was a request.
fn served(session: &mut Session, now: Instant) -> bool {
    let requests = requests(session, now);
    let any = !requests.is_empty();
    for request in requests {
        session
            .timeline
            .set_filtered(request.block, answer(&request), WIDTH);
    }
    any
}

/// The block with its format found, its filter open with one jq step running `program`.
fn open_jq(output: &[&str], program: &str) -> (Session, BlockId) {
    let (mut session, id) = session(output);
    detect(&mut session, id);
    assert!(session.timeline.toggle_filter(id, &session.term, WIDTH));
    session
        .timeline
        .change_filter(id, WIDTH, |filter| {
            filter.remove(0);
            filter.add_jq();
        })
        .expect("open");
    type_text(&mut session, id, program);
    (session, id)
}

fn detect(session: &mut Session, id: BlockId) {
    for (block, text) in session.timeline.queue_detection([id]) {
        let detection = match crate::timeline::structured::detect::detect(&text) {
            Some((format, data)) => Detection::Found(format, std::sync::Arc::new(data), text.len()),
            None => Detection::None,
        };
        session.timeline.set_detection(block, detection);
    }
}

fn offers_jq(session: &Session, id: BlockId) -> bool {
    session
        .timeline
        .filter_view(id)
        .expect("open")
        .controls
        .iter()
        .flatten()
        .any(|zone| zone.action == Action::AddJq)
}

#[test]
fn jq_is_offered_once_the_output_is_found_to_be_json() {
    let (mut session, id) = open(&["{\"a\":1}"]);
    assert!(!offers_jq(&session, id));
    detect(&mut session, id);
    assert!(offers_jq(&session, id));
    let (mut session, id) = open(&["plain", "text"]);
    detect(&mut session, id);
    assert!(!offers_jq(&session, id));
}

#[test]
fn a_chain_with_a_jq_step_is_left_to_the_thread() {
    let (mut session, id) = open_jq(&["{\"items\":[1,2]}"], ".items");
    // The result held stays until the answer.
    assert_eq!(result(&session, id), ["{\"items\":[1,2]}"]);
    assert!(served(&mut session, Instant::now()));
    assert_eq!(result(&session, id), ["[", "  1,", "  2", "]"]);
    assert!(!served(&mut session, Instant::now() + INTERVAL));

    // Without its jq step, the filter applies at once, and the answer of an earlier
    // program is dropped.
    type_text(&mut session, id, " | length");
    let requests = requests(&mut session, Instant::now() + INTERVAL * 2);
    session
        .timeline
        .change_filter(id, WIDTH, |filter| filter.remove(0))
        .expect("open");
    assert_eq!(result(&session, id), ["{\"items\":[1,2]}"]);
    for request in requests {
        assert!(!session.timeline.set_filtered(id, answer(&request), WIDTH));
    }
    assert_eq!(result(&session, id), ["{\"items\":[1,2]}"]);
}

#[test]
fn opening_again_with_a_jq_step_does_not_run_it_on_the_ui_thread() {
    let (mut session, id) = open_jq(&["{\"a\":1}"], ".a");
    assert!(served(&mut session, Instant::now()));
    assert!(session.timeline.toggle_filter(id, &session.term, WIDTH));
    assert!(session.timeline.toggle_filter(id, &session.term, WIDTH));
    assert_eq!(result(&session, id), ["{\"a\":1}"]);
    assert!(served(&mut session, Instant::now()));
    assert_eq!(result(&session, id), ["1"]);
}

#[test]
fn tab_goes_from_a_jq_program_to_the_fields_of_the_other_steps() {
    let (mut session, id) = open_jq(&["{\"a\":1}"], ".a");
    let fields: Vec<Option<Field>> = (0..5)
        .map(|_| {
            session
                .timeline
                .change_filter(id, WIDTH, |filter| {
                    if filter.steps.len() == 1 {
                        filter.add_text();
                    }
                    filter.next_field(false);
                    filter.focus.map(|focus| focus.field)
                })
                .flatten()
        })
        .collect();
    assert_eq!(
        fields,
        [
            Some(Field::Before),
            Some(Field::After),
            Some(Field::Program),
            Some(Field::Pattern),
            Some(Field::Before),
        ]
    );
}

#[test]
fn the_json_label_shows_the_result_and_goes_back_to_the_filter() {
    let (mut session, id) = open_jq(&["{\"items\":[{\"a\":1}],\"n\":2}"], ".items");
    assert!(served(&mut session, Instant::now()));
    let shown = result(&session, id);

    assert!(session.timeline.toggle_structured(id, WIDTH));
    let view = session.timeline.shown_view(id).expect("view");
    assert_eq!(view.result_text(), Some(shown.join("\n").as_str()));
    assert!(matches!(&**view.data(), Data::Tree(Node::Array(items)) if items.len() == 1));
    assert!(session.timeline.filter_view(id).is_none());
    // A reflow and a new detection leave the data of the result.
    assert!(session.timeline.reflow(id, WIDTH - 10));
    let data = std::sync::Arc::new(Data::Tree(Node::Null));
    session
        .timeline
        .set_detection(id, Detection::Found(Format::Toml, data, 1));
    let view = session.timeline.shown_view(id).expect("view");
    assert!(matches!(&**view.data(), Data::Tree(Node::Array(_))));

    assert!(session.timeline.toggle_structured(id, WIDTH));
    assert!(
        session
            .timeline
            .structured(id)
            .expect("block")
            .view
            .is_none()
    );
    assert_eq!(result(&session, id), shown);
}

#[test]
fn several_results_show_as_an_array_and_a_scalar_shows_the_output() {
    let (mut session, id) = open_jq(&["{\"a\":[[1],[2]]}"], ".a[]");
    assert!(served(&mut session, Instant::now()));
    assert!(session.timeline.toggle_structured(id, WIDTH));
    let view = session.timeline.shown_view(id).expect("view");
    assert_eq!(view.format, Format::JsonLines);
    // Opening the filter from there closes the view.
    assert!(session.timeline.toggle_filter(id, &session.term, WIDTH));
    assert!(session.timeline.shown_view(id).is_none());
    assert!(session.timeline.filter_view(id).is_some());

    let (mut session, id) = open_jq(&["{\"a\":1}"], ".a");
    assert!(served(&mut session, Instant::now()));
    assert!(session.timeline.toggle_structured(id, WIDTH));
    let view = session.timeline.shown_view(id).expect("view");
    assert_eq!(view.result_text(), None);
}

#[test]
fn a_running_command_waits_for_the_end_of_its_json() {
    let start = Instant::now();
    let (mut session, id) = opened("{\"a\":1}\r\n");
    session
        .timeline
        .change_filter(id, WIDTH, |filter| {
            filter.remove(0);
            filter.add_jq();
        })
        .expect("open");
    type_text(&mut session, id, ".a");
    assert!(served(&mut session, start));
    assert_eq!(result(&session, id), ["1"]);

    session.feed("{\"a\":\r\n");
    assert!(served(&mut session, start + INTERVAL));
    let view = session.timeline.filter_view(id).expect("open");
    assert!(view.result.waiting());
    assert_eq!(result(&session, id), ["1"]);

    session.feed("2}\r\n");
    assert!(served(&mut session, start + INTERVAL * 2));
    assert_eq!(result(&session, id), ["1", "2"]);
}

#[test]
fn a_single_line_of_json_takes_the_filter_label() {
    let label = |output: &str| {
        let (mut session, id) = session(&[output]);
        detect(&mut session, id);
        let view = view::rows(&session.timeline, &session.term, HEIGHT);
        let row = view
            .iter()
            .position(|row| row.source == RowSource::Header(id))
            .expect("header");
        (0..WIDTH).any(|column| {
            let found = frame::badge_under(
                &session.term,
                &session.timeline,
                &view,
                row,
                column,
                Lang::EnUs,
                false,
            );
            matches!(found, Some((_, frame::Label::Filter { .. })))
        })
    };
    assert!(label("{\"a\":1}"));
    assert!(!label("one line"));
}

#[test]
fn a_view_of_a_result_copies_from_the_text_of_the_result() {
    let (mut session, id) = open_jq(&["{\"a\":{\"b\":1}}"], ".a");
    assert!(served(&mut session, Instant::now()));
    assert!(session.timeline.toggle_structured(id, WIDTH));
    let job = session
        .timeline
        .view_copy(id, Extract::Export(Target::Json, Scope::Shown))
        .expect("view");
    assert_eq!(job.text, "{\n  \"b\": 1\n}");
}
