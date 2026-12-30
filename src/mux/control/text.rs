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
                count: pane_text::block_count(timeline),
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
mod tests;
