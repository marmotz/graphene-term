//! Bookmarks on blocks: marked blocks are kept under a cap of their own (see
//! `Timeline::evict`). Pure: works on the [`Timeline`]. Marking or unmarking a block
//! never evicts anything, so a bookmark removed by mistake can be put back.

use crate::timeline::block_actions::{self, Part};
use crate::timeline::{BlockId, BlockKind, Phase, Status, Timeline};

/// The mark of a block.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bookmark {
    pub name: Option<String>,
}

/// A marked block, as the list of bookmarks shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookmarkedBlock {
    pub id: BlockId,
    pub name: Option<String>,
    /// The first line of its command, read on its prompt when the shell sent none.
    pub command: String,
    pub status: Status,
}

impl Timeline {
    /// The marked blocks, the newest first, the running command included.
    pub fn bookmarked_blocks(&self) -> Vec<BookmarkedBlock> {
        let entry = |id, bookmark: &Bookmark, status| {
            let command = block_actions::text(self, id, Part::Command).unwrap_or_default();
            BookmarkedBlock {
                id,
                name: bookmark.name.clone(),
                command: command.lines().next().unwrap_or_default().to_owned(),
                status,
            }
        };
        let current = self
            .current
            .bookmark
            .as_ref()
            .map(|bookmark| entry(self.current.id, bookmark, Status::Running));
        let finished = self.blocks.iter().rev().filter_map(|block| {
            let bookmark = block.bookmark.as_ref()?;
            Some(entry(block.id, bookmark, block.status))
        });
        current.into_iter().chain(finished).collect()
    }

    /// The bookmark of block `id`, finished or current.
    pub fn bookmark(&self, id: BlockId) -> Option<&Bookmark> {
        if id == self.current.id {
            return self.current.bookmark.as_ref();
        }
        self.block(id)?.bookmark.as_ref()
    }

    /// Whether block `id` can be marked: a finished block with a command line, or the
    /// command running. The prompt waiting for a command cannot.
    pub fn is_bookmarkable(&self, id: BlockId) -> bool {
        if id == self.current.id {
            return self.current.phase == Phase::Running;
        }
        self.block(id)
            .is_some_and(|block| block.status != Status::Empty)
    }

    /// Marks block `id` when it can be, keeping the name of an existing bookmark.
    pub fn add_bookmark(&mut self, id: BlockId) {
        if let Some(slot) = self.bookmark_slot(id) {
            slot.get_or_insert_default();
        }
    }

    /// Removes the bookmark of block `id`, its name with it.
    pub fn remove_bookmark(&mut self, id: BlockId) {
        if let Some(slot) = self.bookmark_slot(id) {
            *slot = None;
        }
    }

    /// Marks the blocks of `ids` that can be, or removes their bookmarks when none of
    /// them is left to mark.
    pub fn toggle_bookmarks(&mut self, ids: &[BlockId]) {
        let unmarked = |id: &BlockId| self.is_bookmarkable(*id) && self.bookmark(*id).is_none();
        let mark = ids.iter().any(unmarked);
        for &id in ids {
            if mark {
                self.add_bookmark(id);
            } else {
                self.remove_bookmark(id);
            }
        }
    }

    /// Names the bookmark of block `id`, marking it first when needed. The name is
    /// trimmed; an empty one leaves the bookmark without a name.
    pub fn name_bookmark(&mut self, id: BlockId, name: &str) {
        if let Some(slot) = self.bookmark_slot(id) {
            let name = name.trim();
            slot.get_or_insert_default().name = (!name.is_empty()).then(|| name.to_owned());
        }
    }

    /// Gives the blocks of the replay to come the bookmarks `saved`: the offset each
    /// block opened at, and the name of its bookmark. Forgotten once the replay ends.
    pub fn restore_bookmarks(&mut self, saved: impl IntoIterator<Item = (u64, Option<String>)>) {
        self.restoring = saved
            .into_iter()
            .map(|(opened, name)| (opened, Bookmark { name }))
            .collect();
    }

    /// The bookmarks, finished or current, as [`Timeline::restore_bookmarks`] takes
    /// them.
    pub fn saved_bookmarks(&self) -> Vec<(u64, Option<String>)> {
        let finished = self
            .blocks
            .iter()
            .filter(|block| block.kind == BlockKind::Shell)
            .map(|block| (block.opened, &block.bookmark));
        finished
            .chain([(self.current.opened, &self.current.bookmark)])
            .filter_map(|(opened, bookmark)| Some((opened, bookmark.as_ref()?.name.clone())))
            .collect()
    }

    /// The ranges of the pane's output to keep for a later replay, when they may have
    /// changed since the last call: the blocks with a bookmark, and those older than the
    /// unbroken end of the timeline. `None` during a replay, the list being partial.
    pub fn take_keep(&mut self) -> Option<Vec<(u64, u64)>> {
        if self.replaying || !std::mem::take(&mut self.keep_changed) {
            return None;
        }
        let ranges = self
            .blocks
            .iter()
            .filter(|block| block.kind == BlockKind::Shell)
            .filter(|block| block.bookmark.is_some() || block.opened < self.tail)
            .map(|block| (block.opened, block.closed))
            .collect();
        Some(ranges)
    }

    /// Where the bookmark of block `id` lives, `None` when it cannot be marked.
    fn bookmark_slot(&mut self, id: BlockId) -> Option<&mut Option<Bookmark>> {
        if !self.is_bookmarkable(id) {
            return None;
        }
        self.keep_changed = true;
        if id == self.current.id {
            return Some(&mut self.current.bookmark);
        }
        self.block_mut(id).map(|block| &mut block.bookmark)
    }
}

#[cfg(test)]
mod tests;
