//! Block actions: which block an action targets, block navigation and the copied texts
//! of a block. Pure: works on the [`Timeline`], no window or clipboard access. The
//! navigable blocks are the finished ones, oldest first, then the current one.

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::Term;

use crate::search::selection::clean_copied_text;
use crate::timeline::block_selection::BlockSelection;
use crate::timeline::{BlockId, BlockKind, Phase, Timeline};

/// Direction of a block navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Previous,
    Next,
}

/// Part of a block copied to the clipboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Command,
    Output,
}

/// `selected` when it is still in the timeline: a finished block or the current one.
fn selectable(timeline: &Timeline, selected: Option<BlockId>) -> Option<BlockId> {
    selected.filter(|id| timeline.contains(*id))
}

fn last_finished(timeline: &Timeline) -> Option<BlockId> {
    let mut blocks = timeline.blocks().iter().rev();
    let last = blocks.find(|block| block.kind != BlockKind::Note);
    last.map(|block| block.id)
}

/// Blocks an action applies to, in terminal order: the selected blocks still there (the
/// current one included), otherwise the last finished block.
pub fn targets(timeline: &Timeline, selection: &BlockSelection) -> Vec<BlockId> {
    let selected = selection.present(timeline);
    if selected.is_empty() {
        last_finished(timeline).into_iter().collect()
    } else {
        selected
    }
}

/// The single block an action on one block acts on: the focused one of `selection`, the
/// last finished block without a selection.
pub fn focused_target(timeline: &Timeline, selection: &BlockSelection) -> Option<BlockId> {
    selection
        .focus(timeline)
        .or_else(|| last_finished(timeline))
}

/// The non-empty `part` texts of the blocks `ids`, one after the other.
pub fn joined_text(timeline: &Timeline, ids: &[BlockId], part: Part) -> Option<String> {
    join(ids.iter().filter_map(|id| text(timeline, *id, part)))
}

/// The non-empty whole texts of the blocks `ids`, one after the other.
pub fn blocks_text(timeline: &Timeline, ids: &[BlockId]) -> Option<String> {
    join(ids.iter().filter_map(|id| block_text(timeline, *id)))
}

fn join(texts: impl Iterator<Item = String>) -> Option<String> {
    let texts: Vec<String> = texts.collect();
    (!texts.is_empty()).then(|| texts.join("\n"))
}

/// Block selected by a navigation through the finished blocks then the current one:
/// the neighbour of the selected block in `direction`, the selected block itself at
/// either end. Without a selected block, `Previous` gives the last finished block
/// (the current one when there is none) and `Next` the current block.
pub fn neighbour(
    timeline: &Timeline,
    selected: Option<BlockId>,
    direction: Direction,
) -> Option<BlockId> {
    let current = timeline.current().id;
    let Some(selected) = selectable(timeline, selected) else {
        return Some(match direction {
            Direction::Previous => last_finished(timeline).unwrap_or(current),
            Direction::Next => current,
        });
    };
    let blocks = timeline.blocks();
    // Finished blocks are ordered oldest first, ids increasing; the current block has
    // the greatest id.
    let found = match direction {
        Direction::Previous => blocks
            .iter()
            .rev()
            .find(|block| block.id < selected)
            .map(|block| block.id),
        Direction::Next if selected == current => None,
        Direction::Next => Some(
            blocks
                .iter()
                .find(|block| block.id > selected)
                .map_or(current, |block| block.id),
        ),
    };
    Some(found.unwrap_or(selected))
}

/// The closest bookmarked block in `direction` from the selected block, the running
/// command included. Without a selected block, `Previous` gives the newest bookmarked
/// block and `Next` nothing. `None` when the selection must not change.
pub fn bookmarked_neighbour(
    timeline: &Timeline,
    selected: Option<BlockId>,
    direction: Direction,
) -> Option<BlockId> {
    let selected = selectable(timeline, selected);
    let current = timeline.current();
    let mut marked = timeline
        .blocks()
        .iter()
        .map(|block| (block.id, block.bookmark.is_some()))
        .chain([(current.id, current.bookmark.is_some())])
        .filter_map(|(id, marked)| marked.then_some(id));
    match (direction, selected) {
        (Direction::Previous, None) => marked.next_back(),
        (Direction::Previous, Some(selected)) => marked.rfind(|id| *id < selected),
        (Direction::Next, None) => None,
        (Direction::Next, Some(selected)) => marked.find(|id| *id > selected),
    }
}

/// Cleaned text of block `id`: its command, then its output. `None` when both are
/// empty.
pub fn block_text(timeline: &Timeline, id: BlockId) -> Option<String> {
    let parts: Vec<String> = [Part::Command, Part::Output]
        .into_iter()
        .filter_map(|part| text(timeline, id, part))
        .collect();
    (!parts.is_empty()).then(|| parts.join("\n"))
}

/// Cleaned text of one part of block `id`, `None` when that part is empty. The command
/// is the one its `start` signal carried, or the last header row (where the command was
/// typed) when the signal carried none. The current block has a command once it runs,
/// none at the prompt, and never an output: it is frozen only when the command ends.
pub fn text(timeline: &Timeline, id: BlockId, part: Part) -> Option<String> {
    let current = timeline.current();
    let (command, header, output) = if id == current.id {
        if current.phase == Phase::Prompt {
            return None;
        }
        (&current.command, current.header.as_ref()?, None)
    } else {
        let block = timeline.block(id)?;
        // The line of a note is no command of the user.
        if block.kind == BlockKind::Note {
            return None;
        }
        (&block.command, &block.header, Some(&block.output))
    };
    let text = match part {
        Part::Command if !command.is_empty() => command.clone(),
        Part::Command => {
            let last = header.bottommost_line();
            rows_text(header, last, last)
        }
        Part::Output => {
            let output = output?;
            rows_text(output, output.topmost_line(), output.bottommost_line())
        }
    };
    Some(clean_copied_text(&text)).filter(|text| !text.is_empty())
}

/// Text of the rows `first` to `last` of a frozen terminal.
fn rows_text<L>(term: &Term<L>, first: Line, last: Line) -> String {
    term.bounds_to_string(
        Point::new(first, Column(0)),
        Point::new(last, term.last_column()),
    )
}

#[cfg(test)]
mod tests;
