use super::*;
use crate::input::platform::Platform;
use alacritty_terminal::event::VoidListener;
use alacritty_terminal::index::Line;
use alacritty_terminal::term::Config;
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::vte::ansi::Processor;
use winit::keyboard::SmolStr;

use Direction::{Backward, Forward};

fn named(key: NamedKey) -> Key {
    Key::Named(key)
}

fn character(c: &str) -> Key {
    Key::Character(SmolStr::new(c))
}

const NONE: ModifiersState = ModifiersState::empty();
const CTRL: ModifiersState = ModifiersState::CONTROL;
const SHIFT: ModifiersState = ModifiersState::SHIFT;
const ALT: ModifiersState = ModifiersState::ALT;

#[test]
fn each_v1_shortcut_maps_to_its_command() {
    use EditorCommand::*;
    let cases = [
        (
            named(NamedKey::ArrowLeft),
            CTRL,
            Move(Motion::Word(Backward)),
        ),
        (
            named(NamedKey::ArrowRight),
            CTRL,
            Move(Motion::Word(Forward)),
        ),
        (named(NamedKey::Backspace), CTRL, DeleteWord(Backward)),
        (named(NamedKey::Delete), CTRL, DeleteWord(Forward)),
        (named(NamedKey::Home), NONE, Move(Motion::Line(Backward))),
        (named(NamedKey::End), NONE, Move(Motion::Line(Forward))),
        (named(NamedKey::Home), CTRL, Move(Motion::Buffer(Backward))),
        (named(NamedKey::End), CTRL, Move(Motion::Buffer(Forward))),
        (
            named(NamedKey::ArrowLeft),
            SHIFT,
            Extend(Motion::Char(Backward)),
        ),
        (
            named(NamedKey::ArrowRight),
            SHIFT,
            Extend(Motion::Char(Forward)),
        ),
        (
            named(NamedKey::ArrowUp),
            SHIFT,
            Extend(Motion::LineVertical(Backward)),
        ),
        (
            named(NamedKey::ArrowDown),
            SHIFT,
            Extend(Motion::LineVertical(Forward)),
        ),
        (named(NamedKey::Home), SHIFT, Extend(Motion::Line(Backward))),
        (named(NamedKey::End), SHIFT, Extend(Motion::Line(Forward))),
        (
            named(NamedKey::ArrowLeft),
            CTRL | SHIFT,
            Extend(Motion::Word(Backward)),
        ),
        (
            named(NamedKey::ArrowRight),
            CTRL | SHIFT,
            Extend(Motion::WordEnd),
        ),
        (character("a"), CTRL, SelectAll),
        (character("A"), CTRL, SelectAll),
        (named(NamedKey::Enter), SHIFT, InsertNewline),
    ];
    for (key, mods, command) in cases {
        assert_eq!(
            editor_command(&key, mods, Platform::Linux),
            Some(command),
            "{key:?} {mods:?}"
        );
    }
}

#[test]
fn keys_outside_the_table_are_not_mapped() {
    let cases = [
        (named(NamedKey::Tab), NONE),
        (named(NamedKey::ArrowUp), NONE),
        (named(NamedKey::ArrowDown), NONE),
        (named(NamedKey::ArrowLeft), NONE),
        (named(NamedKey::ArrowRight), NONE),
        (named(NamedKey::Enter), NONE),
        (named(NamedKey::Backspace), NONE),
        (named(NamedKey::Delete), NONE),
        (character("a"), NONE),
        (character("b"), CTRL),
        (character("a"), CTRL | SHIFT),
        (character("a"), CTRL | ALT),
        (named(NamedKey::ArrowUp), CTRL | SHIFT),
        (named(NamedKey::ArrowDown), CTRL | SHIFT),
        (named(NamedKey::ArrowLeft), ALT),
        (named(NamedKey::Home), CTRL | SHIFT),
        (named(NamedKey::Enter), CTRL),
    ];
    for (key, mods) in cases {
        assert_eq!(
            editor_command(&key, mods, Platform::Linux),
            None,
            "{key:?} {mods:?}"
        );
    }
}

const CMD: ModifiersState = ModifiersState::SUPER;

#[test]
fn each_mac_shortcut_maps_to_its_command() {
    use EditorCommand::*;
    let shift = SHIFT;
    let cases = [
        (NamedKey::ArrowLeft, ALT, Move(Motion::Word(Backward))),
        (NamedKey::ArrowRight, ALT, Move(Motion::Word(Forward))),
        (NamedKey::Backspace, ALT, DeleteWord(Backward)),
        (NamedKey::Delete, ALT, DeleteWord(Forward)),
        (NamedKey::ArrowLeft, CMD, Move(Motion::Line(Backward))),
        (NamedKey::ArrowRight, CMD, Move(Motion::Line(Forward))),
        (NamedKey::ArrowUp, CMD, Move(Motion::Buffer(Backward))),
        (NamedKey::ArrowDown, CMD, Move(Motion::Buffer(Forward))),
        (
            NamedKey::ArrowLeft,
            ALT | shift,
            Extend(Motion::Word(Backward)),
        ),
        (NamedKey::ArrowRight, ALT | shift, Extend(Motion::WordEnd)),
        (
            NamedKey::ArrowLeft,
            CMD | shift,
            Extend(Motion::Line(Backward)),
        ),
        (
            NamedKey::ArrowRight,
            CMD | shift,
            Extend(Motion::Line(Forward)),
        ),
        (NamedKey::ArrowLeft, shift, Extend(Motion::Char(Backward))),
        (NamedKey::Home, NONE, Move(Motion::Line(Backward))),
        (NamedKey::End, shift, Extend(Motion::Line(Forward))),
        (NamedKey::Enter, shift, InsertNewline),
    ];
    for (key, mods, command) in cases {
        assert_eq!(
            editor_command(&named(key), mods, Platform::Mac),
            Some(command),
            "{key:?} {mods:?}"
        );
    }
    assert_eq!(
        editor_command(&character("a"), CMD, Platform::Mac),
        Some(SelectAll)
    );
}

#[test]
fn on_mac_ctrl_keys_and_block_selection_are_not_editor_keys() {
    let cases = [
        (character("a"), CTRL),
        (named(NamedKey::ArrowLeft), CTRL),
        (named(NamedKey::ArrowRight), CTRL | SHIFT),
        (named(NamedKey::Backspace), CTRL),
        (named(NamedKey::Home), CTRL),
        (named(NamedKey::Backspace), CMD),
        (named(NamedKey::ArrowUp), CMD | SHIFT),
        (named(NamedKey::ArrowDown), CMD | SHIFT),
        (character("c"), CMD),
    ];
    for (key, mods) in cases {
        assert_eq!(
            editor_command(&key, mods, Platform::Mac),
            None,
            "{key:?} {mods:?}"
        );
    }
}

#[test]
fn sequence_table_uses_private_csi_u_codes_in_order() {
    for (index, (sequence, bytes)) in SEQUENCES.iter().enumerate() {
        assert_eq!(*sequence as usize, index);
        assert_eq!(sequence.bytes(), *bytes);
        let expected = format!("\x1b[{}u", 59136 + index);
        assert_eq!(*bytes, expected.as_bytes(), "{sequence:?}");
    }
    assert_eq!(Sequence::InsertNewline.bytes(), b"\x1b[59148u");
}

#[test]
fn motions_map_to_their_sequences() {
    let cases = [
        (Motion::Char(Backward), Sequence::CharLeft),
        (Motion::Char(Forward), Sequence::CharRight),
        (Motion::Word(Backward), Sequence::WordLeft),
        (Motion::Word(Forward), Sequence::WordRight),
        (Motion::WordEnd, Sequence::WordEnd),
        (Motion::Line(Backward), Sequence::LineStart),
        (Motion::Line(Forward), Sequence::LineEnd),
        (Motion::LineVertical(Backward), Sequence::LineUp),
        (Motion::LineVertical(Forward), Sequence::LineDown),
        (Motion::Buffer(Backward), Sequence::BufferStart),
        (Motion::Buffer(Forward), Sequence::BufferEnd),
    ];
    for (motion, sequence) in cases {
        assert_eq!(motion_bytes(motion), sequence.bytes(), "{motion:?}");
    }
    assert_eq!(delete_word_bytes(Backward), b"\x1b[59140u");
    assert_eq!(delete_word_bytes(Forward), b"\x1b[59141u");
}

#[test]
fn char_moves_repeat_the_char_sequences() {
    assert_eq!(repeat(Backward, 2), b"\x1b[59136u\x1b[59136u");
    assert_eq!(repeat(Forward, 1), b"\x1b[59137u");
    assert!(repeat(Forward, 0).is_empty());
    assert_eq!(char_moves(-3), repeat(Backward, 3));
    assert_eq!(char_moves(2), repeat(Forward, 2));
    assert!(char_moves(0).is_empty());
}

fn term_with(columns: usize, lines: usize, content: &str) -> Term<VoidListener> {
    let mut term = Term::new(
        Config::default(),
        &TermSize::new(columns, lines),
        VoidListener,
    );
    let mut parser: Processor = Processor::new();
    parser.advance(&mut term, content.as_bytes());
    term
}

fn point(line: i32, column: usize) -> Point {
    Point::new(Line(line), Column(column))
}

fn distance(term: &Term<VoidListener>, from: Point, to: Point) -> isize {
    buffer_distance(term, from, to, skip_none, None)
}

#[test]
fn plain_line_counts_one_per_cell() {
    let term = term_with(20, 3, "$ echo hello");
    assert_eq!(distance(&term, point(0, 2), point(0, 12)), 10);
    assert_eq!(distance(&term, point(0, 7), point(0, 7)), 0);
    assert_eq!(distance(&term, point(0, 7), point(0, 9)), 2);
}

#[test]
fn wrapped_line_has_no_newline() {
    // 10 columns: "$ abcdefgh" fills line 0, "ij" wraps on line 1.
    let term = term_with(10, 3, "$ abcdefghij");
    assert!(
        term.grid()[Line(0)][Column(9)]
            .flags
            .contains(Flags::WRAPLINE)
    );
    assert_eq!(distance(&term, point(0, 2), point(1, 2)), 10);
    assert_eq!(distance(&term, point(0, 8), point(1, 1)), 3);
}

#[test]
fn wide_char_spacers_are_skipped() {
    // Each CJK char takes two cells: the second is a spacer.
    let term = term_with(20, 3, "$ 日本x");
    assert_eq!(distance(&term, point(0, 2), point(0, 7)), 3);
    assert_eq!(distance(&term, point(0, 2), point(0, 4)), 1);
}

#[test]
fn leading_wide_char_spacer_at_a_wrap_is_skipped() {
    // 5 columns: "$ ab" then the wide char does not fit in the last column, which
    // becomes a leading spacer, and wraps to line 1.
    let term = term_with(5, 3, "$ ab日c");
    assert!(
        term.grid()[Line(0)][Column(4)]
            .flags
            .contains(Flags::LEADING_WIDE_CHAR_SPACER)
    );
    assert_eq!(distance(&term, point(0, 2), point(1, 3)), 4);
}

#[test]
fn hard_break_counts_one_newline_and_ignores_trailing_blanks() {
    // A two-line buffer "ab  \ncd": the trailing spaces of line 0 are not counted.
    let term = term_with(10, 3, "$ ab  \r\ncd");
    assert_eq!(distance(&term, point(0, 2), point(1, 2)), 5);
    // From a trailing blank of line 0: only the newline and "c".
    assert_eq!(distance(&term, point(0, 6), point(1, 1)), 2);
    // A target in the trailing blanks stops at the end of the text.
    assert_eq!(distance(&term, point(0, 2), point(0, 8)), 2);
}

#[test]
fn empty_line_in_the_middle_counts_one_newline() {
    let term = term_with(10, 4, "$ a\r\n\r\nb");
    assert_eq!(distance(&term, point(0, 2), point(2, 1)), 4);
}

#[test]
fn distance_is_negative_when_the_target_is_before() {
    let term = term_with(10, 3, "$ ab\r\ncd");
    assert_eq!(distance(&term, point(1, 2), point(0, 2)), -5);
    assert_eq!(distance(&term, point(0, 4), point(0, 2)), -2);
}

#[test]
fn skipped_cells_are_not_counted_nor_content() {
    // A right prompt "RP" at the end of line 0, then "cd" on line 1.
    let term = term_with(10, 3, "$ ab    RP\r\ncd");
    let skip_right_prompt = |point: Point, _: &Cell| point.line == Line(0) && point.column.0 >= 8;
    assert_eq!(
        buffer_distance(&term, point(0, 2), point(1, 2), skip_right_prompt, None),
        5
    );
    assert_eq!(
        buffer_distance(&term, point(0, 2), point(0, 9), skip_right_prompt, None),
        2
    );
}

#[test]
fn rich_mode_needs_an_editing_prompt_on_the_main_screen() {
    let empty = TermMode::empty();
    assert!(rich_mode(Phase::Prompt, true, empty, NONE));
    // No `prompt` signal: no integration, or the prompt not drawn yet.
    assert!(!rich_mode(Phase::Prompt, false, empty, NONE));
    assert!(!rich_mode(Phase::Running, true, empty, NONE));
    assert!(!rich_mode(Phase::Running, false, empty, NONE));
    assert!(!rich_mode(Phase::Prompt, true, TermMode::ALT_SCREEN, NONE));
    // Mouse reserved for an application, unless `Shift` forces Graphene's.
    assert!(!rich_mode(
        Phase::Prompt,
        true,
        TermMode::MOUSE_REPORT_CLICK,
        NONE
    ));
    assert!(rich_mode(
        Phase::Prompt,
        true,
        TermMode::MOUSE_REPORT_CLICK,
        SHIFT
    ));
}

#[test]
fn prompt_commands_only_in_rich_mode() {
    let home = named(NamedKey::Home);
    assert_eq!(
        prompt_command(&home, SHIFT, true, Platform::Linux),
        Some(EditorCommand::Extend(Motion::Line(Backward)))
    );
    assert_eq!(prompt_command(&home, SHIFT, false, Platform::Linux), None);
    assert_eq!(prompt_command(&home, NONE, false, Platform::Linux), None);
    assert_eq!(
        prompt_command(&character("a"), CTRL, false, Platform::Linux),
        None
    );
}

#[test]
fn ctrl_a_still_sends_0x01_outside_rich_mode() {
    let key = character("a");
    assert_eq!(prompt_command(&key, CTRL, false, Platform::Linux), None);
    // In rich mode it selects the input instead.
    assert_eq!(
        prompt_command(&key, CTRL, true, Platform::Linux),
        Some(EditorCommand::SelectAll)
    );
    assert_eq!(
        crate::input::keyboard_protocol::encode(
            &crate::input::keyboard_protocol::KeyInput::new(key, Some("a"), CTRL),
            TermMode::empty(),
            0
        )
        .as_deref(),
        Some(&[0x01][..])
    );
}

#[test]
fn command_bytes_write_the_private_sequences() {
    use EditorCommand::*;
    assert_eq!(
        command_bytes(Move(Motion::Word(Backward))),
        Sequence::WordLeft.bytes()
    );
    assert_eq!(
        command_bytes(Move(Motion::Buffer(Forward))),
        Sequence::BufferEnd.bytes()
    );
    assert_eq!(
        command_bytes(InsertNewline),
        Sequence::InsertNewline.bytes()
    );
    assert_eq!(
        command_bytes(DeleteWord(Forward)),
        Sequence::DeleteWordRight.bytes()
    );
    // An extension moves like the plain move; `SelectAll` goes to the buffer end.
    assert_eq!(
        command_bytes(Extend(Motion::Char(Forward))),
        Sequence::CharRight.bytes()
    );
    assert_eq!(
        command_bytes(Extend(Motion::Line(Backward))),
        Sequence::LineStart.bytes()
    );
    assert_eq!(command_bytes(SelectAll), Sequence::BufferStart.bytes());
}

#[test]
fn click_after_the_cursor_moves_right() {
    // Cursor after "$ echo hello" at column 12, back at column 7 ("hello" start).
    let term = term_with(20, 3, "$ echo hello\x1b[8G");
    let cursor = term.grid().cursor.point;
    assert_eq!(cursor, point(0, 7));
    assert_eq!(
        click_moves(&term, cursor, point(0, 10), Some(point(0, 0))),
        repeat(Forward, 3)
    );
}

#[test]
fn click_before_the_cursor_moves_left() {
    let term = term_with(20, 3, "$ echo hello");
    let cursor = term.grid().cursor.point;
    assert_eq!(
        click_moves(&term, cursor, point(0, 4), Some(point(0, 0))),
        repeat(Backward, 8)
    );
    assert!(click_moves(&term, cursor, cursor, Some(point(0, 0))).is_empty());
}

#[test]
fn click_on_the_prompt_is_clamped_to_its_start() {
    // Output above the prompt, which starts on line 1.
    let term = term_with(20, 4, "motd\r\n$ ls");
    let cursor = term.grid().cursor.point;
    let floor = Some(point(1, 0));
    // On the motd: counted from the prompt start.
    assert_eq!(
        click_moves(&term, cursor, point(0, 2), floor),
        repeat(Backward, 4)
    );
    // On the prompt itself: moves back over it, the shell stops at the buffer start.
    assert_eq!(
        click_moves(&term, cursor, point(1, 1), floor),
        repeat(Backward, 3)
    );
}

#[test]
fn blanks_typed_before_the_cursor_count() {
    // "ls  " typed: the cursor stands after two blanks.
    let term = term_with(20, 3, "$ ls  ");
    let cursor = term.grid().cursor.point;
    assert_eq!(cursor, point(0, 6));
    assert_eq!(
        click_moves(&term, cursor, point(0, 2), None),
        repeat(Backward, 4)
    );
}

#[test]
fn click_on_a_line_below_counts_the_line_break() {
    // Multi-line input "ab" then "cd", cursor at the end of "ab".
    let term = term_with(10, 3, "$ ab\r\ncd\x1b[1;5H");
    let cursor = term.grid().cursor.point;
    assert_eq!(cursor, point(0, 4));
    assert_eq!(
        click_moves(&term, cursor, point(1, 1), None),
        repeat(Forward, 2)
    );
    // Past the end of a line: its end, not the next line.
    let term = term_with(10, 3, "$ ab\r\ncd\x1b[1;3H");
    let cursor = term.grid().cursor.point;
    assert_eq!(
        click_moves(&term, cursor, point(0, 8), None),
        repeat(Forward, 2)
    );
}

// Keyboard selection: a session whose prompt `$ ` was signalled, `typed` after it.

fn editing(typed: &str) -> crate::timeline::testing::Session {
    let mut session = crate::timeline::testing::Session::new(100);
    session.feed(&format!(
        "motd\r\n{}$ {typed}",
        crate::timeline::testing::prompt()
    ));
    session
}

/// Text of the selection over the session's grids.
fn selected(session: &crate::timeline::testing::Session) -> Option<String> {
    crate::search::timeline_selection::text(&session.term, &session.timeline)
}

/// Applies an extension the way the app does once the cursor moved.
fn finish(
    session: &mut crate::timeline::testing::Session,
    pending: PendingExtend,
    selection: &mut TimelineSelection,
) -> bool {
    let Some(cursor) = pending.moved(&session.term) else {
        return false;
    };
    selection.update(cursor_end(cursor), &session.term);
    crate::search::timeline_selection::apply(
        Some(selection),
        &mut session.term,
        &mut session.timeline,
    );
    true
}

#[test]
fn extension_waits_for_the_cursor_to_move() {
    let mut session = editing("echo hi");
    let pending = PendingExtend::at(&session.term);
    assert_eq!(pending.moved(&session.term), None);
    // Output that leaves the cursor in place is no move.
    session.feed("\x1b[s\x1b[u");
    assert_eq!(pending.moved(&session.term), None);
    // The shell moves it two characters left.
    session.feed("\x08\x08");
    assert_eq!(pending.moved(&session.term), Some(point(1, 7)));
}

#[test]
fn screen_scroll_alone_is_no_move() {
    let mut session = editing("ls");
    let pending = PendingExtend::at(&session.term);
    // A line feed at the bottom, the cursor back on the same text: same absolute
    // place, the view line changed.
    session.feed("\r\n\r\n\r\n\r\n\x1b[4A\x1b[4C");
    assert!(session.term.grid().history_size() > 0);
    assert_eq!(pending.moved(&session.term), None);
}

#[test]
fn extension_starts_at_the_cursor_and_follows_it() {
    let mut session = editing("echo hello");
    let mut selection = extend_selection(None, &session.timeline, &session.term);
    assert!(selection.is_empty(&session.timeline, &session.term));
    let pending = PendingExtend::at(&session.term);
    // Not applied before the cursor moved.
    assert!(!finish(&mut session, pending, &mut selection));
    session.feed("\x08\x08\x08");
    assert!(finish(&mut session, pending, &mut selection));
    assert_eq!(selected(&session).as_deref(), Some("llo"));
}

#[test]
fn successive_extensions_keep_the_anchor() {
    let mut session = editing("echo hello");
    let selection = extend_selection(None, &session.timeline, &session.term);
    let pending = PendingExtend::at(&session.term);
    session.feed("\x08");
    let mut selection = Some(selection);
    assert!(finish(&mut session, pending, selection.as_mut().unwrap()));
    assert_eq!(selected(&session).as_deref(), Some("o"));

    // The next `Shift+Left` grows the same selection.
    let mut selection = extend_selection(selection, &session.timeline, &session.term);
    let pending = PendingExtend::at(&session.term);
    session.feed("\x08\x08");
    assert!(finish(&mut session, pending, &mut selection));
    assert_eq!(selected(&session).as_deref(), Some("llo"));

    // Back right onto the anchor: nothing selected any more.
    let mut selection = extend_selection(Some(selection), &session.timeline, &session.term);
    let pending = PendingExtend::at(&session.term);
    session.feed("\x1b[3C");
    assert!(finish(&mut session, pending, &mut selection));
    assert!(selection.is_empty(&session.timeline, &session.term));
}

#[test]
fn extension_past_the_anchor_flips_to_its_other_side() {
    // Cursor on "w" of "echo hello world", anchor there.
    let mut session = editing("echo hello world\x1b[5D");
    let mut selection = extend_selection(None, &session.timeline, &session.term);
    let pending = PendingExtend::at(&session.term);
    session.feed("\x1b[3D");
    assert!(finish(&mut session, pending, &mut selection));
    // "lo " selected, copied without its trailing blank.
    assert_eq!(selected(&session).as_deref(), Some("lo"));

    let mut selection = extend_selection(Some(selection), &session.timeline, &session.term);
    let pending = PendingExtend::at(&session.term);
    session.feed("\x1b[6C");
    assert!(finish(&mut session, pending, &mut selection));
    assert_eq!(selected(&session).as_deref(), Some("wor"));
}

#[test]
fn extension_restarts_once_the_command_ran() {
    let mut session = editing("ls");
    let selection = extend_selection(None, &session.timeline, &session.term);
    session.feed(&format!(
        "\r\n{}{}{}$ ",
        crate::timeline::testing::start("ls"),
        crate::timeline::testing::end(0),
        crate::timeline::testing::prompt()
    ));
    assert!(selection.is_stale(&session.timeline));
    let fresh = extend_selection(Some(selection), &session.timeline, &session.term);
    assert!(!fresh.is_stale(&session.timeline));
    assert!(fresh.is_empty(&session.timeline, &session.term));
}

/// Runs `SelectAll` the way the app does, the shell moving the cursor to the buffer
/// start by `back` columns and then to the end by as many: the selected text.
fn select_all_after(typed: &str, back: usize, now: Instant) -> Option<String> {
    let mut session = editing(typed);
    let wait = SelectAllWait::start(&session.term, now);
    if back > 0 {
        session.feed(&format!("\x1b[{back}D"));
    }
    assert!(wait.ready(&session.term, now + SELECT_ALL_DELAY));
    let mut selection = extend_selection(None, &session.timeline, &session.term);
    let pending = PendingExtend::at(&session.term);
    if back > 0 {
        session.feed(&format!("\x1b[{back}C"));
    }
    let _ = finish(&mut session, pending, &mut selection);
    selected(&session)
}

#[test]
fn select_all_selects_the_command_only_with_the_cursor_at_the_end() {
    let now = Instant::now();
    assert_eq!(
        select_all_after("echo a", 6, now).as_deref(),
        Some("echo a")
    );
}

#[test]
fn select_all_selects_the_command_only_with_the_cursor_in_the_middle() {
    let mut session = editing("echo a\x1b[3D");
    let now = Instant::now();
    let wait = SelectAllWait::start(&session.term, now);
    // The shell goes to the start, then to the end.
    session.feed("\x1b[3D");
    assert!(wait.ready(&session.term, now));
    let mut selection = extend_selection(None, &session.timeline, &session.term);
    let pending = PendingExtend::at(&session.term);
    session.feed("\x1b[6C");
    assert!(finish(&mut session, pending, &mut selection));
    assert_eq!(selected(&session).as_deref(), Some("echo a"));
}

#[test]
fn select_all_with_the_cursor_at_the_start_waits_for_its_deadline() {
    let mut session = editing("echo a\x1b[6D");
    let now = Instant::now();
    let wait = SelectAllWait::start(&session.term, now);
    // The shell writes nothing: not ready until the delay is over.
    assert!(!wait.ready(&session.term, now));
    assert!(!wait.ready(&session.term, now + SELECT_ALL_DELAY / 2));
    assert_eq!(wait.deadline(), now + SELECT_ALL_DELAY);
    assert!(wait.ready(&session.term, now + SELECT_ALL_DELAY));
    let mut selection = extend_selection(None, &session.timeline, &session.term);
    let pending = PendingExtend::at(&session.term);
    session.feed("\x1b[6C");
    assert!(finish(&mut session, pending, &mut selection));
    assert_eq!(selected(&session).as_deref(), Some("echo a"));
}

#[test]
fn select_all_on_an_empty_command_selects_nothing() {
    let session = editing("");
    let now = Instant::now();
    let wait = SelectAllWait::start(&session.term, now);
    assert!(!wait.ready(&session.term, now));
    assert!(wait.ready(&session.term, now + SELECT_ALL_DELAY));
    let selection = extend_selection(None, &session.timeline, &session.term);
    assert!(selection.is_empty(&session.timeline, &session.term));
}

#[test]
fn keyboard_selection_keeps_its_snapshot_text() {
    let mut session = editing("echo hello");
    let mut selection = extend_selection(None, &session.timeline, &session.term);
    let pending = PendingExtend::at(&session.term);
    session.feed("\x08\x08");
    assert!(finish(&mut session, pending, &mut selection));
    let mut snapshot = crate::search::selection::SelectionSnapshot::capture(&session.term).unwrap();
    // The shell redraws the line unchanged: the selection survives.
    session.feed("\r\x1b[K$ echo hello\x1b[2D");
    assert!(snapshot.validate(&mut session.term));
    assert_eq!(selected(&session).as_deref(), Some("lo"));
}

// Selection replacement.

fn live(line: i32, column: usize, side: Side) -> End {
    End {
        source: RowSource::Live,
        point: point(line, column),
        side,
    }
}

/// A selection of kind `ty` from `from` to `to`, set on the grids.
fn select_in(
    session: &mut crate::timeline::testing::Session,
    ty: SelectionType,
    from: End,
    to: End,
) -> TimelineSelection {
    let mut selection = TimelineSelection::new(ty, from, &session.timeline, &session.term);
    selection.update(to, &session.term);
    crate::search::timeline_selection::apply(
        Some(&selection),
        &mut session.term,
        &mut session.timeline,
    );
    selection
}

/// Bytes typing `typed` over `selection`, `None` when it is not in the input.
fn replace(
    session: &crate::timeline::testing::Session,
    selection: &TimelineSelection,
    typed: &[u8],
) -> Option<Vec<u8>> {
    let bounds = input_selection(selection, &session.timeline, &session.term)?;
    let cursor = session.term.grid().cursor.point;
    Some(replacement_bytes(&session.term, cursor, bounds, typed))
}

fn expected(moves: isize, erased: usize, typed: &[u8]) -> Vec<u8> {
    let mut bytes = char_moves(moves);
    bytes.extend(vec![0x7f; erased]);
    bytes.extend_from_slice(typed);
    bytes
}

#[test]
fn typing_over_a_selection_before_the_cursor() {
    // "$ echo hello", cursor at the end, "hello" selected.
    let mut session = editing("echo hello");
    let selection = select_in(
        &mut session,
        SelectionType::Simple,
        live(1, 7, Side::Left),
        live(1, 12, Side::Left),
    );
    assert_eq!(selected(&session).as_deref(), Some("hello"));
    assert_eq!(
        replace(&session, &selection, b"X"),
        Some(expected(0, 5, b"X"))
    );
}

#[test]
fn typing_over_a_selection_after_the_cursor() {
    // Cursor on "e" of "echo", "hello" selected: move right to its end first.
    let mut session = editing("echo hello\x1b[10D");
    assert_eq!(session.term.grid().cursor.point, point(1, 2));
    let selection = select_in(
        &mut session,
        SelectionType::Simple,
        live(1, 7, Side::Left),
        live(1, 12, Side::Left),
    );
    assert_eq!(
        replace(&session, &selection, b"world"),
        Some(expected(10, 5, b"world"))
    );
}

#[test]
fn typing_over_a_selection_holding_the_cursor() {
    // Cursor on the second "l" of "hello", "hello" selected.
    let mut session = editing("echo hello\x1b[3D");
    let selection = select_in(
        &mut session,
        SelectionType::Simple,
        live(1, 12, Side::Left),
        live(1, 7, Side::Left),
    );
    assert_eq!(
        replace(&session, &selection, b"a"),
        Some(expected(3, 5, b"a"))
    );
}

#[test]
fn backspace_over_a_selection_erases_it_only() {
    let mut session = editing("echo hello\x1b[3D");
    let selection = select_in(
        &mut session,
        SelectionType::Simple,
        live(1, 2, Side::Left),
        live(1, 6, Side::Left),
    );
    // Back left to the end of "echo", then four backspaces.
    assert_eq!(
        replace(&session, &selection, b""),
        Some(expected(-3, 4, b""))
    );
}

#[test]
fn multi_line_selection_counts_its_line_breaks() {
    // Input "ab" then "cd" on the next line, cursor at the end of "cd".
    let mut session = editing("ab\r\ncd");
    assert_eq!(session.term.grid().cursor.point, point(2, 2));
    let selection = select_in(
        &mut session,
        SelectionType::Simple,
        live(1, 3, Side::Left),
        live(2, 1, Side::Left),
    );
    // "b", the line break, "c".
    assert_eq!(
        replace(&session, &selection, b""),
        Some(expected(-1, 3, b""))
    );

    // A keyboard selection ending left of the next line's first cell holds the line
    // break.
    let selection = select_in(
        &mut session,
        SelectionType::Simple,
        live(1, 4, Side::Left),
        live(2, 0, Side::Left),
    );
    assert_eq!(
        replace(&session, &selection, b""),
        Some(expected(-2, 1, b""))
    );
}

#[test]
fn dragged_and_double_clicked_selections_cover_their_cells() {
    let mut session = editing("echo hello");
    // Dragged from the right side of the blank to the right side of the last "l".
    let selection = select_in(
        &mut session,
        SelectionType::Simple,
        live(1, 6, Side::Right),
        live(1, 10, Side::Right),
    );
    assert_eq!(selected(&session).as_deref(), Some("hell"));
    assert_eq!(
        replace(&session, &selection, b""),
        Some(expected(-1, 4, b""))
    );

    // A double click on "hello" grows to the word.
    let selection = select_in(
        &mut session,
        SelectionType::Semantic,
        live(1, 8, Side::Left),
        live(1, 8, Side::Right),
    );
    assert_eq!(selected(&session).as_deref(), Some("hello"));
    assert_eq!(
        replace(&session, &selection, b""),
        Some(expected(0, 5, b""))
    );
}

#[test]
fn selection_from_the_prompt_text_counts_it_too() {
    // "$ e" selected from the prompt start: three backspaces, the two extra ones
    // absorbed by the shell at the buffer start.
    let mut session = editing("echo");
    let selection = select_in(
        &mut session,
        SelectionType::Simple,
        live(1, 0, Side::Left),
        live(1, 3, Side::Left),
    );
    assert_eq!(
        replace(&session, &selection, b""),
        Some(expected(-3, 3, b""))
    );
}

#[test]
fn selection_outside_the_input_keeps_the_normal_path() {
    let mut session = editing("echo hello");
    // From the output above the prompt into the input.
    let selection = select_in(
        &mut session,
        SelectionType::Simple,
        live(0, 0, Side::Left),
        live(1, 4, Side::Left),
    );
    assert_eq!(replace(&session, &selection, b"x"), None);
    // A block selection in the input.
    let selection = select_in(
        &mut session,
        SelectionType::Block,
        live(1, 2, Side::Left),
        live(1, 6, Side::Left),
    );
    assert_eq!(replace(&session, &selection, b"x"), None);
    // An empty selection.
    let selection = select_in(
        &mut session,
        SelectionType::Simple,
        live(1, 4, Side::Left),
        live(1, 4, Side::Left),
    );
    assert_eq!(replace(&session, &selection, b"x"), None);
}

#[test]
fn selection_of_a_finished_command_is_not_replaced() {
    let mut session = editing("ls");
    let selection = select_in(
        &mut session,
        SelectionType::Simple,
        live(1, 2, Side::Left),
        live(1, 4, Side::Left),
    );
    session.feed(&crate::timeline::testing::start("ls"));
    assert_eq!(replace(&session, &selection, b"x"), None);
}

#[test]
fn keys_replacing_a_selection() {
    assert_eq!(
        replacing_text(&named(NamedKey::Backspace), None, NONE),
        Some(Vec::new())
    );
    assert_eq!(
        replacing_text(&named(NamedKey::Delete), None, NONE),
        Some(Vec::new())
    );
    assert_eq!(
        replacing_text(&named(NamedKey::Space), Some(" "), NONE),
        Some(b" ".to_vec())
    );
    assert_eq!(
        replacing_text(&character("a"), Some("a"), NONE),
        Some(b"a".to_vec())
    );
    assert_eq!(
        replacing_text(&character("A"), Some("A"), SHIFT),
        Some(b"A".to_vec())
    );
    assert_eq!(
        replacing_text(&character("é"), Some("é"), NONE),
        Some("é".as_bytes().to_vec())
    );
    // Shortcuts, control keys and keys without text keep the normal path.
    assert_eq!(replacing_text(&character("c"), Some("c"), CTRL), None);
    assert_eq!(replacing_text(&character("b"), Some("b"), ALT), None);
    assert_eq!(
        replacing_text(&named(NamedKey::Backspace), None, CTRL),
        None
    );
    assert_eq!(
        replacing_text(&named(NamedKey::Enter), Some("\r"), NONE),
        None
    );
    assert_eq!(
        replacing_text(&named(NamedKey::Tab), Some("\t"), NONE),
        None
    );
    assert_eq!(
        replacing_text(&named(NamedKey::ArrowLeft), None, NONE),
        None
    );
    assert_eq!(
        replacing_text(&named(NamedKey::Escape), Some("\x1b"), NONE),
        None
    );
}

#[test]
fn commands_replacing_a_selection() {
    assert_eq!(
        command_replacing_text(EditorCommand::DeleteWord(Backward)),
        Some(&b""[..])
    );
    assert_eq!(
        command_replacing_text(EditorCommand::DeleteWord(Forward)),
        Some(&b""[..])
    );
    assert_eq!(
        command_replacing_text(EditorCommand::InsertNewline),
        Some(Sequence::InsertNewline.bytes())
    );
    assert_eq!(
        command_replacing_text(EditorCommand::Move(Motion::Char(Backward))),
        None
    );
    assert_eq!(
        command_replacing_text(EditorCommand::Extend(Motion::Char(Forward))),
        None
    );
    assert_eq!(command_replacing_text(EditorCommand::SelectAll), None);
}
