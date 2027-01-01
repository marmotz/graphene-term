use super::*;
use crate::config::BlocksConfig;
use crate::theme::contrast;
use crate::timeline::triggers::TriggerColor;
use alacritty_terminal::index::Side;
use alacritty_terminal::selection::{Selection, SelectionType};
use std::time::Duration;

use crate::timeline::testing::{Session, TOKEN_A, base64, end, signal, start};

/// A 10x3 session fed with `bytes`, without any signal.
fn session_with(bytes: &str) -> Session {
    let mut session = Session::sized(10, 3, 100);
    session.feed(bytes);
    session
}

fn view_rows(session: &Session) -> Vec<ViewRow> {
    view::rows(
        &session.timeline,
        &session.term,
        session.term.screen_lines(),
    )
}

fn capture_selected(session: &Session, selected_block: Option<BlockId>) -> Frame {
    let selection = selected_block.map_or_else(BlockSelection::default, BlockSelection::single);
    capture_selection(session, &selection)
}

fn capture_selection(session: &Session, selection: &BlockSelection) -> Frame {
    let rows = view_rows(session);
    Frame::capture(
        &session.term,
        &session.timeline,
        &rows,
        &Palette::default(),
        true,
        true,
        selection,
    )
}

fn capture(session: &Session, palette: &Palette, focused: bool) -> Frame {
    let rows = view_rows(session);
    Frame::capture(
        &session.term,
        &session.timeline,
        &rows,
        palette,
        focused,
        true,
        &BlockSelection::default(),
    )
}

fn row_text(frame: &Frame, line: usize) -> String {
    frame.rows[line]
        .iter()
        .filter(|c| !c.spacer)
        .map(|c| c.c)
        .collect()
}

fn texts(frame: &Frame) -> Vec<String> {
    (0..frame.rows.len())
        .map(|line| row_text(frame, line).trim_end().to_owned())
        .collect()
}

fn image_cell(image: u32, placement: u32, row: u32, col: u32) -> Option<ImageCell> {
    Some(ImageCell {
        image,
        placement,
        row,
        col,
    })
}

#[test]
fn placeholder_cells_become_image_cells_without_text_or_background() {
    // Image 9, placement 3: the first cell gives its row and column, the next one
    // gives nothing and continues it.
    let session = session_with(&format!(
        "a\x1b[38;2;0;0;9;48;5;1m\x1b[58;2;0;0;3m{PLACEHOLDER}\u{030D}\u{0305}{PLACEHOLDER}\x1b[0mb"
    ));
    let frame = capture(&session, &Palette::default(), true);
    let cells = &frame.rows[0];
    assert_eq!(cells[0].image, None);
    assert_eq!(cells[1].image, image_cell(9, 3, 1, 0));
    // Column inferred from the left neighbour.
    assert_eq!(cells[2].image, image_cell(9, 3, 1, 1));
    assert_eq!(cells[3].image, None);
    for cell in &cells[1..3] {
        assert_eq!(cell.c, ' ');
        assert_eq!(cell.bg, frame.background);
        assert!(!cell.underline);
    }
    assert_eq!(row_text(&frame, 0).trim_end(), "a  b");
}

#[test]
fn attach_images_lists_each_shown_placement_once() {
    use crate::renderer::graphics::{self, CursorMove, Placement, PlacementKind};

    let mut session = session_with("");
    graphics::place(&mut session.term, 9, 3, 2, 2, CursorMove::After);
    graphics::place(&mut session.term, 8, 1, 1, 1, CursorMove::After);
    let mut frame = capture(&session, &Palette::default(), true);
    assert!(frame.images.is_empty());

    let mut store = ImageStore::new();
    let pixels = Pixels::new(2, 1, vec![0; 8]).unwrap();
    store.insert(9, vec![pixels.clone()]);
    store.place(
        9,
        3,
        Placement {
            cols: 2,
            rows: 2,
            source: None,
            kind: PlacementKind::Internal,
            z: 0,
        },
    );
    frame.attach_images(&store);
    // Image 8 is not in the store: its cells draw nothing.
    assert_eq!(
        frame.images,
        vec![FrameImage {
            image: 9,
            placement: 3,
            cols: 2,
            rows: 2,
            source: SourceRect {
                x: 0,
                y: 0,
                width: 2,
                height: 1
            },
            pixels,
        }]
    );
}

#[test]
fn an_export_carries_the_images_of_the_output() {
    use crate::renderer::graphics::{self, CursorMove, Placement, PlacementKind};
    use crate::timeline::testing::{COLUMNS, Session, end, start};

    let mut session = Session::new(100);
    session.feed(&format!("$ icat\r\n{}", start("icat")));
    graphics::place(&mut session.term, 9, 3, 2, 2, CursorMove::After);
    session.feed(&format!("\r\n{}", end(0)));
    let mut store = ImageStore::new();
    store.insert(9, vec![Pixels::new(2, 1, vec![0; 8]).unwrap()]);
    store.place(
        9,
        3,
        Placement {
            cols: 2,
            rows: 2,
            source: None,
            kind: PlacementKind::Internal,
            z: 0,
        },
    );
    let document = crate::timeline::export::testing::document(&session);
    let frame = Frame::export(
        &CapturedBlocks::capture(&mut session.timeline, &document, COLUMNS),
        &[],
        &Palette::default(),
        &Colors::default(),
        Lang::EnUs,
        &store,
    );
    assert_eq!(frame.images.len(), 1);
    assert!(frame.rows[1][0].image.is_some());
}

#[test]
fn dimmed_moves_colors_toward_the_background() {
    let session = session_with("\x1b[31;44mR\x1b[0m plain");
    let mut frame = capture(&session, &Palette::default(), true);
    frame.cursor = Some(FrameCursor {
        column: 0,
        line: 0,
        shape: CursorShape::Beam,
        color: Rgb {
            r: 255,
            g: 255,
            b: 255,
        },
    });
    let background = frame.background;
    // Dimming by zero changes nothing.
    assert_eq!(frame.clone().dimmed(0.0), frame);
    let toward = |color: Rgb| blend(color, background, 0.3);
    let dimmed = frame.clone().dimmed(0.3);

    let (cell, before) = (dimmed.rows[0][0], frame.rows[0][0]);
    assert_eq!((cell.fg, cell.bg), (toward(before.fg), toward(before.bg)));
    assert_ne!(cell.fg, before.fg);
    // Default-background cells keep the background, so they still draw no rect.
    assert_eq!(dimmed.rows[0][5].bg, background);
    assert_eq!(dimmed.background, background);
    assert_eq!(
        dimmed.block_colors.card_tint,
        toward(frame.block_colors.card_tint)
    );
    assert_eq!(
        dimmed.block_colors.failure,
        toward(frame.block_colors.failure)
    );
    assert_eq!(
        dimmed.cursor.unwrap().color,
        toward(Rgb {
            r: 255,
            g: 255,
            b: 255
        })
    );
    // Text and layout are untouched.
    assert_eq!(texts(&dimmed), texts(&frame));
    assert_eq!(dimmed.row_tops, frame.row_tops);
}

#[test]
fn captures_text_and_dimensions() {
    let frame = capture(&session_with("hello\r\nworld"), &Palette::default(), true);
    assert_eq!((frame.rows[0].len(), frame.rows.len()), (10, 2));
    assert_eq!(row_text(&frame, 0), "hello     ");
    assert_eq!(row_text(&frame, 1), "world     ");
}

#[test]
fn applies_sgr_attributes() {
    let p = Palette::default();
    let frame = capture(
        &session_with("\x1b[1;31mR\x1b[0m\x1b[4mU\x1b[0m\x1b[48;2;1;2;3mX"),
        &p,
        true,
    );
    let r = frame.rows[0][0];
    assert!(r.bold);
    assert_eq!(r.fg, p.indexed[1]);
    assert!(frame.rows[0][1].underline);
    assert!(!frame.rows[0][1].bold);
    // Truecolor background.
    assert_eq!(frame.rows[0][2].bg, Rgb { r: 1, g: 2, b: 3 });
}

#[test]
fn block_cursor_is_baked_into_cell() {
    let p = Palette::default();
    let frame = capture(&session_with("ab"), &p, true);
    assert_eq!(frame.cursor, None);
    assert_eq!(frame.rows[0][2].bg, p.cursor);
    assert_eq!(frame.rows[0][2].fg, p.cursor_text);
}

#[test]
fn hidden_cursor_is_not_drawn() {
    let p = Palette::default();
    let frame = capture(&session_with("\x1b[?25l"), &p, true);
    assert_eq!(frame.cursor, None);
    assert_eq!(frame.rows[0][0].bg, p.background);
}

fn capture_blink(session: &Session, focused: bool, cursor_visible: bool) -> Frame {
    let rows = view_rows(session);
    Frame::capture(
        &session.term,
        &session.timeline,
        &rows,
        &Palette::default(),
        focused,
        cursor_visible,
        &BlockSelection::default(),
    )
}

#[test]
fn the_blink_phase_hides_the_cursor_of_a_focused_pane_only() {
    let p = Palette::default();
    let block = capture_blink(&session_with("ab"), true, false);
    assert_eq!(block.cursor, None);
    assert_eq!(block.rows[0][2].bg, p.background);

    let beam = capture_blink(&session_with("ab\x1b[5 q"), true, false);
    assert_eq!(beam.cursor, None);
    let beam = capture_blink(&session_with("ab\x1b[5 q"), true, true);
    assert_eq!(
        beam.cursor.expect("cursor visible").shape,
        CursorShape::Beam
    );

    // Unfocused, the cursor is hollow in both phases.
    for cursor_visible in [true, false] {
        let frame = capture_blink(&session_with("ab"), false, cursor_visible);
        let cursor = frame.cursor.expect("cursor visible");
        assert_eq!((cursor.column, cursor.line), (2, 0), "{cursor_visible}");
        assert_eq!(cursor.shape, CursorShape::HollowBlock, "{cursor_visible}");
    }
}

#[test]
fn ligature_break_follows_the_cursor_whatever_the_blink_and_focus() {
    let session = session_with("ab");
    for (focused, cursor_visible) in [(true, true), (true, false), (false, false)] {
        let frame = capture_blink(&session, focused, cursor_visible);
        assert_eq!(
            frame.ligature_break,
            Some((0, 2)),
            "{focused} {cursor_visible}"
        );
    }
}

#[test]
fn ligature_break_is_unset_when_the_cursor_is_hidden_or_out_of_view() {
    let hidden = capture(&session_with("\x1b[?25l"), &Palette::default(), true);
    assert_eq!(hidden.ligature_break, None);

    let mut session = session_with("1\r\n2\r\n3\r\n4\r\n5");
    let id = session.timeline.current().id;
    view::scroll_block(&mut session.timeline, &session.term, id, 3, 2);
    let scrolled = capture(&session, &Palette::default(), true);
    assert_eq!(scrolled.ligature_break, None);
}

fn select<L>(term: &mut Term<L>, start: (i32, usize), end: (i32, usize)) {
    let start = Point::new(Line(start.0), Column(start.1));
    let end = Point::new(Line(end.0), Column(end.1));
    let mut selection = Selection::new(SelectionType::Simple, start, Side::Left);
    selection.update(end, Side::Right);
    term.selection = Some(selection);
}

#[test]
fn selected_cells_use_the_selection_background() {
    let p = Palette::default();
    assert_eq!(p.selection_foreground, None);
    let mut session = session_with("\x1b[31mhe\x1b[0mllo\r\n");
    select(&mut session.term, (0, 1), (0, 2));
    let frame = capture(&session, &p, true);
    // Each cell keeps its own foreground.
    assert_eq!(frame.rows[0][1].fg, p.indexed[1]);
    assert_eq!(frame.rows[0][2].fg, p.foreground);
    for column in [1, 2] {
        assert_eq!(frame.rows[0][column].bg, p.selection_background);
    }
    for column in [0, 3] {
        assert_eq!(frame.rows[0][column].bg, p.background);
    }

    // A selection foreground overrides the one of the selected cells only.
    let white = Rgb {
        r: 255,
        g: 255,
        b: 255,
    };
    let p = Palette {
        selection_foreground: Some(white),
        ..p
    };
    let frame = capture(&session, &p, true);
    assert_eq!(frame.rows[0][1].fg, white);
    assert_eq!(frame.rows[0][0].fg, p.indexed[1]);
}

#[test]
fn selected_wide_char_is_fully_highlighted() {
    let p = Palette::default();
    let mut session = session_with("x日\r\n");
    select(&mut session.term, (0, 1), (0, 1));
    let frame = capture(&session, &p, true);
    assert!(frame.rows[0][2].spacer);
    for column in [1, 2] {
        assert_eq!(frame.rows[0][column].bg, p.selection_background);
    }
    assert_eq!(frame.rows[0][0].bg, p.background);

    // Selecting only the spacer highlights the whole character too.
    select(&mut session.term, (0, 2), (0, 2));
    let frame = capture(&session, &p, true);
    for column in [1, 2] {
        assert_eq!(frame.rows[0][column].bg, p.selection_background);
    }
}

#[test]
fn block_cursor_wins_over_selection() {
    let p = Palette::default();
    let mut session = session_with("ab");
    select(&mut session.term, (0, 0), (0, 4));
    let frame = capture(&session, &p, true);
    assert_eq!(frame.rows[0][2].bg, p.cursor);
    assert_eq!(frame.rows[0][2].fg, p.cursor_text);
    assert_eq!(frame.rows[0][1].bg, p.selection_background);
}

#[test]
fn wide_chars_mark_spacer() {
    let frame = capture(&session_with("日x"), &Palette::default(), true);
    assert_eq!(frame.rows[0][0].c, '日');
    assert!(frame.rows[0][1].spacer);
    assert_eq!(frame.rows[0][2].c, 'x');
}

#[test]
fn scrolled_block_shows_older_rows_and_hides_the_cursor() {
    let mut session = session_with("1\r\n2\r\n3\r\n4\r\n5");
    let id = session.timeline.current().id;
    view::scroll_block(&mut session.timeline, &session.term, id, 3, 2);
    let frame = capture(&session, &Palette::default(), false);
    assert_eq!(texts(&frame), ["2", "3"]);
    assert_eq!(frame.cursor, None);
}

#[test]
fn selection_follows_scrolled_rows() {
    let p = Palette::default();
    let mut session = session_with("1\r\n2\r\n3\r\n4\r\n5");
    // Grid line -1 holds "2", history line of the live grid.
    select(&mut session.term, (-1, 0), (-1, 0));
    let id = session.timeline.current().id;
    view::scroll_block(&mut session.timeline, &session.term, id, 3, 2);
    let frame = capture(&session, &p, true);
    assert_eq!(texts(&frame), ["2", "3"]);
    assert_eq!(frame.rows[0][0].bg, p.selection_background);
    assert_eq!(frame.rows[1][0].bg, p.background);
}

fn card(rows: Range<usize>, status: Option<Status>, chevron: Option<Fold>) -> Card {
    Card {
        rows,
        clipped_top: false,
        bar: None,
        buttons: None,
        checkbox: None,
        status,
        chevron,
        bookmark: None,
        assistant: None,
        reconnect: None,
        fold_progress: 1.0,
        selected: false,
        status_bar_hovered: false,
        scroll: None,
        progress: None,
        host: None,
    }
}

#[test]
fn without_signals_the_session_is_one_neutral_card() {
    let frame = capture(&session_with("hello\r\nworld"), &Palette::default(), true);
    assert_eq!(frame.decorations, vec![RowDecoration::default(); 2]);
    assert_eq!(frame.cards, [card(0..2, None, None)]);
}

/// Two finished commands ("ls" printing "out", "false" printing nothing), then a
/// prompt, in a 10x8 session.
fn two_blocks() -> Session {
    let mut session = Session::sized(10, 8, 1000);
    session.command("ls", &["out"], 0);
    session.command("false", &[], 1);
    session.feed("$ ");
    session
}

fn underlined(frame: &Frame) -> Vec<String> {
    frame
        .rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|c| if c.underline { 'u' } else { '.' })
                .collect()
        })
        .collect()
}

#[test]
fn the_hovered_link_range_is_underlined_across_wrapped_rows() {
    let session = session_with("ab https://x.y/z");
    let rows = view_rows(&session);
    let mut frame = capture(&session, &Palette::default(), true);
    let range = Point::new(Line(0), Column(3))..=Point::new(Line(1), Column(5));
    frame.underline_link(&rows, RowSource::Live, &range);
    assert_eq!(underlined(&frame), ["...uuuuuuu", "uuuuuu...."]);
}

#[test]
fn the_hovered_link_only_underlines_its_own_source() {
    let session = two_blocks();
    let rows = view_rows(&session);
    let mut frame = capture(&session, &Palette::default(), true);
    let range = Point::new(Line(0), Column(0))..=Point::new(Line(0), Column(2));
    frame.underline_link(&rows, RowSource::Output(BlockId(0)), &range);
    assert_eq!(
        underlined(&frame),
        ["..........", "uuu.......", "..........", ".........."]
    );
}

const MATCH_BG: Rgb = Rgb { r: 1, g: 2, b: 3 };
const CURRENT_BG: Rgb = Rgb { r: 4, g: 5, b: 6 };

fn search_colors() -> UiColors {
    let mut colors = UiColors::uniform(Rgb { r: 9, g: 9, b: 9 });
    colors.search_match_background = MATCH_BG;
    colors.search_current_background = CURRENT_BG;
    colors
}

/// Each cell: `m` on a match background, `c` on the current one, `.` otherwise.
fn highlighted(frame: &Frame) -> Vec<String> {
    frame
        .rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|c| match c.bg {
                    MATCH_BG => 'm',
                    CURRENT_BG => 'c',
                    _ => '.',
                })
                .collect()
        })
        .collect()
}

fn span(line: i32, first: usize, last: usize) -> RangeInclusive<Point> {
    Point::new(Line(line), Column(first))..=Point::new(Line(line), Column(last))
}

const LABEL_FG: Rgb = Rgb {
    r: 200,
    g: 200,
    b: 200,
};
const LABEL_BG: Rgb = Rgb {
    r: 10,
    g: 20,
    b: 30,
};
const TARGET_BG: Rgb = Rgb {
    r: 11,
    g: 21,
    b: 31,
};
const CHECKED_BG: Rgb = Rgb {
    r: 12,
    g: 22,
    b: 32,
};

fn hint_colors() -> UiColors {
    let mut colors = UiColors::uniform(Rgb { r: 9, g: 9, b: 9 });
    colors.hint_label_foreground = LABEL_FG;
    colors.hint_label_background = LABEL_BG;
    colors.hint_target_background = TARGET_BG;
    colors.hint_checked_background = CHECKED_BG;
    colors
}

fn hint(first: usize, last: usize, label: Option<&str>, typed: usize) -> HintLabel {
    HintLabel {
        source: RowSource::Live,
        range: span(0, first, last),
        label: label.map(str::to_owned),
        typed,
        checked: false,
        marked: false,
    }
}

fn with_labels(text: &str, labels: Vec<HintLabel>) -> Frame {
    let session = session_with(text);
    let rows = view_rows(&session);
    let mut frame = capture(&session, &Palette::default(), true);
    frame.with_hints(&rows, &HintView { labels }, &hint_colors());
    frame
}

/// Each cell: `t` a target, `c` a checked one, `.` otherwise.
fn hinted(frame: &Frame) -> String {
    frame.rows[0]
        .iter()
        .map(|c| match c.bg {
            TARGET_BG => 't',
            CHECKED_BG => 'c',
            _ => '.',
        })
        .collect()
}

fn text_of(frame: &Frame) -> String {
    frame.rows[0].iter().map(|c| c.c).collect()
}

/// Column and text of each badge.
fn badges(frame: &Frame) -> Vec<(isize, String)> {
    frame
        .badges
        .iter()
        .map(|b| (b.column, b.text.iter().map(|&(c, _)| c).collect()))
        .collect()
}

#[test]
fn a_hint_label_goes_before_its_target_without_moving_the_text() {
    let frame = with_labels("ab 12345", vec![hint(3, 7, Some("a"), 0)]);
    assert_eq!(text_of(&frame), "ab 12345  ");
    assert_eq!(hinted(&frame), "...ttttt..");
    assert_eq!(badges(&frame), [(2, "a".to_owned())]);
    assert_eq!(frame.badges[0].background, LABEL_BG);
    assert_eq!(frame.cursor, None);
}

#[test]
fn a_hint_label_takes_the_margin_or_else_covers_its_target() {
    // The margin counts as a blank cell.
    let frame = with_labels("12345", vec![hint(0, 4, Some("a"), 0)]);
    assert_eq!(badges(&frame), [(-1, "a".to_owned())]);
    // Two letters after one blank cell: one of them on the target.
    let frame = with_labels("x 12345", vec![hint(2, 6, Some("ab"), 0)]);
    assert_eq!(badges(&frame), [(1, "ab".to_owned())]);
    // Text glued to the target: the label covers its start.
    let frame = with_labels("(12345", vec![hint(1, 5, Some("a"), 0)]);
    assert_eq!(badges(&frame), [(1, "a".to_owned())]);
}

#[test]
fn hint_labels_of_a_row_do_not_overlap() {
    let labels = vec![hint(0, 1, Some("ab"), 0), hint(3, 4, Some("cd"), 0)];
    let frame = with_labels("12 34", labels);
    assert_eq!(
        badges(&frame),
        [(-1, "ab".to_owned()), (2, "cd".to_owned())]
    );
}

#[test]
fn the_text_out_of_the_hint_targets_is_dimmed() {
    let session = session_with("ab 12345");
    let rows = view_rows(&session);
    let plain = capture(&session, &Palette::default(), true);
    let mut frame = plain.clone();
    let labels = vec![hint(3, 7, None, 0)];
    frame.with_hints(&rows, &HintView { labels }, &hint_colors());
    assert_ne!(frame.rows[0][0].fg, plain.rows[0][0].fg);
    assert_eq!(frame.rows[0][3].fg, plain.rows[0][3].fg);
}

#[test]
fn typed_hint_letters_are_dimmed() {
    let frame = with_labels("12345", vec![hint(0, 4, Some("as"), 1)]);
    let [typed, left] = [frame.badges[0].text[0].1, frame.badges[0].text[1].1];
    assert_eq!(typed, blend(LABEL_FG, LABEL_BG, HINT_TYPED_DIM));
    assert_eq!(left, LABEL_FG);
}

#[test]
fn a_checked_target_is_marked_with_or_without_a_label() {
    let mut labelled = hint(2, 4, Some("a"), 0);
    labelled.checked = true;
    labelled.marked = true;
    let mut unlabelled = hint(7, 9, None, 0);
    unlabelled.checked = true;
    unlabelled.marked = true;
    let frame = with_labels("  345  890", vec![labelled, unlabelled]);
    assert_eq!(hinted(&frame), "..ccc..ccc");
    assert_eq!(badges(&frame), [(0, "✓a".to_owned()), (6, "✓".to_owned())]);
    assert_eq!(frame.badges[0].background, HINT_CHECKED_BADGE);
}

#[test]
fn checking_a_target_leaves_its_label_in_place() {
    // One blank cell before the target, then none before the margin.
    for (text, first, column) in [("x(12", 2, 2), ("12", 0, -1)] {
        let mut label = hint(first, first + 1, Some("a"), 0);
        let plain = with_labels(text, vec![label.clone()]);
        assert_eq!(badges(&plain), [(column, "a".to_owned())], "{text}");
        label.checked = true;
        label.marked = true;
        let checked = with_labels(text, vec![label]);
        assert_eq!(badges(&checked), [(column - 1, "✓a".to_owned())], "{text}");
    }
}

#[test]
fn a_target_starting_above_the_view_is_labelled_on_its_first_visible_row() {
    let session = session_with("x");
    let rows = view_rows(&session);
    let mut frame = capture(&session, &Palette::default(), true);
    let mut label = hint(5, 0, Some("a"), 0);
    label.range = Point::new(Line(-1), Column(5))..=Point::new(Line(0), Column(0));
    frame.with_hints(
        &rows,
        &HintView {
            labels: vec![label],
        },
        &hint_colors(),
    );
    assert_eq!((frame.badges[0].row, frame.badges[0].column), (0, -1));
}

#[test]
fn a_hint_of_a_source_missing_from_the_view_changes_nothing() {
    let mut label = hint(0, 2, Some("a"), 0);
    label.source = RowSource::Output(BlockId(0));
    let frame = with_labels("123", vec![label]);
    assert_eq!(hinted(&frame), "..........");
    assert!(frame.badges.is_empty());
}

#[test]
fn search_matches_get_their_background_and_the_current_one_its_own() {
    let session = session_with("foo bar foo");
    let rows = view_rows(&session);
    let mut frame = capture(&session, &Palette::default(), true);
    let before = frame.clone();
    let matches = [
        (RowSource::Live, span(0, 0, 2)),
        (RowSource::Live, span(0, 8, 9)),
    ];
    frame.highlight_matches(&rows, &matches, Some(1), &search_colors());
    assert_eq!(highlighted(&frame), ["mmm.....cc", ".........."]);
    // Only the backgrounds change: the text keeps its colors.
    for (row, old) in frame.rows.iter().zip(&before.rows) {
        for (cell, old) in row.iter().zip(old) {
            assert_eq!((cell.c, cell.fg), (old.c, old.fg));
        }
    }
}

fn highlight(source: RowSource, range: RangeInclusive<Point>, color: TriggerColor) -> Highlight {
    Highlight {
        source,
        range,
        color,
    }
}

#[test]
fn triggers_tint_the_background_and_the_last_one_wins() {
    let session = session_with("foo bar");
    let rows = view_rows(&session);
    let palette = Palette::default();
    let mut frame = capture(&session, &palette, true);
    let before = frame.clone();
    let highlights = [
        highlight(RowSource::Live, span(0, 0, 6), TriggerColor::Red),
        highlight(RowSource::Live, span(0, 4, 6), TriggerColor::Green),
    ];
    frame.highlight_triggers(&rows, &highlights, &palette);
    let tint = |color| blend(before.rows[0][0].bg, palette.named(color), TRIGGER_TINT);
    assert_eq!(frame.rows[0][0].bg, tint(NamedColor::Red));
    assert_eq!(frame.rows[0][4].bg, tint(NamedColor::Green));
    assert_eq!(frame.rows[0][7], before.rows[0][7]);
    assert_eq!(frame.rows[0][0].fg, before.rows[0][0].fg);
}

#[test]
fn the_search_paints_over_the_triggers() {
    let session = session_with("foo bar");
    let rows = view_rows(&session);
    let palette = Palette::default();
    let mut frame = capture(&session, &palette, true);
    let line = highlight(RowSource::Live, span(0, 0, 6), TriggerColor::Red);
    frame.highlight_triggers(&rows, &[line], &palette);
    frame.highlight_matches(
        &rows,
        &[(RowSource::Live, span(0, 0, 2))],
        None,
        &search_colors(),
    );
    assert_eq!(highlighted(&frame)[0], "mmm.......");
}

#[test]
fn a_search_match_is_highlighted_across_wrapped_rows() {
    let session = session_with("ab foo-barbaz");
    let rows = view_rows(&session);
    let mut frame = capture(&session, &Palette::default(), true);
    let range = Point::new(Line(0), Column(3))..=Point::new(Line(1), Column(2));
    frame.highlight_matches(&rows, &[(RowSource::Live, range)], None, &search_colors());
    assert_eq!(highlighted(&frame), ["...mmmmmmm", "mmm......."]);
}

#[test]
fn a_search_match_of_a_source_missing_from_the_view_changes_nothing() {
    let session = two_blocks();
    let rows = view_rows(&session);
    let mut frame = capture(&session, &Palette::default(), true);
    let before = frame.clone();
    let matches = [
        (RowSource::Output(BlockId(7)), span(0, 0, 2)),
        (RowSource::Header(BlockId(9)), span(0, 0, 2)),
    ];
    frame.highlight_matches(&rows, &matches, Some(0), &search_colors());
    assert_eq!(frame, before);
    // The same range in a source of the view is highlighted, on its rows only.
    let matches = [(RowSource::Output(BlockId(0)), span(0, 0, 2))];
    frame.highlight_matches(&rows, &matches, Some(0), &search_colors());
    assert_eq!(
        highlighted(&frame),
        ["..........", "ccc.......", "..........", ".........."]
    );
}

#[test]
fn rows_come_from_frozen_and_live_sources() {
    let session = two_blocks();
    let rows = view_rows(&session);
    let sources: Vec<RowSource> = rows.iter().map(|row| row.source).collect();
    assert_eq!(
        sources,
        [
            RowSource::Header(BlockId(0)),
            RowSource::Output(BlockId(0)),
            RowSource::Header(BlockId(1)),
            RowSource::Live,
        ]
    );
    let frame = capture(&session, &Palette::default(), true);
    assert_eq!(texts(&frame), ["$ ls", "out", "$ false", "$"]);
    // The cursor is on the live row.
    assert_eq!(frame.rows[3][2].bg, Palette::default().cursor);
}

#[test]
fn cards_of_finished_failed_and_active_prompt_blocks() {
    let frame = capture(&two_blocks(), &Palette::default(), true);
    assert_eq!(
        frame.cards,
        vec![
            // A finished block with output: an unfolded chevron.
            card(0..2, Some(Status::Success), Some(Fold::Unfolded)),
            // No output: no chevron.
            card(2..3, Some(Status::Failure(1)), None),
            // The active prompt: a neutral card.
            card(3..4, None, None),
        ]
    );
    assert!(frame.decorations.iter().all(|d| d.summary.is_none()));
    let p = Palette::default();
    assert_eq!(frame.block_colors.success, p.indexed[2]);
    assert_eq!(frame.block_colors.failure, p.indexed[1]);
    assert_eq!(frame.block_colors.running, p.indexed[3]);
    assert_eq!(frame.block_colors.dim, p.named(NamedColor::DimForeground));
    assert_eq!(frame.block_colors.card_tint, p.foreground);
}

#[test]
fn blend_moves_each_channel_toward_the_target() {
    let black = Rgb { r: 0, g: 0, b: 0 };
    let white = Rgb {
        r: 255,
        g: 255,
        b: 255,
    };
    assert_eq!(blend(black, white, 0.0), black);
    assert_eq!(blend(black, white, 1.0), white);
    assert_eq!(
        blend(black, white, 0.06),
        Rgb {
            r: 15,
            g: 15,
            b: 15
        }
    );
    assert_eq!(
        blend(white, black, 0.14),
        Rgb {
            r: 219,
            g: 219,
            b: 219
        }
    );
}

#[test]
fn card_of_a_block_continuing_above_the_view_is_clipped() {
    let mut session = Session::sized(10, 4, 100);
    session.command("seq", &["1", "2", "3"], 0);
    session.feed("$ ");
    let frame = capture(&session, &Palette::default(), true);
    // The block's header and first rows are above the view: no chevron. Capped at
    // 3 rows, it shows its last 2 output rows of 3: a scroll indicator.
    assert_eq!(texts(&frame), ["2", "3", "$"]);
    assert_eq!(
        frame.cards,
        vec![
            Card {
                clipped_top: true,
                bar: None,
                buttons: None,
                checkbox: None,
                scroll: Some(ScrollBar {
                    rows: 0..2,
                    start: 1.0 / 3.0,
                    length: 2.0 / 3.0,
                }),
                ..card(0..2, Some(Status::Success), None)
            },
            card(2..3, None, None),
        ]
    );
}

/// A finished `seq` printing 1 to 6 then a prompt, in a 10x6 session: capped at 5
/// rows, the block shows its header and its last 4 output rows of 6; with the
/// prompt's card below, its header is above the view.
fn tall_block() -> Session {
    let mut session = Session::sized(10, 6, 100);
    session.command("seq", &["1", "2", "3", "4", "5", "6"], 0);
    session.feed("$ ");
    session
}

#[test]
fn scroll_indicator_beside_the_output_of_a_capped_block() {
    let mut session = tall_block();
    let frame = capture(&session, &Palette::default(), true);
    assert_eq!(texts(&frame), ["3", "4", "5", "6", "$"]);
    let bar = ScrollBar {
        rows: 0..4,
        start: 2.0 / 6.0,
        length: 4.0 / 6.0,
    };
    assert_eq!(frame.cards[0].scroll, Some(bar.clone()));
    // The prompt's card does not scroll.
    assert_eq!(frame.cards[1].scroll, None);

    // Scrolled to its top, the whole block is revealed, its command back at the
    // top, and the thumb moves up beside the output rows.
    let lines = session.term.screen_lines();
    view::scroll_block(&mut session.timeline, &session.term, BlockId(0), lines, 5);
    let frame = capture(&session, &Palette::default(), true);
    assert_eq!(texts(&frame), ["$ seq", "1", "2", "3", "4"]);
    assert_eq!(
        frame.cards[0].scroll,
        Some(ScrollBar {
            rows: 1..5,
            start: 0.0,
            ..bar
        })
    );
}

#[test]
fn no_scroll_indicator_on_a_folded_block() {
    let mut session = tall_block();
    session.timeline.toggle_fold(BlockId(0));
    let frame = capture(&session, &Palette::default(), true);
    assert!(frame.cards.iter().all(|card| card.scroll.is_none()));
}

#[test]
fn scroll_indicator_on_the_live_output_of_a_tall_current_block() {
    // No signal: one block holding the whole session, capped at 2 rows of 3 lines.
    let frame = capture(
        &session_with("1\r\n2\r\n3\r\n4\r\n5"),
        &Palette::default(),
        true,
    );
    assert_eq!(
        frame.cards[0].scroll,
        Some(ScrollBar {
            rows: 0..2,
            start: 3.0 / 5.0,
            length: 2.0 / 5.0,
        })
    );
}

#[test]
fn block_selection_marks_the_card_of_the_selected_block() {
    let session = two_blocks();
    let p = Palette::default();
    for (id, expected) in [
        (BlockId(0), [true, false, false]),
        // The current block.
        (session.timeline.current().id, [false, false, true]),
        // A block no longer in the timeline.
        (BlockId(7), [false, false, false]),
    ] {
        let frame = capture_selected(&session, Some(id));
        let selected: Vec<_> = frame.cards.iter().map(|card| card.selected).collect();
        assert_eq!(selected, expected, "{id:?}");
        // Its cells are not highlighted.
        assert!(
            frame
                .rows
                .iter()
                .flatten()
                .all(|cell| cell.bg != p.selection_background),
            "{id:?}"
        );
    }
}

#[test]
fn every_block_of_the_selection_has_a_selected_card() {
    let mut session = Session::sized(20, 10, 1000);
    session.command("a", &["1"], 0);
    session.command("b", &["2"], 0);
    session.command("c", &["3"], 0);
    session.feed("$ ");
    let mut selection = BlockSelection::default();
    for id in [0, 2] {
        selection.press(&session.timeline, BlockId(id), false, true);
    }
    let frame = capture_selection(&session, &selection);
    let selected: Vec<bool> = frame.cards.iter().map(|card| card.selected).collect();
    assert_eq!(selected, [true, false, true, false]);
}

#[test]
fn selection_in_a_frozen_block_highlights_its_cells() {
    let mut session = two_blocks();
    let output = &mut session.timeline.block_mut(BlockId(0)).unwrap().output;
    select(output, (0, 0), (0, 1));
    let p = Palette::default();
    let frame = capture(&session, &p, true);
    assert_eq!(frame.rows[1][0].bg, p.selection_background);
    assert_eq!(frame.rows[1][1].bg, p.selection_background);
    assert_eq!(frame.rows[1][2].bg, p.background);
    // Same lines in other sources are not highlighted.
    assert_eq!(frame.rows[0][0].bg, p.background);
    assert_eq!(frame.rows[2][0].bg, p.background);
}

#[test]
fn folded_block_shows_a_summary_row_and_a_folded_chevron() {
    let mut session = Session::sized(10, 8, 1000);
    session.command("seq", &["1", "2", "3"], 0);
    session.feed("$ ");
    session.timeline.toggle_fold(BlockId(0));
    let frame = capture(&session, &Palette::default(), true);
    assert_eq!(texts(&frame), ["$ seq", "", "$"]);
    assert_eq!(
        frame.cards,
        [
            card(0..2, Some(Status::Success), Some(Fold::Folded)),
            card(2..3, None, None)
        ]
    );
    let summaries: Vec<_> = frame.decorations.iter().map(|d| d.summary).collect();
    assert_eq!(summaries, [None, Some(3), None]);
}

#[test]
fn the_card_of_a_prompt_with_leading_blank_rows_is_not_clipped() {
    let mut session = Session::sized(10, 6, 100);
    session.feed(&format!("$ a\r\n{}a1\r\n{}\r\n$ ", start("a"), end(0)));
    let frame = capture(&session, &Palette::default(), true);
    assert_eq!(texts(&frame), ["$ a", "a1", "$"]);
    assert_eq!(frame.cards[1], card(2..3, None, None));
}

#[test]
fn the_bookmark_icon_shows_on_a_marked_card_and_is_offered_on_the_hovered_one() {
    let mut session = Session::sized(10, 8, 1000);
    session.command("ls", &["out"], 0);
    session.command("pwd", &["out"], 0);
    session.feed("$ ");
    session.timeline.add_bookmark(BlockId(0));
    let current = session.timeline.current().id;
    let rows = view_rows(&session);
    let (term, timeline) = (&session.term, &session.timeline);
    let (_, mut cards) = marks(term, timeline, &rows);
    let shown = |cards: &[Card]| cards.iter().map(|c| c.bookmark.clone()).collect::<Vec<_>>();
    assert_eq!(
        shown(&cards),
        [Some(BookmarkMark::Set { name: None }), None, None]
    );
    // The prompt cannot be marked, a marked block stays filled.
    offer_bookmark(&mut cards, timeline, &rows, current);
    offer_bookmark(&mut cards, timeline, &rows, BlockId(0));
    offer_bookmark(&mut cards, timeline, &rows, BlockId(1));
    assert_eq!(
        shown(&cards),
        [
            Some(BookmarkMark::Set { name: None }),
            Some(BookmarkMark::Offered),
            None
        ]
    );
    let prompt = cards[2].rows.start;
    assert!(has_bookmark_control(term, timeline, &rows, 0));
    assert!(!has_bookmark_control(term, timeline, &rows, 1));
    assert!(!has_bookmark_control(term, timeline, &rows, prompt));
}

#[test]
fn has_chevron_only_on_the_first_row_of_a_card_with_one() {
    let session = two_blocks();
    let rows = view_rows(&session);
    let (term, timeline) = (&session.term, &session.timeline);
    assert!(has_chevron(term, timeline, &rows, 0));
    assert!(!has_chevron(term, timeline, &rows, 1));
    assert!(!has_chevron(term, timeline, &rows, 2));
    assert!(!has_chevron(term, timeline, &rows, 3));
}

#[test]
fn running_block_has_a_running_card_and_no_chevron() {
    let mut session = Session::sized(10, 6, 100);
    session.feed(&format!("$ yes\r\n{}y\r\ny\r\n", start("yes")));
    let frame = capture(&session, &Palette::default(), true);
    assert_eq!(texts(&frame), ["$ yes", "y", "y", ""]);
    assert_eq!(frame.cards, [card(0..4, Some(Status::Running), None)]);
    session.feed(&end(0));
    let frame = capture(&session, &Palette::default(), true);
    assert_eq!(frame.cards[0].status, Some(Status::Success));
}

fn indeterminate() -> ProgressView {
    ProgressView {
        state: crate::terminal::progress::ProgressState::Indeterminate,
        value: 0,
        offset: 0.5,
    }
}

#[test]
fn progress_goes_on_the_card_of_the_running_block() {
    let mut session = two_blocks();
    session.feed(&format!("$ yes\r\n{}y\r\n", start("yes")));
    let mut frame = capture(&session, &Palette::default(), true);
    frame.show_progress(indeterminate(), 3.0);
    let running: Vec<_> = frame
        .cards
        .iter()
        .map(|card| (card.status, card.progress.is_some()))
        .filter(|(_, shown)| *shown)
        .collect();
    assert_eq!(running, [(Some(Status::Running), true)]);
    assert_eq!(frame.progress_thickness, 3.0);

    // Without a running block, nothing is shown.
    let mut frame = capture(&two_blocks(), &Palette::default(), true);
    frame.show_progress(indeterminate(), 3.0);
    assert!(frame.cards.iter().all(|card| card.progress.is_none()));
    assert_eq!(frame.progress_thickness, 0.0);
}

#[test]
fn progress_colors_come_from_the_palette_and_dim_with_the_frame() {
    let p = Palette::default();
    let frame = capture(&two_blocks(), &p, true);
    assert_eq!(
        frame.progress_colors,
        ProgressColors::resolve(&p, &Colors::default())
    );
    let dimmed = frame.clone().dimmed(0.5);
    assert_eq!(
        dimmed.progress_colors.error,
        blend(frame.progress_colors.error, frame.background, 0.5)
    );
}

#[test]
fn a_name_takes_the_free_cells_and_at_least_a_third_of_the_row() {
    let label = |name, used| name_label(name, used, 30);
    assert_eq!(label("build", 4), Some((25, "build".to_owned())));
    // Content up to the edge leaves a third of the row.
    assert_eq!(
        label("a very long bookmark name", 30),
        Some((20, "a very lo…".to_owned()))
    );
    // Free room beyond a third is used.
    assert_eq!(
        label("a very long bookmark name", 2),
        Some((5, "a very long bookmark name".to_owned()))
    );
    // Wide characters take two cells and are never cut in two.
    assert_eq!(name_label("漢漢漢", 0, 4), Some((1, "漢…".to_owned())));
    assert_eq!(name_label("", 0, 30), None);
    assert_eq!(name_label("x", 0, 1), None);
    assert_eq!(name_label("x", 0, 2), Some((1, "x".to_owned())));
}

#[test]
fn a_folded_block_keeps_its_name_and_answers_under_it() {
    let mut session = Session::new(100);
    session.command("echo hello", &["hello"], 0);
    let id = BlockId(0);
    session.timeline.name_bookmark(id, "build");
    session.timeline.toggle_fold(id);
    let view = view_rows(&session);
    let (_, cards) = marks(&session.term, &session.timeline, &view);
    assert_eq!(
        cards[0].bookmark,
        Some(BookmarkMark::Set {
            name: Some("build".into())
        })
    );
    let columns = session.term.columns();
    let under = |row, column| {
        bookmark_name_under(&session.term, &session.timeline, &view, row, column, false)
    };
    assert_eq!(under(0, columns - 1), Some(id));
    assert_eq!(under(0, columns - 5), Some(id));
    assert_eq!(under(0, columns - 6), None);
    assert_eq!(under(1, columns - 1), None);
}

#[test]
fn the_structured_view_label_sits_on_the_last_header_row() {
    let mut session = Session::sized(40, 10, 1000);
    session.timeline.set_filter_label("Filter:");
    session.command("cat", &["{\"a\": 1}"], 0);
    let queued = session.timeline.queue_detection([BlockId(0)]);
    let (format, data) =
        crate::timeline::structured::detect::detect(&queued[0].1).expect("structured");
    session.timeline.set_detection(
        BlockId(0),
        Detection::Found(format, Arc::new(data), WARN_SIZE + 1),
    );
    let view = view::rows(&session.timeline, &session.term, 10);
    let (decorations, _) = marks(&session.term, &session.timeline, &view);
    let badge = Badge {
        format,
        open: false,
        warn: true,
    };
    assert_eq!(decorations[0].badge, Some(badge));
    assert!(decorations[1..].iter().all(|d| d.badge.is_none()));
    assert_eq!(badge.label(Lang::EnUs), "JSON ⚠");

    // "$ cat", a space, then the label.
    let under = |column| {
        badge_under(
            &session.term,
            &session.timeline,
            &view,
            0,
            column,
            Lang::EnUs,
            false,
        )
        .map(|(id, _)| id)
    };
    assert_eq!(under(5), None);
    assert_eq!(under(6), Some(BlockId(0)));
    assert_eq!(under(11), Some(BlockId(0)));
    assert_eq!(under(12), None);

    assert!(session.timeline.toggle_structured(BlockId(0), 40));
    let view = view::rows(&session.timeline, &session.term, 10);
    let (decorations, _) = marks(&session.term, &session.timeline, &view);
    assert_eq!(
        decorations[0].badge.map(|badge| badge.label(Lang::Fr)),
        Some("Texte ⚠".to_owned())
    );
}

#[test]
fn a_running_command_has_its_label_on_its_header() {
    use crate::timeline::structured::detect::detect;
    use std::time::Instant;

    let mut session = Session::sized(40, 10, 1000);
    session.feed(&format!("$ cat\r\n{}a,b\r\n1,2\r\n", start("cat")));
    let (id, text, _) = session
        .timeline
        .queue_live(&session.term, Instant::now())
        .expect("queued");
    let (format, data) = detect(&text).expect("table");
    session.timeline.set_live_detection(
        id,
        Detection::Found(format, Arc::new(data), text.len()),
        40,
    );
    let view = view::rows(&session.timeline, &session.term, 10);
    let (decorations, _) = marks(&session.term, &session.timeline, &view);
    assert_eq!(decorations[0].badge.map(|badge| badge.open), Some(false));
    assert!(session.timeline.toggle_structured(id, 40));
    let view = view::rows(&session.timeline, &session.term, 10);
    let (decorations, _) = marks(&session.term, &session.timeline, &view);
    assert_eq!(decorations[0].badge.map(|badge| badge.open), Some(true));
}

#[test]
fn summary_column_follows_the_last_non_blank_cell() {
    let blank = |text: &str| text.chars().map(|c| c == ' ').collect::<Vec<_>>();
    assert_eq!(summary_column(blank("$ ls      ").into_iter()), 5);
    assert_eq!(summary_column(blank("          ").into_iter()), 0);
    // Clamped to the row width.
    assert_eq!(summary_column(blank("         x").into_iter()), 10);
}

#[test]
fn alternate_screen_is_not_decorated() {
    let mut session = Session::sized(10, 3, 100);
    session.feed(&format!("$ vim\r\n{}\x1b[?1049hx", start("vim")));
    let frame = capture(&session, &Palette::default(), true);
    assert_eq!(frame.rows.len(), 3);
    assert_eq!(row_text(&frame, 0), "x         ");
    assert_eq!(frame.decorations, vec![RowDecoration::default(); 3]);
    assert!(frame.cards.is_empty());
}

#[test]
fn frozen_rows_narrower_than_the_live_grid_are_padded() {
    let mut session = Session::sized(10, 8, 1000);
    session.command("ls", &["out"], 0);
    session
        .term
        .resize(alacritty_terminal::term::test::TermSize::new(14, 8));
    let frame = capture(&session, &Palette::default(), true);
    assert_eq!(frame.rows[0].len(), 14);
    assert_eq!(row_text(&frame, 1), "out           ");
}

fn preedit(text: &str, cursor: Option<usize>) -> Preedit {
    Preedit {
        text: text.to_owned(),
        cursor: cursor.map(|at| (at, at)),
    }
}

/// Which cells of `line` are underlined, as a string of `_` and spaces.
fn underlined_cells(frame: &Frame, line: usize) -> String {
    frame.rows[line]
        .iter()
        .map(|c| if c.underline { '_' } else { ' ' })
        .collect()
}

/// The column of `line` whose background is the cursor color, if any.
fn block_column(frame: &Frame, line: usize) -> Option<usize> {
    let color = Palette::default().cursor;
    frame.rows[line]
        .iter()
        .position(|c| c.bg == color && !c.spacer)
}

#[test]
fn capture_anchors_the_cursor_cell() {
    let frame = capture(&session_with("abcd\x1b[2D"), &Palette::default(), true);
    let anchor = frame.anchor.unwrap();
    assert_eq!((anchor.line, anchor.column), (0, 2));
    assert!(anchor.block.is_some());
    // A cursor hidden by the application anchors nothing.
    let hidden = capture(&session_with("ab\x1b[?25l"), &Palette::default(), true);
    assert_eq!(hidden.anchor, None);
}

#[test]
fn preedit_shifts_the_cells_right_at_the_prompt() {
    let mut frame = capture(&session_with("abcd\x1b[2D"), &Palette::default(), true);
    let background = frame.background;
    frame.with_preedit(&preedit("xy", Some(2)), true);
    assert_eq!(row_text(&frame, 0), "abxycd    ");
    assert_eq!(underlined_cells(&frame, 0), "  __      ");
    // The composed cells take the colors of the cell, not of the block cursor.
    assert_eq!(frame.rows[0][2].bg, background);
    // The cursor follows the cursor of the composition.
    assert_eq!(block_column(&frame, 0), Some(4));
    assert_eq!(frame.ligature_break, Some((0, 4)));
}

#[test]
fn preedit_is_drawn_over_the_cells_outside_the_prompt() {
    let mut frame = capture(&session_with("abcd\x1b[2D"), &Palette::default(), true);
    frame.with_preedit(&preedit("x", Some(1)), false);
    assert_eq!(row_text(&frame, 0), "abxd      ");
    assert_eq!(underlined_cells(&frame, 0), "  _       ");
    assert_eq!(block_column(&frame, 0), Some(3));
}

#[test]
fn preedit_is_cut_at_the_right_edge() {
    for shift in [true, false] {
        let mut frame = capture(&session_with("abcdefgh"), &Palette::default(), true);
        frame.with_preedit(&preedit("xyz", Some(3)), shift);
        assert_eq!(row_text(&frame, 0), "abcdefghxy", "shift: {shift}");
        // Nothing wraps to another row.
        assert_eq!(frame.rows.len(), 1);
        assert_eq!(frame.rows[0].len(), 10);
        // The cursor stays on the last column.
        assert_eq!(block_column(&frame, 0), Some(9), "shift: {shift}");
    }
}

#[test]
fn shifted_cells_past_the_right_edge_are_cut() {
    let mut frame = capture(&session_with("abcdefgh\x1b[6D"), &Palette::default(), true);
    frame.with_preedit(&preedit("xyz", Some(3)), true);
    assert_eq!(row_text(&frame, 0), "abxyzcdefg");
}

#[test]
fn wide_composed_characters_take_two_cells() {
    let mut frame = capture(&session_with(""), &Palette::default(), true);
    frame.with_preedit(&preedit("日本", Some("日本".len())), false);
    let row = &frame.rows[0];
    assert_eq!((row[0].c, row[1].spacer), ('日', true));
    assert_eq!((row[2].c, row[3].spacer), ('本', true));
    assert_eq!(underlined_cells(&frame, 0), "____      ");
    assert_eq!(block_column(&frame, 0), Some(4));
    // A cursor inside the composition counts the wide characters as two cells.
    let mut frame = capture(&session_with(""), &Palette::default(), true);
    frame.with_preedit(&preedit("日本", Some("日".len())), false);
    assert_eq!(block_column(&frame, 0), Some(2));
}

#[test]
fn wide_composed_character_cut_by_the_edge_is_drawn_blank() {
    for shift in [true, false] {
        let mut frame = capture(&session_with("abcdefghi"), &Palette::default(), true);
        frame.with_preedit(&preedit("日", None), shift);
        let last = frame.rows[0][9];
        assert_eq!((last.c, last.spacer, last.underline), (' ', false, false));
    }
}

#[test]
fn preedit_over_half_a_wide_character_blanks_the_other_half() {
    let mut frame = capture(&session_with("日x\r"), &Palette::default(), true);
    frame.with_preedit(&preedit("a", Some(1)), false);
    assert_eq!(row_text(&frame, 0), "a x       ");
    assert!(!frame.rows[0][1].spacer);
}

#[test]
fn preedit_without_a_cursor_hides_it() {
    let mut frame = capture(&session_with("ab"), &Palette::default(), true);
    frame.with_preedit(&preedit("x", None), true);
    assert_eq!(block_column(&frame, 0), None);
    assert_eq!(frame.cursor, None);
    assert_eq!(frame.ligature_break, None);
}

#[test]
fn preedit_moves_a_beam_cursor() {
    let mut frame = capture(&session_with("\x1b[6 qab"), &Palette::default(), true);
    assert_eq!(frame.cursor.map(|c| c.column), Some(2));
    frame.with_preedit(&preedit("xyz", Some(2)), true);
    assert_eq!(frame.cursor.map(|c| c.column), Some(4));
    assert_eq!(block_column(&frame, 0), None);
}

#[test]
fn preedit_in_the_hidden_phase_of_the_blink_shows_no_cursor() {
    let mut frame = capture_blink(&session_with("ab"), true, false);
    frame.with_preedit(&preedit("x", Some(1)), true);
    assert_eq!(row_text(&frame, 0), "abx       ");
    assert_eq!(block_column(&frame, 0), None);
    assert_eq!(frame.cursor, None);
}

#[test]
fn preedit_is_not_drawn_while_the_application_hides_the_cursor() {
    let mut frame = capture(&session_with("ab\x1b[?25l"), &Palette::default(), true);
    let before = frame.clone();
    frame.with_preedit(&preedit("x", Some(1)), true);
    assert_eq!(frame, before);
}

#[test]
fn the_assistant_button_sits_under_the_chevron_of_a_failed_command() {
    let mut session = Session::sized(20, 20, 100);
    session.command("false", &[], 1);
    session.command("make", &["a", "b"], 2);
    session.command("true", &[], 0);
    session.feed("$ ");
    let timeline = &session.timeline;
    let rows = view_rows(&session);
    let (_, mut cards) = marks(&session.term, timeline, &rows);
    offer_assistant(&mut cards, timeline, &rows, Some(BlockId(1)));
    let buttons: Vec<_> = cards.iter().map(|card| card.assistant).collect();
    let at = |index: usize, offset, hovered| {
        Some(CardButton {
            row: cards[index].rows.start + offset,
            hovered,
        })
    };
    // No output: first row. Output: second row. A success and the prompt: none.
    assert_eq!(buttons, [at(0, 0, false), at(1, 1, true), None, None]);
}

#[test]
fn the_assistant_button_of_folded_and_clipped_cards() {
    let mut session = Session::sized(20, 20, 100);
    session.command("make", &["a", "b"], 2);
    session.timeline.toggle_fold(BlockId(0));
    session.feed("$ ");
    let timeline = &session.timeline;
    let rows = view_rows(&session);
    // Folded: under the chevron, on the summary row.
    assert_eq!(
        assistant_buttons(&session.term, timeline, &rows),
        [(1, BlockId(0))]
    );
    // Cut at the top: no chevron, so the first row shown holds it.
    assert_eq!(
        assistant_buttons(&session.term, timeline, &rows[1..]),
        [(0, BlockId(0))]
    );
}

#[test]
fn the_scroll_indicator_starts_below_the_assistant_button() {
    let mut session = Session::sized(20, 20, 100);
    session.command("make", &["a", "b"], 2);
    session.feed("$ ");
    let timeline = &session.timeline;
    let rows = view_rows(&session);
    let (_, mut cards) = marks(&session.term, timeline, &rows);
    cards[0].scroll = Some(ScrollBar {
        rows: 1..3,
        start: 0.0,
        length: 0.5,
    });
    offer_assistant(&mut cards, timeline, &rows, None);
    assert_eq!(cards[0].scroll.as_ref().map(|s| s.rows.clone()), Some(2..3));
}

/// A 30x8 session with header bars: `fail` ran `seconds` and exited 2, then the prompt.
fn failed_command(seconds: u64, bar: BlocksConfig) -> Session {
    let mut session = Session::sized(30, 8, 100);
    session.timeline.set_bar(bar);
    session.feed(&format!("$ fail\r\n{}out\r\n", start("fail")));
    session.now += Duration::from_secs(seconds);
    session.feed(&end(2));
    session.feed("$ ");
    session
}

const BARS: BlocksConfig = BlocksConfig {
    show_duration: true,
    show_exit_code: true,
    show_start_time: false,
    rerun_button: false,
    copy_command_button: false,
    copy_output_button: false,
    menu_button: false,
    failure_dashes: false,
};

#[test]
fn the_header_bar_holds_the_controls_of_the_card() {
    let mut session = failed_command(3, BARS);
    let id = session.timeline.blocks()[0].id;
    session.timeline.toggle_bookmarks(&[id]);
    let frame = capture_selected(&session, None);
    assert_eq!(texts(&frame), ["", "$ fail", "out", "$"]);
    let card = &frame.cards[0];
    assert_eq!(card.rows, 0..3);
    assert!(!card.clipped_top);
    assert_eq!(
        card.bar,
        Some(HeaderBar {
            watching: false,
            exit_code: Some(2),
            interrupted: false,
            duration: Some(Duration::from_secs(3)),
            start: None,
            buttons: 0,
        })
    );
    assert_eq!(card.chevron, Some(Fold::Unfolded));
    assert!(card.bookmark.is_some());
    // The prompt has none.
    assert_eq!(frame.cards[1].bar, None);
}

#[test]
fn the_header_bar_shows_only_the_elements_turned_on() {
    let bar_of = |seconds, bar| capture_selected(&failed_command(seconds, bar), None).cards[0].bar;
    // Under a second, no duration.
    assert_eq!(
        bar_of(0, BARS),
        Some(HeaderBar {
            watching: false,
            exit_code: Some(2),
            interrupted: false,
            duration: None,
            start: None,
            buttons: 0,
        })
    );
    let duration_only = BlocksConfig {
        show_exit_code: false,
        ..BARS
    };
    assert_eq!(
        bar_of(1, duration_only),
        Some(HeaderBar {
            watching: false,
            exit_code: None,
            interrupted: false,
            duration: Some(Duration::from_secs(1)),
            start: None,
            buttons: 0,
        })
    );
    assert_eq!(bar_of(1, BlocksConfig::default()), None);
}

#[test]
fn the_header_bar_shows_when_the_command_started() {
    let timed = BlocksConfig {
        show_start_time: true,
        ..BlocksConfig::default()
    };
    let start_of = |session: &Session| {
        let frame = capture_selected(session, None);
        frame.cards[0].bar.expect("a bar").start
    };
    // Started now, by Graphene's clock.
    assert!(start_of(&failed_command(0, timed)).is_some_and(|start| start.today));
    // Started long ago, by the clock of the shell, and still running.
    let mut session = Session::sized(30, 8, 100);
    session.timeline.set_bar(timed);
    session.feed(&format!(
        "$ sleep\r\n{}{}",
        signal("time;100000"),
        start("sleep")
    ));
    let start_time = start_of(&session).expect("a start time");
    assert!(!start_time.today);
    assert_eq!(start_time.at.date.year, 1970);
    // Turned off, nothing of it.
    assert_eq!(
        capture_selected(&failed_command(3, BARS), None).cards[0]
            .bar
            .and_then(|bar| bar.start),
        None
    );
}

#[test]
fn a_header_without_its_bar_above_the_view_has_no_controls() {
    let mut session = failed_command(3, BARS);
    session.command("next", &["1", "2", "3", "4"], 0);
    let lines = session.term.screen_lines();
    let all = view::rows(&session.timeline, &session.term, 40);
    let header = all
        .iter()
        .position(|row| matches!(row.source, RowSource::Header(_)))
        .unwrap();
    let (_, cards) = marks(&session.term, &session.timeline, &all[header..]);
    assert!(view::bar_shown(
        &session.timeline,
        &session.term,
        session.timeline.blocks()[0].id,
        lines
    ));
    assert!(cards[0].clipped_top);
    assert_eq!(cards[0].chevron, None);
}

#[test]
fn the_header_bar_answers_clicks_on_the_chevron_and_the_bookmark_name() {
    let mut session = failed_command(3, BARS);
    let id = session.timeline.blocks()[0].id;
    session.timeline.toggle_bookmarks(&[id]);
    session.timeline.name_bookmark(id, "build");
    let rows = view_rows(&session);
    let (live, timeline) = (&session.term, &session.timeline);
    assert!(has_chevron(live, timeline, &rows, 0));
    assert!(!has_chevron(live, timeline, &rows, 1));
    assert!(has_bookmark_control(live, timeline, &rows, 0));
    // The name ends before the checkbox: columns 21 to 25.
    assert_eq!(
        bookmark_name_under(live, timeline, &rows, 0, 21, false),
        Some(id)
    );
    assert_eq!(
        bookmark_name_under(live, timeline, &rows, 0, 20, false),
        None
    );
}

#[test]
fn the_header_bar_of_the_running_command_takes_its_live_duration() {
    let mut session = failed_command(3, BARS);
    session.feed(&format!("sleep\r\n{}", start("sleep")));
    let rows = view_rows(&session);
    let id = session.timeline.current().id;
    let (_, mut cards) = marks(&session.term, &session.timeline, &rows);
    let finished = cards[0].bar;
    let running = |cards: &[Card]| cards[1].bar.expect("a bar").duration;
    assert_eq!(running(&cards), None);
    // Under a second, nothing yet.
    show_elapsed(&mut cards, &rows, id, Duration::ZERO);
    assert_eq!(running(&cards), None);
    show_elapsed(&mut cards, &rows, id, Duration::from_secs(1));
    assert_eq!(running(&cards), Some(Duration::from_secs(1)));
    assert_eq!(cards[0].bar, finished);
}

const BUTTONS: BlocksConfig = BlocksConfig {
    rerun_button: true,
    copy_command_button: true,
    copy_output_button: true,
    menu_button: true,
    ..BARS
};

#[test]
fn a_header_bar_offers_the_buttons_its_block_can_use() {
    let session = failed_command(1, BUTTONS);
    let id = session.timeline.blocks()[0].id;
    let all = BarButtons {
        stop_watch: false,
        rerun: true,
        copy_command: true,
        copy_output: true,
        menu: true,
        before_checkbox: true,
    };
    assert_eq!(bar_buttons(&session.timeline, id, 30), all);
    // No room beside the exit code.
    assert_eq!(
        bar_buttons(&session.timeline, id, 11),
        BarButtons::default()
    );

    // A running command has no output to copy yet.
    let mut session = Session::sized(30, 8, 100);
    session.timeline.set_bar(BUTTONS);
    session.feed(&format!("$ sleep\r\n{}tick\r\n", start("sleep")));
    let current = session.timeline.current().id;
    assert_eq!(
        bar_buttons(&session.timeline, current, 30),
        BarButtons {
            rerun: false,
            copy_output: false,
            ..all
        }
    );

    // Each button has its own switch.
    let menu_only = BlocksConfig {
        rerun_button: false,
        copy_command_button: false,
        copy_output_button: false,
        ..BUTTONS
    };
    let session = failed_command(1, menu_only);
    let id = session.timeline.blocks()[0].id;
    assert_eq!(
        bar_buttons(&session.timeline, id, 30),
        BarButtons {
            menu: true,
            before_checkbox: true,
            ..BarButtons::default()
        }
    );
}

#[test]
fn only_the_hovered_card_shows_its_buttons() {
    let session = failed_command(1, BUTTONS);
    let id = session.timeline.blocks()[0].id;
    let rows = view_rows(&session);
    let mut frame = capture_selected(&session, None);
    assert!(frame.cards.iter().all(|card| card.buttons.is_none()));
    // Their columns are kept whether shown or not.
    assert_eq!(frame.cards[0].bar.map(|bar| bar.buttons), Some(4));
    offer_buttons(
        &mut frame.cards,
        &session.timeline,
        &rows,
        id,
        30,
        Some(BarButton::Menu),
        true,
    );
    let buttons = frame.cards[0].buttons.expect("buttons");
    assert!(buttons.rerun_disabled && buttons.shown.rerun);
    assert_eq!(buttons.hovered, Some(BarButton::Menu));
    assert!(buttons.shown.copy_output);
    assert_eq!(frame.cards[1].buttons, None);
}

#[test]
fn only_the_hovered_status_bar_is_highlighted() {
    let session = failed_command(1, BUTTONS);
    let id = session.timeline.blocks()[0].id;
    let rows = view_rows(&session);
    let mut frame = capture_selected(&session, None);
    assert!(frame.cards.iter().all(|card| !card.status_bar_hovered));
    hover_status_bar(&mut frame.cards, &rows, id);
    assert!(frame.cards[0].status_bar_hovered);
    assert!(!frame.cards[1].status_bar_hovered);
}

#[test]
fn the_explanation_rows_of_a_frame_say_whether_its_command_can_be_inserted() {
    let mut session = Session::sized(60, 10, 100);
    session.timeline.set_explanations(Some(Lang::EnUs));
    session.command(
        "cp a b",
        &["cp: error writing 'b': No space left on device"],
        1,
    );
    session.feed("$ ");
    let inserts = |frame: &Frame| {
        frame
            .explanations
            .iter()
            .filter_map(|row| match &row.content {
                ExplanationContent::Command {
                    enabled, hovered, ..
                } => Some((row.row, *enabled, *hovered)),
                ExplanationContent::Text(_) => None,
            })
            .collect::<Vec<_>>()
    };
    let mut frame = capture(&session, &Palette::default(), true);
    assert_eq!(frame.explanations.len(), 3);
    assert_eq!(inserts(&frame), [(4, true, None)]);
    assert!(frame.rows[2].iter().all(|cell| cell.c == ' '));
    frame.hover_suggestion(ButtonKind::Run);
    assert_eq!(inserts(&frame), [(4, true, Some(ButtonKind::Run))]);

    session.feed(&format!("sleep 9\r\n{}", start("sleep 9")));
    let frame = capture(&session, &Palette::default(), true);
    assert!(matches!(inserts(&frame)[..], [(_, false, None)]));
}

#[test]
fn a_capture_takes_the_failure_dashes_of_the_configuration() {
    let dashed = BlocksConfig {
        failure_dashes: true,
        ..BARS
    };
    let session = failed_command(3, dashed);
    assert!(capture_selected(&session, None).failure_dashes);
}

fn low_contrast_frame(output: &str) -> Frame {
    capture(&session_with(output), &Palette::default(), true)
}

#[test]
fn ensure_contrast_corrects_the_text_only_where_it_is_too_faint() {
    // A dark gray text, then the default one.
    let mut frame = low_contrast_frame("\x1b[38;2;60;60;60mab\x1b[0mc\r\n");
    let before = frame.clone();
    frame.ensure_contrast(contrast::READABLE);
    for column in 0..2 {
        let cell = frame.rows[0][column];
        assert!(contrast::contrast_ratio(cell.fg, cell.bg) >= contrast::READABLE);
        assert_eq!(cell.bg, before.rows[0][column].bg);
    }
    assert_eq!(frame.rows[0][2], before.rows[0][2]);
}

#[test]
fn ensure_contrast_follows_the_asked_ratio() {
    let output = "\x1b[38;2;60;60;60mab\r\n";
    let mut readable = low_contrast_frame(output);
    readable.ensure_contrast(contrast::READABLE);
    let mut strong = low_contrast_frame(output);
    strong.ensure_contrast(contrast::STRONG);
    let cell = strong.rows[0][0];
    assert!(contrast::contrast_ratio(cell.fg, cell.bg) >= contrast::STRONG);
    assert_ne!(readable.rows[0][0].fg, cell.fg);
}

#[test]
fn ensure_contrast_keeps_hidden_text_shapes_and_images() {
    // Concealed text, then box drawing, block and Powerline characters in a faint color.
    let mut frame = low_contrast_frame(
        "\x1b[38;2;40;40;40;48;2;40;40;40mh\x1b[0m\x1b[38;2;60;60;60m\u{2500}\u{259f}\u{e0b0}\u{e0bf}x\r\n",
    );
    frame.rows[0][6] = FrameCell {
        image: image_cell(1, 1, 0, 0),
        ..frame.rows[0][5]
    };
    let before = frame.clone();
    frame.ensure_contrast(contrast::STRONG);
    for column in [0, 1, 2, 3, 4, 6] {
        assert_eq!(
            frame.rows[0][column], before.rows[0][column],
            "column {column}"
        );
    }
    assert_ne!(frame.rows[0][5].fg, before.rows[0][5].fg);
}

fn capture_copy_cursor(
    session: &Session,
    source: RowSource,
    line: i32,
    column: usize,
) -> (Frame, Palette) {
    let palette = Palette::default();
    let mut frame = capture(session, &palette, true);
    frame.with_copy_cursor(
        &view_rows(session),
        source,
        Point::new(Line(line), Column(column)),
        &palette,
        session.term.colors(),
    );
    (frame, palette)
}

#[test]
fn a_frozen_view_is_drawn_from_its_copy_without_the_terminal_cursor() {
    let mut session = Session::sized(10, 4, 100);
    session.feed("one\r\ntwo");
    session.timeline.freeze_view(&session.term);
    session.feed("\x1b[2J\x1b[Hnew");

    let frame = capture(&session, &Palette::default(), true);

    assert_eq!(texts(&frame), ["one", "two"]);
    assert!(frame.cursor.is_none());
    assert!(frame.anchor.is_none());
}

#[test]
fn the_copy_cursor_is_a_block_on_a_live_row_and_on_a_finished_one() {
    let mut session = Session::sized(10, 6, 100);
    session.command("ls", &["ab"], 0);
    session.feed("$ ");
    session.timeline.freeze_view(&session.term);
    let id = session.timeline.blocks()[0].id;

    for (source, row) in [(RowSource::Output(id), 1), (RowSource::Live, 2)] {
        let (frame, palette) = capture_copy_cursor(&session, source, 0, 1);
        let cursor = palette.resolve(Color::Named(NamedColor::Cursor), session.term.colors());
        assert_eq!(frame.rows[row][1].bg, cursor, "{source:?}");
        assert_eq!(frame.rows[row][1].fg, palette.cursor_text, "{source:?}");
        assert_ne!(frame.rows[row][0].bg, cursor, "{source:?}");
        assert!(frame.cursor.is_none());
    }
}

#[test]
fn the_copy_cursor_is_drawn_on_a_summary_row_and_not_on_a_row_out_of_view() {
    let mut session = Session::sized(10, 6, 100);
    session.command("ls", &["ab"], 0);
    let id = session.timeline.blocks()[0].id;
    session.timeline.toggle_fold(id);
    session.timeline.freeze_view(&session.term);

    let (frame, palette) = capture_copy_cursor(&session, RowSource::Summary(id), 0, 0);
    let cursor = palette.resolve(Color::Named(NamedColor::Cursor), session.term.colors());
    assert_eq!(frame.rows[1][0].bg, cursor);

    let (frame, _) = capture_copy_cursor(&session, RowSource::Output(id), 0, 0);
    assert!(frame.rows.iter().flatten().all(|cell| cell.bg != cursor));
}

#[test]
fn a_tall_block_frozen_while_running_keeps_its_scroll_bar_once_finished() {
    let mut session = Session::sized(10, 5, 100);
    session.feed(&format!("$ make\r\n{}", start("make")));
    session.feed("1\r\n2\r\n3\r\n4\r\n5\r\n6\r\n7\r\n8");
    session.timeline.freeze_view(&session.term);
    let palette = Palette::default();
    let frozen = capture(&session, &palette, true);
    let bar = frozen.cards.last().and_then(|card| card.scroll.clone());
    assert!(bar.is_some());

    session.feed(&end(0));
    let finished = capture(&session, &palette, true);

    assert_eq!(
        finished.cards.last().and_then(|card| card.scroll.clone()),
        bar
    );
    assert_eq!(texts(&finished), texts(&frozen));
}

#[test]
fn an_output_of_several_rows_has_a_filter_label_after_the_format_one() {
    let mut session = Session::sized(40, 10, 1000);
    session.command("cat", &["one", "two"], 0);
    session.command("ls", &["one"], 0);
    let labels_of = |session: &Session| {
        let view = view::rows(&session.timeline, &session.term, 10);
        let (decorations, _) = marks(&session.term, &session.timeline, &view);
        decorations
    };
    let decorations = labels_of(&session);
    assert_eq!(decorations[0].filter, Some(false));
    // A single line has nothing to filter.
    assert!(decorations[1..].iter().all(|d| d.filter.is_none()));

    // "$ cat", a space, then the label.
    let under = |session: &Session, column| {
        let view = view::rows(&session.timeline, &session.term, 10);
        badge_under(
            &session.term,
            &session.timeline,
            &view,
            0,
            column,
            Lang::EnUs,
            false,
        )
    };
    assert_eq!(under(&session, 5), None);
    assert_eq!(
        under(&session, 6),
        Some((BlockId(0), Label::Filter { open: false }))
    );
    assert_eq!(under(&session, 12), None);

    let badge = Badge {
        format: Format::Json,
        open: false,
        warn: false,
    };
    let (text, cells) = labels(
        RowDecoration {
            summary: None,
            badge: Some(badge),
            filter: Some(false),
        },
        Lang::EnUs,
    );
    assert_eq!(text, "JSON  Filter");
    assert_eq!(
        cells,
        [
            (0..4, Label::Format(badge)),
            (6..12, Label::Filter { open: false })
        ]
    );

    assert!(
        session
            .timeline
            .toggle_filter(BlockId(0), &session.term, 40)
    );
    assert_eq!(labels_of(&session)[0].filter, Some(true));
    assert_eq!(Label::Filter { open: true }.text(Lang::EnUs), "Text");
}

#[test]
fn a_running_command_takes_the_filter_label_from_two_complete_lines() {
    let mut session = Session::sized(40, 10, 1000);
    session.feed(&format!("$ tail\r\n{}one\r\n", start("tail")));
    let id = session.timeline.current().id;
    let label = |session: &Session| filter_label(&session.timeline, id, Line(0));
    assert_eq!(label(&session), None);
    session.feed("two\r\n");
    assert_eq!(label(&session), Some(false));
    assert!(session.timeline.toggle_filter(id, &session.term, 40));
    assert_eq!(label(&session), Some(true));
}

#[test]
fn the_checkbox_takes_the_right_end_when_it_fits_beside_the_buttons() {
    let bar = HeaderBar {
        watching: false,
        exit_code: Some(127),
        interrupted: false,
        duration: None,
        start: None,
        buttons: 3,
    };
    // It takes the last three columns, the buttons standing left of it.
    assert_eq!(bar.checkbox_column(30), Some(27));
    // "✗ 127", the checkbox, the buttons and the gap: 18 columns.
    assert_eq!(bar.checkbox_column(18), Some(15));
    assert_eq!(bar.checkbox_column(17), None);
    assert_eq!(bar.button_columns(17), 10);
    // Alone, it keeps its own gap.
    let bare = HeaderBar { buttons: 0, ..bar };
    assert_eq!(bare.checkbox_column(30), Some(27));
    assert_eq!(bare.checkbox_column(9), Some(6));
    assert_eq!(bare.checkbox_column(8), None);
    // Buttons which do not fit leave their room to it.
    assert_eq!(bar.checkbox_column(12), Some(9));
}

/// The checkbox column of each card of `session` once offered.
fn checkboxes_of(
    session: &Session,
    selecting: bool,
    hovered: Option<BlockId>,
) -> Vec<Option<usize>> {
    let rows = view_rows(session);
    let (_, mut cards) = marks(&session.term, &session.timeline, &rows);
    offer_checkboxes(
        &mut cards,
        &session.timeline,
        &rows,
        session.term.columns(),
        selecting,
        hovered,
        None,
    );
    cards
        .iter()
        .map(|card| card.checkbox.map(|checkbox| checkbox.column))
        .collect()
}

#[test]
fn a_header_checkbox_shows_on_hover_then_on_every_block_but_the_prompt() {
    let mut session = failed_command(3, BARS);
    session.command("next", &["1"], 0);
    session.feed("$ ");
    let first = session.timeline.blocks()[0].id;
    let prompt = session.timeline.current().id;
    let column = Some(session.term.columns() - 3);

    assert_eq!(checkboxes_of(&session, false, None), [None, None, None]);
    assert_eq!(
        checkboxes_of(&session, false, Some(first)),
        [column, None, None]
    );
    assert_eq!(checkboxes_of(&session, true, None), [column, column, None]);
    assert_eq!(
        checkboxes_of(&session, false, Some(prompt)),
        [None, None, None]
    );
}

#[test]
fn without_a_header_bar_the_checkbox_only_shows_while_blocks_are_selected() {
    let session = failed_command(
        3,
        BlocksConfig {
            show_exit_code: false,
            show_duration: false,
            show_start_time: false,
            ..BARS
        },
    );
    let first = session.timeline.blocks()[0].id;
    let column = Some(session.term.columns() - 3);

    assert_eq!(checkboxes_of(&session, false, Some(first)), [None, None]);
    assert_eq!(checkboxes_of(&session, true, None), [column, None]);
    let rows = view_rows(&session);
    assert_eq!(
        checkbox_on_row(&session.term, &session.timeline, &rows, 0, true),
        column
    );
    assert_eq!(
        checkbox_on_row(&session.term, &session.timeline, &rows, 0, false),
        None
    );
}

#[test]
fn a_bookmark_name_stays_left_of_the_checkbox() {
    let mut session = failed_command(3, BARS);
    let id = session.timeline.blocks()[0].id;
    session.timeline.toggle_bookmarks(&[id]);
    session.timeline.name_bookmark(id, "build");
    let rows = view_rows(&session);
    let (live, timeline) = (&session.term, &session.timeline);
    // The checkbox takes columns 27 to 29, the name ends before a gap.
    assert_eq!(
        bookmark_name_under(live, timeline, &rows, 0, 25, false),
        Some(id)
    );
    assert_eq!(
        bookmark_name_under(live, timeline, &rows, 0, 26, false),
        None
    );
    assert_eq!(
        bookmark_name_under(live, timeline, &rows, 0, 27, false),
        None
    );
}

#[test]
fn the_watched_card_says_so_and_keeps_its_stop_button() {
    // Every element of the bar hidden.
    let mut session = failed_command(1, BlocksConfig::default());
    let id = session.timeline.blocks()[0].id;
    session.timeline.watch = Some(crate::terminal::watch::State::new(
        id,
        "fail".to_owned(),
        None,
        "/work".into(),
        Status::Failure(2),
    ));
    let mut frame = capture_selected(&session, None);
    let bar = frame.cards[0].bar.expect("the watched block has a bar");
    assert!(bar.watching);
    assert_eq!(bar.buttons, 1);
    offer_stop_watch(
        &mut frame.cards,
        &session.timeline,
        &view_rows(&session),
        30,
    );
    let buttons = frame.cards[0].buttons.expect("a button without hover");
    assert_eq!(
        buttons.shown,
        BarButtons {
            stop_watch: true,
            before_checkbox: true,
            ..BarButtons::default()
        }
    );
}

/// A session where `ssh prod` failed after printing `output`, then the prompt.
fn failed_ssh(output: &[&str]) -> Session {
    let mut session = Session::sized(30, 20, 100);
    session.feed(&format!("$ ssh prod\r\n{}", start("ssh prod")));
    let host = base64(b"me@prod");
    session.feed(&signal(&format!("ssh-mode;1;{host};{TOKEN_A}")));
    for line in output {
        session.feed(&format!("{line}\r\n"));
    }
    session.feed(&end(255));
    session.feed("$ ");
    session
}

#[test]
fn the_reconnect_button_sits_under_the_assistant_button() {
    let session = failed_ssh(&["one", "two", "three"]);
    let timeline = &session.timeline;
    let rows = view_rows(&session);
    let row = |assistant| reconnect_button(&session.term, timeline, &rows, assistant);
    // Without the assistant: under the chevron.
    assert_eq!(row(false), Some((1, BlockId(0))));
    assert_eq!(row(true), Some((2, BlockId(0))));

    let (_, mut cards) = marks(&session.term, timeline, &rows);
    cards[0].scroll = Some(ScrollBar {
        rows: 1..4,
        start: 0.0,
        length: 0.5,
    });
    offer_assistant(&mut cards, timeline, &rows, None);
    offer_reconnect(&mut cards, timeline, &rows, Some(BlockId(0)));
    assert_eq!(
        cards[0].reconnect,
        Some(CardButton {
            row: cards[0].rows.start + 2,
            hovered: true,
        })
    );
    assert_eq!(cards[0].scroll.as_ref().map(|s| s.rows.clone()), Some(3..4));
    assert!(cards[1..].iter().all(|card| card.reconnect.is_none()));
}

#[test]
fn a_card_too_low_has_no_reconnect_button() {
    let session = failed_ssh(&["refused"]);
    let timeline = &session.timeline;
    let rows = view_rows(&session);
    let row = |assistant| reconnect_button(&session.term, timeline, &rows, assistant);
    assert_eq!(row(false), Some((1, BlockId(0))));
    assert_eq!(row(true), None);
}
