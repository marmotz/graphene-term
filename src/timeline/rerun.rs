//! Running the command of a finished block again: whether it can be, and why not. Pure:
//! works on the [`Timeline`], the caller runs the command.

use crate::assistant::answer::{self, Prompt, Refusal};
use crate::i18n::{AssistantMsg, Msg, TerminalMsg};
use crate::timeline::{BlockId, BlockKind, Status, Timeline};

/// Why the command of a block cannot be run again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unavailable {
    /// The block holds no command: the current one, a note, an empty or abandoned line.
    NoCommand,
    /// The prompt is not on the host the command ran on.
    OtherHost,
    /// The shell cannot receive the command now.
    Refused(Refusal),
}

impl Unavailable {
    /// The sentence telling the user why.
    pub fn reason(self) -> Msg {
        match self {
            Self::NoCommand => Msg::Terminal(TerminalMsg::RerunNoCommand),
            Self::OtherHost => Msg::Terminal(TerminalMsg::RerunOtherHost),
            Self::Refused(refusal) => Msg::Assistant(AssistantMsg::Refusal(refusal)),
        }
    }
}

/// The command which running block `id` again sends to a shell in the state `prompt`.
pub fn command(timeline: &Timeline, id: BlockId, prompt: Prompt) -> Result<&str, Unavailable> {
    // The running command, waiting for its end, is not a finished block.
    if id == timeline.current().id && !prompt.editing {
        return Err(Unavailable::Refused(Refusal::NotAtPrompt));
    }
    let block = timeline
        .block(id)
        .filter(|block| {
            block.kind != BlockKind::Note
                && !block.command.is_empty()
                && !matches!(block.status, Status::Empty | Status::Cancelled)
        })
        .ok_or(Unavailable::NoCommand)?;
    if block.host != timeline.current().host {
        return Err(Unavailable::OtherHost);
    }
    answer::execution(&block.command, prompt).map_err(Unavailable::Refused)?;
    Ok(&block.command)
}

#[cfg(test)]
mod tests;
