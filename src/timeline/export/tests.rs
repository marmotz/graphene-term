use super::testing::document;
use super::*;
use crate::timeline::testing::{Session, cancel, end, start};

fn texts(block: &ExportBlock) -> Vec<String> {
    block.text_lines()
}

#[test]
fn wrapped_lines_are_joined_and_indentation_is_kept() {
    let mut session = Session::sized(10, 5, 1000);
    session.command("cat f", &["    abcdefghij   ", "", "  end"], 0);
    let block = &document(&session).blocks[0];
    assert_eq!(texts(block), ["$ cat f", "    abcdefghij", "", "  end"]);
}

#[test]
fn wide_characters_appear_once() {
    let mut session = Session::sized(5, 5, 1000);
    session.command("x", &["漢字漢字 e\u{301}"], 0);
    let block = &document(&session).blocks[0];
    assert_eq!(texts(block), ["$ x", "漢字漢字 e\u{301}"]);
}

#[test]
fn colored_blanks_at_the_end_of_a_line_are_kept() {
    let mut session = Session::new(1000);
    session.command("x", &["a\x1b[41m  \x1b[0m   "], 0);
    let line = &document(&session).blocks[0].lines[0];
    assert_eq!(line.len(), 2);
    assert_eq!(line[1].text, "  ");
    assert_eq!(line[1].bg, Color::Named(NamedColor::Red));
}

#[test]
fn a_missing_command_never_brings_the_prompt_in() {
    let mut session = Session::new(1000);
    session.feed(&format!("me@host$ ls\r\n{}out\r\n{}", start(""), end(0)));
    let block = &document(&session).blocks[0];
    assert_eq!(block.command, None);
    assert_eq!(texts(block), ["out"]);
}

#[test]
fn only_finished_commands_are_captured() {
    let mut session = Session::new(1000);
    session.command("one", &["1"], 0);
    session.feed(&format!("$ typed{}\r\n", cancel()));
    session.command("two", &[], 3);
    session.feed(&format!("$ make\r\n{}", start("make")));
    let timeline = &session.timeline;
    let mut ids: Vec<BlockId> = timeline.blocks().iter().map(|b| b.id).collect();
    ids.push(timeline.current().id);
    let document = Document::capture(timeline, &ids).expect("two commands");
    let commands: Vec<_> = document
        .blocks
        .iter()
        .map(|b| b.command.as_deref())
        .collect();
    assert_eq!(commands, [Some("one"), Some("two")]);
    assert_eq!(document.blocks[1].status, Status::Failure(3));
    assert!(document.blocks[1].lines.is_empty());
    assert_eq!(Document::capture(timeline, &[timeline.current().id]), None);
}

#[test]
fn status_line_leaves_out_what_is_unknown() {
    let mut block = ExportBlock {
        id: BlockId(0),
        command: None,
        status: Status::Failure(2),
        duration: Some(Duration::from_secs(75)),
        lines: Vec::new(),
    };
    let line = |block: &ExportBlock| block.status_line(Lang::EnUs);
    assert_eq!(
        line(&block).as_deref(),
        Some("Failed (code 2) · 1 min 15 s")
    );
    block.duration = None;
    assert_eq!(line(&block).as_deref(), Some("Failed (code 2)"));
    block.status = Status::Unknown;
    assert_eq!(line(&block), None);
    block.duration = Some(Duration::from_secs(4));
    assert_eq!(line(&block).as_deref(), Some("4 s"));
    block.status = Status::Success;
    assert_eq!(
        block.status_line(Lang::Fr).as_deref(),
        Some("Réussie · 4 s")
    );
}

#[test]
fn plain_text_separates_the_blocks() {
    let mut session = Session::new(1000);
    session.command("one", &["1"], 0);
    session.command("two", &[], 1);
    let mut document = document(&session);
    for block in &mut document.blocks {
        block.duration = None;
    }
    assert_eq!(
        document.plain_text(Lang::EnUs),
        "$ one\n1\nSucceeded\n\n$ two\nFailed (code 1)\n"
    );
}

#[test]
fn a_recorded_block_takes_its_status_from_the_exit_code() {
    for (exit_code, status) in [
        (Some(0), Status::Success),
        (Some(2), Status::Failure(2)),
        (None, Status::Unknown),
    ] {
        let block = ExportBlock::recorded("ls\x1b -l", exit_code, None, Vec::new());
        assert_eq!(block.status, status);
        assert_eq!(block.command.as_deref(), Some("ls -l"));
    }
    assert_eq!(
        ExportBlock::recorded("", Some(0), None, Vec::new()).command,
        None
    );
}
