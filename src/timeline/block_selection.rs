//! Selected blocks of a pane: one or several, the anchor of a range and the last block
//! targeted. Pure: works on the [`Timeline`]. Block ids increase with time, so the set
//! is in terminal order.

use std::collections::BTreeSet;

use crate::timeline::{BlockId, Phase, Timeline};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BlockSelection {
    blocks: BTreeSet<BlockId>,
    /// Where a range starts.
    anchor: Option<BlockId>,
    /// Where the block navigation and the page scrolling start.
    last: Option<BlockId>,
}

impl BlockSelection {
    /// Block `id` alone, which is the anchor.
    pub fn single(id: BlockId) -> Self {
        Self {
            blocks: BTreeSet::from([id]),
            anchor: Some(id),
            last: Some(id),
        }
    }

    /// Every finished block and the command running, the first one being the anchor.
    pub fn all(timeline: &Timeline) -> Self {
        let current = timeline.current();
        let running = (current.phase == Phase::Running).then_some(current.id);
        let blocks: BTreeSet<BlockId> = timeline
            .blocks()
            .iter()
            .map(|block| block.id)
            .chain(running)
            .collect();
        Self {
            anchor: blocks.first().copied(),
            last: blocks.last().copied(),
            blocks,
        }
    }

    /// Whether a range can start: the anchor is still in the timeline.
    pub fn has_anchor(&self, timeline: &Timeline) -> bool {
        self.anchor.is_some_and(|anchor| timeline.contains(anchor))
    }

    /// Whether the selected blocks are those of `other`, whatever their anchors.
    pub fn same_blocks(&self, other: &Self) -> bool {
        self.blocks == other.blocks
    }

    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    pub fn len(&self) -> usize {
        self.blocks.len()
    }

    pub fn contains(&self, id: BlockId) -> bool {
        self.blocks.contains(&id)
    }

    /// A click on the status bar of block `id`: `Shift` (`extend`) selects the blocks
    /// from the anchor to it, `Ctrl` (`toggle`) adds or removes it, otherwise it is
    /// selected alone. `Shift` wins over `Ctrl`.
    pub fn press(&mut self, timeline: &Timeline, id: BlockId, extend: bool, toggle: bool) {
        if extend {
            self.extend(timeline, id);
        } else if toggle {
            self.toggle(id);
        } else {
            *self = Self::single(id);
        }
    }

    /// Selects every block from the anchor to `id`, the anchor staying. Without an
    /// anchor still in the timeline, `id` alone.
    fn extend(&mut self, timeline: &Timeline, id: BlockId) {
        let Some(anchor) = self.anchor.filter(|anchor| timeline.contains(*anchor)) else {
            *self = Self::single(id);
            return;
        };
        let range = anchor.min(id)..=anchor.max(id);
        self.blocks = timeline
            .blocks()
            .iter()
            .map(|block| block.id)
            .chain([timeline.current().id])
            .filter(|block| range.contains(block))
            .collect();
        self.last = Some(id);
    }

    /// Adds `id`, or removes it when selected. It becomes the anchor.
    fn toggle(&mut self, id: BlockId) {
        if !self.blocks.remove(&id) {
            self.blocks.insert(id);
        }
        self.anchor = Some(id);
        self.last = Some(id);
    }

    /// The selected blocks still in the timeline, in terminal order.
    pub fn present(&self, timeline: &Timeline) -> Vec<BlockId> {
        self.blocks
            .iter()
            .copied()
            .filter(|id| timeline.contains(*id))
            .collect()
    }

    /// The last block targeted while it is in the timeline, otherwise the last selected
    /// one. `None` without a selection.
    pub fn focus(&self, timeline: &Timeline) -> Option<BlockId> {
        if self.blocks.is_empty() {
            return None;
        }
        self.last
            .filter(|id| timeline.contains(*id))
            .or_else(|| self.present(timeline).pop())
    }
}

#[cfg(test)]
mod tests;
