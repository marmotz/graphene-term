//! Bookmarks on blocks: marked blocks are kept under a cap of their own (see
//! `Timeline::evict`). Pure: works on the [`Timeline`]. Marking or unmarking a block
//! never evicts anything, so a bookmark removed by mistake can be put back.

use crate::timeline::block_actions::{self, Part};
use crate::timeline::{BlockId, Phase, Status, Timeline};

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
mod tests {
    use super::*;
    use crate::timeline::testing::{Session, end, prompt, start};

    /// The ids of the finished blocks.
    fn ids(session: &Session) -> Vec<u64> {
        session.timeline.blocks().iter().map(|b| b.id.0).collect()
    }

    /// Runs the command `name`, two frozen rows, ending at the offset `closed`.
    fn command_until(session: &mut Session, name: &str, closed: u64) {
        session.timeline.set_offset(closed);
        session.command(name, &["out"], 0);
    }

    #[test]
    fn the_list_reads_the_command_on_the_prompt_when_the_shell_sent_none() {
        let mut session = Session::new(100);
        session.command("", &["out"], 0);
        session.timeline.add_bookmark(BlockId(0));
        let list = session.timeline.bookmarked_blocks();
        assert!(!list[0].command.is_empty(), "{list:?}");
    }

    #[test]
    fn the_list_gives_the_marked_blocks_newest_first_with_the_running_one() {
        let mut session = Session::new(100);
        session.command("make", &["ok"], 0);
        session.command("ls", &["a"], 0);
        session.command("false", &[], 1);
        session.timeline.name_bookmark(BlockId(0), "build");
        session.timeline.add_bookmark(BlockId(2));
        session.feed(&format!("top\r\n{}", start("top")));
        let current = session.timeline.current().id;
        session.timeline.add_bookmark(current);
        let list = session.timeline.bookmarked_blocks();
        let shown: Vec<_> = list
            .iter()
            .map(|b| (b.id, b.name.as_deref(), b.command.as_str(), b.status))
            .collect();
        assert_eq!(
            shown,
            [
                (current, None, "top", Status::Running),
                (BlockId(2), None, "false", Status::Failure(1)),
                (BlockId(0), Some("build"), "make", Status::Success),
            ]
        );
    }

    #[test]
    fn marks_names_and_unmarks_a_finished_block() {
        let mut session = Session::new(1000);
        session.command("ls", &["out"], 0);
        let id = BlockId(0);
        session.timeline.add_bookmark(id);
        assert_eq!(session.timeline.bookmark(id), Some(&Bookmark::default()));
        session.timeline.name_bookmark(id, "  build  ");
        session.timeline.add_bookmark(id);
        let name = |s: &Session| s.timeline.bookmark(id).and_then(|b| b.name.clone());
        assert_eq!(name(&session).as_deref(), Some("build"));
        session.timeline.name_bookmark(id, "   ");
        assert_eq!(session.timeline.bookmark(id), Some(&Bookmark::default()));
        session.timeline.name_bookmark(id, "again");
        session.timeline.remove_bookmark(id);
        assert_eq!(session.timeline.bookmark(id), None);
        session.timeline.add_bookmark(id);
        assert_eq!(name(&session), None);
    }

    #[test]
    fn toggling_several_blocks_marks_them_all_then_unmarks_them_all() {
        let mut session = Session::new(1000);
        session.command("a", &["1"], 0);
        session.command("b", &["2"], 0);
        let ids = [BlockId(0), BlockId(1)];
        let marked = |s: &Session| ids.map(|id| s.timeline.bookmark(id).is_some());
        session.timeline.add_bookmark(BlockId(0));
        session.timeline.toggle_bookmarks(&ids);
        assert_eq!(marked(&session), [true, true]);
        session.timeline.toggle_bookmarks(&ids);
        assert_eq!(marked(&session), [false, false]);
        // The waiting prompt is skipped.
        let current = session.timeline.current().id;
        session.timeline.toggle_bookmarks(&[BlockId(0), current]);
        assert_eq!(marked(&session), [true, false]);
        session.timeline.toggle_bookmarks(&[BlockId(0), current]);
        assert_eq!(marked(&session), [false, false]);
    }

    #[test]
    fn naming_an_unmarked_block_marks_it() {
        let mut session = Session::new(1000);
        session.command("ls", &["out"], 0);
        session.timeline.name_bookmark(BlockId(0), "x");
        assert!(session.timeline.bookmark(BlockId(0)).is_some());
    }

    #[test]
    fn the_prompt_an_empty_line_and_unknown_blocks_cannot_be_marked() {
        let mut session = Session::new(1000);
        session.feed(&format!("{}$ \r\n{}$ ", prompt(), prompt()));
        let current = session.timeline.current().id;
        for id in [BlockId(0), current, BlockId(42)] {
            assert!(!session.timeline.is_bookmarkable(id));
            session.timeline.add_bookmark(id);
            assert_eq!(session.timeline.bookmark(id), None);
        }
    }

    #[test]
    fn the_bookmark_of_the_running_command_stays_once_it_ends() {
        let mut session = Session::new(1000);
        session.feed(&format!("$ make\r\n{}", start("make")));
        let id = session.timeline.current().id;
        session.timeline.name_bookmark(id, "build");
        session.feed(&end(0));
        let block = session.timeline.block(id).expect("finished block");
        assert_eq!(
            block.bookmark.as_ref().and_then(|b| b.name.as_deref()),
            Some("build")
        );
        assert_eq!(session.timeline.current().bookmark, None);
    }

    #[test]
    fn a_block_is_closed_where_the_next_one_opens() {
        let mut session = Session::new(1000);
        command_until(&mut session, "a", 10);
        assert_eq!(session.timeline.blocks()[0].closed, 10);
        assert_eq!(session.timeline.current().opened, 10);
    }

    #[test]
    fn bookmarked_blocks_do_not_count_in_the_scrollback() {
        // Two blocks of two rows fit.
        let mut session = Session::new(4);
        session.command("keep", &["out"], 0);
        session.timeline.add_bookmark(BlockId(0));
        for name in ["a", "b", "c"] {
            session.command(name, &["out"], 0);
        }
        assert_eq!(ids(&session), [0, 2, 3]);
    }

    #[test]
    fn a_big_output_cannot_evict_the_bookmarks() {
        let mut session = Session::sized(20, 10, 4);
        session.command("keep", &["out"], 0);
        session.timeline.add_bookmark(BlockId(0));
        session.command("huge", &["1", "2", "3", "4", "5", "6"], 0);
        assert_eq!(ids(&session), [0]);
    }

    #[test]
    fn the_oldest_bookmarked_block_goes_past_their_own_cap() {
        let mut session = Session::new(4);
        for (id, name) in ["a", "b", "c"].into_iter().enumerate() {
            session.feed(&format!("$ {name}\r\n{}", start(name)));
            session.timeline.add_bookmark(BlockId(id as u64));
            session.feed(&format!("out\r\n{}", end(0)));
        }
        assert_eq!(ids(&session), [1, 2]);
    }

    #[test]
    fn the_newest_bookmarked_block_stays_even_alone_over_the_cap() {
        let mut session = Session::new(1);
        session.feed(&format!("$ a\r\n{}", start("a")));
        session.timeline.add_bookmark(BlockId(0));
        session.feed(&format!("out\r\n{}", end(0)));
        assert_eq!(ids(&session), [0]);
    }

    #[test]
    fn marking_and_unmarking_evict_nothing_until_the_next_eviction() {
        let mut session = Session::new(4);
        session.command("a", &["out"], 0);
        session.timeline.add_bookmark(BlockId(0));
        session.command("b", &["out"], 0);
        session.command("c", &["out"], 0);
        session.timeline.remove_bookmark(BlockId(0));
        assert_eq!(ids(&session), [0, 1, 2]);
        session.command("d", &["out"], 0);
        assert_eq!(ids(&session), [2, 3]);
    }

    #[test]
    fn the_trim_offset_is_the_end_of_the_newest_evicted_block() {
        let mut session = Session::new(4);
        command_until(&mut session, "keep", 10);
        session.timeline.add_bookmark(BlockId(0));
        command_until(&mut session, "a", 20);
        command_until(&mut session, "b", 30);
        assert_eq!(session.timeline.take_trim(), None);
        command_until(&mut session, "c", 40);
        // `a`, above `keep`, is gone: all after it is continuous.
        assert_eq!(session.timeline.take_trim(), Some(20));
        // Evicting the older unmarked block again does not move the offset back.
        session.timeline.remove_bookmark(BlockId(0));
        session.timeline.set_scrollback(4);
        assert_eq!(session.timeline.take_trim(), Some(20));
        assert_eq!(ids(&session), [2, 3]);
    }
}
