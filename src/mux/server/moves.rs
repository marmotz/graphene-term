//! Moving panes between server windows: the panes of a window go to a new detached one,
//! which a new window attaches (`--attach`), or which an attached window is offered and
//! merges into its own. Their programs never stop, and their journals are replayed to
//! the window that takes them.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::Server;
use super::control::{Role, leaves};
use super::registry::{ClientId, MoveError, Registry};
use crate::mux::layout::Layout;
use crate::mux::protocol::{
    AttachedWindow, DetachedWindow, MOVE_HANDOFF_FORMAT, OtherWindow, ServerMessage, ServerPaneId,
    WindowId,
};
use crate::state::session::{NodeSnapshot, WindowKind};
use crate::workspace::title_for;

/// How long the window holding moved panes may stay detached before the icon counts
/// it: the time for a new window to start.
const TRANSIT_GRACE: Duration = Duration::from_secs(10);

/// The detached windows that hold panes being moved, each with the time from which it is
/// one left behind.
#[derive(Default)]
pub(super) struct Moving(BTreeMap<WindowId, Instant>);

impl Moving {
    /// How long until the next move is given up, at `now`.
    pub(super) fn timeout(&self, now: Instant) -> Option<Duration> {
        self.0
            .values()
            .map(|until| until.saturating_duration_since(now))
            .min()
    }

    /// How many detached windows of `registry` the icon shows at `now`: not those on
    /// their way to another window, the ones taken or left behind being forgotten.
    fn shown(&mut self, registry: &Registry, now: Instant) -> usize {
        self.0.retain(|&window, until| {
            *until > now
                && registry
                    .get(window)
                    .is_some_and(|window| window.client.is_none())
        });
        registry.detached_count() - self.0.len()
    }
}

impl Server {
    /// How many detached windows the icon shows at `now` (see [`Moving::shown`]).
    pub(super) fn detached_to_show(&mut self, now: Instant) -> usize {
        self.moving.shown(&self.registry, now)
    }

    /// Moves `panes` of the window of `id` into a new detached window of `layout`,
    /// offered to the window `to` when given, and answers with it. Nothing moves when
    /// refused.
    pub(super) fn move_panes(
        &mut self,
        id: ClientId,
        panes: &[ServerPaneId],
        layout: String,
        to: Option<WindowId>,
    ) {
        let target = to.map(|to| self.receiver(to, id).ok_or("no window to move to"));
        let result = target.transpose().and_then(|target| {
            self.registry
                .split_off(id, panes, layout, super::now_ms())
                .map(|window| (window, target))
                .map_err(refusal)
        });
        let (window, target) = match result {
            Ok(moved) => moved,
            Err(error) => {
                log::warn!("cannot move panes: {error}");
                let result = Err(error.to_owned());
                self.send(id, &ServerMessage::Moved { result });
                return;
            }
        };
        self.moving.0.insert(window, Instant::now() + TRANSIT_GRACE);
        self.send(id, &ServerMessage::Moved { result: Ok(window) });
        let Some((target, held)) = target.zip(self.registry.get(window)) else {
            return;
        };
        let offered = DetachedWindow {
            id: window,
            detached_at_ms: held.detached_at_ms,
            layout: held.layout.clone(),
            panes: held.panes.clone(),
        };
        self.send(target, &ServerMessage::Offered { window: offered });
    }

    /// Adds the panes of the detached `window` to the window of `id`, then replays
    /// their journals to it.
    pub(super) fn merge(&mut self, id: ClientId, window: WindowId) {
        let uuid = self.registry.get(window).map(|window| window.uuid);
        match self.registry.merge(window, id) {
            Ok(panes) => {
                let result = Ok(AttachedWindow {
                    uuid: uuid.unwrap_or_default(),
                    panes: self.attached_panes(&panes),
                });
                self.send(id, &ServerMessage::Merged { window, result });
                self.replay(id, &panes);
            }
            Err(error) => {
                let error = refusal(error);
                log::warn!("cannot merge window {}: {error}", window.0);
                let result = Err(error.to_owned());
                self.send(id, &ServerMessage::Merged { window, result });
            }
        }
    }

    /// The attached windows other than the one of `id` that panes can be moved to.
    pub(super) fn other_windows(&self, id: ClientId) -> Vec<OtherWindow> {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        self.registry
            .windows()
            .iter()
            .filter_map(|(&window, held)| {
                self.receiver(window, id)?;
                let layout = Layout::from_blob(&held.layout)?;
                Some(OtherWindow {
                    window,
                    title: label(&layout, home.as_deref()),
                    tabs: layout.window.tabs.len(),
                })
            })
            .collect()
    }

    /// The client of `window` when it can take panes of the client `from`: another
    /// window, attached and recent enough, whose layout tells that it is not the quick
    /// terminal.
    fn receiver(&self, window: WindowId, from: ClientId) -> Option<ClientId> {
        let held = self.registry.get(window)?;
        let id = held.client.filter(|&client| client != from)?;
        let client = self.clients.get(&id)?;
        let able = matches!(client.role, Role::Window)
            && client.handoff_format >= MOVE_HANDOFF_FORMAT
            && !client.closed
            && !client.output_closed;
        let normal = Layout::from_blob(&held.layout)
            .is_some_and(|layout| layout.window.kind == WindowKind::Normal);
        (able && normal).then_some(id)
    }
}

/// Why `error` refused a move, as told to the window.
fn refusal(error: MoveError) -> &'static str {
    match error {
        MoveError::NoWindow => "no window is attached",
        MoveError::NotOwned => "the panes are not those of the window",
        MoveError::Unknown => "no such window",
        MoveError::Taken => "the window is attached to another one",
    }
}

/// What tells the window of `layout` apart: the title of its active tab, else the folder
/// of the active pane of that tab (`home` shown as `~`), else its shell.
fn label(layout: &Layout, home: Option<&Path>) -> String {
    let tabs = &layout.window.tabs;
    let Some(tab) = tabs.get(layout.window.active_tab) else {
        return String::new();
    };
    let before: usize = tabs
        .iter()
        .take(layout.window.active_tab)
        .map(|tab| leaves(&tab.tree))
        .sum();
    let shell = layout
        .panes
        .get(before + tab.active)
        .and_then(Option::as_ref)
        .and_then(|pane| pane.shell_name.as_deref());
    title_for(
        tab.title.as_deref(),
        folder(&tab.tree, tab.active),
        home,
        shell,
    )
    .unwrap_or_default()
}

/// The folder of the pane of rank `rank` among the leaves of `node`, depth first.
fn folder(node: &NodeSnapshot, rank: usize) -> Option<&Path> {
    match node {
        NodeSnapshot::Pane { cwd, .. } => cwd.as_deref().filter(|_| rank == 0),
        NodeSnapshot::Split { first, second, .. } => match rank.checked_sub(leaves(first)) {
            Some(rank) => folder(second, rank),
            None => folder(first, rank),
        },
    }
}

#[cfg(test)]
mod tests;
