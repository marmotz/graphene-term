use super::*;
use crate::mux::control::{BlockStatus, BlockText, TextRange};
use crate::mux::journal::Journal;
use crate::mux::layout::BookmarkLayout;
use crate::timeline::testing::{Session, TOKEN, end, prompt, start};

const SIZE: PtySize = PtySize {
    cols: 20,
    rows: 5,
    cell_width: 8,
    cell_height: 16,
};

fn recording(journal: &Journal) -> Recording {
    Recording {
        kept: journal.kept().cloned().collect(),
        journal: journal.replay(),
        size: SIZE,
        saved: PaneLayout {
            token: TOKEN.into(),
            ..PaneLayout::default()
        },
    }
}

fn journal(bytes: &str) -> Journal {
    let mut journal = Journal::new();
    journal.append(bytes.as_bytes());
    journal
}

fn config() -> Config {
    Config {
        scrolling_history: 100,
        kitty_keyboard: true,
        ..Config::default()
    }
}

fn get(recording: &Recording, range: TextRange, ansi: bool) -> Result<Reply, ControlError> {
    match run(recording, config(), true, &Action::GetText { range, ansi })? {
        Outcome::Answer(reply) => Ok(reply),
        other => panic!("expected an answer, got {other:?}"),
    }
}

fn text(recording: &Recording, range: TextRange) -> String {
    match get(recording, range, false) {
        Ok(Reply::Text { text }) => text,
        other => panic!("expected a text, got {other:?}"),
    }
}

fn press(bytes: &str, keys: &[&str]) -> Result<Outcome, ControlError> {
    let keys = keys.iter().map(|key| (*key).to_owned()).collect();
    run(
        &recording(&journal(bytes)),
        config(),
        true,
        &Action::SendKey { keys },
    )
}

/// A command and its output, as the shell integration marks them.
fn command(name: &str, output: &str, status: i32) -> String {
    format!(
        "{}$ {name}\r\n{}{output}{}",
        prompt(),
        start(name),
        end(status)
    )
}

#[test]
fn a_replayed_pane_reads_as_the_one_of_a_window() {
    let stream = [
        command(
            "ls",
            "\x1b[31mred\x1b[0m\r\na line longer than the grid\r\n",
            0,
        ),
        command("make", "failed\r\n", 2),
        format!("{}$ typ", prompt()),
    ]
    .concat();
    let mut shown = Session::sized(SIZE.cols.into(), SIZE.rows.into(), 100);
    shown.feed(&stream);
    let recording = recording(&journal(&stream));
    for range in [
        TextRange::Screen,
        TextRange::History,
        TextRange::Block { number: 1 },
        TextRange::Block { number: 2 },
        TextRange::Block { number: 3 },
    ] {
        for ansi in [false, true] {
            assert_eq!(
                get(&recording, range, ansi),
                text::read(&shown.timeline, &shown.term, range, ansi),
                "{range:?} {ansi}"
            );
        }
    }
    assert_eq!(
        get(&recording, TextRange::Block { number: 1 }, false),
        Ok(Reply::Block(BlockText {
            command: Some("make".into()),
            output: "failed".into(),
            status: BlockStatus::Failure,
            exit_code: Some(2),
        }))
    );
}

#[test]
fn a_pane_whose_token_is_lost_has_no_block() {
    let mut recording = recording(&journal(&command("ls", "file\r\n", 0)));
    recording.saved = PaneLayout::default();
    assert_eq!(
        get(&recording, TextRange::Block { number: 1 }, false),
        Err(ControlError::NoBlock { count: 0 })
    );
    assert!(text(&recording, TextRange::History).contains("file"));
}

#[test]
fn a_journal_cut_at_its_start_is_read_from_there() {
    let mut journal = Journal::with_cap(64);
    for line in 0..30 {
        journal.append(format!("line {line}\r\n").as_bytes());
    }
    assert!(journal.is_truncated());
    let text = text(&recording(&journal), TextRange::History);
    assert!(!text.contains("line 1\n"), "{text}");
    assert!(text.starts_with("line 2"), "{text}");
    assert!(text.ends_with("line 28\nline 29"), "{text}");
}

#[test]
fn a_bookmarked_block_kept_apart_is_read_before_the_journal() {
    let kept = command("first", "one\r\n", 0);
    let mut journal = journal(&kept);
    let cut = journal.end();
    journal.keep(vec![(0, cut)]);
    journal.append(command("lost", "two\r\n", 0).as_bytes());
    let end = journal.end();
    journal.append(command("last", "three\r\n", 0).as_bytes());
    journal.trim(end);
    let mut recording = recording(&journal);
    assert_eq!(recording.kept.len(), 1);
    recording.saved.bookmarks = vec![BookmarkLayout {
        opened: 0,
        name: None,
    }];
    let text = text(&recording, TextRange::History);
    assert!(text.contains("one") && text.contains("three"), "{text}");
    assert!(!text.contains("two"), "{text}");
    assert!(matches!(
        get(&recording, TextRange::Block { number: 2 }, false),
        Ok(Reply::Block(block)) if block.command.as_deref() == Some("first")
    ));
}

#[test]
fn the_size_of_the_pane_is_the_one_of_its_screen() {
    let mut recording = recording(&journal("1\r\n2\r\n3\r\n4"));
    recording.size.rows = 2;
    assert_eq!(text(&recording, TextRange::Screen), "3\n4");
    // Unknown, or too small for a grid.
    recording.size = PtySize::default();
    assert_eq!(text(&recording, TextRange::Screen), "1\n2\n3\n4");
    recording.size = PtySize {
        cols: 1,
        rows: 1,
        ..PtySize::default()
    };
    assert_eq!(text(&recording, TextRange::Screen), "4");
}

#[test]
fn what_a_synchronized_update_holds_back_is_read() {
    let recording = recording(&journal("before\r\n\x1b[?2026hheld"));
    assert_eq!(text(&recording, TextRange::Screen), "before\nheld");
}

#[test]
fn keys_are_pressed_for_the_mode_the_program_left() {
    let typed = |bytes: &[u8]| Ok(Outcome::Type(bytes.to_vec()));
    assert_eq!(press("", &["up", "enter"]), typed(b"\x1b[A\r"));
    assert_eq!(press("\x1b[?1h", &["up"]), typed(b"\x1bOA"));
    assert_eq!(press("\x1b[>1u", &["ctrl+c"]), typed(b"\x1b[99;5u"));
    assert_eq!(press("\x1b[?1h\x1b[?1l", &["up"]), typed(b"\x1b[A"));
    assert_ne!(
        press("\x1b[>4;2m", &["ctrl+enter"]),
        press("", &["ctrl+enter"])
    );
    assert_eq!(
        press("", &["a", "copy"]),
        Err(ControlError::InvalidKey { key: "copy".into() })
    );
}

#[test]
fn an_image_is_left_for_the_window() {
    let (path, name) = crate::renderer::graphics::testing::temp_image_file("headless", &[0; 4]);
    let stream = format!("a\x1b_Ga=T,f=32,s=1,v=1,t=t;{name}\x1b\\b");
    assert_eq!(text(&recording(&journal(&stream)), TextRange::Screen), "ab");
    assert!(path.exists());
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn the_standard_marks_follow_the_setting() {
    let recording = recording(&journal("> ls\r\n\x1b]133;C\x07a\r\n\x1b]133;D;0\x07"));
    let block = Action::GetText {
        range: TextRange::Block { number: 1 },
        ansi: false,
    };
    assert!(matches!(
        run(&recording, config(), true, &block),
        Ok(Outcome::Answer(Reply::Block(_)))
    ));
    assert_eq!(
        run(&recording, config(), false, &block),
        Err(ControlError::NoBlock { count: 0 })
    );
}
