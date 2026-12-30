//! Copy mode of a session: the pane in it follows the active mode of the keys.
//!
//! The mode itself, its cursor and its movements are in [`crate::terminal::copy_mode`].

use std::time::Instant;

use crate::input::keybindings::COPY_MODE;
use crate::terminal::PaneId;
use crate::terminal::copy_mode::{CopyArrow, CopyMotion, CopySelect};
use crate::terminal::pane::Pane;

use super::Session;

/// What brings the panes in line with the active mode.
#[derive(Debug, PartialEq, Eq)]
enum Follow {
    Keep,
    /// The mode was just entered: the pane enters it.
    Enter(PaneId),
    /// The mode was entered where no pane can take it: it is left.
    Refuse,
    /// The pane leaves it; `reset` when the mode is still active.
    Leave {
        pane: PaneId,
        reset: bool,
    },
}

/// `active` tells whether the copy mode is the active one, `held` the pane in it,
/// `shown` the pane having the keyboard, and `kept` whether `held` still has its cursor
/// (a resize or closing the pane drops it).
fn follow(active: bool, held: Option<PaneId>, shown: Option<PaneId>, kept: bool) -> Follow {
    match (held, active) {
        (None, false) => Follow::Keep,
        (None, true) => shown.map_or(Follow::Refuse, Follow::Enter),
        (Some(pane), false) => Follow::Leave { pane, reset: false },
        (Some(pane), true) if kept && shown == Some(pane) => Follow::Keep,
        (Some(pane), true) => Follow::Leave { pane, reset: true },
    }
}

impl Session {
    /// Enters the copy mode, like `switch_mode:copy`.
    pub(super) fn open_copy_mode(&mut self) {
        if let Some(id) = self.keybindings.mode_id(COPY_MODE) {
            self.keys.enter(id, Instant::now());
            self.sync_copy_mode();
        }
    }

    /// Whether the search bar of the pane in copy mode has the keyboard: its keys are
    /// not given to the mode.
    pub(super) fn copy_search_focused(&self) -> bool {
        self.copy_pane
            .and_then(|id| self.workspace.pane(id))
            .is_some_and(Pane::search_focused)
    }

    pub(super) fn move_copy_cursor(&mut self, motion: CopyMotion) {
        self.with_copy_pane(|pane| pane.move_copy_cursor(motion));
    }

    pub(super) fn select_copy(&mut self, kind: CopySelect) {
        self.with_copy_pane(|pane| pane.select_copy(kind));
    }

    pub(super) fn extend_copy_selection(&mut self, arrow: CopyArrow) {
        self.with_copy_pane(|pane| pane.extend_copy_selection(arrow));
    }

    fn with_copy_pane(&mut self, run: impl FnOnce(&mut Pane)) {
        if let Some(pane) = self.copy_pane.and_then(|id| self.workspace.pane_mut(id)) {
            run(pane);
            self.window.request_redraw();
        }
    }

    /// Leaves the copy mode. Returns the pane which was in it.
    pub(super) fn close_copy_mode(&mut self) -> Option<PaneId> {
        let pane = self.copy_pane?;
        self.reset_keys();
        Some(pane)
    }

    /// Makes the pane in copy mode follow the active mode: it enters it with the mode,
    /// and leaves it with the mode, or once it no longer has the keyboard.
    pub(super) fn sync_copy_mode(&mut self) {
        let active = self
            .keys
            .mode()
            .and_then(|id| self.keybindings.mode(id))
            .is_some_and(|mode| mode.name == COPY_MODE);
        let shown = if self.settings_shown() || self.overlay.is_some() {
            None
        } else {
            self.workspace.active_pane_id()
        };
        let kept = self
            .copy_pane
            .and_then(|id| self.workspace.pane(id))
            .is_some_and(|pane| pane.copy.is_some());
        match follow(active, self.copy_pane, shown, kept) {
            Follow::Keep => return,
            Follow::Enter(id) => {
                self.clear_composition();
                self.hover.link = None;
                let entered = self
                    .workspace
                    .pane_mut(id)
                    .is_some_and(|pane| pane.enter_copy_mode());
                if entered {
                    self.copy_pane = Some(id);
                } else {
                    self.keys.reset();
                }
            }
            Follow::Refuse => self.keys.reset(),
            Follow::Leave { pane, reset } => {
                self.copy_pane = None;
                if reset {
                    self.keys.reset();
                }
                if let Some(pane) = self.workspace.pane_mut(pane) {
                    pane.leave_copy_mode();
                }
            }
        }
        self.window.request_redraw();
    }
}

#[cfg(test)]
mod tests;
