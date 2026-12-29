use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};

use super::*;
use crate::timeline::export::ansi::render_line;

fn span(text: &str, fg: Color, flags: Flags) -> Span {
    Span {
        text: text.to_owned(),
        fg,
        bg: Color::Named(NamedColor::Background),
        flags,
    }
}

fn text_of(line: &[Span]) -> String {
    line.iter().map(|span| span.text.as_str()).collect()
}

#[test]
fn what_the_database_keeps_gives_the_same_spans_back() {
    let original = vec![
        vec![
            span("error", Color::Named(NamedColor::Red), Flags::BOLD),
            span(" ", Color::Named(NamedColor::Foreground), Flags::empty()),
            span("rgb", Color::Spec(Rgb { r: 1, g: 2, b: 3 }), Flags::ITALIC),
            span("indexed", Color::Indexed(200), Flags::UNDERCURL),
        ],
        Vec::new(),
        vec![span(
            "plain",
            Color::Named(NamedColor::Foreground),
            Flags::empty(),
        )],
    ];
    let stored: Vec<String> = original.iter().map(|line| render_line(line)).collect();

    assert_eq!(lines(&stored.join("\n")), original);
}

#[test]
fn a_line_longer_than_the_terminal_stays_one_line() {
    let long = "x".repeat(5 * COLUMNS + 7);
    let replayed = lines(&format!("{long}\n{}", "y".repeat(COLUMNS)));

    assert_eq!(replayed.len(), 2);
    assert_eq!(text_of(&replayed[0]), long);
    assert_eq!(text_of(&replayed[1]), "y".repeat(COLUMNS));
}

#[test]
fn every_line_of_a_long_output_is_kept_with_wide_characters() {
    let text: Vec<String> = (0..3000)
        .map(|n| format!("{n} {}", "漢".repeat(150)))
        .collect();
    let replayed = lines(&text.join("\n"));

    assert_eq!(replayed.len(), 3000);
    assert_eq!(text_of(&replayed[0]), text[0]);
    assert_eq!(text_of(&replayed[2999]), text[2999]);
}

#[test]
fn blank_lines_at_the_end_are_left_out() {
    assert!(lines("").is_empty());
    assert_eq!(lines("a\n\n").len(), 1);
}

#[test]
fn a_replayed_screen_holds_the_whole_text_without_scrollback() {
    let text = format!("{}\n\nlast", "x".repeat(25));

    let term = screen(&text, 10);

    assert_eq!(term.columns(), 10);
    // Three rows for the long line, the empty one and the last.
    assert_eq!(term.screen_lines(), 5);
    assert_eq!(term.history_size(), 0);
}
