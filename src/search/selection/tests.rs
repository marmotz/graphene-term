use super::*;
use crate::input::platform::Platform;

#[test]
fn ctrl_press_off_a_link_is_the_broadcast_click() {
    let ctrl = ModifiersState::CONTROL;
    let linux = Platform::Linux;
    assert!(is_broadcast_press(ctrl, false, linux));
    // On a link, the link wins.
    assert!(!is_broadcast_press(ctrl, true, linux));
    assert!(!is_broadcast_press(ModifiersState::empty(), false, linux));
    assert!(!is_broadcast_press(ModifiersState::SHIFT, false, linux));
}

#[test]
fn on_mac_cmd_press_off_a_link_is_the_broadcast_click() {
    let cmd = ModifiersState::SUPER;
    assert!(is_broadcast_press(cmd, false, Platform::Mac));
    assert!(!is_broadcast_press(cmd, true, Platform::Mac));
    assert!(!is_broadcast_press(
        ModifiersState::CONTROL,
        false,
        Platform::Mac
    ));
}

#[test]
fn a_broadcast_click_turns_into_a_selection_only_off_captured_areas() {
    assert_eq!(broadcast_move(false, false), BroadcastMove::Pending);
    assert_eq!(broadcast_move(false, true), BroadcastMove::Pending);
    assert_eq!(broadcast_move(true, false), BroadcastMove::Select);
    assert_eq!(broadcast_move(true, true), BroadcastMove::Ignore);
}

#[test]
fn a_broadcast_click_toggles_on_release_without_a_drag() {
    assert!(broadcast_release_toggles(false));
    assert!(!broadcast_release_toggles(true));
}
use crate::config::SEMANTIC_ESCAPE_CHARS;
use alacritty_terminal::event::VoidListener;
use alacritty_terminal::index::{Column, Line, Side};
use alacritty_terminal::selection::Selection;
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::term::{Config, Term};
use alacritty_terminal::vte::ansi::Processor;

/// Left press on `point` in one grid: with `Shift` held, extends the existing
/// selection; otherwise starts a new one whose kind depends on the click count. A
/// single click starts an empty selection, which renders nothing.
fn start_selection<T>(
    term: &mut Term<T>,
    point: Point,
    side: Side,
    clicks: u8,
    mods: ModifiersState,
) {
    match term.selection.as_mut() {
        Some(selection) if mods.shift_key() => selection.update(point, side),
        _ => {
            term.selection = Some(Selection::new(
                selection_type(clicks, mods, Platform::Linux),
                point,
                side,
            ))
        }
    }
}

/// Left release in one grid: an empty selection (click without drag) is cleared and
/// `None` returned; otherwise returns the cleaned selected text.
fn finish_selection<T>(term: &mut Term<T>) -> Option<String> {
    if term.selection.as_ref().is_none_or(Selection::is_empty) {
        term.selection = None;
        return None;
    }
    selected_text(term)
}

fn point(line: i32, column: usize) -> Point {
    Point::new(Line(line), Column(column))
}

#[test]
fn auto_scroll_is_idle_inside_the_grid() {
    assert_eq!(auto_scroll_delta(0, TermMode::empty()), 0);
}

#[test]
fn auto_scroll_goes_up_into_history_above_the_grid() {
    assert_eq!(auto_scroll_delta(-1, TermMode::empty()), 1);
    assert_eq!(auto_scroll_delta(-3, TermMode::empty()), 3);
}

#[test]
fn auto_scroll_goes_down_below_the_grid() {
    assert_eq!(auto_scroll_delta(1, TermMode::empty()), -1);
    assert_eq!(auto_scroll_delta(4, TermMode::empty()), -4);
}

#[test]
fn auto_scroll_is_capped() {
    assert_eq!(
        auto_scroll_delta(-50, TermMode::empty()),
        AUTO_SCROLL_MAX_LINES
    );
    assert_eq!(
        auto_scroll_delta(50, TermMode::empty()),
        -AUTO_SCROLL_MAX_LINES
    );
}

#[test]
fn auto_scroll_is_disabled_on_alternate_screen() {
    assert_eq!(auto_scroll_delta(-3, TermMode::ALT_SCREEN), 0);
    assert_eq!(auto_scroll_delta(3, TermMode::ALT_SCREEN), 0);
}

#[test]
fn counts_consecutive_clicks_on_same_cell() {
    let mut tracker = ClickTracker::default();
    let t0 = Instant::now();
    assert_eq!(tracker.click(point(0, 0), t0), 1);
    assert_eq!(
        tracker.click(point(0, 0), t0 + Duration::from_millis(200)),
        2
    );
    assert_eq!(
        tracker.click(point(0, 0), t0 + Duration::from_millis(400)),
        3
    );
    assert_eq!(tracker.count(), 3);
}

#[test]
fn fourth_click_starts_over() {
    let mut tracker = ClickTracker::default();
    let t0 = Instant::now();
    for _ in 0..3 {
        tracker.click(point(0, 0), t0);
    }
    assert_eq!(tracker.click(point(0, 0), t0), 1);
    assert_eq!(tracker.click(point(0, 0), t0), 2);
}

#[test]
fn slow_click_starts_over() {
    let mut tracker = ClickTracker::default();
    let t0 = Instant::now();
    tracker.click(point(0, 0), t0);
    assert_eq!(
        tracker.click(point(0, 0), t0 + Duration::from_millis(401)),
        1
    );
}

#[test]
fn click_on_other_cell_starts_over() {
    let mut tracker = ClickTracker::default();
    let t0 = Instant::now();
    tracker.click(point(0, 0), t0);
    assert_eq!(tracker.click(point(0, 1), t0), 1);
    assert_eq!(tracker.click(point(1, 1), t0), 1);
}

#[test]
fn counts_clicks_on_any_spot_kind() {
    let mut tracker: ClickTracker<u64> = ClickTracker::default();
    let t0 = Instant::now();
    assert_eq!(tracker.count(), 0);
    assert_eq!(tracker.click(7, t0), 1);
    assert_eq!(tracker.click(7, t0 + Duration::from_millis(300)), 2);
    assert_eq!(tracker.click(8, t0 + Duration::from_millis(350)), 1);
}

#[test]
fn selection_type_per_click_count() {
    let none = ModifiersState::empty();
    for (platform, block) in [
        (Platform::Linux, ModifiersState::CONTROL),
        (Platform::Mac, ModifiersState::ALT),
    ] {
        let kind = |clicks, mods| selection_type(clicks, mods, platform);
        assert_eq!(kind(1, none), SelectionType::Simple);
        assert_eq!(kind(1, block), SelectionType::Block);
        assert_eq!(kind(2, none), SelectionType::Semantic);
        assert_eq!(kind(2, block), SelectionType::Semantic);
        assert_eq!(kind(3, none), SelectionType::Lines);
    }
}

#[test]
fn on_mac_ctrl_and_cmd_do_not_select_a_rectangle() {
    for mods in [ModifiersState::CONTROL, ModifiersState::SUPER] {
        assert_eq!(
            selection_type(1, mods, Platform::Mac),
            SelectionType::Simple
        );
    }
}

#[test]
fn an_option_click_on_mac_does_not_place_the_cursor() {
    assert!(!click_places_cursor(SelectionType::Block, Platform::Mac));
    assert!(click_places_cursor(SelectionType::Simple, Platform::Mac));
    assert!(click_places_cursor(SelectionType::Block, Platform::Linux));
}

#[test]
fn removes_trailing_spaces() {
    assert_eq!(clean_copied_text("foo   \nbar\t \n"), "foo\nbar");
}

#[test]
fn removes_every_trailing_newline() {
    assert_eq!(clean_copied_text("ls -la\n\n\n"), "ls -la");
    assert_eq!(clean_copied_text("\n"), "");
}

#[test]
fn dedents_common_indentation() {
    assert_eq!(
        clean_copied_text("    fn a() {\n        b();\n    }"),
        "fn a() {\n    b();\n}"
    );
}

#[test]
fn dedent_ignores_blank_lines() {
    assert_eq!(clean_copied_text("    a\n\n  \n    b"), "a\n\n\nb");
}

#[test]
fn dedent_compares_tabs_and_spaces_literally() {
    assert_eq!(clean_copied_text("\t  a\n\t b"), " a\nb");
    assert_eq!(clean_copied_text("\ta\n    b"), "\ta\n    b");
}

#[test]
fn keeps_powerline_glyphs_and_combining_chars() {
    let text = " \u{e0b0} main \u{f418} cafe\u{301}  \n";
    assert_eq!(
        clean_copied_text(text),
        "\u{e0b0} main \u{f418} cafe\u{301}"
    );
}

#[test]
fn url_is_selected_as_one_word() {
    let config = Config {
        semantic_escape_chars: SEMANTIC_ESCAPE_CHARS.to_owned(),
        ..Default::default()
    };
    let mut term = Term::new(config, &TermSize::new(60, 2), VoidListener);
    let mut parser: Processor = Processor::new();
    parser.advance(&mut term, b"see https://example.com:8080/a?b=c ok");

    term.selection = Some(Selection::new(
        SelectionType::Semantic,
        point(0, 12),
        Side::Left,
    ));
    assert_eq!(
        term.selection_to_string().as_deref(),
        Some("https://example.com:8080/a?b=c")
    );
}

fn term_with(columns: usize, lines: usize, content: &[u8]) -> Term<VoidListener> {
    let mut term = Term::new(
        Config::default(),
        &TermSize::new(columns, lines),
        VoidListener,
    );
    let mut parser: Processor = Processor::new();
    parser.advance(&mut term, content);
    term
}

#[test]
fn clicks_are_reserved_only_in_mouse_mode_without_shift() {
    let none = ModifiersState::empty();
    assert!(!mouse_reserved(TermMode::empty(), none));
    assert!(mouse_reserved(TermMode::MOUSE_REPORT_CLICK, none));
    assert!(mouse_reserved(
        TermMode::MOUSE_DRAG,
        ModifiersState::CONTROL
    ));
    assert!(mouse_reserved(TermMode::MOUSE_MOTION, none));
    assert!(!mouse_reserved(
        TermMode::MOUSE_REPORT_CLICK,
        ModifiersState::SHIFT
    ));
    assert!(!mouse_reserved(TermMode::BRACKETED_PASTE, none));
}

#[test]
fn single_click_without_drag_clears_the_selection() {
    let mut term = term_with(20, 2, b"hello world");
    start_selection(
        &mut term,
        point(0, 3),
        Side::Left,
        1,
        ModifiersState::empty(),
    );
    assert!(term.selection.is_some());
    assert_eq!(finish_selection(&mut term), None);
    assert!(term.selection.is_none());
}

#[test]
fn drag_selects_cells() {
    let mut term = term_with(20, 2, b"hello world");
    start_selection(
        &mut term,
        point(0, 0),
        Side::Left,
        1,
        ModifiersState::empty(),
    );
    term.selection
        .as_mut()
        .unwrap()
        .update(point(0, 4), Side::Right);
    assert_eq!(finish_selection(&mut term).as_deref(), Some("hello"));
    assert!(term.selection.is_some());
}

#[test]
fn double_click_selects_a_word() {
    let mut term = term_with(20, 2, b"hello world");
    start_selection(
        &mut term,
        point(0, 8),
        Side::Left,
        2,
        ModifiersState::empty(),
    );
    assert_eq!(finish_selection(&mut term).as_deref(), Some("world"));
}

#[test]
fn shift_click_extends_the_existing_selection() {
    let mut term = term_with(20, 2, b"hello world");
    start_selection(
        &mut term,
        point(0, 0),
        Side::Left,
        1,
        ModifiersState::empty(),
    );
    term.selection
        .as_mut()
        .unwrap()
        .update(point(0, 1), Side::Right);
    start_selection(
        &mut term,
        point(0, 7),
        Side::Right,
        1,
        ModifiersState::SHIFT,
    );
    assert_eq!(selected_text(&term).as_deref(), Some("hello wo"));
}

#[test]
fn shift_click_without_selection_starts_one() {
    let mut term = term_with(20, 2, b"hello world");
    start_selection(&mut term, point(0, 2), Side::Left, 1, ModifiersState::SHIFT);
    let selection = term.selection.as_ref().unwrap();
    assert_eq!(selection.ty, SelectionType::Simple);
}

#[test]
fn wrapped_line_is_copied_as_one_line() {
    let mut term = term_with(10, 3, b"abcdefghijklmno");
    start_selection(
        &mut term,
        point(0, 0),
        Side::Left,
        1,
        ModifiersState::empty(),
    );
    term.selection
        .as_mut()
        .unwrap()
        .update(point(1, 4), Side::Right);
    assert_eq!(
        finish_selection(&mut term).as_deref(),
        Some("abcdefghijklmno")
    );
}

#[test]
fn line_selection_is_copied_without_trailing_newline() {
    let mut term = term_with(10, 3, b"  abcdefghijklmno\r\nnext");
    start_selection(
        &mut term,
        point(1, 2),
        Side::Left,
        3,
        ModifiersState::empty(),
    );
    assert_eq!(
        term.selection_to_string().as_deref(),
        Some("  abcdefghijklmno\n")
    );
    assert_eq!(
        finish_selection(&mut term).as_deref(),
        Some("abcdefghijklmno")
    );
}

#[test]
fn no_selection_has_no_text() {
    let term = term_with(10, 2, b"abc");
    assert_eq!(selected_text(&term), None);
}

/// `term` with "hello" selected on the first line and its snapshot.
fn snapshot_of_hello(content: &[u8]) -> (Term<VoidListener>, SelectionSnapshot) {
    let mut term = term_with(20, 3, content);
    start_selection(
        &mut term,
        point(0, 0),
        Side::Left,
        1,
        ModifiersState::empty(),
    );
    term.selection
        .as_mut()
        .unwrap()
        .update(point(0, 4), Side::Right);
    let snapshot = SelectionSnapshot::capture(&term).unwrap();
    (term, snapshot)
}

fn feed(term: &mut Term<VoidListener>, bytes: &[u8]) {
    let mut parser: Processor = Processor::new();
    parser.advance(term, bytes);
}

#[test]
fn empty_selection_has_no_snapshot() {
    let mut term = term_with(20, 2, b"hello");
    assert!(SelectionSnapshot::capture(&term).is_none());
    start_selection(
        &mut term,
        point(0, 0),
        Side::Left,
        1,
        ModifiersState::empty(),
    );
    assert!(SelectionSnapshot::capture(&term).is_none());
}

#[test]
fn unchanged_output_keeps_the_selection() {
    let (mut term, mut snapshot) = snapshot_of_hello(b"hello world");
    assert!(snapshot.validate(&mut term));
    assert_eq!(selected_text(&term).as_deref(), Some("hello"));
}

#[test]
fn same_text_redrawn_after_erase_keeps_the_selection() {
    let (mut term, mut snapshot) = snapshot_of_hello(b"hello world");
    feed(&mut term, b"\x1b[H\x1b[2K");
    assert!(term.selection.is_none(), "Term clears the selection on EL");
    feed(&mut term, b"hello world");
    assert!(snapshot.validate(&mut term));
    assert_eq!(selected_text(&term).as_deref(), Some("hello"));
}

#[test]
fn different_text_after_erase_clears_the_selection() {
    let (mut term, mut snapshot) = snapshot_of_hello(b"hello world");
    feed(&mut term, b"\x1b[H\x1b[2Kbye world");
    assert!(!snapshot.validate(&mut term));
    assert!(term.selection.is_none());
}

#[test]
fn overwritten_character_clears_the_selection() {
    let (mut term, mut snapshot) = snapshot_of_hello(b"hello world");
    feed(&mut term, b"\x1b[HJ");
    assert!(
        term.selection.is_some(),
        "Term keeps the selection on overwrite"
    );
    assert!(!snapshot.validate(&mut term));
    assert!(term.selection.is_none());
}

#[test]
fn scrolled_output_keeps_the_selection_on_its_text() {
    let (mut term, mut snapshot) = snapshot_of_hello(b"hello world\r\nsecond");
    feed(&mut term, b"\r\nthird\r\nfourth\r\nfifth");
    assert!(snapshot.validate(&mut term));
    assert_eq!(selected_text(&term).as_deref(), Some("hello"));
    // The refreshed snapshot follows the rotated selection.
    assert!(snapshot.validate(&mut term));
}

/// `ab`, a 2x2 image (id 7, placement 3) after them, then `cd` below the image, at its
/// first column, and a 1x1 image (id 9, placement 1) after `cd`.
fn term_with_images() -> Term<VoidListener> {
    use crate::renderer::graphics::{CursorMove, place};
    let mut term = term_with(10, 6, b"ab");
    place(&mut term, 7, 3, 2, 2, CursorMove::Below);
    let mut parser: Processor = Processor::new();
    parser.advance(&mut term, b"cd");
    place(&mut term, 9, 1, 1, 1, CursorMove::After);
    term
}

fn select<T>(term: &mut Term<T>, from: Point, to: Point) {
    let mut selection = Selection::new(SelectionType::Simple, from, Side::Left);
    selection.update(to, Side::Right);
    term.selection = Some(selection);
}

#[test]
fn placeholders_and_their_diacritics_are_stripped() {
    let row = '\u{305}';
    let col = '\u{30d}';
    let text = format!("a{PLACEHOLDER}{row}{col}{PLACEHOLDER}{row}b\u{301}");
    // Combining marks outside a placeholder are kept.
    assert_eq!(strip_placeholders(&text), "ab\u{301}");
}

#[test]
fn copied_text_never_holds_placeholders() {
    let mut term = term_with_images();
    select(&mut term, point(0, 0), point(2, 9));
    let text = selected_text(&term).unwrap();
    assert!(!text.contains(PLACEHOLDER), "{text:?}");
    assert_eq!(text, "ab\n\n  cd");
}

#[test]
fn selected_images_lists_each_placement_once_in_reading_order() {
    let mut term = term_with_images();
    select(&mut term, point(0, 0), point(2, 9));
    assert_eq!(selected_images(&term), vec![(7, 3), (9, 1)]);
}

#[test]
fn selected_images_counts_only_cells_inside_the_selection() {
    let mut term = term_with_images();
    // Second row of the first image only.
    select(&mut term, point(1, 2), point(1, 3));
    assert_eq!(selected_images(&term), vec![(7, 3)]);
    // Text before the first image.
    select(&mut term, point(0, 0), point(0, 1));
    assert!(selected_images(&term).is_empty());
    term.selection = None;
    assert!(selected_images(&term).is_empty());
}
