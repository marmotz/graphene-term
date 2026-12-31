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
use crate::timeline::view::{self, RowSource};
use crate::timeline::{BlockId, Phase, Timeline, empty_term_sized};

/// The current block as it was when the view was frozen.
pub(super) struct FrozenView {
    /// The block which was current: the last one the view shows.
    pub(super) id: BlockId,
    pub(super) phase: Phase,
    /// The command line of the block was being edited.
    editing: bool,
    /// The command of the block.
    command: String,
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
    /// Copy of the grid of the open filter, with its rows of controls.
    pub(super) filtered: Option<(Term<VoidListener>, usize)>,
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
            RowSource::Filtered(id) if id == self.id => {
                Some(self.filtered.as_ref().map(|(grid, _)| grid))
            }
            _ => None,
        }
    }
}

/// The current block as the view shows it: read from the copy while frozen. Its live
/// grid is not held here: see [`Timeline::frozen_live`].
pub(crate) struct ShownCurrent<'a> {
    pub(crate) id: BlockId,
    pub(crate) phase: Phase,
    pub(crate) editing: bool,
    pub(crate) command: &'a str,
    pub(crate) header: Option<&'a Term<VoidListener>>,
    /// The grid of the open structured view.
    pub(crate) structured: Option<&'a Term<VoidListener>>,
    /// The grid of the open filter and its rows of controls.
    pub(crate) filtered: Option<(&'a Term<VoidListener>, usize)>,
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
            editing: current.editing,
            command: current.command.clone(),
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
            filtered: current
                .filter
                .view
                .as_ref()
                .map(|view| (copy(view.grid.grid()), view.control_rows())),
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

    /// The current block of the view: the one which was current when it was frozen. The
    /// view shows the blocks before it, and none which came after.
    pub(crate) fn shown_current(&self) -> ShownCurrent<'_> {
        if let Some(frozen) = &self.frozen_view {
            return ShownCurrent {
                id: frozen.id,
                phase: frozen.phase,
                editing: frozen.editing,
                command: &frozen.command,
                header: frozen.header.as_ref(),
                structured: frozen.structured.as_ref(),
                filtered: frozen
                    .filtered
                    .as_ref()
                    .map(|(grid, controls)| (grid, *controls)),
            };
        }
        let current = &self.current;
        ShownCurrent {
            id: current.id,
            phase: current.phase,
            editing: current.editing,
            command: &current.command,
            header: current.header.as_ref(),
            structured: current.structured.view.as_ref().map(|view| &view.grid),
            filtered: current
                .filter
                .view
                .as_ref()
                .map(|view| (&view.grid, view.control_rows())),
        }
    }

    /// The grid of the open filter of block `id` as the view shows it, with its rows of
    /// controls.
    pub(crate) fn filtered_grid(&self, id: BlockId) -> Option<(&Term<VoidListener>, usize)> {
        if self.is_frozen_on(id) {
            return self.shown_current().filtered;
        }
        self.filter_view(id)
            .map(|view| (&view.grid, view.control_rows()))
    }

    /// The terminal the view reads the rows of `source` from: the copies while frozen.
    /// `None` for the rows without grid, and for the live grid while the view is not
    /// frozen.
    pub(crate) fn shown_term(&self, source: RowSource) -> Option<&Term<VoidListener>> {
        match source {
            RowSource::Live => self.frozen_live(),
            _ => view::frozen_term(self, source),
        }
    }

    /// The copies of the frozen view.
    pub(crate) fn copies_mut(&mut self) -> impl Iterator<Item = &mut Term<VoidListener>> {
        self.frozen_view.iter_mut().flat_map(|frozen| {
            [&mut frozen.live]
                .into_iter()
                .chain(frozen.header.as_mut())
                .chain(frozen.structured.as_mut())
                .chain(frozen.filtered.as_mut().map(|(grid, _)| grid))
        })
    }

    /// The phase of the current block the view shows: at the time of the copy while
    /// frozen.
    pub(crate) fn shown_phase(&self) -> Phase {
        self.frozen_view
            .as_ref()
            .map_or(self.current.phase, |frozen| frozen.phase)
    }

    /// The terminal the view reads the rows of `source` from, to move a vi cursor in
    /// its grid; `None` for the rows without grid, and for the live grid while the view
    /// is not frozen.
    pub(crate) fn shown_term_mut(&mut self, source: RowSource) -> Option<&mut Term<VoidListener>> {
        if let Some(frozen) = &mut self.frozen_view {
            match source {
                RowSource::Live => return Some(&mut frozen.live),
                RowSource::Header(id) if id == frozen.id => return frozen.header.as_mut(),
                RowSource::Structured(id) if id == frozen.id => return frozen.structured.as_mut(),
                RowSource::Filtered(id) if id == frozen.id => {
                    return frozen.filtered.as_mut().map(|(grid, _)| grid);
                }
                _ => {}
            }
        }
        let current = &mut self.current;
        let finished = &mut self.blocks;
        match source {
            RowSource::Header(id) if id == current.id => current.header.as_mut(),
            RowSource::Header(id) => finished
                .iter_mut()
                .find(|block| block.id == id)
                .map(|block| &mut block.header),
            RowSource::Output(id) => finished
                .iter_mut()
                .find(|block| block.id == id)
                .map(|block| &mut block.output),
            RowSource::Structured(id) if id == current.id => {
                current.structured.view.as_mut().map(|view| &mut view.grid)
            }
            RowSource::Structured(id) => finished
                .iter_mut()
                .find(|block| block.id == id)
                .and_then(|block| block.structured.view.as_mut())
                .map(|view| &mut view.grid),
            RowSource::Filtered(id) if id == current.id => {
                current.filter.view.as_mut().map(|view| &mut view.grid)
            }
            RowSource::Filtered(id) => finished
                .iter_mut()
                .find(|block| block.id == id)
                .and_then(|block| block.filter.view.as_mut())
                .map(|view| &mut view.grid),
            RowSource::Live
            | RowSource::Bar(_)
            | RowSource::Summary(_)
            | RowSource::Explanation(_) => None,
        }
    }

    /// Whether the view is frozen on block `id` as its current one.
    pub(crate) fn is_frozen_on(&self, id: BlockId) -> bool {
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
