//! Taking back a detached window of the multiplexing server: its layout rebuilt, its
//! panes replayed, the other detached windows reopened each in a process of its own;
//! and the layout of a window kept up to date on the server for that.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::config;
use crate::mux::layout::{Layout, PaneLayout};
use crate::mux::protocol::{DetachedWindow, ServerPaneId, WindowId as ServerWindowId};
use crate::perf;
use crate::state::window_state::WindowState;
use crate::terminal::layout::GridLayout;
use crate::terminal::pane::Pane;
use crate::terminal::{EventProxy, Host, PaneId, Terminal};
use crate::workspace::Workspace;

use super::Session;
use super::application::{App, spawn_window};
use super::panes::launch_spec;

/// How often the layout of a window is checked for changes to send to the server.
pub(super) const LAYOUT_SYNC_INTERVAL: Duration = Duration::from_secs(1);

/// A detached window this launch takes back.
pub(super) struct Attaching {
    pub(super) window: ServerWindowId,
    pub(super) layout: Layout,
    /// The panes of the window still running when it was listed.
    pub(super) running: Vec<ServerPaneId>,
    /// Whether the launch only opens for this window (`--attach`): it ends with
    /// [`WindowGone`] when the window cannot be taken back, rather than opening a fresh
    /// shell.
    pub(super) only: bool,
}

/// The window given to `--attach` is gone, or another window took it back first: the
/// process ends without opening a window.
#[derive(Debug)]
pub(super) struct WindowGone;

impl std::fmt::Display for WindowGone {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the detached window is gone or was already taken back")
    }
}

impl std::error::Error for WindowGone {}

impl Attaching {
    /// The detached `window` to take back, `only` it when it was given to the launch; a
    /// window of `state` when it has no layout.
    pub(super) fn new(window: DetachedWindow, state: WindowState, only: bool) -> Self {
        Self {
            layout: Layout::of_detached(&window.layout, &window.panes, state),
            window: window.id,
            running: window.panes,
            only,
        }
    }

    /// What was saved of the pane of rank `rank` among the leaves of the layout, when
    /// it still runs.
    pub(super) fn pane(&self, rank: usize) -> Option<&PaneLayout> {
        self.layout
            .panes
            .get(rank)?
            .as_ref()
            .filter(|pane| self.running.contains(&pane.pane))
    }
}

/// Keeps the layout of a window on the server: checked every
/// [`LAYOUT_SYNC_INTERVAL`], sent when it changed.
#[derive(Default)]
pub(super) struct LayoutSync {
    /// The blob last sent.
    sent: Option<String>,
    /// When the layout is next checked.
    next_check: Option<Instant>,
}

impl LayoutSync {
    /// Whether the layout is due for a check at `now`; the next one is then planned.
    fn due(&mut self, now: Instant) -> bool {
        if self.next_check.is_some_and(|next| now < next) {
            return false;
        }
        self.next_check = Some(now + LAYOUT_SYNC_INTERVAL);
        true
    }

    /// `blob` when it differs from the one last sent, which it becomes.
    fn changed(&mut self, blob: String) -> Option<String> {
        if self.sent.as_ref() == Some(&blob) {
            return None;
        }
        self.sent = Some(blob.clone());
        Some(blob)
    }
}

/// Starts `graphene --attach <window>`, the window that takes back the detached
/// `window`, in a session of its own and without waiting for it.
pub(super) fn spawn_attached_window(window: ServerWindowId) -> std::io::Result<()> {
    spawn_window(&["--attach".into(), window.0.to_string().into()])
}

impl App {
    /// The panes of `attaching` that still run, rebuilt in its saved tabs, each with
    /// `layout` and its saved font offset. Their output is replayed once the window
    /// is laid out (see [`Session::finish_attach`]).
    pub(super) fn attach_workspace(
        &self,
        connection: &Arc<crate::mux::client::Connection<EventProxy>>,
        attaching: &Attaching,
        layout: GridLayout,
    ) -> Workspace<Pane> {
        let mut rank = 0;
        let workspace = Workspace::restore(
            &attaching.layout.window.tabs,
            attaching.layout.window.active_tab,
            |id, restored| {
                let saved = attaching.pane(rank);
                rank += 1;
                let terminal = Terminal::attach(
                    connection,
                    EventProxy::new(self.proxy.clone(), id),
                    layout.window_size(),
                    self.config.term_config(),
                    saved?,
                );
                let mut pane = Pane::new(id, terminal, layout, restored.font_offset);
                pane.profile = restored.profile;
                pane.tmux_font_offset = saved?.tmux_font_offset;
                Some(pane)
            },
        );
        perf::mark("detached window rebuilt");
        workspace
    }
}

impl Session {
    /// Attaches the detached `window`, whose panes were rebuilt and laid out: their
    /// output is replayed in the background. A pane that ended meanwhile leaves the
    /// tree. When the window cannot be attached, or none of its panes is left, the
    /// window opens with a fresh shell instead, or fails with [`WindowGone`] when `only`
    /// that window was asked for.
    pub(super) fn finish_attach(
        &mut self,
        window: ServerWindowId,
        only: bool,
    ) -> anyhow::Result<()> {
        let Some(connection) = self.host.connection().cloned() else {
            return Ok(());
        };
        // Where a fresh shell goes, should none of the panes be left.
        let Some(layout) = self.workspace.active_pane().map(|pane| pane.layout) else {
            return Ok(());
        };
        match connection.attach(window) {
            Ok(running) => {
                let gone: Vec<PaneId> = self
                    .workspace
                    .panes()
                    .filter(|(_, pane)| {
                        pane.terminal
                            .server_pane()
                            .is_none_or(|pane| !running.contains(&pane))
                    })
                    .map(|(id, _)| id)
                    .collect();
                let mut empty = self.workspace.tabs().is_empty();
                for id in gone {
                    empty |= self.workspace.close_pane(id).is_err();
                }
                if !empty {
                    perf::mark("detached window attached");
                    self.relayout();
                    return Ok(());
                }
                log::warn!("no pane left in the detached window");
            }
            Err(error) => {
                log::warn!("cannot take back the detached window: {error}");
            }
        }
        if only {
            return Err(WindowGone.into());
        }
        self.open_fresh(&connection, layout)
    }

    /// Replaces the panes of the window, none of which could be taken back, with a
    /// fresh shell laid out with `layout`, in a new server window.
    fn open_fresh(
        &mut self,
        connection: &Arc<crate::mux::client::Connection<EventProxy>>,
        layout: GridLayout,
    ) -> anyhow::Result<()> {
        self.workspace = Workspace::new();
        if let Err(error) = connection.create_window(None) {
            log::warn!("programs run in the window: {error}");
            self.host = Host::Local;
            self.local_banner = true;
            self.runtime_refusal = config::runtime_dir_refusal();
        }
        let id = self.workspace.allocate_id();
        let (spec, profile) = launch_spec(
            config::config_dir().as_deref(),
            None,
            self.default_profile.as_deref(),
            None,
            std::env::var_os("HOME").map(PathBuf::from),
        );
        let terminal = Terminal::spawn(
            &self.host,
            EventProxy::new(self.proxy.clone(), id),
            layout.window_size(),
            self.term_config.clone(),
            spec,
        )?;
        let mut pane = Pane::new(id, terminal, layout, 0.0);
        pane.profile = profile;
        self.workspace.new_tab(id, pane);
        self.relayout();
        Ok(())
    }

    /// The layout blob of the window: its saved window, and what each pane needs to be
    /// taken back.
    pub(super) fn layout_blob(&self) -> String {
        let panes = self
            .workspace
            .tabs()
            .iter()
            // As the snapshot, which the panes follow in order.
            .filter(|tab| !tab.is_tmux())
            .flat_map(|tab| tab.tree.leaves())
            .map(|id| {
                let pane = self.workspace.pane(id)?;
                Some(PaneLayout {
                    tmux_font_offset: pane
                        .tmux
                        .as_ref()
                        .map_or(pane.tmux_font_offset, |session| session.font_offset),
                    ..pane.terminal.layout()?
                })
            })
            .collect();
        Layout::new(self.window_snapshot(None), panes).to_blob()
    }

    /// Sends the layout of the window to the server when it changed, at most every
    /// [`LAYOUT_SYNC_INTERVAL`]. Returns when to check again; `None` when the panes
    /// run in the window.
    pub(super) fn sync_layout(&mut self, now: Instant) -> Option<Instant> {
        let connection = self.host.connection()?.clone();
        if self.layout_sync.due(now)
            && let Some(blob) = self.layout_sync.changed(self.layout_blob())
        {
            connection.set_layout(blob);
        }
        self.layout_sync.next_check
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn detached(layout: &str, panes: &[u64]) -> DetachedWindow {
        DetachedWindow {
            id: ServerWindowId(3),
            detached_at_ms: 0,
            layout: layout.to_owned(),
            panes: panes.iter().map(|&pane| ServerPaneId(pane)).collect(),
        }
    }

    fn state() -> WindowState {
        WindowState {
            width: 640,
            height: 480,
            maximized: false,
        }
    }

    #[test]
    fn a_pane_that_ended_is_left_out_of_the_window_taken_back() {
        let attaching = Attaching::new(detached("", &[4, 7]), state(), false);
        let mut ended = attaching;
        ended.running = vec![ServerPaneId(7)];
        assert!(ended.pane(0).is_none());
        assert_eq!(ended.pane(1).map(|pane| pane.pane), Some(ServerPaneId(7)));
        assert!(ended.pane(2).is_none());
    }

    #[test]
    fn the_layout_is_sent_when_it_changed_at_most_every_interval() {
        let mut sync = LayoutSync::default();
        let start = Instant::now();
        assert!(sync.due(start));
        assert_eq!(sync.changed("a".into()).as_deref(), Some("a"));
        assert!(!sync.due(start + LAYOUT_SYNC_INTERVAL / 2));
        assert!(sync.due(start + LAYOUT_SYNC_INTERVAL));
        assert_eq!(sync.changed("a".into()), None);
        assert_eq!(sync.changed("b".into()).as_deref(), Some("b"));
    }
}
