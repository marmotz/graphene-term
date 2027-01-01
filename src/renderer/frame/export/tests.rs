use alacritty_terminal::term::color::Colors;

use super::*;
use crate::renderer::graphics::{self, CursorMove, Pixels, Placement, PlacementKind};
use crate::timeline::export::redact::{Identity, Redaction, redact};
use crate::timeline::export::testing::document;
use crate::timeline::testing::{Session, end, start};

/// A finished block of the given output lines, in a terminal 20 columns wide.
fn shell(command: &str, output: &[&str]) -> Session {
    let mut session = Session::new(100);
    session.command(command, output, 0);
    session
}

fn adding(values: &[&str]) -> Redaction {
    Redaction {
        added: values.iter().map(|value| (*value).to_owned()).collect(),
        ..Redaction::default()
    }
}

fn frame(captured: &CapturedBlocks, marks: &[BlockMarks], images: &ImageStore) -> Frame {
    Frame::export(
        captured,
        marks,
        &Palette::default(),
        &Colors::default(),
        Lang::EnUs,
        images,
    )
}

/// The picture of the blocks of `session` at `columns`, masked by `redaction`.
fn masked(session: &mut Session, columns: usize, redaction: &Redaction) -> Frame {
    let document = document(session);
    let captured = CapturedBlocks::capture(&mut session.timeline, &document, columns);
    let marks = redact(&document, &Identity::default(), redaction).marks;
    frame(&captured, &marks, &ImageStore::default())
}

fn texts(frame: &Frame) -> Vec<String> {
    frame
        .rows
        .iter()
        .map(|row| {
            let line: String = row.iter().filter(|c| !c.spacer).map(|c| c.c).collect();
            line.trim_end().to_owned()
        })
        .collect()
}

#[test]
fn the_captured_lines_have_the_indices_of_the_document() {
    let output = [
        "a line long enough to wrap more than once",
        "",
        "wide 漢字漢字漢字漢字漢字 end",
        "combining e\u{301}e\u{301}e\u{301}",
        "12345678901234567890",
        "last",
    ];
    for columns in [7, 20, 60] {
        let mut session = shell("cat", &output);
        let document = document(&session);
        let captured = CapturedBlocks::capture(&mut session.timeline, &document, columns);

        let lines: Vec<String> = captured.blocks[0]
            .lines
            .iter()
            .map(|rows| {
                rows.iter()
                    .flat_map(|row| row[..].iter())
                    .filter(|cell| {
                        !cell
                            .flags
                            .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
                    })
                    .flat_map(|cell| {
                        std::iter::once(cell.c)
                            .chain(cell.zerowidth().into_iter().flatten().copied())
                    })
                    .collect::<String>()
                    .trim_end()
                    .to_owned()
            })
            .collect();

        assert_eq!(lines, output, "{columns} columns");
        let expected: Vec<String> = document.blocks[0]
            .lines
            .iter()
            .map(|spans| spans.iter().map(|span| span.text.as_str()).collect())
            .collect();
        assert_eq!(lines, expected, "{columns} columns");
    }
}

#[test]
fn a_masked_line_is_wrapped_again_and_the_others_are_kept() {
    let mut session = shell("env", &["key=abcdefghijklmnop end", "kept", "x abc"]);

    let frame = masked(&mut session, 10, &adding(&["abcdefghijklmnop", "abc"]));

    // `abc` is inside the longer value on the first line.
    assert_eq!(
        texts(&frame),
        ["$ env", "key=[secre", "t 2] end", "kept", "x [secret", "1]"]
    );
    assert!(frame.rows.iter().all(|row| row.len() == 10));
    assert_eq!(frame.row_tops, [0, 2, 4, 6, 8, 10]);
    assert_eq!(frame.cards[0].rows, 0..6);
}

#[test]
fn a_shorter_line_takes_fewer_rows() {
    let mut session = shell("env", &["token abcdefghijklmnopqrstuvwxyz0123", "next"]);

    let frame = masked(
        &mut session,
        20,
        &adding(&["abcdefghijklmnopqrstuvwxyz0123"]),
    );

    assert_eq!(texts(&frame), ["$ env", "token [secret 1]", "next"]);
}

#[test]
fn a_replacement_takes_the_style_of_what_it_hides() {
    let mut session = shell("env", &["a \x1b[31mpassw\x1b[0m b"]);

    let frame = masked(&mut session, 20, &adding(&["passw"]));

    let row = &frame.rows[1];
    assert_eq!(texts(&frame)[1], "a [secret 1] b");
    assert_ne!(row[2].fg, row[0].fg);
    assert!(row[2..12].iter().all(|cell| cell.fg == row[2].fg));
    assert_eq!(row[13].fg, row[0].fg);
}

#[test]
fn positions_count_wide_and_combining_characters() {
    let mut session = shell("cat", &["漢e\u{301} secret 字 tail"]);

    let frame = masked(&mut session, 10, &adding(&["secret"]));

    assert_eq!(texts(&frame), ["$ cat", "漢e [secre", "t 1] 字 ta", "il"]);
    let row = &frame.rows[1];
    assert!(row[1].spacer);
}

#[test]
fn a_wide_character_is_not_cut_by_the_new_wrapping() {
    let mut session = shell("cat", &["pw 漢字"]);

    let frame = masked(&mut session, 12, &adding(&["pw"]));

    assert_eq!(texts(&frame), ["$ cat", "[secret 1]", "漢字"]);
    assert_eq!(frame.rows[1][11].c, ' ');
    assert!(!frame.rows[1][11].spacer);
    assert!(frame.rows[2][1].spacer && frame.rows[2][3].spacer);
}

#[test]
fn a_value_over_several_lines_leaves_no_row_for_the_swallowed_ones() {
    let mut session = shell("cat", &["begin AAA", "BBB", "CCC end", "after"]);

    let frame = masked(&mut session, 20, &adding(&["AAA\nBBB\nCCC"]));

    assert_eq!(
        texts(&frame),
        ["$ cat", "begin [secret 1]", " end", "after"]
    );
}

#[test]
fn the_command_is_masked() {
    let mut session = shell("login hunter2", &["ok"]);

    let frame = masked(&mut session, 20, &adding(&["hunter2"]));

    assert_eq!(texts(&frame), ["$ login [secret 1]", "ok"]);
}

#[test]
fn a_restored_value_is_drawn_as_captured() {
    let mut session = shell("env", &["key e\u{301}t"]);
    let document = document(&session);
    let captured = CapturedBlocks::capture(&mut session.timeline, &document, 20);
    let redaction = Redaction {
        restored: ["e\u{301}t".to_owned()].into(),
        ..adding(&["e\u{301}t"])
    };
    let marks = redact(&document, &Identity::default(), &redaction).marks;
    let images = ImageStore::default();

    assert_eq!(
        frame(&captured, &marks, &images),
        frame(&captured, &[], &images)
    );
}

#[test]
fn a_masked_line_keeps_its_images() {
    let mut session = Session::new(100);
    session.feed(&format!("$ icat\r\n{}secret ", start("icat")));
    graphics::place(&mut session.term, 9, 3, 2, 1, CursorMove::After);
    session.feed(&format!("\r\n{}", end(0)));
    let mut store = ImageStore::new();
    store.insert(9, vec![Pixels::new(2, 1, vec![0; 8]).unwrap()]);
    let placement = Placement {
        cols: 2,
        rows: 1,
        source: None,
        kind: PlacementKind::Internal,
        z: 0,
    };
    store.place(9, 3, placement);
    let document = document(&session);
    let captured = CapturedBlocks::capture(&mut session.timeline, &document, 20);
    let marks = redact(&document, &Identity::default(), &adding(&["secret"])).marks;

    let plain = frame(&captured, &[], &store);
    let frame = frame(&captured, &marks, &store);

    let images =
        |frame: &Frame| -> Vec<_> { frame.rows[1].iter().filter_map(|cell| cell.image).collect() };
    assert_eq!(images(&frame), images(&plain));
    assert_eq!(images(&frame).len(), 2);
    assert_eq!(frame.images, plain.images);
    assert_eq!(texts(&frame)[1], "[secret 1]");
}

#[test]
fn the_capture_does_not_follow_the_timeline() {
    let mut session = shell("echo", &["before"]);
    let document = document(&session);
    let captured = CapturedBlocks::capture(&mut session.timeline, &document, 20);
    let id = document.blocks[0].id;

    session.timeline.reflow(id, 4);

    let frame = frame(&captured, &[], &ImageStore::default());
    assert_eq!(texts(&frame), ["$ echo", "before"]);
}
