use alacritty_terminal::event::VoidListener;
use alacritty_terminal::index::Point;
use alacritty_terminal::term::Config;
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

use super::*;

fn term(columns: usize, lines: usize) -> Term<VoidListener> {
    let config = Config {
        scrolling_history: 100,
        ..Config::default()
    };
    Term::new(config, &TermSize::new(columns, lines), VoidListener)
}

fn feed(term: &mut Term<VoidListener>, text: &str) {
    let mut processor: Processor<StdSyncHandler> = Processor::new();
    processor.advance(term, text.as_bytes());
}

fn line_cells(term: &Term<VoidListener>, line: i32) -> Vec<Option<ImageCell>> {
    row_cells(&term.grid()[Line(line)])
}

fn cell(image: u32, placement: u32, row: u32, col: u32) -> Option<ImageCell> {
    Some(ImageCell {
        image,
        placement,
        row,
        col,
    })
}

#[test]
fn diacritics_encode_their_index() {
    assert_eq!(diacritic_value('\u{0305}'), Some(0));
    assert_eq!(diacritic_value('\u{030D}'), Some(1));
    assert_eq!(diacritic_value('\u{1D244}'), Some(296));
    assert_eq!(diacritic_value('a'), None);
    assert!(DIACRITICS.windows(2).all(|pair| pair[0] < pair[1]));
}

#[test]
fn place_writes_ids_and_diacritics_and_restores_the_template() {
    let mut term = term(10, 5);
    feed(&mut term, "\x1b[1;31mab");
    let image = 0x0201_0203;
    place(&mut term, image, 7, 3, 2, CursorMove::After);

    let first = &term.grid()[Line(0)][Column(2)];
    assert_eq!(first.c, PLACEHOLDER);
    assert_eq!(first.fg, Color::Spec(Rgb { r: 1, g: 2, b: 3 }));
    assert_eq!(
        first.underline_color(),
        Some(Color::Spec(Rgb { r: 0, g: 0, b: 7 }))
    );
    assert_eq!(
        first.zerowidth().unwrap(),
        &[DIACRITICS[0], DIACRITICS[0], DIACRITICS[2]]
    );
    assert_eq!(
        line_cells(&term, 1)[2..6],
        [
            cell(image, 7, 1, 0),
            cell(image, 7, 1, 1),
            cell(image, 7, 1, 2),
            None
        ]
    );
    assert_eq!(line_cells(&term, 0)[..2], [None, None]);

    // The text attributes in use before the image are back.
    feed(&mut term, "c");
    let after = &term.grid()[Line(1)][Column(5)];
    assert_eq!(after.c, 'c');
    assert_eq!(
        after.fg,
        Color::Named(alacritty_terminal::vte::ansi::NamedColor::Red)
    );
    assert!(after.underline_color().is_none());
}

#[test]
fn place_without_placement_sets_no_underline_color() {
    let mut term = term(10, 5);
    place(&mut term, 5, 0, 1, 1, CursorMove::After);
    let first = &term.grid()[Line(0)][Column(0)];
    assert!(first.underline_color().is_none());
    assert_eq!(line_cells(&term, 0)[0], cell(5, 0, 0, 0));
}

#[test]
fn place_clips_at_the_right_edge() {
    let mut term = term(6, 4);
    feed(&mut term, "abcd");
    place(&mut term, 1, 1, 5, 2, CursorMove::After);
    for line in 0..2 {
        let cells = line_cells(&term, line);
        assert_eq!(cells[4], cell(1, 1, line as u32, 0));
        assert_eq!(cells[5], cell(1, 1, line as u32, 1));
    }
    // Nothing wrapped onto the next lines.
    assert!(line_cells(&term, 2).iter().all(Option::is_none));
    assert_eq!(term.grid()[Line(1)][Column(0)].c, ' ');
}

#[test]
fn place_scrolls_at_the_bottom_and_the_image_survives_in_history() {
    let mut term = term(8, 3);
    feed(&mut term, "top\r\n\r\n");
    place(&mut term, 9, 2, 2, 3, CursorMove::After);
    // Two rows did not fit: the screen scrolled twice, `top` went to history.
    assert_eq!(term.grid().history_size(), 2);
    assert_eq!(term.grid()[Line(-2)][Column(0)].c, 't');
    assert_eq!(line_cells(&term, 0)[0], cell(9, 2, 0, 0));
    assert_eq!(line_cells(&term, 2)[1], cell(9, 2, 2, 1));

    // More output scrolls the image into the history, cells intact.
    feed(&mut term, "\r\n\r\n\r\n");
    assert_eq!(line_cells(&term, -3)[0], cell(9, 2, 0, 0));
    assert_eq!(line_cells(&term, -1)[1], cell(9, 2, 2, 1));
}

#[test]
fn place_leaves_the_cursor_as_asked() {
    let mut after = term(10, 5);
    feed(&mut after, "ab");
    place(&mut after, 1, 1, 3, 2, CursorMove::After);
    assert_eq!(after.grid().cursor.point, Point::new(Line(1), Column(5)));

    let mut below = term(10, 5);
    feed(&mut below, "ab");
    place(&mut below, 1, 1, 3, 2, CursorMove::Below);
    assert_eq!(below.grid().cursor.point, Point::new(Line(2), Column(2)));

    let mut keep = term(10, 5);
    feed(&mut keep, "ab");
    place(&mut keep, 1, 1, 3, 2, CursorMove::Keep);
    assert_eq!(keep.grid().cursor.point, Point::new(Line(0), Column(2)));
}

#[test]
fn place_after_at_the_right_edge_wraps_the_next_text() {
    let mut term = term(5, 4);
    feed(&mut term, "ab");
    place(&mut term, 1, 1, 3, 1, CursorMove::After);
    assert!(term.grid().cursor.input_needs_wrap);
    feed(&mut term, "x");
    assert_eq!(term.grid()[Line(1)][Column(0)].c, 'x');
}

#[test]
fn place_keep_follows_the_text_when_the_screen_scrolls() {
    let mut term = term(8, 3);
    feed(&mut term, "\r\n\r\nab");
    place(&mut term, 1, 1, 1, 2, CursorMove::Keep);
    assert_eq!(term.grid().cursor.point, Point::new(Line(1), Column(2)));
}

#[test]
fn erase_blanks_one_placement_or_the_whole_image_in_screen_and_history() {
    let mut term = term(8, 3);
    place(&mut term, 4, 1, 2, 1, CursorMove::Below);
    place(&mut term, 4, 2, 2, 1, CursorMove::Below);
    place(&mut term, 5, 1, 2, 1, CursorMove::Below);
    feed(&mut term, "\r\n\r\n");
    assert!(term.grid().history_size() > 0);

    assert_eq!(erase(&mut term, 4, Some(1)), 2);
    let all: Vec<_> = (-(term.grid().history_size() as i32)..3)
        .flat_map(|line| line_cells(&term, line))
        .flatten()
        .collect();
    assert_eq!(all.len(), 4);
    assert!(
        all.iter()
            .all(|cell| !(cell.image == 4 && cell.placement == 1))
    );

    assert_eq!(erase(&mut term, 4, None), 2);
    assert_eq!(erase(&mut term, 5, None), 2);
    assert_eq!(erase(&mut term, 5, None), 0);
}

#[test]
fn text_over_an_image_and_erase_in_line_remove_its_cells() {
    let mut term = term(8, 3);
    place(&mut term, 3, 1, 4, 1, CursorMove::Keep);
    feed(&mut term, "x\x1b[2C\x1b[K");
    assert_eq!(
        line_cells(&term, 0)[..4],
        [None, cell(3, 1, 0, 1), cell(3, 1, 0, 2), None]
    );
}

#[test]
fn missing_column_and_high_byte_are_inferred_from_the_left_neighbour() {
    let mut term = term(8, 2);
    // Row and column on the first cell only, high byte 1; the next cells say nothing.
    let row = DIACRITICS[2];
    let col = DIACRITICS[4];
    let high = DIACRITICS[1];
    let text = format!(
        "\x1b[38;2;0;0;9m\x1b[58;2;0;0;3m{PLACEHOLDER}{row}{col}{high}{PLACEHOLDER}{PLACEHOLDER}{row}"
    );
    feed(&mut term, &text);
    let image = 1 << 24 | 9;
    assert_eq!(
        line_cells(&term, 0)[..4],
        [
            cell(image, 3, 2, 4),
            cell(image, 3, 2, 5),
            cell(image, 3, 2, 6),
            None
        ]
    );
}

#[test]
fn a_lone_placeholder_without_diacritics_is_row_and_column_zero() {
    let mut term = term(8, 2);
    feed(&mut term, &format!("\x1b[38;5;42m{PLACEHOLDER}"));
    assert_eq!(line_cells(&term, 0)[0], cell(42, 0, 0, 0));
    // Without an id color, it is not an image cell.
    let mut plain = super::tests::term(8, 2);
    feed(&mut plain, &PLACEHOLDER.to_string());
    assert_eq!(line_cells(&plain, 0)[0], None);
}

#[test]
fn on_screen_lists_the_selected_cells_of_the_screen_only() {
    let mut term = term(8, 3);
    place(&mut term, 4, 1, 2, 2, CursorMove::After);
    place(&mut term, 0x0100_0005, 2, 1, 1, CursorMove::After);
    assert_eq!(
        on_screen(&term, |_| true),
        BTreeSet::from([(4, 1), (0x0100_0005, 2)])
    );
    assert_eq!(
        on_screen(&term, |point| point == Point::new(Line(1), Column(1))),
        BTreeSet::from([(4, 1)])
    );
    assert_eq!(
        on_screen(&term, |point| point.column == Column(2)),
        BTreeSet::from([(0x0100_0005, 2)])
    );

    // Scrolled into the history: no longer on the screen.
    feed(&mut term, "\r\n\r\n\r\n");
    assert!(on_screen(&term, |_| true).is_empty());
}
