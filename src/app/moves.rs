//! Moving a tab to another window of the multiplexing server, its programs running on:
//! the source lets go of its panes, and the target merges them into its own window.

use winit::event_loop::ActiveEventLoop;
use winit::window::UserAttentionType;

use crate::mux::layout::{Layout, PaneLayout};
use crate::mux::protocol::{DetachedWindow, ServerPaneId, WindowId as ServerWindowId};
use crate::renderer::chrome::command_palette::{self, CommandPalette};
use crate::renderer::chrome::context_menu::MoveTargets;
use crate::state::history::writer::History;
use crate::state::session::{WindowKind, WindowSnapshot};
use crate::terminal::PaneId;
use crate::terminal::pane::Pane;
use crate::workspace::Workspace;

use super::attach::{Attaching, append_attached, spawn_attached_window};
use super::toast::ToastNotice;
use super::{Drag, Session};
use crate::i18n::{ActionMsg, Msg};

/// What decides whether a tab can leave its window.
#[derive(Debug, Clone, Copy)]
struct TabFacts {
    /// The window is the quick terminal.
    quick: bool,
    /// The multiplexing server can move panes.
    server_moves: bool,
    /// The tab is one of tmux, or a pane of it controls a tmux session.
    tmux: bool,
    /// Every pane of the tab runs on the server.
    on_server: bool,
}

impl TabFacts {
    fn can_leave(self) -> bool {
        !self.quick && self.server_moves && !self.tmux && self.on_server
    }
}

/// The layout of a window holding only the tab of rank `rank` among those of `window`,
/// whose leaves are described by `panes`. `None` without such a tab.
fn one_tab_layout(
    mut window: WindowSnapshot,
    rank: usize,
    panes: Vec<Option<PaneLayout>>,
) -> Option<Layout> {
    if rank >= window.tabs.len() {
        return None;
    }
    let tab = window.tabs.swap_remove(rank);
    window.groups.retain(|group| tab.group == Some(group.id));
    window.tabs = vec![tab];
    window.active_tab = 0;
    window.kind = WindowKind::Normal;
    // The window that takes it must not open on top of this one.
    window.placement = None;
    Some(Layout::new(window, panes))
}

/// Removes the panes `ids`, which left the window, from `workspace`, after `let_go` of
/// each. `false` when the window has none left.
fn remove_moved<P>(
    workspace: &mut Workspace<P>,
    ids: &[PaneId],
    mut let_go: impl FnMut(&mut P),
) -> bool {
    let mut left = true;
    for &id in ids {
        if let Some(pane) = workspace.pane_mut(id) {
            let_go(pane);
        }
        left &= workspace.close_pane(id).is_ok();
    }
    left
}

impl Session {
    /// Whether the tab `index` can move to another window.
    pub(super) fn tab_can_leave(&self, index: usize) -> bool {
        let Some(tab) = self.workspace.tabs().get(index) else {
            return false;
        };
        let panes: Vec<&Pane> = tab
            .tree
            .leaves()
            .into_iter()
            .filter_map(|id| self.workspace.pane(id))
            .collect();
        TabFacts {
            quick: self.quick,
            server_moves: self
                .host
                .connection()
                .is_some_and(|connection| connection.can_move()),
            tmux: tab.is_tmux() || panes.iter().any(|pane| pane.tmux.is_some()),
            on_server: panes
                .iter()
                .all(|pane| pane.terminal.server_pane().is_some()),
        }
        .can_leave()
    }

    /// Where the tab `index` can move: nowhere when it cannot leave its window. A
    /// window of its own only when it is not alone in this one, and the other windows,
    /// asked to the server.
    pub(super) fn move_targets(&self, index: usize) -> MoveTargets {
        let Some(connection) = self.host.connection() else {
            return MoveTargets::default();
        };
        if !self.tab_can_leave(index) {
            return MoveTargets::default();
        }
        let windows = connection.list_windows().unwrap_or_else(|error| {
            log::warn!("cannot list the other windows: {error}");
            Vec::new()
        });
        MoveTargets {
            new_window: self.workspace.tabs().len() > 1,
            windows,
        }
    }

    /// Opens the list of the windows the active tab can move to; nothing without one.
    pub(super) fn open_move_list(&mut self) {
        let windows = self.move_targets(self.workspace.active_index()).windows;
        if windows.is_empty() {
            return;
        }
        let entries = command_palette::window_entries(&windows, self.lang);
        let palette = CommandPalette::new(self.lang, entries, Vec::new())
            .with_placeholder(Msg::Action(ActionMsg::MoveTabPlaceholder));
        self.open_palette_box(palette, Vec::new(), None);
    }

    /// Moves the tab `index` to the window `to`, else to a window of its own, its
    /// programs running on; the window of its own takes the size `follow` and the cursor
    /// when given. Moving the only tab closes this window, without asking.
    pub(super) fn move_tab_away(
        &mut self,
        index: usize,
        to: Option<ServerWindowId>,
        follow: Option<(u32, u32)>,
        event_loop: &ActiveEventLoop,
    ) {
        if !self.tab_can_leave(index) || (to.is_none() && self.workspace.tabs().len() < 2) {
            return;
        }
        let Some(connection) = self.host.connection().cloned() else {
            return;
        };
        let ids = self.workspace.tabs()[index].tree.leaves();
        let panes: Vec<ServerPaneId> = ids
            .iter()
            .filter_map(|&id| self.workspace.pane(id)?.terminal.server_pane())
            .collect();
        // The snapshot leaves the tabs of tmux out.
        let rank = self.workspace.tabs()[..index]
            .iter()
            .filter(|tab| !tab.is_tmux())
            .count();
        let layouts = ids.iter().map(|&id| self.pane_layout(id)).collect();
        let Some(layout) = one_tab_layout(self.window_snapshot(None), rank, layouts) else {
            return;
        };
        match connection.move_panes(panes, layout.to_blob(), to) {
            Ok(window) => {
                self.let_tab_go(&ids, event_loop);
                if to.is_none()
                    && let Err(error) = spawn_attached_window(window, follow)
                {
                    log::warn!("cannot open the window of the moved tab: {error}");
                    self.show_toast(ToastNotice::TabLeftDetached);
                }
            }
            Err(error) => {
                log::warn!("cannot move the tab: {error}");
                self.show_toast(ToastNotice::TabNotMoved);
            }
        }
    }

    /// Takes the panes `ids` of a moved tab out of the window, which ends without them
    /// when they were all it had. Their programs are left alone.
    fn let_tab_go(&mut self, ids: &[PaneId], event_loop: &ActiveEventLoop) {
        self.drop_tab_gestures();
        let old = self.workspace.active_pane_id();
        if !remove_moved(&mut self.workspace, ids, |pane| pane.terminal.release()) {
            self.end_window(event_loop);
            return;
        }
        self.forget_closed_panes();
        self.focus_changed(old);
    }

    /// Drops what is being dragged, or puts it back: the tabs are about to change.
    fn drop_tab_gestures(&mut self) {
        match self.drag {
            Some(Drag::Pane { .. }) => self.cancel_pane_drag(),
            Some(
                Drag::Tab { .. }
                | Drag::Group { .. }
                | Drag::Divider { .. }
                | Drag::TmuxBorder { .. },
            ) => {
                self.drag = None;
            }
            _ => {}
        }
    }

    /// Merges the tab of `window`, which another window offers, into this one, shows it
    /// and brings the window to the front. When it cannot, the tab stays in the
    /// detached window.
    pub(super) fn take_offered(&mut self, window: DetachedWindow, history: &History) {
        let Some(connection) = self.host.connection().cloned() else {
            return;
        };
        let Some(layout) = self.workspace.active_pane().map(|pane| pane.layout) else {
            return;
        };
        let id = window.id;
        let attaching = Attaching::new(window, self.window_snapshot(None).window, false);
        // The list asking what to open would open it over the tab.
        if self.picker_open() {
            self.overlay = None;
        }
        self.drop_tab_gestures();
        let (old, shown) = (
            self.workspace.active_pane_id(),
            self.workspace.active_index(),
        );
        let first = self.workspace.tabs().len();
        // Asked before the new tab narrows the bar the pointer is on.
        #[cfg(target_os = "linux")]
        let slot = self.tab_slot_under_cursor();
        if !append_attached(
            &mut self.workspace,
            &connection,
            &self.proxy,
            &attaching,
            layout,
            &self.term_config,
            self.standard_marks,
            history,
        ) {
            log::warn!("no pane left in the offered window");
            self.show_toast(ToastNotice::TabLeftDetached);
            return;
        }
        let new: Vec<(PaneId, ServerPaneId)> = self.workspace.tabs()[first..]
            .iter()
            .flat_map(|tab| tab.tree.leaves())
            .filter_map(|id| Some((id, self.workspace.pane(id)?.terminal.server_pane()?)))
            .collect();
        // Laid out before their output is replayed.
        self.relayout();
        let server: Vec<ServerPaneId> = new.iter().map(|&(_, pane)| pane).collect();
        let merged = connection.merge(id, &server);
        let running = match &merged {
            Ok(running) => running.as_slice(),
            Err(error) => {
                log::warn!("cannot take the offered window: {error}");
                &[]
            }
        };
        let gone: Vec<PaneId> = new
            .iter()
            .filter(|(_, pane)| !running.contains(pane))
            .map(|&(id, _)| id)
            .collect();
        // Released, not closed: dropping them must not stop a program.
        remove_moved(&mut self.workspace, &gone, |pane| pane.terminal.release());
        if gone.len() == new.len() {
            self.workspace.select(shown);
            self.relayout();
            self.show_toast(ToastNotice::TabLeftDetached);
            return;
        }
        for (pane, _) in new
            .iter()
            .filter_map(|&(id, pane)| Some((self.workspace.pane(id)?, pane)))
        {
            pane.terminal.resend_size(pane.layout.window_size());
        }
        self.fetch_restored(new.iter().map(|&(id, _)| id));
        #[cfg(target_os = "linux")]
        if let Some(slot) = slot {
            self.workspace.move_tab(first, slot);
        }
        self.focus_changed(old);
        if self.window.is_minimized() == Some(true) {
            self.window.set_minimized(false);
        }
        self.window.focus_window();
        // Where a window cannot take the focus itself (Wayland).
        self.window
            .request_user_attention(Some(UserAttentionType::Informational));
        if let Some(blob) = self.layout_sync.changed(self.layout_blob()) {
            connection.set_layout(blob);
        }
    }
}

#[cfg(test)]
mod tests;
