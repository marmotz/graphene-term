//! Private panes and tabs: nothing of them goes to the block history.

use crate::terminal::PaneId;

use super::Session;

/// What toggling a set of panes turns their private mode to, `states` being their
/// current ones: off when they are all private, else on.
fn toggled(states: impl IntoIterator<Item = bool>) -> bool {
    !states.into_iter().all(|private| private)
}

impl Session {
    /// Turns the private mode of the active pane on or off.
    pub(super) fn toggle_pane_private(&mut self) {
        let panes = self.workspace.active_pane_id().into_iter().collect();
        self.toggle_private(panes);
    }

    /// Makes every pane of the shown tab private, or none when they all are.
    pub(super) fn toggle_tab_private(&mut self) {
        let panes = self
            .workspace
            .active_tab()
            .map(|tab| tab.tree.leaves())
            .unwrap_or_default();
        self.toggle_private(panes);
    }

    fn toggle_private(&mut self, panes: Vec<PaneId>) {
        let private = toggled(
            panes
                .iter()
                .filter_map(|&id| self.workspace.pane(id))
                .map(|pane| pane.private()),
        );
        for id in panes {
            if let Some(pane) = self.workspace.pane_mut(id) {
                pane.set_private(private);
            }
        }
        // At once: a window lost before the next check must not forget it.
        if let Some(connection) = self.host.connection().cloned()
            && let Some(blob) = self.layout_sync.changed(self.layout_blob())
        {
            connection.set_layout(blob);
        }
        self.window.request_redraw();
    }

    /// Makes the pane `to`, opened from the pane `from`, private when that one is.
    pub(super) fn inherit_private(&mut self, from: Option<PaneId>, to: PaneId) {
        let private = from
            .and_then(|id| self.workspace.pane(id))
            .is_some_and(|pane| pane.private());
        if private && let Some(pane) = self.workspace.pane_mut(to) {
            pane.set_private(true);
        }
    }
}

#[cfg(test)]
mod tests;
