//! The history view held still while output arrives: what it showed of the current block
//! when it was frozen.
//!
//! Finished blocks no longer change, only the current one does: its live grid, header and
//! open structured view are copied. While a view is frozen, the view functions of
//! [`view`](crate::timeline::view) ignore the blocks which came after it and read it from
//! the copy, even once it finished or was evicted.

use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::{Dimensions, Grid};
use alacritty_terminal::term::cell::Cell;
use alacritty_terminal::term::{Term, TermMode};

use crate::timeline::explanation::Explanation;
use crate::timeline::view::RowSource;
use crate::timeline::{BlockId, Phase, Timeline, empty_term_sized};

/// The current block as it was when the view was frozen.
pub(super) struct FrozenView {
    /// The block which was current: the last one the view shows.
    pub(super) id: BlockId,
    pub(super) phase: Phase,
    /// The alternate screen was active: the view shows the copied screen alone.
    pub(super) alternate: bool,
    /// The block had a header bar.
    pub(super) bar: bool,
    /// The block the view showed at its top after a screen clear.
    pub(super) pinned: Option<BlockId>,
    /// The explanation shown under the last failed block.
    pub(super) explanation: Option<Explanation>,
    /// Copy of the live grid, with the same size and line numbers.
    pub(super) live: Term<VoidListener>,
    /// Copy of the header, once the command ran.
    pub(super) header: Option<Term<VoidListener>>,
    /// Copy of the grid of the open structured view, shown in place of the live grid.
    pub(super) structured: Option<Term<VoidListener>>,
    /// Fold and scroll of the block, used once it is evicted: until then they are those
    /// of the block itself.
    pub(super) folded: bool,
    pub(super) scroll: usize,
}

impl FrozenView {
    /// The copy `source` is read from, `None` when `source` is not of the current block
    /// at the time of the copy.
    pub(super) fn term(&self, source: RowSource) -> Option<Option<&Term<VoidListener>>> {
        match source {
            RowSource::Header(id) if id == self.id => Some(self.header.as_ref()),
            RowSource::Structured(id) if id == self.id => Some(self.structured.as_ref()),
            _ => None,
        }
    }
}

/// A terminal holding a copy of `grid`.
fn copy(grid: &Grid<Cell>) -> Term<VoidListener> {
    let mut term = empty_term_sized(grid.columns(), grid.screen_lines());
    *term.grid_mut() = grid.clone();
    term
}

impl Timeline {
    /// Freezes the view on what it shows now, `live` being the terminal of the session:
    /// until [`Timeline::unfreeze_view`], output and new blocks do not change its rows.
    /// Scrolls and folds still apply.
    pub fn freeze_view<L>(&mut self, live: &Term<L>) {
        self.frozen_view = None;
        let current = &self.current;
        let id = current.id;
        self.frozen_view = Some(Box::new(FrozenView {
            id,
            phase: current.phase,
            alternate: live.mode().contains(TermMode::ALT_SCREEN),
            bar: self.has_bar(id),
            pinned: self.pinned(),
            explanation: self.explanation(live.columns()),
            live: copy(live.grid()),
            header: current.header.as_ref().map(|header| copy(header.grid())),
            structured: current
                .structured
                .view
                .as_ref()
                .map(|view| copy(view.grid.grid())),
            folded: current.folded,
            scroll: current.scroll,
        }));
    }

    /// Lets the view follow the timeline again.
    pub fn unfreeze_view(&mut self) {
        self.frozen_view = None;
    }

    /// The copy of the live grid the view shows in place of the live one while frozen:
    /// what [`RowSource::Live`] rows are read from.
    pub fn frozen_live(&self) -> Option<&Term<VoidListener>> {
        self.frozen_view.as_ref().map(|frozen| &frozen.live)
    }

    /// Whether the view is frozen on block `id` as its current one.
    pub(super) fn is_frozen_on(&self, id: BlockId) -> bool {
        self.frozen_view
            .as_ref()
            .is_some_and(|frozen| frozen.id == id)
    }

    /// Output rows block `id` hides below: the current block, a finished one, or the one
    /// the frozen view still shows after its eviction.
    pub(super) fn block_scroll_mut(&mut self, id: BlockId) -> Option<&mut usize> {
        if id == self.current.id {
            return Some(&mut self.current.scroll);
        }
        if let Some(block) = self.blocks.iter_mut().find(|block| block.id == id) {
            return Some(&mut block.scroll);
        }
        self.frozen_view
            .as_mut()
            .filter(|frozen| frozen.id == id)
            .map(|frozen| &mut frozen.scroll)
    }
}
