//! Comparison tabs: views beside the tabs of the workspace showing how the outputs of
//! two blocks differ. They stand outside the [`Workspace`](crate::workspace::Workspace),
//! so they are neither saved nor reopened. The shown one covers the panes.

mod session;
mod view;

pub(super) use view::show;

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use crate::terminal::PaneId;
use crate::timeline::compare::{Comparison, comparable};
use crate::timeline::export::Document;
use crate::timeline::{BlockId, Status, Timeline};

/// Where a side of a comparison comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Source {
    Block { pane: PaneId, block: BlockId },
}

/// One side of a comparison: a copy of a finished block, which outlives it.
#[derive(Debug, Clone)]
pub(super) struct Side {
    pub source: Source,
    pub command: Option<String>,
    /// The lines of the output, without their styles.
    pub lines: Vec<String>,
    pub status: Status,
    pub directory: Option<PathBuf>,
    pub host: Option<Arc<str>>,
    pub started_at: Option<SystemTime>,
    pub duration: Option<Duration>,
}

impl Side {
    /// The copy of the finished command `id` of the pane `pane`.
    fn capture(timeline: &Timeline, pane: PaneId, id: BlockId) -> Option<Self> {
        let block = timeline.block(id)?;
        let copy = Document::capture(timeline, &[id])?.blocks.pop()?;
        Some(Self {
            source: Source::Block { pane, block: id },
            command: copy.command,
            lines: copy
                .lines
                .iter()
                .map(|spans| spans.iter().map(|span| span.text.as_str()).collect())
                .collect(),
            status: copy.status,
            directory: block.directory.clone(),
            host: block.host.clone(),
            started_at: block.started_at,
            duration: block.duration,
        })
    }
}

/// The two sides of the comparison of the blocks `ids` of the pane `pane`, the older
/// one first; as given when a start time is unknown. `None` unless they are
/// [`comparable`].
pub(super) fn sides(timeline: &Timeline, pane: PaneId, ids: &[BlockId]) -> Option<[Side; 2]> {
    let &[first, second] = ids else {
        return None;
    };
    if !comparable(timeline, ids) {
        return None;
    }
    let mut sides = [
        Side::capture(timeline, pane, first)?,
        Side::capture(timeline, pane, second)?,
    ];
    older_first(&mut sides);
    Some(sides)
}

/// Puts the side which started first on the left, when both times are known.
fn older_first(sides: &mut [Side; 2]) {
    if let [Some(first), Some(second)] = [sides[0].started_at, sides[1].started_at]
        && second < first
    {
        sides.swap(0, 1);
    }
}

/// How the keyboard scrolls a comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Scroll {
    Lines(i32),
    Pages(i32),
    Top,
    Bottom,
    /// In columns.
    Sideways(i32),
}

/// A comparison tab.
#[derive(Debug)]
pub(super) struct CompareTab {
    /// Tells it from the others, closed ones included: its result comes back with it.
    pub id: u64,
    pub old: Side,
    pub new: Side,
    /// `None` while it is computed.
    pub comparison: Option<Comparison>,
    /// The folds shown in full.
    pub unfolded: BTreeSet<usize>,
    /// The scroll a key asked for, applied by the next frame.
    pub scroll: Option<Scroll>,
}

impl CompareTab {
    /// Whether it compares these two blocks, whatever their order.
    fn compares(&self, a: Source, b: Source) -> bool {
        let own = [self.old.source, self.new.source];
        own == [a, b] || own == [b, a]
    }
}

/// The comparison tabs of a window, after the tabs of the workspace in the bar.
#[derive(Debug, Default)]
pub(super) struct Compares {
    tabs: Vec<CompareTab>,
    /// The one shown in place of the panes.
    shown: Option<usize>,
    /// The pane which was active when it was shown.
    over: Option<PaneId>,
    next_id: u64,
}

impl Compares {
    pub fn tabs(&self) -> &[CompareTab] {
        &self.tabs
    }

    pub fn shown(&self) -> Option<usize> {
        self.shown
    }

    pub fn shown_mut(&mut self) -> Option<&mut CompareTab> {
        self.tabs.get_mut(self.shown?)
    }

    /// Shows the tab `index`, `over` being the active pane it covers.
    pub fn show(&mut self, index: usize, over: Option<PaneId>) {
        if index < self.tabs.len() {
            self.shown = Some(index);
            self.over = over;
        }
    }

    /// Shows the comparison of `old` and `new`: the tab of this pair when there is one,
    /// else a new one, whose id is returned for its result to be computed.
    pub fn open(&mut self, [old, new]: [Side; 2], over: Option<PaneId>) -> Option<u64> {
        let existing = self
            .tabs
            .iter()
            .position(|tab| tab.compares(old.source, new.source));
        if let Some(index) = existing {
            self.show(index, over);
            return None;
        }
        let id = self.next_id;
        self.next_id += 1;
        self.tabs.push(CompareTab {
            id,
            old,
            new,
            comparison: None,
            unfolded: BTreeSet::new(),
            scroll: None,
        });
        self.show(self.tabs.len() - 1, over);
        Some(id)
    }

    /// Gives the panes their place back.
    pub fn leave(&mut self) {
        self.shown = None;
    }

    /// Closes the tab `index`. When it was shown, the next one takes its place, else the
    /// previous one, else the panes.
    pub fn close(&mut self, index: usize) {
        if index >= self.tabs.len() {
            return;
        }
        self.tabs.remove(index);
        self.shown = match self.shown {
            Some(shown) if shown > index => Some(shown - 1),
            Some(shown) => self.tabs.len().checked_sub(1).map(|last| shown.min(last)),
            None => None,
        };
    }

    /// Stores the result of the tab `id`, unless it was closed since.
    pub fn set_comparison(&mut self, id: u64, comparison: Comparison) {
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
            tab.comparison = Some(comparison);
        }
    }

    /// Follows the active pane: another one gives the panes their place back, whatever
    /// brought it (a new tab, a command of `graphene ctl`, a tmux window). The covered
    /// pane closing on its own does not.
    pub fn follow(&mut self, active: Option<PaneId>, exists: impl Fn(PaneId) -> bool) {
        if self.shown.is_none() || self.over == active {
            return;
        }
        if self.over.is_some_and(exists) {
            self.leave();
        } else {
            self.over = active;
        }
    }
}

#[cfg(test)]
mod tests;
