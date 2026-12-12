//! Panes and tabs of a session: focus, split, creation and closing.

use std::path::PathBuf;
use std::time::Instant;

use winit::event_loop::ActiveEventLoop;

use crate::input::mouse;
use crate::renderer::chrome::dialog::{Answer, CloseRequest, Target};
use crate::state::session::{Placement, SESSION_VERSION, WindowKind, WindowSnapshot};
use crate::state::window_state::{self, WindowState};
use crate::terminal::layout::GridLayout;
use crate::terminal::pane::Pane;
use crate::terminal::{EventProxy, PaneId, Terminal};
use crate::workspace::tree::Axis;
use crate::workspace::{self, Workspace};

use super::{Drag, Overlay, Session};

impl Session {
    /// Gives the keyboard focus to the pane `id`.
    pub(super) fn focus_pane(&mut self, id: PaneId) {
        let old = self.workspace.active_pane_id();
        if self.workspace.focus(id) {
            self.focus_changed(old);
        }
    }

    /// After the active pane may have changed from `old`: reports the focus change to
    /// both panes when they asked for it and the window has the focus, lays the tabs
    /// out again (a focus change unzooms) and refreshes the title and the pointer.
    pub(super) fn focus_changed(&mut self, old: Option<PaneId>) {
        let new = self.workspace.active_pane_id();
        if old != new && self.focused {
            for (id, focused) in [(old, false), (new, true)] {
                if let Some(pane) = id.and_then(|id| self.workspace.pane(id))
                    && let Some(bytes) = mouse::focus_report(focused, pane.mode())
                {
                    pane.terminal.write(bytes);
                }
            }
        }
        self.relayout();
        self.refresh_title();
        self.update_pointer();
        // The new active pane is now watched.
        self.clear_watched();
    }

    /// What a new pane placed at `place` is spawned from: the directory its shell starts
    /// in (the active pane's, else the home directory), a first layout, the active
    /// pane's (the new pane is laid out for real by `relayout`), and its font offset.
    /// `None` without active pane.
    pub(super) fn new_pane_start(
        &self,
        place: NewPane,
    ) -> Option<(Option<PathBuf>, GridLayout, f32)> {
        let active = self.workspace.active_pane()?;
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let cwd = workspace::start_dir(active.terminal.current_dir(), home);
        Some((cwd, active.layout, place.font_offset(active.font_offset)))
    }

    /// A closure spawning the pane of a given id, starting in `cwd` with `layout`, its
    /// font `font_offset` points away from the configured size.
    pub(super) fn pane_spawner(
        &self,
        cwd: Option<PathBuf>,
        layout: GridLayout,
        font_offset: f32,
    ) -> impl FnOnce(PaneId) -> Option<Pane> + use<> {
        let (proxy, config) = (self.proxy.clone(), self.term_config.clone());
        let host = self.host.clone();
        move |id| match Terminal::spawn(
            &host,
            EventProxy::new(proxy, id),
            layout.window_size(),
            config,
            cwd,
            None,
        ) {
            Ok(terminal) => Some(Pane::new(id, terminal, layout, font_offset)),
            Err(error) => {
                log::error!("cannot start a shell for the new pane: {error:#}");
                None
            }
        }
    }

    /// Splits the active pane along `axis`; the new pane takes the focus.
    pub(super) fn split(&mut self, axis: Axis) {
        let Some((cwd, layout, font_offset)) = self.new_pane_start(NewPane::Split) else {
            return;
        };
        let old = self.workspace.active_pane_id();
        let spawn = self.pane_spawner(cwd, layout, font_offset);
        if self.workspace.split(axis, self.geometry(), spawn).is_some() {
            self.focus_changed(old);
            self.tips_split();
        }
    }

    /// Opens a tab after the last one and shows it.
    pub(super) fn new_tab(&mut self) {
        self.leave_settings();
        let Some((cwd, layout, font_offset)) = self.new_pane_start(NewPane::Tab) else {
            return;
        };
        let old = self.workspace.active_pane_id();
        let id = self.workspace.allocate_id();
        if let Some(pane) = self.pane_spawner(cwd, layout, font_offset)(id) {
            self.workspace.new_tab(id, pane);
            self.focus_changed(old);
            self.tips.tab_opened(self.workspace.tabs().len());
        }
    }

    /// Shows the tab chosen by `select` on the workspace, when it changes the shown tab;
    /// the settings tab is left for it in any case.
    pub(super) fn change_tab(&mut self, select: impl FnOnce(&mut Workspace<Pane>) -> bool) {
        self.leave_settings();
        let (old, index) = (
            self.workspace.active_pane_id(),
            self.workspace.active_index(),
        );
        if select(&mut self.workspace) && self.workspace.active_index() != index {
            self.focus_changed(old);
        }
    }

    /// Writes the window size and maximized state to `window.json`, whatever the startup
    /// mode, so that switching to `remember` later restores the last window. A failure
    /// is only logged. The position is not saved.
    pub(super) fn save_window_state(&self) {
        let Some(file) = window_state::path() else {
            return;
        };
        let state = self.window_state();
        if let Err(error) = state.save(&file) {
            log::warn!("cannot write {}: {error}", file.display());
        }
    }

    /// Size and maximized state of the window; the size is the last one seen while not
    /// maximized.
    fn window_state(&self) -> WindowState {
        WindowState {
            width: self.restore_size.width,
            height: self.restore_size.height,
            maximized: self.window.is_maximized(),
        }
    }

    /// What the session saves of this window, `closed_at` being the Unix seconds of a
    /// clean exit. The placement is `None` where the platform does not give the
    /// position (Wayland).
    pub(super) fn window_snapshot(&self, closed_at: Option<u64>) -> WindowSnapshot {
        let (tabs, active_tab) = self.workspace.snapshot();
        let placement = self.window.outer_position().ok().map(|position| Placement {
            x: position.x,
            y: position.y,
            monitor: self
                .window
                .current_monitor()
                .and_then(|monitor| monitor.name()),
        });
        WindowSnapshot {
            version: SESSION_VERSION,
            kind: if self.quick {
                WindowKind::Quick
            } else {
                WindowKind::Normal
            },
            window: self.window_state(),
            placement,
            tabs,
            active_tab,
            closed_at,
        }
    }

    /// Asks to close `target`: at once when none of its panes runs a program other
    /// than its shell, otherwise once the user confirms in a dialog.
    pub(super) fn request_close(&mut self, target: Target, event_loop: &ActiveEventLoop) {
        let programs: Vec<_> = target
            .panes(&self.workspace)
            .into_iter()
            .map(|id| {
                self.workspace
                    .pane(id)
                    .and_then(|pane| pane.terminal.foreground_program())
            })
            .collect();
        // The quick terminal starts over when it closes: its programs never go on.
        let background = target == Target::Window && !self.quick && !self.host.is_local();
        match CloseRequest::new(target.clone(), programs, self.on_close, background) {
            CloseRequest::Ask(confirm) => {
                self.overlay = Some(Overlay::Confirm(confirm));
                self.window.request_redraw();
                self.update_pointer();
            }
            CloseRequest::Now(Answer::Keep) => self.close_keeping(event_loop),
            CloseRequest::Now(_) => self.close(&target, event_loop),
        }
    }

    /// Closes the window, its programs left running on the server for the next window
    /// to take back (see [`App::exiting`](winit::application::ApplicationHandler::exiting)).
    pub(super) fn close_keeping(&mut self, event_loop: &ActiveEventLoop) {
        self.keep_programs = true;
        self.end_window(event_loop);
    }

    /// Closes `target` without asking: the window, the quick terminal process, the window
    /// another process reopens, or each of its panes still open; the window ends with the last pane (see [`Session::end_window`]).
    pub(super) fn close(&mut self, target: &Target, event_loop: &ActiveEventLoop) {
        match target {
            Target::Window => return self.end_window(event_loop),
            Target::QuickTerminal => return event_loop.exit(),
            Target::Restart => return self.restart_local(event_loop),
            Target::Pane(_) | Target::Tab(_) => {}
        }
        for id in target.panes(&self.workspace) {
            if event_loop.exiting() || self.quick_closed {
                return;
            }
            self.close_pane(id, event_loop);
        }
    }

    /// Closes the pane `id`; the window ends with the last one (see
    /// [`Session::end_window`]).
    pub(super) fn close_pane(&mut self, id: PaneId, event_loop: &ActiveEventLoop) {
        // The closed pane's selection, and a divider of the tree it leaves, are dropped.
        // A dragged tab may be the one closing: the drag is dropped. A dragged pane is
        // put back, whichever pane closes: the tab indices it holds may shift.
        if matches!(self.drag, Some(Drag::Pane { .. })) {
            self.cancel_pane_drag();
        }
        let shown_tab = self.workspace.tab_of(id) == Some(self.workspace.active_index());
        match self.drag {
            Some(Drag::Selection { pane, .. } | Drag::BroadcastClick { pane, .. })
                if pane == id =>
            {
                self.drag = None
            }
            Some(Drag::Divider { .. }) if shown_tab => self.drag = None,
            Some(Drag::Tab { .. }) => self.drag = None,
            _ => {}
        }
        let old = self.workspace.active_pane_id();
        if self.workspace.close_pane(id).is_err() {
            self.end_window(event_loop);
            return;
        }
        // The closed pane's unseen notices leave the window's total.
        self.sync_badge(Instant::now());
        // A dialog about panes that are all gone has nothing left to close.
        if let Some(Overlay::Confirm(confirm)) = &self.overlay
            && !confirm.target.whole_window()
            && confirm.target.panes(&self.workspace).is_empty()
        {
            self.overlay = None;
        }
        // Nothing waits for the mode in a closed pane.
        if let Some(Overlay::SshMode(request)) = &self.overlay
            && request.pane == id
        {
            self.overlay = None;
        }
        // The new active pane gets the focus-in; the closed one is gone.
        self.focus_changed(old);
    }
}

/// Where a new pane goes, which decides the font size it starts with.
#[derive(Debug, Clone, Copy)]
pub(super) enum NewPane {
    /// Next to the active pane, in its tab.
    Split,
    /// Alone in a new tab.
    Tab,
}

impl NewPane {
    /// Font offset of the new pane, the active one being `active` points away from the
    /// configured size: a split keeps the active pane's size, a new tab starts at the
    /// configured size.
    fn font_offset(self, active: f32) -> f32 {
        match self {
            Self::Split => active,
            Self::Tab => 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_inherits_the_font_offset_of_the_active_pane() {
        assert_eq!(NewPane::Split.font_offset(3.0), 3.0);
        assert_eq!(NewPane::Split.font_offset(-2.0), -2.0);
    }

    #[test]
    fn new_tab_starts_at_the_configured_size() {
        assert_eq!(NewPane::Tab.font_offset(3.0), 0.0);
    }
}
