use super::*;
use crate::theme::palette::Palette;
use crate::timeline::block_selection::BlockSelection;
use crate::timeline::testing::Session;

/// A GitHub token of 40 columns.
const TOKEN: &str = "ghp_a1B2a1B2a1B2a1B2a1B2a1B2a1B2a1B2a1B2";

fn session(columns: usize, lines: usize, bytes: &str) -> Session {
    let mut session = Session::sized(columns, lines, 1000);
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

fn captured(session: &Session) -> (Frame, FrameText) {
    let rows = view_rows(session);
    let frame = Frame::capture(
        &session.term,
        &session.timeline,
        &rows,
        &Palette::default(),
        true,
        true,
        &BlockSelection::default(),
    );
    let read = FrameText::read(&rows, &session.timeline, &session.term);
    (frame, read)
}

fn masked(session: &Session) -> Frame {
    let (mut frame, read) = captured(session);
    Redactor::default().frame(&mut frame, &read);
    frame
}

fn texts(frame: &Frame) -> Vec<String> {
    frame
        .rows
        .iter()
        .map(|row| {
            let text: String = row.iter().filter(|c| !c.spacer).map(|c| c.c).collect();
            text.trim_end().to_owned()
        })
        .filter(|text| !text.is_empty())
        .collect()
}

fn bullets(count: usize) -> String {
    "•".repeat(count)
}

#[test]
fn a_frame_without_secret_is_left_alone() {
    let session = session(20, 4, "$ ls\r\nsrc target\r\n");
    let (frame, _) = captured(&session);
    assert_eq!(masked(&session), frame);
}

#[test]
fn each_character_of_a_secret_becomes_a_bullet() {
    let session = session(60, 3, &format!("key {TOKEN} ok"));
    let frame = masked(&session);
    assert_eq!(texts(&frame), [format!("key {} ok", bullets(40))]);
    assert!(frame.rows.iter().all(|row| row.len() == 60));
}

#[test]
fn a_secret_wrapped_on_several_lines_is_masked() {
    let session = session(16, 5, TOKEN);
    assert_eq!(
        texts(&masked(&session)),
        [bullets(16), bullets(16), bullets(8)]
    );
}

#[test]
fn a_line_end_without_a_wrap_separates_two_lines() {
    let (head, tail) = TOKEN.split_at(20);
    let session = session(20, 4, &format!("{head}\r\n{tail}"));
    assert_eq!(texts(&masked(&session)), [head, tail]);
}

#[test]
fn a_secret_cut_by_the_top_of_the_view_is_recognised() {
    let mut session = session(16, 2, &format!("{TOKEN}\r\n"));
    session.feed("x\r\n");
    let frame = masked(&session);
    let shown = texts(&frame);
    assert!(shown.contains(&"x".to_owned()), "{shown:?}");
    assert!(!shown.join("").contains("a1B2"), "{shown:?}");
}

#[test]
fn a_secret_cut_by_the_bottom_of_the_view_is_recognised() {
    let session = session(16, 4, TOKEN);
    let rows = view_rows(&session);
    let first = rows
        .iter()
        .position(|row| row.source == RowSource::Live)
        .unwrap();
    // Only the first line of the token is shown: too short to be one by itself.
    let shown = &rows[first..=first];
    let mut frame = Frame::capture(
        &session.term,
        &session.timeline,
        shown,
        &Palette::default(),
        true,
        false,
        &BlockSelection::default(),
    );
    let read = FrameText::read(shown, &session.timeline, &session.term);
    Redactor::default().frame(&mut frame, &read);
    assert_eq!(texts(&frame), [bullets(16)]);
}

#[test]
fn a_private_key_is_recognised_from_the_lines_above_the_view() {
    let mut session = session(30, 4, "-----BEGIN PRIVATE KEY-----\r\n");
    for _ in 0..40 {
        session.feed("MIIEvgIBADAN\r\n");
    }
    let frame = masked(&session);
    let shown = texts(&frame);
    assert!(!shown.is_empty());
    assert!(shown.iter().all(|line| *line == bullets(12)), "{shown:?}");
}

#[test]
fn the_lines_too_far_above_the_view_are_not_read() {
    let mut session = session(30, 4, "-----BEGIN PRIVATE KEY-----\r\n");
    for _ in 0..(LINES_ABOVE + 20) {
        session.feed("MIIEvgIBADAN\r\n");
    }
    assert!(texts(&masked(&session)).contains(&"MIIEvgIBADAN".to_owned()));
}

#[test]
fn a_wide_character_takes_two_bullets() {
    let session = session(30, 3, "password=\"日本語x\" end");
    let frame = masked(&session);
    assert_eq!(texts(&frame), [format!("password=\"{}\" end", bullets(7))]);
    let row = frame.rows.iter().find(|row| row[0].c == 'p').unwrap();
    assert!(row.iter().all(|cell| !cell.spacer));
    assert_eq!(row[19].c, 'e');
}

#[test]
fn a_value_recognised_once_is_masked_everywhere() {
    let mut first = session(40, 4, "");
    // Shown before the line which tells what it is.
    first.command("echo hunter2x", &["password=hunter2x"], 0);
    let mut redactor = Redactor::default();
    let (mut frame, read) = captured(&first);
    redactor.frame(&mut frame, &read);
    let shown = texts(&frame).join("\n");
    assert!(!shown.contains("hunter2x"), "{shown}");
    assert_eq!(redactor.known(), 1);

    let other = session(40, 3, "login hunter2x");
    let (mut frame, read) = captured(&other);
    redactor.frame(&mut frame, &read);
    assert_eq!(texts(&frame), [format!("login {}", bullets(8))]);
}

#[test]
fn the_text_read_stays_valid_once_the_terminal_moved_on() {
    let mut session = session(50, 3, TOKEN);
    let (mut frame, read) = captured(&session);
    session.feed("\r\none\r\ntwo\r\nthree\r\nfour");
    Redactor::default().frame(&mut frame, &read);
    assert_eq!(texts(&frame), [bullets(40)]);
}

#[test]
fn the_alternate_screen_is_masked() {
    let session = session(50, 3, &format!("\x1b[?1049h{TOKEN}"));
    assert_eq!(texts(&masked(&session)), [bullets(40)]);
}

#[test]
fn a_text_keeps_its_width() {
    let mut redactor = Redactor::default();
    assert!(matches!(redactor.text("vim notes"), Cow::Borrowed(_)));
    assert_eq!(
        redactor.text(&format!("echo {TOKEN} | cat")),
        format!("echo {} | cat", bullets(40))
    );
    assert_eq!(
        redactor.text("token='日本語abc'"),
        format!("token='{}'", bullets(9))
    );
    assert_eq!(redactor.known(), 2);
}

#[test]
fn a_bookmark_name_is_masked() {
    let session = session(40, 3, "ls");
    let (mut frame, read) = captured(&session);
    frame.cards[0].bookmark = Some(BookmarkMark::Set {
        name: Some(format!("use {TOKEN}").into()),
    });
    Redactor::default().frame(&mut frame, &read);
    assert_eq!(
        frame.cards[0].bookmark,
        Some(BookmarkMark::Set {
            name: Some(format!("use {}", bullets(40)).into()),
        })
    );
}

#[test]
fn a_range_of_a_masked_text_covers_the_bullets_of_its_characters() {
    let original = "token='日本語abc' ok";
    let masked = Redactor::default().text(original).into_owned();
    let range_of = |text: &str, part: &str| {
        let start = text.find(part).expect("part of the text");
        start..start + part.len()
    };

    for (part, shown) in [
        ("token", "token".to_owned()),
        ("本語a", bullets(5)),
        ("' ok", "' ok".to_owned()),
    ] {
        let range = masked_range(original, &masked, &range_of(original, part));
        assert_eq!(&masked[range], shown);
    }
    let whole = masked_range(original, &masked, &(0..original.len()));
    assert_eq!(whole, 0..masked.len());
}

#[test]
fn the_screen_mask_leaves_texts_alone_without_a_redactor() {
    assert_eq!(ScreenMask::default().text(TOKEN), TOKEN);
    assert_eq!(ScreenMask::default().known(), None);

    let redactor = RefCell::new(Redactor::default());
    let mask = ScreenMask::new(Some(&redactor));
    assert_eq!(mask.text(TOKEN), bullets(40));
    assert_eq!(mask.known(), Some(1));
}
