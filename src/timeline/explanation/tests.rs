use super::*;
use crate::config::BlocksConfig;
use crate::timeline::testing::{Session, cancel, end, start};
use crate::timeline::view::{self, RowSource, ViewRow};

const COLUMNS: usize = 60;
const FULL: &str = "cp: error writing 'b': No space left on device";

/// A session showing the explanations in English, with the header bars off.
fn session() -> Session {
    let mut session = Session::sized(COLUMNS, 20, 1000);
    session.timeline.set_explanations(Some(Lang::EnUs));
    session
}

/// A session whose last command filled the disk, back at its prompt.
fn full_disk() -> Session {
    let mut session = session();
    session.command("cp a b", &[FULL], 1);
    session.feed("$ ");
    session
}

fn explanation(session: &Session) -> Option<Explanation> {
    session.timeline.explanation(COLUMNS)
}

fn rows_of(session: &Session, lines: usize) -> Vec<ViewRow> {
    view::rows(&session.timeline, &session.term, lines)
}

fn sources(session: &Session, lines: usize) -> Vec<RowSource> {
    rows_of(session, lines)
        .iter()
        .map(|row| row.source)
        .collect()
}

#[test]
fn a_failure_is_explained_with_its_command_and_button() {
    let explanation = explanation(&full_disk()).expect("explanation");
    assert_eq!(explanation.block, BlockId(0));
    assert_eq!(
        explanation.lines,
        [
            "The disk is full. Free some space, then run the command",
            "again."
        ]
    );
    let command = explanation.command.expect("command");
    assert_eq!(
        (command.command.as_str(), command.shown.as_str()),
        ("df -h", "df -h")
    );
    assert_eq!(
        (command.button, command.width, command.label.as_str()),
        (9, 8, "Insert")
    );
    assert!(!command.on_button(8));
    assert!(command.on_button(9));
    assert!(command.on_button(16));
    assert!(!command.on_button(17));
}

#[test]
fn nothing_is_explained_with_the_tips_off_nor_without_a_diagnosis() {
    let mut session = full_disk();
    session.timeline.set_explanations(None);
    assert_eq!(explanation(&session), None);
    assert!(!sources(&session, 20).contains(&RowSource::Explanation(BlockId(0))));

    session.timeline.set_explanations(Some(Lang::EnUs));
    session.command("false", &[], 1);
    assert_eq!(explanation(&session), None);
}

#[test]
fn only_the_last_command_is_explained_past_empty_and_cancelled_lines() {
    let mut session = full_disk();
    // Ctrl+C on a half typed line, then an empty one.
    session.feed(&format!("ls{}\r\n", cancel()));
    session.feed(&format!("$ \r\n{}", end(1)));
    assert_eq!(explanation(&session).map(|e| e.block), Some(BlockId(0)));

    session.command("true", &[], 0);
    assert_eq!(explanation(&session), None);
}

#[test]
fn a_folded_block_has_no_explanation() {
    let mut session = full_disk();
    session.timeline.toggle_fold(BlockId(0));
    assert_eq!(explanation(&session), None);
}

#[test]
fn the_rows_of_the_explanation_end_the_card_of_the_block() {
    let mut session = full_disk();
    session.timeline.set_bar(BlocksConfig::default());
    let id = BlockId(0);
    let rows = rows_of(&session, 20);
    let shown: Vec<_> = rows.iter().map(|row| (row.source, row.line.0)).collect();
    assert_eq!(
        shown,
        [
            (RowSource::Header(id), 0),
            (RowSource::Output(id), 0),
            (RowSource::Explanation(id), 0),
            (RowSource::Explanation(id), 1),
            (RowSource::Explanation(id), 2),
            (RowSource::Live, 0),
        ]
    );
    assert!(rows[..5].iter().all(|row| row.block == Some(id)));
}

#[test]
fn a_tall_output_leaves_room_for_the_explanation_under_the_cap() {
    let mut session = session();
    let output: Vec<&str> = std::iter::repeat_n("line", 30).chain([FULL]).collect();
    session.command("cp a b", &output, 1);
    let id = BlockId(0);
    let lines = 10;
    let card: Vec<_> = sources(&session, lines)
        .into_iter()
        .filter(|source| *source != RowSource::Live)
        .collect();
    // The block takes its cap, its first row above the view: the prompt has the last
    // line. Three rows of the cap go to the explanation, one to the header.
    assert_eq!(card.len(), view::cap(lines) - 1);
    assert_eq!(
        view::max_block_scroll(&session.timeline, &session.term, id, lines),
        31 - (view::cap(lines) - 1 - 3)
    );
    assert_eq!(card[card.len() - 3..], [RowSource::Explanation(id); 3]);
    assert!(view::can_scroll(
        &session.timeline,
        &session.term,
        id,
        lines
    ));

    // A view too small for it keeps the output.
    assert!(!sources(&session, 4).contains(&RowSource::Explanation(id)));
}

#[test]
fn the_alternate_screen_shows_no_explanation() {
    let mut session = full_disk();
    session.feed("\x1b[?1049h");
    assert!(
        sources(&session, 20)
            .iter()
            .all(|row| *row == RowSource::Live)
    );
}

#[test]
fn the_command_is_inserted_from_its_button_at_the_prompt_only() {
    let mut session = full_disk();
    let id = BlockId(0);
    let at =
        |session: &Session, line, column| session.timeline.insertion_at(id, line, column, COLUMNS);
    assert_eq!(at(&session, 2, 10), Some("df -h".to_owned()));
    assert_eq!(at(&session, 1, 10), None);
    assert_eq!(at(&session, 2, 3), None);
    assert_eq!(
        session.timeline.insertion_at(BlockId(7), 2, 10, COLUMNS),
        None
    );

    session.feed(&format!("sleep 9\r\n{}", start("sleep 9")));
    assert!(!session.timeline.can_insert_suggestion());
    assert_eq!(at(&session, 2, 10), None);
    // Still explained until that command ends.
    assert!(explanation(&session).is_some());
}

#[test]
fn a_name_from_the_output_is_shown_without_hidden_characters() {
    let mut session = session();
    session.command("cat x", &["cat: a\u{202e}b: No such file or directory"], 1);
    let explanation = explanation(&session).expect("explanation");
    let text = explanation.lines.join(" ");
    assert!(text.contains("a<U+202E>b"), "{text}");
    let command = explanation.command.expect("command");
    assert_eq!(command.shown, "ls -la '.'");
}

#[test]
fn a_command_wider_than_the_pane_is_cut_before_the_button() {
    let row = CommandRow::new(
        "ls -la '/a/very/long/path'".to_owned(),
        "Insert".to_owned(),
        24,
    )
    .expect("row");
    assert_eq!(row.shown, "ls -la '/a/…");
    assert_eq!(row.button + row.width, 24);
    assert_eq!(row.command, "ls -la '/a/very/long/path'");
    assert_eq!(
        CommandRow::new("df -h".to_owned(), "Insert".to_owned(), 12),
        None
    );
}

#[test]
fn the_text_wraps_between_words_and_is_cut_after_a_few_rows() {
    assert_eq!(wrap("one two three", 7, 4), ["one two", "three"]);
    assert_eq!(wrap("abcdefghij", 4, 4), ["abcd", "efgh", "ij"]);
    assert_eq!(wrap("aa bb cc dd ee", 2, 3), ["aa", "bb", "c…"]);
}
