//! The answer to [`Action::GetText`](super::Action::GetText), read from the terminal of
//! a pane and its command blocks. Pure: the same for a pane of a window and for one
//! replayed without a window.

use alacritty_terminal::term::Term;

use super::{BlockStatus, BlockText, ControlError, Reply, TextRange};
use crate::mux::protocol::MAX_PAYLOAD_LEN;
use crate::timeline::pane_text::{self, Style};
use crate::timeline::{Block, Status, Timeline};

/// The longest answer sent, in bytes of JSON: under what a peer accepts, with room for
/// the rest of the message.
const MAX_TEXT: usize = MAX_PAYLOAD_LEN - 1024 * 1024;

/// Reads `range` of the pane whose current block is in `live`, with its ANSI sequences
/// when `ansi`.
pub fn read<L>(
    timeline: &Timeline,
    live: &Term<L>,
    range: TextRange,
    ansi: bool,
) -> Result<Reply, ControlError> {
    let style = if ansi { Style::Ansi } else { Style::Plain };
    let reply = match range {
        TextRange::Screen => Reply::Text {
            text: pane_text::screen(timeline, live, style),
        },
        TextRange::History => Reply::Text {
            text: pane_text::history(timeline, live, style),
        },
        TextRange::Block { number } => {
            let block = pane_text::block(timeline, number).ok_or(ControlError::NoBlock {
                count: timeline.blocks().len(),
            })?;
            Reply::Block(block_text(timeline, block, style))
        }
    };
    within(reply, MAX_TEXT)
}

fn block_text(timeline: &Timeline, block: &Block, style: Style) -> BlockText {
    let (status, exit_code) = match block.status {
        Status::Success => (BlockStatus::Success, Some(0)),
        Status::Failure(code) => (BlockStatus::Failure, Some(code)),
        Status::Cancelled => (BlockStatus::Cancelled, None),
        Status::Empty => (BlockStatus::Empty, None),
        // A finished block is never running.
        Status::Unknown | Status::Running => (BlockStatus::Unknown, None),
    };
    BlockText {
        command: pane_text::command(timeline, block),
        output: pane_text::output(timeline, block, style),
        status,
        exit_code,
    }
}

/// `reply`, refused when its texts take more than `max` bytes of JSON: a peer closes the
/// connection on a message too long.
fn within(reply: Reply, max: usize) -> Result<Reply, ControlError> {
    let len = match &reply {
        Reply::Text { text } => json_len(text),
        Reply::Block(block) => {
            json_len(&block.output) + block.command.as_deref().map_or(0, json_len)
        }
        _ => 0,
    };
    if len > max {
        return Err(ControlError::TextTooLong);
    }
    Ok(reply)
}

/// The bytes `text` takes in a JSON string.
fn json_len(text: &str) -> usize {
    text.bytes()
        .map(|byte| match byte {
            b'"' | b'\\' | b'\n' | b'\r' | b'\t' | 0x08 | 0x0c => 2,
            0..=0x1f => 6,
            _ => 1,
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::testing::{Session, cancel, prompt};

    fn read_from(session: &Session, range: TextRange, ansi: bool) -> Result<Reply, ControlError> {
        read(&session.timeline, &session.term, range, ansi)
    }

    fn block(number: usize) -> TextRange {
        TextRange::Block { number }
    }

    #[test]
    fn each_range_is_read_plain_or_styled() {
        let mut session = Session::sized(20, 2, 1000);
        session.command("ls", &["\x1b[31ma\x1b[0m", "b"], 2);
        session.feed("$ ");
        let text = |text: &str| Ok(Reply::Text { text: text.into() });
        let read = |range, ansi| read_from(&session, range, ansi);
        assert_eq!(read(TextRange::Screen, false), text("b\n$"));
        assert_eq!(read(TextRange::History, false), text("$ ls\na\nb\n$"));
        assert_eq!(
            read(TextRange::History, true),
            text("$ ls\n\x1b[31ma\x1b[0m\nb\n$")
        );
        let ls = |output: &str| {
            Ok(Reply::Block(BlockText {
                command: Some("ls".into()),
                output: output.into(),
                status: BlockStatus::Failure,
                exit_code: Some(2),
            }))
        };
        assert_eq!(read(block(1), false), ls("a\nb"));
        assert_eq!(read(block(1), true), ls("\x1b[31ma\x1b[0m\nb"));
    }

    #[test]
    fn a_missing_block_tells_how_many_there_are() {
        let mut session = Session::new(1000);
        session.feed("no shell integration\r\n");
        let missing = |count| Err(ControlError::NoBlock { count });
        assert_eq!(read_from(&session, block(1), false), missing(0));
        session.command("ls", &[], 0);
        assert!(read_from(&session, block(1), false).is_ok());
        assert_eq!(read_from(&session, block(2), false), missing(1));
    }

    #[test]
    fn a_command_line_that_ran_nothing_has_no_exit_code() {
        let mut session = Session::new(1000);
        session.feed(&format!("{}$ typed{}\r\n", prompt(), cancel()));
        let Ok(Reply::Block(cancelled)) = read_from(&session, block(1), false) else {
            panic!("expected a block");
        };
        assert_eq!(cancelled.status, BlockStatus::Cancelled);
        assert_eq!((cancelled.exit_code, &*cancelled.output), (None, ""));
    }

    #[test]
    fn a_text_too_long_for_a_message_is_refused() {
        let reply = |text: &str| Reply::Text { text: text.into() };
        assert_eq!(within(reply("abcd"), 4), Ok(reply("abcd")));
        assert_eq!(within(reply("abcde"), 4), Err(ControlError::TextTooLong));
        // Counted as sent.
        let escaped = "\x1b[1m\t\"\u{e9}\n\u{7f}\u{1}";
        let sent = serde_json::to_string(escaped).unwrap().len() - 2;
        assert_eq!(json_len(escaped), sent);
        assert!(within(reply(escaped), sent - 1).is_err());
        let block = Reply::Block(BlockText {
            command: Some("ls".into()),
            output: "abc".into(),
            ..BlockText::default()
        });
        assert!(within(block.clone(), 5).is_ok());
        assert!(within(block, 4).is_err());
    }
}
