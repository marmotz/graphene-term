//! Running the command of a finished block again: whether it can be, and why not. Pure:
//! works on the [`Timeline`], the caller runs the command.

use std::path::{Path, PathBuf};

use crate::assistant::answer::{self, Prompt, Refusal};
use crate::i18n::{AssistantMsg, Msg, TerminalMsg};
use crate::input::hidden;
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
    /// The shell cannot go to the directory of the block.
    NoDirectoryChange,
}

/// Where the command of a block runs again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunIn {
    /// The directory of the prompt.
    Here,
    /// The directory the block ran in; the shell comes back after the command.
    Original,
}

/// The two directories to choose from, when they differ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Directories {
    /// Where the block ran.
    pub original: PathBuf,
    /// Where the prompt is.
    pub current: PathBuf,
    /// The shell can go to [`Self::original`] for one command.
    pub enterable: bool,
}

/// What running a block again sends to the shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub command: String,
    /// Directory to enter first, `None` to run where the prompt is.
    pub directory: Option<String>,
}

impl Unavailable {
    /// The sentence telling the user why.
    pub fn reason(self) -> Msg {
        match self {
            Self::NoCommand => Msg::Terminal(TerminalMsg::RerunNoCommand),
            Self::OtherHost => Msg::Terminal(TerminalMsg::RerunOtherHost),
            Self::Refused(refusal) => Msg::Assistant(AssistantMsg::Refusal(refusal)),
            Self::NoDirectoryChange => Msg::Terminal(TerminalMsg::RerunNoDirectoryChange),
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

/// The path to paste for `directory`, `None` when pasting would change it: control or
/// hidden characters.
fn pasted(directory: &Path) -> Option<&str> {
    directory
        .to_str()
        .filter(|text| !text.chars().any(char::is_control) && hidden::find(text).is_empty())
}

/// The directories of block `id` and of the prompt, when both are known and differ.
pub fn directories(timeline: &Timeline, id: BlockId, prompt: Prompt) -> Option<Directories> {
    let original = timeline.block(id)?.directory.clone()?;
    let current = timeline.current();
    let here = current.directory.clone()?;
    if original == here {
        return None;
    }
    // The path is pasted: without bracketed paste, a tab in it would complete.
    let enterable = current.rundir && prompt.bracketed && pasted(&original).is_some();
    Some(Directories {
        original,
        current: here,
        enterable,
    })
}

/// What running block `id` again in `place` sends to a shell in the state `prompt`.
/// [`RunIn::Original`] changes nothing when the prompt is in that directory.
pub fn run(
    timeline: &Timeline,
    id: BlockId,
    prompt: Prompt,
    place: RunIn,
) -> Result<Run, Unavailable> {
    let command = command(timeline, id, prompt)?.to_owned();
    let directory = match (place, directories(timeline, id, prompt)) {
        (RunIn::Original, Some(directories)) => Some(
            pasted(&directories.original)
                .filter(|_| directories.enterable)
                .ok_or(Unavailable::NoDirectoryChange)?
                .to_owned(),
        ),
        _ => None,
    };
    Ok(Run { command, directory })
}

#[cfg(test)]
mod tests;
