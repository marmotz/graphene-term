//! The server side of the remote control: the connections of `graphene ctl`, and what
//! the windows are asked for them.
//!
//! The server knows the panes, their directories and their programs; the tabs and the
//! titles live in the windows. It relays [`Action::Describe`] to each attached window
//! and puts their answers together with what it reads in the layout blob of the
//! detached ones. Nothing blocks its loop: a request waits in [`Relays`] for the
//! windows, [`RELAY_TIMEOUT`] at most.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use uuid::Uuid;

use super::Server;
use super::registry::{ClientId, Window};
use crate::mux::control::{
    Action, ControlError, PaneInfo, Reply, Request, Snapshot, TabInfo, Target, WindowInfo, target,
};
use crate::mux::layout::Layout;
use crate::mux::protocol::{CONTROL_HANDOFF_FORMAT, ServerMessage, ServerPaneId, WindowId};
use crate::state::session::NodeSnapshot;
use crate::workspace::title_for;

/// How long a window may take to answer.
const RELAY_TIMEOUT: Duration = Duration::from_secs(2);

/// What a connection is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Role {
    /// The connection of a window.
    #[default]
    Window,
    /// The connection of a `graphene ctl`, `allowed` by `window.remote_control` when it
    /// sent its first request. It never has a window.
    Control { allowed: bool },
}

/// The requests waiting for the answers of windows.
#[derive(Default)]
pub(super) struct Relays {
    /// Number of the last command sent to a window.
    last: u64,
    lists: Vec<PendingList>,
}

/// A `list` whose windows were asked to describe themselves.
struct PendingList {
    client: ClientId,
    request: u64,
    target: Target,
    /// The windows asked, by the number of the command each was sent, with their client.
    waiting: BTreeMap<u64, (WindowId, ClientId)>,
    /// What each window asked answered, `None` when it did not or refused.
    described: BTreeMap<WindowId, Option<WindowInfo>>,
    deadline: Instant,
}

impl Relays {
    /// How long the loop may sleep before a request must be answered without the
    /// missing windows, `None` when nothing waits.
    pub(super) fn timeout(&self, now: Instant) -> Option<Duration> {
        self.lists
            .iter()
            .map(|list| list.deadline.saturating_duration_since(now))
            .min()
    }

    /// Records the answer of `client` to the command numbered `command`. An answer that
    /// comes too late, or from another window than the one asked, is ignored.
    fn answered(&mut self, client: ClientId, command: u64, window: Option<WindowInfo>) {
        for list in &mut self.lists {
            if let Some(&(id, asked)) = list.waiting.get(&command)
                && asked == client
            {
                list.waiting.remove(&command);
                list.described.insert(id, window);
                return;
            }
        }
        log::debug!("ignored an answer to the command {command}");
    }
}

impl Server {
    /// Handles `request` of the connection `id`, the first one making it the one of a
    /// `graphene ctl`.
    pub(super) fn control(&mut self, id: ClientId, request: Request) {
        let has_window = self.registry.window_of(id).is_some();
        let Some(client) = self.clients.get_mut(&id) else {
            return;
        };
        let allowed = match client.role {
            Role::Control { allowed } => allowed,
            Role::Window if has_window => {
                log::warn!("dropped a window that sent a remote control request");
                client.closed = true;
                return;
            }
            Role::Window => {
                let allowed = crate::config::load().0.window.remote_control;
                client.role = Role::Control { allowed };
                allowed
            }
        };
        let error = match request.action {
            _ if !allowed => ControlError::Disabled,
            Action::List => return self.start_list(id, request.request, request.target),
            Action::Describe | Action::Unknown => ControlError::Unsupported,
        };
        self.reply(id, request.request, Err(error));
    }

    fn reply(&mut self, id: ClientId, request: u64, result: Result<Reply, ControlError>) {
        self.send(id, &ServerMessage::ControlReply { request, result });
    }

    /// Whether the window of `client` takes [`ServerMessage::Command`].
    fn is_controllable(&self, client: ClientId) -> bool {
        self.clients
            .get(&client)
            .is_some_and(|client| client.handoff_format >= CONTROL_HANDOFF_FORMAT)
    }

    /// Asks every attached window to describe itself, for the `list` numbered `request`
    /// of `id`, answered by [`Server::settle_controls`].
    fn start_list(&mut self, id: ClientId, request: u64, target: Target) {
        let asked: Vec<_> = self
            .registry
            .windows()
            .iter()
            .filter_map(|(window, state)| Some((*window, state.client?)))
            .filter(|(_, client)| self.is_controllable(*client))
            .collect();
        let mut waiting = BTreeMap::new();
        for (window, client) in asked {
            self.relays.last += 1;
            let command = self.relays.last;
            waiting.insert(command, (window, client));
            self.send(
                client,
                &ServerMessage::Command {
                    request: command,
                    action: Action::Describe,
                    target: Target::default(),
                },
            );
        }
        self.relays.lists.push(PendingList {
            client: id,
            request,
            target,
            waiting,
            described: BTreeMap::new(),
            deadline: Instant::now() + RELAY_TIMEOUT,
        });
    }

    /// Takes the answer of the window of `id` to the command numbered `command`.
    pub(super) fn command_done(
        &mut self,
        id: ClientId,
        command: u64,
        result: Result<Reply, ControlError>,
    ) {
        let window = match result {
            Ok(Reply::Described(window)) => Some(window),
            Ok(other) => {
                log::debug!("unexpected answer of a window: {other:?}");
                None
            }
            Err(error) => {
                log::debug!("a window refused a command: {error}");
                None
            }
        };
        self.relays.answered(id, command, window);
    }

    /// Answers the requests that wait for nothing more at `now`: every window asked
    /// answered or left, or the time is up. Called at the end of each turn of the loop.
    pub(super) fn settle_controls(&mut self, now: Instant) {
        let mut lists = std::mem::take(&mut self.relays.lists);
        lists.retain_mut(|list| {
            if !self.clients.contains_key(&list.client) {
                return false;
            }
            list.waiting
                .retain(|_, (window, client)| self.registry.window_of(*client) == Some(*window));
            if !list.waiting.is_empty() && now < list.deadline {
                return true;
            }
            for (window, _) in std::mem::take(&mut list.waiting).into_values() {
                log::warn!("window {} did not answer the remote control", window.0);
                list.described.insert(window, None);
            }
            let snapshot = self.snapshot(&mut list.described);
            let result = target::narrow(snapshot, &list.target).map(Reply::Windows);
            self.reply(list.client, list.request, result);
            if let Some(client) = self.clients.get_mut(&list.client) {
                client.flush();
            }
            false
        });
        self.relays.lists = lists;
    }

    /// The state of every window, those attached as `described` by themselves.
    fn snapshot(&mut self, described: &mut BTreeMap<WindowId, Option<WindowInfo>>) -> Snapshot {
        let ids: Vec<_> = self.registry.windows().keys().copied().collect();
        let windows = ids
            .into_iter()
            .filter_map(|id| {
                let window = self.registry.get(id)?;
                let Some(client) = window.client else {
                    return self.describe_detached(id);
                };
                // Read from the layout, which every window writes: a window that does
                // not describe itself may still be the quick terminal.
                let silent = |controllable| WindowInfo {
                    kind: Layout::from_blob(&window.layout)
                        .map(|layout| layout.window.kind.into())
                        .unwrap_or_default(),
                    controllable,
                    responding: !controllable,
                    ..WindowInfo::default()
                };
                let mut info = match described.remove(&id) {
                    Some(Some(info)) => WindowInfo {
                        controllable: true,
                        responding: true,
                        ..info
                    },
                    Some(None) => silent(true),
                    None if !self.is_controllable(client) => silent(false),
                    // Opened or attached since the request.
                    None => return None,
                };
                info.id = window.uuid;
                info.attached = true;
                for pane in info.tabs.iter_mut().flat_map(|tab| &mut tab.panes) {
                    self.complete(pane);
                }
                info.title_from_tabs();
                Some(info)
            })
            .collect();
        Snapshot { windows }
    }

    /// Adds to `pane` what only the server reads without waiting: its directory, and the
    /// program in its foreground when the window did not tell the command.
    fn complete(&self, pane: &mut PaneInfo) {
        let Some(running) = self.panes.values().find(|running| running.uuid == pane.id) else {
            return;
        };
        pane.cwd = running
            .pty
            .current_dir()
            .map(|dir| dir.to_string_lossy().into_owned());
        if pane.command.is_none() {
            pane.command = running.pty.foreground().map(|program| program.name);
        }
    }

    /// The state of the detached window `id`, from its layout and its running panes.
    fn describe_detached(&mut self, id: WindowId) -> Option<WindowInfo> {
        let window = self.registry.get(id)?.clone();
        let layout = Layout::from_blob(&window.layout);
        // A layout written before the tabs had an id is given new ones on each reading:
        // the first are kept, so that the next request finds the same.
        if let Some(layout) = &layout
            && Layout::from_blob(&window.layout).as_ref() != Some(layout)
        {
            self.registry.replace_layout(id, layout.to_blob());
        }
        let home = std::env::var_os("HOME").map(PathBuf::from);
        Some(describe_detached(
            &window,
            layout.as_ref(),
            home.as_deref(),
            |pane| {
                let mut info = PaneInfo {
                    id: self.panes.get(&pane)?.uuid,
                    ..PaneInfo::default()
                };
                self.complete(&mut info);
                Some(info)
            },
        ))
    }
}

/// The state of the detached window `window`, saved as `layout`: `running` tells the id,
/// the directory and the program of a pane, `None` when it ended. A pane that the layout
/// does not hold is shown in a tab of its own, under the id of the pane.
fn describe_detached(
    window: &Window,
    layout: Option<&Layout>,
    home: Option<&Path>,
    running: impl Fn(ServerPaneId) -> Option<PaneInfo>,
) -> WindowInfo {
    let describe = |pane: ServerPaneId, shell: Option<&str>| {
        let mut info = running(pane)?;
        info.title =
            title_for(None, info.cwd.as_deref().map(Path::new), home, shell).unwrap_or_default();
        Some(info)
    };
    let mut tabs = Vec::new();
    let mut shown = Vec::new();
    if let Some(layout) = layout {
        let mut saved = layout.panes.iter();
        for (index, tab) in layout.window.tabs.iter().enumerate() {
            let mut panes = Vec::new();
            for (rank, saved) in saved.by_ref().take(leaves(&tab.tree)).enumerate() {
                let Some(saved) = saved else { continue };
                shown.push(saved.pane);
                if let Some(mut info) = describe(saved.pane, saved.shell_name.as_deref()) {
                    info.active = rank == tab.active;
                    panes.push(info);
                }
            }
            tabs.extend(described_tab(
                tab.id,
                tab.title.as_deref(),
                index == layout.window.active_tab,
                panes,
            ));
        }
    }
    for pane in window.panes.iter().filter(|pane| !shown.contains(pane)) {
        if let Some(info) = describe(*pane, None) {
            tabs.extend(described_tab(info.id, None, false, vec![info]));
        }
    }
    if !tabs.iter().any(|tab| tab.active)
        && let Some(first) = tabs.first_mut()
    {
        first.active = true;
    }
    let mut info = WindowInfo {
        id: window.uuid,
        kind: layout
            .map(|layout| layout.window.kind.into())
            .unwrap_or_default(),
        controllable: true,
        responding: true,
        tabs,
        ..WindowInfo::default()
    };
    info.title_from_tabs();
    info
}

/// The tab `id` of `panes`, titled `title` else as its active pane; `None` without panes.
fn described_tab(
    id: Uuid,
    title: Option<&str>,
    active: bool,
    mut panes: Vec<PaneInfo>,
) -> Option<TabInfo> {
    if !panes.iter().any(|pane| pane.active) {
        panes.first_mut()?.active = true;
    }
    let title = title.map(str::to_owned).unwrap_or_else(|| {
        panes
            .iter()
            .find(|pane| pane.active)
            .map(|pane| pane.title.clone())
            .unwrap_or_default()
    });
    Some(TabInfo {
        id,
        title,
        active,
        panes,
    })
}

/// How many panes the split tree `node` has.
fn leaves(node: &NodeSnapshot) -> usize {
    match node {
        NodeSnapshot::Pane { .. } => 1,
        NodeSnapshot::Split { first, second, .. } => leaves(first) + leaves(second),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mux::control::Kind;
    use crate::mux::layout::PaneLayout;
    use crate::state::session::{SESSION_VERSION, TabSnapshot, WindowKind, WindowSnapshot};
    use crate::state::window_state::WindowState;
    use crate::workspace::tree::Axis;

    const A: ClientId = ClientId(1);
    const B: ClientId = ClientId(2);

    fn saved(pane: u64) -> Option<PaneLayout> {
        Some(PaneLayout {
            pane: ServerPaneId(pane),
            shell_name: Some("zsh".into()),
            ..PaneLayout::default()
        })
    }

    fn leaf() -> NodeSnapshot {
        NodeSnapshot::Pane {
            cwd: None,
            font_offset: 0.0,
            profile: None,
        }
    }

    /// A quick terminal of two tabs: panes 1 and 2 side by side, then pane 3, shown.
    fn layout() -> Layout {
        let tab = |id, title: Option<&str>, tree, active| TabSnapshot {
            id: Uuid::from_u128(id),
            title: title.map(str::to_owned),
            tree,
            active,
            zoomed: false,
        };
        let split = NodeSnapshot::Split {
            axis: Axis::Horizontal,
            ratio: 0.5,
            first: Box::new(leaf()),
            second: Box::new(leaf()),
        };
        let window = WindowSnapshot {
            version: SESSION_VERSION,
            kind: WindowKind::Quick,
            window: WindowState {
                width: 800,
                height: 600,
                maximized: false,
            },
            placement: None,
            tabs: vec![tab(10, Some("build"), split, 1), tab(20, None, leaf(), 0)],
            active_tab: 1,
            closed_at: None,
        };
        Layout::new(window, vec![saved(1), saved(2), saved(3)])
    }

    /// The detached window of panes 1 to 4, of which only `running` still run.
    fn described(layout: Option<&Layout>, running: &[u64]) -> WindowInfo {
        let window = Window {
            uuid: Uuid::from_u128(99),
            panes: running.iter().map(|&pane| ServerPaneId(pane)).collect(),
            ..Window::default()
        };
        describe_detached(&window, layout, Some(Path::new("/home/me")), |pane| {
            running.contains(&pane.0).then(|| PaneInfo {
                id: Uuid::from_u128(pane.0.into()),
                cwd: Some(format!("/home/me/{}", pane.0)),
                ..PaneInfo::default()
            })
        })
    }

    /// The id of a tab, and of its panes, the active ones as `true`.
    type Shape = (u128, bool, Vec<(u128, bool)>);

    fn shape(window: &WindowInfo) -> Vec<Shape> {
        let panes = |tab: &TabInfo| {
            tab.panes
                .iter()
                .map(|pane| (pane.id.as_u128(), pane.active))
                .collect()
        };
        window
            .tabs
            .iter()
            .map(|tab| (tab.id.as_u128(), tab.active, panes(tab)))
            .collect()
    }

    #[test]
    fn a_detached_window_is_described_from_its_layout() {
        let window = described(Some(&layout()), &[1, 2, 3]);
        assert_eq!(window.id, Uuid::from_u128(99));
        assert_eq!(window.kind, Kind::Quick);
        assert!(!window.attached && !window.focused);
        assert!(window.controllable && window.responding);
        assert_eq!(
            shape(&window),
            [
                (10, false, vec![(1, false), (2, true)]),
                (20, true, vec![(3, true)]),
            ]
        );
        assert_eq!(window.tabs[0].title, "build");
        assert_eq!(window.tabs[1].title, "~/3");
        assert_eq!(window.title, "~/3");
    }

    #[test]
    fn a_pane_that_ended_is_left_out_with_the_tab_it_leaves_empty() {
        let window = described(Some(&layout()), &[1]);
        assert_eq!(shape(&window), [(10, true, vec![(1, true)])]);
    }

    #[test]
    fn a_pane_out_of_the_layout_has_a_tab_of_its_own() {
        let window = described(Some(&layout()), &[3, 4]);
        assert_eq!(
            shape(&window),
            [(20, true, vec![(3, true)]), (4, false, vec![(4, true)])]
        );
        // The window left before it wrote its layout.
        let window = described(None, &[1, 2]);
        assert_eq!(
            shape(&window),
            [(1, true, vec![(1, true)]), (2, false, vec![(2, true)])]
        );
    }

    fn pending(deadline: Instant, waiting: &[(u64, ClientId)]) -> PendingList {
        PendingList {
            client: ClientId(9),
            request: 1,
            target: Target::default(),
            waiting: waiting
                .iter()
                .map(|&(command, client)| (command, (WindowId(client.0), client)))
                .collect(),
            described: BTreeMap::new(),
            deadline,
        }
    }

    #[test]
    fn only_the_window_asked_answers_a_command() {
        let mut relays = Relays::default();
        relays
            .lists
            .push(pending(Instant::now(), &[(1, A), (2, B)]));
        relays.answered(B, 1, Some(WindowInfo::default()));
        assert_eq!(relays.lists[0].waiting.len(), 2);
        relays.answered(A, 1, Some(WindowInfo::default()));
        relays.answered(A, 1, None);
        assert_eq!(relays.lists[0].waiting.len(), 1);
        assert_eq!(
            relays.lists[0].described.get(&WindowId(A.0)),
            Some(&Some(WindowInfo::default()))
        );
    }

    #[test]
    fn the_loop_sleeps_until_the_first_deadline() {
        let now = Instant::now();
        let mut relays = Relays::default();
        assert_eq!(relays.timeout(now), None);
        relays.lists.push(pending(now + RELAY_TIMEOUT, &[(1, A)]));
        relays
            .lists
            .push(pending(now + RELAY_TIMEOUT / 2, &[(2, B)]));
        assert_eq!(relays.timeout(now), Some(RELAY_TIMEOUT / 2));
        assert_eq!(relays.timeout(now + RELAY_TIMEOUT), Some(Duration::ZERO));
    }
}
