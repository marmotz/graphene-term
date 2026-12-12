//! Selected blocks of a pane: one or several, the anchor of a range and the last block
//! targeted. Pure: works on the [`Timeline`]. Block ids increase with time, so the set
//! is in terminal order.

use std::collections::BTreeSet;

use crate::timeline::{BlockId, Timeline};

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
mod tests {
    use super::*;
    use crate::timeline::testing::Session;

    /// Four finished blocks, then a fresh prompt.
    fn blocks() -> Session {
        let mut session = Session::sized(20, 10, 1000);
        for command in ["one", "two", "three", "four"] {
            session.command(command, &["x"], 0);
        }
        session.feed("$ ");
        session
    }

    fn ids(selection: &BlockSelection, timeline: &Timeline) -> Vec<u64> {
        selection.present(timeline).iter().map(|id| id.0).collect()
    }

    #[test]
    fn a_click_selects_one_block() {
        let timeline = &blocks().timeline;
        let mut selection = BlockSelection::default();
        selection.press(timeline, BlockId(1), false, false);
        selection.press(timeline, BlockId(2), false, false);
        assert_eq!(ids(&selection, timeline), [2]);
        assert_eq!(selection.focus(timeline), Some(BlockId(2)));
    }

    #[test]
    fn shift_extends_from_the_anchor_both_ways() {
        let timeline = &blocks().timeline;
        let mut selection = BlockSelection::single(BlockId(1));
        selection.press(timeline, BlockId(3), true, false);
        assert_eq!(ids(&selection, timeline), [1, 2, 3]);
        selection.press(timeline, BlockId(0), true, false);
        assert_eq!(ids(&selection, timeline), [0, 1]);
        assert_eq!(selection.focus(timeline), Some(BlockId(0)));

        // The range may end on the current block.
        let current = timeline.current().id;
        selection.press(timeline, current, true, false);
        assert_eq!(ids(&selection, timeline), [1, 2, 3, current.0]);
    }

    #[test]
    fn shift_without_anchor_is_a_click() {
        let timeline = &blocks().timeline;
        let mut selection = BlockSelection::default();
        selection.press(timeline, BlockId(2), true, false);
        assert_eq!(selection, BlockSelection::single(BlockId(2)));
    }

    #[test]
    fn control_adds_and_removes_blocks_and_moves_the_anchor() {
        let timeline = &blocks().timeline;
        let mut selection = BlockSelection::single(BlockId(0));
        selection.press(timeline, BlockId(2), false, true);
        assert_eq!(ids(&selection, timeline), [0, 2]);
        selection.press(timeline, BlockId(3), true, false);
        assert_eq!(ids(&selection, timeline), [2, 3]);
        selection.press(timeline, BlockId(3), false, true);
        assert_eq!(ids(&selection, timeline), [2]);
        assert_eq!(selection.focus(timeline), Some(BlockId(3)));
        selection.press(timeline, BlockId(2), false, true);
        assert!(selection.is_empty());
        assert_eq!(selection.focus(timeline), None);
    }

    #[test]
    fn evicted_blocks_leave_the_selection_and_the_anchor() {
        // A scrollback of 4 rows keeps the last two blocks only.
        let mut session = Session::new(4);
        session.command("a", &["1"], 0);
        let mut selection = BlockSelection::single(BlockId(0));
        session.command("b", &["1"], 0);
        selection.press(&session.timeline, BlockId(1), false, true);
        session.command("c", &["1"], 0);
        let timeline = &session.timeline;
        assert_eq!(ids(&selection, timeline), [1]);
        assert_eq!(selection.focus(timeline), Some(BlockId(1)));

        let mut gone = BlockSelection::single(BlockId(0));
        assert_eq!(gone.focus(timeline), None);
        gone.press(timeline, BlockId(2), true, false);
        assert_eq!(gone, BlockSelection::single(BlockId(2)));
    }
}
