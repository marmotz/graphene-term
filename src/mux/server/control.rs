//! The server side of the remote control: the connections of `graphene ctl`, and what
//! the windows are asked for them.
//!
//! The server knows the panes, their directories and their programs; the tabs and the
//! titles live in the windows. It relays [`Action::Describe`] to each attached window
//! and puts their answers together with what it reads in the layout blob of the
//! detached ones. An action on a pane, a tab or a window is resolved on that state, then
//! relayed to the window concerned, or done here for a detached one
//! ([`replays`](super::replays) when its output must be read). Nothing blocks its loop: a
//! request waits in [`Relays`] for the windows, [`RELAY_TIMEOUT`] at most for each of the
//! two steps.
//!
//! The server never starts a window itself, for its display, folder and environment are
//! not those of the command: it has the `graphene ctl` that wants one do it
//! ([`Reply::Open`]), and recognizes the window by its token. It does the same to open a
//! detached window again ([`Reply::Attach`]), or to start the quick terminal
//! ([`Reply::StartQuick`]).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use uuid::Uuid;

use super::Server;
use super::registry::{ClientId, Window};
use crate::mux::control::{
    Action, ControlError, Created, CreatedTab, Kind, Level, PaneInfo, Reply, Request, Snapshot,
    TabInfo, Target, WindowInfo, target,
};
use crate::mux::layout::Layout;
use crate::mux::protocol::{CONTROL_HANDOFF_FORMAT, ServerMessage, ServerPaneId, WindowId};
use crate::state::session::NodeSnapshot;
use crate::workspace::title_for;

/// How long a window may take to answer.
const RELAY_TIMEOUT: Duration = Duration::from_secs(2);
/// How long a new window may take to open: its process starts, then the GPU.
const OPEN_TIMEOUT: Duration = Duration::from_secs(10);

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
    /// Number of the last command sent to a window, never used again: the late answer to
    /// a command given up is not taken for the one of another.
    last: u64,
    lists: Vec<PendingList>,
    actions: Vec<PendingAction>,
    windows: Vec<PendingWindow>,
    shows: Vec<PendingShow>,
}

/// A detached window that a `graphene ctl` was told to open again.
struct PendingShow {
    client: ClientId,
    request: u64,
    window: WindowId,
    deadline: Instant,
}

/// A window that a `graphene ctl` was told to start.
struct PendingWindow {
    client: ClientId,
    request: u64,
    /// What the window gives when it is created.
    token: Uuid,
    /// The window opens a layout: the answer tells all its tabs and panes.
    layout: bool,
    /// The window, its client and its id for the user, once created.
    opened: Option<(WindowId, ClientId, Uuid)>,
    /// The number of the [`Action::Describe`] sent once its pane started, for the id of
    /// its tab.
    command: Option<u64>,
    result: Option<Result<Reply, ControlError>>,
    deadline: Instant,
}

impl PendingWindow {
    fn is_of(&self, client: ClientId) -> bool {
        self.opened.is_some_and(|(_, asked, _)| asked == client)
    }
}

/// An action relayed to the window it applies to.
struct PendingAction {
    client: ClientId,
    request: u64,
    /// The number of the command sent to the window.
    command: u64,
    /// The window asked, and its client.
    window: WindowId,
    asked: ClientId,
    /// The action closes something: the window may leave instead of answering.
    closes: bool,
    result: Option<Result<Reply, ControlError>>,
    deadline: Instant,
}

/// A `list`, or an action to resolve, whose windows were asked to describe themselves.
struct PendingList {
    client: ClientId,
    request: u64,
    /// The action to relay once its target is found; `None` for a `list`.
    action: Option<Action>,
    target: Target,
    /// The window of the pane designated by its id, when it is one of the server's.
    owner: Option<WindowId>,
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
            .map(|list| list.deadline)
            .chain(self.actions.iter().map(|action| action.deadline))
            .chain(self.windows.iter().map(|window| window.deadline))
            .chain(self.shows.iter().map(|show| show.deadline))
            .map(|deadline| deadline.saturating_duration_since(now))
            .min()
    }

    /// Records the answer of `client` to the command numbered `command`. An answer that
    /// comes too late, or from another window than the one asked, is ignored.
    fn answered(&mut self, client: ClientId, command: u64, result: Result<Reply, ControlError>) {
        if let Some(action) = self
            .actions
            .iter_mut()
            .find(|action| action.command == command && action.asked == client)
        {
            action.result = Some(result);
            return;
        }
        if let Some(pending) = self
            .windows
            .iter_mut()
            .find(|pending| pending.command == Some(command) && pending.is_of(client))
        {
            let window = pending.opened.map(|(_, _, uuid)| uuid).unwrap_or_default();
            pending.result = Some(
                description(result)
                    .and_then(|info| shown_in(window, &info, pending.layout))
                    .map(Reply::Created)
                    .ok_or(ControlError::SpawnFailed),
            );
            return;
        }
        for list in &mut self.lists {
            if let Some(&(id, asked)) = list.waiting.get(&command)
                && asked == client
            {
                list.waiting.remove(&command);
                list.described.insert(id, description(result));
                return;
            }
        }
        log::debug!("ignored an answer to the command {command}");
    }
}

/// The window described by the answer to [`Action::Describe`], `None` for any other.
fn description(result: Result<Reply, ControlError>) -> Option<WindowInfo> {
    match result {
        Ok(Reply::Described(window)) => Some(window),
        Ok(other) => {
            log::debug!("unexpected answer of a window: {other:?}");
            None
        }
        Err(error) => {
            log::debug!("a window refused to describe itself: {error}");
            None
        }
    }
}

/// The ids of what the window `window`, described as `info`, shows, and with `all` of
/// everything in it.
fn shown_in(window: Uuid, info: &WindowInfo, all: bool) -> Option<Created> {
    let tab = info.tabs.iter().find(|tab| tab.active)?;
    let pane = tab.panes.iter().find(|pane| pane.active)?;
    Some(Created {
        window,
        tab: tab.id,
        pane: pane.id,
        tabs: info
            .tabs
            .iter()
            .filter(|_| all)
            .map(|tab| CreatedTab {
                tab: tab.id,
                panes: tab.panes.iter().map(|pane| pane.id).collect(),
            })
            .collect(),
    })
}

/// Whether `action` opens tabs in a window, or in a new one when there is none.
fn opens_tabs(action: &Action) -> bool {
    matches!(action, Action::NewTab { .. } | Action::OpenLayout { .. })
}

/// Whether a window opened for `action` opens a layout.
fn opens_layout(action: &Action) -> bool {
    matches!(
        action,
        Action::OpenLayout { .. }
            | Action::NewWindow {
                layout: Some(_),
                ..
            }
    )
}

/// The level `action` applies to on `target`, `None` for one that is not relayed.
fn level_of(action: &Action, target: &Target) -> Option<Level> {
    match action {
        Action::NewTab { .. } | Action::OpenLayout { .. } | Action::Show | Action::Hide => {
            Some(Level::Window)
        }
        Action::Split { .. }
        | Action::SendText { .. }
        | Action::SendKey { .. }
        | Action::GetText { .. } => Some(Level::Pane),
        Action::Close | Action::Focus => Some(target.level()),
        Action::List
        | Action::Describe
        | Action::NewWindow { .. }
        | Action::Watch { .. }
        | Action::Unknown => None,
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
            Action::List => {
                return self.describe_windows(id, request.request, None, request.target);
            }
            action @ Action::NewWindow { .. } => {
                return self.ask_for_window(id, request.request, &action);
            }
            Action::Watch { events } => return self.watch(id, request.request, events),
            action
                if opens_tabs(&action)
                    && !request.target.is_explicit()
                    && !self.has_controllable_window() =>
            {
                return self.ask_for_window(id, request.request, &action);
            }
            action if level_of(&action, &request.target).is_some() => {
                return self.describe_windows(id, request.request, Some(action), request.target);
            }
            _ => ControlError::Unsupported,
        };
        self.reply(id, request.request, Err(error));
    }

    pub(super) fn reply(
        &mut self,
        id: ClientId,
        request: u64,
        result: Result<Reply, ControlError>,
    ) {
        self.send(id, &ServerMessage::ControlReply { request, result });
    }

    /// Whether the window of `client` takes [`ServerMessage::Command`].
    pub(super) fn is_controllable(&self, client: ClientId) -> bool {
        self.clients
            .get(&client)
            .is_some_and(|client| client.handoff_format >= CONTROL_HANDOFF_FORMAT)
    }

    /// Whether a window can take an action.
    fn has_controllable_window(&self) -> bool {
        self.registry
            .windows()
            .values()
            .filter_map(|window| window.client)
            .any(|client| self.is_controllable(client))
    }

    /// Has the `graphene ctl` of `id` start a window for its request numbered `request`,
    /// which asks for `action`, answered once the window opened.
    fn ask_for_window(&mut self, id: ClientId, request: u64, action: &Action) {
        let token = Uuid::now_v7();
        self.relays.windows.push(PendingWindow {
            client: id,
            request,
            token,
            layout: opens_layout(action),
            opened: None,
            command: None,
            result: None,
            deadline: Instant::now() + OPEN_TIMEOUT,
        });
        self.answer(id, request, Ok(Reply::Open { token }));
    }

    /// The client `id` created `window` with `token`. One given up meanwhile is a window
    /// like the others.
    pub(super) fn window_opened(&mut self, id: ClientId, window: WindowId, token: Uuid) {
        let uuid = self.registry.get(window).map(|window| window.uuid);
        let pending = self
            .relays
            .windows
            .iter_mut()
            .find(|pending| pending.token == token && pending.opened.is_none());
        match (pending, uuid) {
            (Some(pending), Some(uuid)) => pending.opened = Some((window, id, uuid)),
            _ => log::debug!("no request waits for the window {}", window.0),
        }
    }

    /// The window of the client `id` spawned a pane, which `started` or not: the first
    /// one of a window that is waited for ends its opening. Called after the window was
    /// told, so that it knows its pane when it describes itself.
    pub(super) fn window_started(&mut self, id: ClientId, started: bool) {
        let Some(index) = self
            .relays
            .windows
            .iter()
            .position(|pending| pending.is_of(id) && pending.command.is_none())
        else {
            return;
        };
        if started {
            let command = self.command(id, Action::Describe, Target::default());
            self.relays.windows[index].command = Some(command);
        } else {
            self.relays.windows[index].result = Some(Err(ControlError::SpawnFailed));
        }
    }

    /// The window of the pane that `target` designates by its id, or by default as the
    /// one the command was started from; `None` when it designates none this way. The
    /// server knows every pane: one it does not find is an error at once.
    fn owner(&self, target: &Target) -> Result<Option<WindowId>, ControlError> {
        let (uuid, missing) = match (target.pane, target.current) {
            (Some(pane), _) => (pane, ControlError::NotFound),
            (None, Some(current)) if !target.is_explicit() => {
                (current, ControlError::CurrentPaneGone)
            }
            _ => return Ok(None),
        };
        self.panes
            .iter()
            .find(|(_, pane)| pane.uuid == uuid)
            .and_then(|(pane, _)| self.registry.window_of_pane(*pane))
            .map(Some)
            .ok_or(missing)
    }

    /// Asks the attached windows to describe themselves, for the request numbered
    /// `request` of `id`, a `list` or `action`: [`Server::settle_controls`] goes on once
    /// they answered. An action whose window is known only asks that one, so that
    /// another one, stuck, does not hold it back.
    pub(super) fn describe_windows(
        &mut self,
        id: ClientId,
        request: u64,
        action: Option<Action>,
        target: Target,
    ) {
        let owner = match (&action, self.owner(&target)) {
            (_, Ok(owner)) => owner,
            // Narrowed to nothing once the windows are known.
            (None, Err(_)) => None,
            (Some(_), Err(error)) => return self.reply(id, request, Err(error)),
        };
        let asked: Vec<_> = self
            .registry
            .windows()
            .iter()
            .filter_map(|(window, state)| Some((*window, state.client?)))
            .filter(|(_, client)| self.is_controllable(*client))
            .filter(|(window, _)| {
                action.is_none()
                    || match (owner, target.window) {
                        (Some(owner), _) => owner == *window,
                        (None, Some(uuid)) => self
                            .registry
                            .get(*window)
                            .is_some_and(|window| window.uuid == uuid),
                        (None, None) => true,
                    }
            })
            .collect();
        let mut waiting = BTreeMap::new();
        for (window, client) in asked {
            let command = self.command(client, Action::Describe, Target::default());
            waiting.insert(command, (window, client));
        }
        self.relays.lists.push(PendingList {
            client: id,
            request,
            action,
            target,
            owner,
            waiting,
            described: BTreeMap::new(),
            deadline: Instant::now() + RELAY_TIMEOUT,
        });
    }

    /// Sends `action` on `target` to the window of `client`, and returns the number of
    /// the command.
    fn command(&mut self, client: ClientId, action: Action, target: Target) -> u64 {
        self.relays.last += 1;
        let request = self.relays.last;
        self.send(
            client,
            &ServerMessage::Command {
                request,
                action,
                target,
            },
        );
        request
    }

    /// Takes the answer of the window of `id` to the command numbered `command`.
    pub(super) fn command_done(
        &mut self,
        id: ClientId,
        command: u64,
        result: Result<Reply, ControlError>,
    ) {
        self.relays.answered(id, command, result);
    }

    /// Goes on with the requests that wait for nothing more at `now`: every window asked
    /// answered or left, or the time is up. Called at the end of each turn of the loop.
    pub(super) fn settle_controls(&mut self, now: Instant) {
        // Before the lists: an action may be handed to the window that took its pane back.
        self.settle_replays(now);
        self.settle_actions(now);
        self.settle_windows(now);
        self.settle_shows(now);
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
            let result = match list.action.take() {
                None => target::narrow(snapshot, &list.target).map(Reply::Windows),
                Some(action) => match self.relay(list, action, &snapshot, now) {
                    Ok(()) => return false,
                    Err(error) => Err(error),
                },
            };
            self.answer(list.client, list.request, result);
            false
        });
        self.relays.lists = lists;
        self.start_replays();
    }

    /// Answers the actions whose window answered or left, or whose time is up at `now`.
    fn settle_actions(&mut self, now: Instant) {
        let mut actions = std::mem::take(&mut self.relays.actions);
        actions.retain_mut(|action| {
            if !self.clients.contains_key(&action.client) {
                return false;
            }
            let left = self.registry.window_of(action.asked) != Some(action.window);
            let result = match action.result.take() {
                Some(Ok(Reply::Created(created))) => Ok(Reply::Created(Created {
                    window: self
                        .registry
                        .get(action.window)
                        .map(|window| window.uuid)
                        .unwrap_or_default(),
                    ..created
                })),
                Some(result) => result,
                None if left && action.closes => Ok(Reply::Done),
                None if left => Err(ControlError::WindowGone),
                None if now >= action.deadline => {
                    log::warn!("window {} did not do a remote action", action.window.0);
                    Err(ControlError::Timeout)
                }
                None => return true,
            };
            self.answer(action.client, action.request, result);
            false
        });
        self.relays.actions = actions;
    }

    /// Answers the requests whose new window opened or left, or whose time is up at `now`.
    fn settle_windows(&mut self, now: Instant) {
        let mut windows = std::mem::take(&mut self.relays.windows);
        windows.retain_mut(|pending| {
            if !self.clients.contains_key(&pending.client) {
                return false;
            }
            let left = pending
                .opened
                .is_some_and(|(window, asked, _)| self.registry.window_of(asked) != Some(window));
            let result = match pending.result.take() {
                Some(result) => result,
                None if left => Err(ControlError::WindowGone),
                None if now >= pending.deadline => {
                    log::warn!("a window asked by the remote control did not open");
                    Err(ControlError::NotOpened)
                }
                None => return true,
            };
            self.answer(pending.client, pending.request, result);
            false
        });
        self.relays.windows = windows;
    }

    /// Answers the requests whose window was taken back or closed, or whose time is up at
    /// `now`.
    fn settle_shows(&mut self, now: Instant) {
        let mut shows = std::mem::take(&mut self.relays.shows);
        shows.retain(|show| {
            if !self.clients.contains_key(&show.client) {
                return false;
            }
            let result = match self.registry.get(show.window) {
                None => Err(ControlError::WindowGone),
                Some(window) if window.client.is_some() => Ok(Reply::Done),
                Some(_) if now >= show.deadline => {
                    log::warn!("the window {} was not taken back", show.window.0);
                    Err(ControlError::NotOpened)
                }
                Some(_) => return true,
            };
            self.answer(show.client, show.request, result);
            false
        });
        self.relays.shows = shows;
    }

    /// Answers the request numbered `request` of `id` at once.
    pub(super) fn answer(
        &mut self,
        id: ClientId,
        request: u64,
        result: Result<Reply, ControlError>,
    ) {
        self.reply(id, request, result);
        if let Some(client) = self.clients.get_mut(&id) {
            client.flush();
        }
    }

    /// Finds in `snapshot` what the request `list` designates for `action`, and relays it
    /// to its window with the ids found, or does it when the window is detached.
    fn relay(
        &mut self,
        list: &PendingList,
        action: Action,
        snapshot: &Snapshot,
        now: Instant,
    ) -> Result<(), ControlError> {
        let owner = list
            .owner
            .and_then(|owner| self.registry.get(owner))
            .map(|window| window.uuid);
        let (window, target) = match resolve(snapshot, &action, &list.target, owner)? {
            Destination::Attached { window, target } => (window, target),
            Destination::Shown => {
                self.answer(list.client, list.request, Ok(Reply::Done));
                return Ok(());
            }
            Destination::NewWindow => {
                self.ask_for_window(list.client, list.request, &action);
                return Ok(());
            }
            Destination::StartQuick => {
                self.answer(list.client, list.request, Ok(Reply::StartQuick));
                return Ok(());
            }
            Destination::Detached {
                window,
                kind,
                panes,
            } => return self.do_detached(list, action, window, kind, &panes, now),
        };
        let (window, asked) = self
            .registry
            .windows()
            .iter()
            .find(|(_, state)| state.uuid == window)
            .and_then(|(id, state)| Some((*id, state.client?)))
            .ok_or(ControlError::WindowGone)?;
        let closes = action == Action::Close;
        let command = self.command(asked, action, target);
        if let Some(client) = self.clients.get_mut(&asked) {
            client.flush();
        }
        self.relays.actions.push(PendingAction {
            client: list.client,
            request: list.request,
            command,
            window,
            asked,
            closes,
            result: None,
            deadline: now + RELAY_TIMEOUT,
        });
        Ok(())
    }

    /// Does `action`, asked by `list`, on `panes`, those it applies to in the detached
    /// window `window` of this `kind`.
    fn do_detached(
        &mut self,
        list: &PendingList,
        action: Action,
        window: Uuid,
        kind: Kind,
        panes: &[Uuid],
        now: Instant,
    ) -> Result<(), ControlError> {
        let (client, request) = (list.client, list.request);
        let panes: Vec<_> = self
            .panes
            .iter()
            .filter(|(_, pane)| panes.contains(&pane.uuid))
            .map(|(id, _)| *id)
            .collect();
        match action {
            Action::Show => {
                let (id, _) = self
                    .registry
                    .windows()
                    .iter()
                    .find(|(_, state)| state.uuid == window)
                    .ok_or(ControlError::WindowGone)?;
                let window = *id;
                self.relays.shows.push(PendingShow {
                    client,
                    request,
                    window,
                    deadline: now + OPEN_TIMEOUT,
                });
                let window = window.0;
                self.answer(client, request, Ok(Reply::Attach { window, kind }));
            }
            Action::Close => {
                if let Some(window) = panes
                    .first()
                    .and_then(|pane| self.registry.window_of_pane(*pane))
                {
                    // The window goes with its last pane.
                    self.change_window(window, |server| {
                        for pane in panes {
                            server.registry.remove_pane(pane);
                            server.close_pane(pane);
                        }
                    });
                }
                self.answer(client, request, Ok(Reply::Done));
            }
            action => {
                let pane = panes.first().ok_or(ControlError::NotFound)?;
                self.act_on_detached(client, request, *pane, action);
            }
        }
        Ok(())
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
    pub(super) fn describe_detached(&mut self, id: WindowId) -> Option<WindowInfo> {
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

/// Where an action is done.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Destination {
    /// In the attached window of this id, with its target there.
    Attached { window: Uuid, target: Target },
    /// Nowhere: the window to show is.
    Shown,
    /// In a window to open.
    NewWindow,
    /// In the quick terminal to start.
    StartQuick,
    /// By the server, on `panes` of the detached window `window`.
    Detached {
        window: Uuid,
        kind: Kind,
        panes: Vec<Uuid>,
    },
}

/// Where to do `action`, on the one thing that `target` designates in `snapshot`, by its
/// id. `owner` is the window of the pane designated, when the server knows it.
fn resolve(
    snapshot: &Snapshot,
    action: &Action,
    target: &Target,
    owner: Option<Uuid>,
) -> Result<Destination, ControlError> {
    let level = level_of(action, target).ok_or(ControlError::Unsupported)?;
    if matches!(action, Action::Show | Action::Hide)
        && target.is_quick_terminal()
        && let Some(destination) = resolve_quick(snapshot, action, target)
    {
        return destination;
    }
    // The window that had the focus last may be one that did not answer: no guess.
    if !target.is_explicit()
        && target.current.is_none()
        && let Some(error @ ControlError::Timeout) = target::unknown_tabs(snapshot, target, owner)
    {
        return Err(error);
    }
    let found = target::resolve(snapshot, target, level).map_err(|error| match error {
        ControlError::NotFound | ControlError::CurrentPaneGone => {
            target::unknown_tabs(snapshot, target, owner).unwrap_or(error)
        }
        error => error,
    })?;
    // Nothing is on the screen: the user would not see the tab open.
    if opens_tabs(action)
        && !target.is_explicit()
        && target.current.is_none()
        && found.window.hidden
    {
        return Ok(Destination::NewWindow);
    }
    if *action == Action::Hide {
        match (found.window.kind, found.window.attached) {
            (Kind::Normal, _) => return Err(ControlError::NotQuick),
            (Kind::Quick, false) => return Err(ControlError::NoQuick),
            (Kind::Quick, true) => {}
        }
    }
    if !found.window.attached {
        if *action == Action::Show
            && found.window.kind == Kind::Quick
            && open_quick(snapshot).is_some()
        {
            return Err(ControlError::QuickRunning);
        }
        let panes = |tab: &TabInfo| tab.panes.iter().map(|pane| pane.id).collect::<Vec<_>>();
        return match action {
            // They need the layout, which only a window changes.
            Action::NewTab { .. }
            | Action::OpenLayout { .. }
            | Action::Split { .. }
            | Action::Focus => Err(ControlError::Detached),
            _ => Ok(Destination::Detached {
                window: found.window.id,
                kind: found.window.kind,
                panes: match level {
                    Level::Window => found.window.tabs.iter().flat_map(panes).collect(),
                    Level::Tab => panes(found.tab),
                    Level::Pane => vec![found.pane.id],
                },
            }),
        };
    }
    if *action == Action::Show && found.window.kind == Kind::Normal {
        return Ok(Destination::Shown);
    }
    let mut relayed = Target::default();
    match level {
        Level::Window => relayed.window = Some(found.window.id),
        Level::Tab => relayed.tab = Some(found.tab.id),
        Level::Pane => relayed.pane = Some(found.pane.id),
    }
    Ok(Destination::Attached {
        window: found.window.id,
        target: relayed,
    })
}

/// The quick terminal that runs.
fn open_quick(snapshot: &Snapshot) -> Option<&WindowInfo> {
    snapshot
        .windows
        .iter()
        .find(|window| window.attached && window.kind == Kind::Quick)
}

/// Where to do `action`, a [`Action::Show`] or [`Action::Hide`], on the quick terminal
/// that `target` designates by its kind: the one that runs, whatever was left detached
/// by another. `None` when only detached ones may do.
fn resolve_quick(
    snapshot: &Snapshot,
    action: &Action,
    target: &Target,
) -> Option<Result<Destination, ControlError>> {
    if let Some(quick) = open_quick(snapshot) {
        return Some(if !quick.controllable {
            Err(ControlError::WindowTooOld)
        } else if !quick.responding {
            Err(ControlError::Timeout)
        } else {
            Ok(Destination::Attached {
                window: quick.id,
                target: Target {
                    window: Some(quick.id),
                    ..Target::default()
                },
            })
        });
    }
    if *action == Action::Hide {
        // A silent window may be the quick terminal, before it told its kind.
        let unknown = target::unknown_tabs(snapshot, target, None);
        return Some(Err(unknown.unwrap_or(ControlError::NoQuick)));
    }
    let detached = |window: &WindowInfo| window.kind == Kind::Quick;
    (!snapshot.windows.iter().any(detached)).then_some(Ok(Destination::StartQuick))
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
            action: None,
            target: Target::default(),
            owner: None,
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
        let window = || Ok(Reply::Described(WindowInfo::default()));
        relays.answered(B, 1, window());
        assert_eq!(relays.lists[0].waiting.len(), 2);
        relays.answered(A, 1, window());
        relays.answered(A, 1, Err(ControlError::Unsupported));
        assert_eq!(relays.lists[0].waiting.len(), 1);
        assert_eq!(
            relays.lists[0].described.get(&WindowId(A.0)),
            Some(&Some(WindowInfo::default()))
        );
    }

    #[test]
    fn a_late_answer_is_not_taken_for_the_one_of_the_next_action() {
        let action = |command| PendingAction {
            client: ClientId(9),
            request: 1,
            command,
            window: WindowId(A.0),
            asked: A,
            closes: false,
            result: None,
            deadline: Instant::now(),
        };
        let mut relays = Relays::default();
        // The command 1 was given up.
        relays.actions.push(action(2));
        relays.answered(A, 1, Ok(Reply::Done));
        relays.answered(B, 2, Ok(Reply::Done));
        assert_eq!(relays.actions[0].result, None);
        relays.answered(A, 2, Ok(Reply::Done));
        assert_eq!(relays.actions[0].result, Some(Ok(Reply::Done)));
    }

    /// A window waited for, created by the client `A` and asked to describe itself by the
    /// command 1.
    fn waited(deadline: Instant, layout: bool) -> PendingWindow {
        PendingWindow {
            client: ClientId(9),
            request: 1,
            token: Uuid::from_u128(7),
            layout,
            opened: Some((WindowId(A.0), A, Uuid::from_u128(1))),
            command: Some(1),
            result: None,
            deadline,
        }
    }

    #[test]
    fn a_new_window_is_known_by_the_tab_and_the_pane_it_shows() {
        use crate::mux::control::tests::{pane, tab, window};
        let info = window(
            0,
            None,
            vec![tab(11, "", 0, vec![pane(111, "", "/", None)])],
        );
        let result = |info, layout| {
            let mut relays = Relays::default();
            relays.windows.push(waited(Instant::now(), layout));
            relays.answered(B, 1, Ok(Reply::Done));
            assert_eq!(relays.windows[0].result, None);
            relays.answered(A, 1, Ok(Reply::Described(info)));
            relays.windows.remove(0).result
        };
        let created = Created {
            window: Uuid::from_u128(1),
            tab: Uuid::from_u128(11),
            pane: Uuid::from_u128(111),
            tabs: Vec::new(),
        };
        assert_eq!(
            result(info.clone(), false),
            Some(Ok(Reply::Created(created.clone())))
        );
        let with_layout = Created {
            tabs: vec![CreatedTab {
                tab: created.tab,
                panes: vec![created.pane],
            }],
            ..created
        };
        assert_eq!(result(info, true), Some(Ok(Reply::Created(with_layout))));
        assert_eq!(
            result(WindowInfo::default(), false),
            Some(Err(ControlError::SpawnFailed))
        );
    }

    #[test]
    fn an_action_is_relayed_on_the_ids_of_its_level() {
        use crate::mux::control::tests::{pane, tab, window};
        let id = |id| Some(Uuid::from_u128(id));
        let mut kept = window(
            2,
            None,
            vec![tab(21, "", 0, vec![pane(211, "", "/", None)])],
        );
        kept.attached = false;
        let mut snapshot = Snapshot {
            windows: vec![
                window(
                    1,
                    Some(5),
                    vec![tab(11, "", 0, vec![pane(111, "", "/", None)])],
                ),
                kept,
            ],
        };
        let relayed = |snapshot: &Snapshot, action: &Action, target: &Target| {
            resolve(snapshot, action, target, None).map(|destination| match destination {
                Destination::Attached { window, target } => {
                    assert_eq!(window, Uuid::from_u128(1));
                    (target.window, target.tab, target.pane)
                }
                other => panic!("not relayed: {other:?}"),
            })
        };
        let new_tab = Action::NewTab {
            title: None,
            launch: Default::default(),
        };
        let none = Target::default();
        assert_eq!(relayed(&snapshot, &new_tab, &none), Ok((id(1), None, None)));
        assert_eq!(
            relayed(&snapshot, &Action::Close, &none),
            Ok((None, None, id(111)))
        );
        let by_tab = Target {
            tab: id(11),
            ..Target::default()
        };
        assert_eq!(
            relayed(&snapshot, &Action::Focus, &by_tab),
            Ok((None, id(11), None))
        );
        // The silent window may be the one that had the focus last.
        snapshot.windows.push(WindowInfo {
            id: Uuid::from_u128(3),
            attached: true,
            controllable: true,
            ..WindowInfo::default()
        });
        assert_eq!(
            relayed(&snapshot, &Action::Close, &none),
            Err(ControlError::Timeout)
        );
        assert_eq!(
            relayed(&snapshot, &Action::Close, &by_tab),
            Ok((None, id(11), None))
        );
    }

    #[test]
    fn the_server_acts_on_the_panes_of_a_detached_window() {
        use crate::mux::control::tests::{pane, tab, window};
        let id = |id| Some(Uuid::from_u128(id));
        let one = |id| pane(id, "", "/", None);
        let mut kept = window(
            2,
            None,
            vec![
                tab(21, "", 1, vec![one(211), one(212)]),
                tab(22, "", 0, vec![one(221)]),
            ],
        );
        kept.attached = false;
        let mut open = window(1, Some(5), vec![tab(11, "", 0, vec![one(111)])]);
        open.kind = Kind::Quick;
        let mut snapshot = Snapshot {
            windows: vec![kept, open],
        };
        let panes = |action: &Action, target: &Target| {
            resolve(&snapshot, action, target, None).map(|destination| match destination {
                Destination::Detached { window, panes, .. } => {
                    assert_eq!(window, Uuid::from_u128(2));
                    panes.iter().map(Uuid::as_u128).collect::<Vec<_>>()
                }
                other => panic!("not detached: {other:?}"),
            })
        };
        let by_window = Target {
            window: id(2),
            ..Target::default()
        };
        let by_tab = Target {
            tab: id(21),
            ..Target::default()
        };
        let by_pane = Target {
            pane: id(211),
            ..Target::default()
        };
        let close = Action::Close;
        assert_eq!(panes(&close, &by_window), Ok(vec![211, 212, 221]));
        assert_eq!(panes(&close, &by_tab), Ok(vec![211, 212]));
        assert_eq!(panes(&close, &by_pane), Ok(vec![211]));
        assert_eq!(panes(&Action::Show, &by_pane), Ok(vec![211, 212, 221]));
        let text = Action::SendText { text: "a".into() };
        assert_eq!(panes(&text, &by_tab), Ok(vec![212]));
        let split = Action::Split {
            side: Default::default(),
            share: Default::default(),
            launch: Default::default(),
        };
        assert_eq!(panes(&split, &by_pane), Err(ControlError::Detached));
        assert_eq!(panes(&Action::Focus, &by_tab), Err(ControlError::Detached));
        let layout = Action::OpenLayout { name: "dev".into() };
        assert_eq!(panes(&layout, &by_window), Err(ControlError::Detached));

        // An open window is shown already, but the quick terminal may be hidden: it is
        // told so either way, and the window does nothing when it is.
        let show = |snapshot: &Snapshot| {
            let target = Target {
                window: id(1),
                ..Target::default()
            };
            resolve(snapshot, &Action::Show, &target, None)
        };
        assert_eq!(show(&snapshot), Ok(on_quick(1)));
        snapshot.windows[1].kind = Kind::Normal;
        assert_eq!(show(&snapshot), Ok(Destination::Shown));
    }

    /// Where an action on the running quick terminal `id` goes.
    fn on_quick(id: u128) -> Destination {
        let window = Uuid::from_u128(id);
        Destination::Attached {
            window,
            target: Target {
                window: Some(window),
                ..Target::default()
            },
        }
    }

    /// A window of one pane, whose ids follow `id`.
    fn single(id: u128, kind: Kind, attached: bool) -> WindowInfo {
        use crate::mux::control::tests::{pane, tab, window};
        let panes = vec![pane(id * 100, "", "/", None)];
        WindowInfo {
            kind,
            attached,
            ..window(id, None, vec![tab(id * 10, "", 0, panes)])
        }
    }

    #[test]
    fn the_quick_terminal_is_found_by_its_kind_or_started() {
        let by_kind = Target {
            filters: vec![crate::mux::control::Filter::Kind(Kind::Quick)],
            // The command may run in any pane.
            current: Some(Uuid::from_u128(100)),
            ..Target::default()
        };
        let to = |action: Action, target: &Target, windows: &[WindowInfo]| {
            let windows = windows.to_vec();
            resolve(&Snapshot { windows }, &action, target, None)
        };
        let normal = single(1, Kind::Normal, true);
        let open = single(2, Kind::Quick, true);
        let kept = single(3, Kind::Quick, false);
        let show = |windows: &[WindowInfo]| to(Action::Show, &by_kind, windows);
        let hide = |windows: &[WindowInfo]| to(Action::Hide, &by_kind, windows);

        assert_eq!(show(&[]), Ok(Destination::StartQuick));
        assert_eq!(
            show(std::slice::from_ref(&normal)),
            Ok(Destination::StartQuick)
        );
        assert_eq!(
            hide(std::slice::from_ref(&normal)),
            Err(ControlError::NoQuick)
        );
        // The running one, whatever another left behind.
        let both = [kept.clone(), open.clone()];
        assert_eq!(show(&both), Ok(on_quick(2)));
        assert_eq!(hide(&both), Ok(on_quick(2)));
        assert!(matches!(
            show(std::slice::from_ref(&kept)),
            Ok(Destination::Detached {
                kind: Kind::Quick,
                ..
            })
        ));
        assert_eq!(
            hide(std::slice::from_ref(&kept)),
            Err(ControlError::NoQuick)
        );
        let on = |id| Target {
            window: Some(Uuid::from_u128(id)),
            ..Target::default()
        };
        assert_eq!(
            to(Action::Show, &on(3), &both),
            Err(ControlError::QuickRunning)
        );
        assert_eq!(
            to(Action::Hide, &on(1), std::slice::from_ref(&normal)),
            Err(ControlError::NotQuick)
        );

        let silent = |kind| WindowInfo {
            tabs: Vec::new(),
            responding: false,
            ..single(4, kind, true)
        };
        assert_eq!(show(&[silent(Kind::Quick)]), Err(ControlError::Timeout));
        assert_eq!(hide(&[silent(Kind::Normal)]), Err(ControlError::Timeout));
        let old = WindowInfo {
            tabs: Vec::new(),
            controllable: false,
            ..open
        };
        assert_eq!(show(&[old]), Err(ControlError::WindowTooOld));
    }

    #[test]
    fn a_new_tab_does_not_open_unseen() {
        let hidden = WindowInfo {
            hidden: true,
            focused_at_ms: Some(9),
            ..single(2, Kind::Quick, true)
        };
        let new_tab = |target: &Target, windows: &[WindowInfo]| {
            let action = Action::NewTab {
                title: None,
                launch: Default::default(),
            };
            let snapshot = Snapshot {
                windows: windows.to_vec(),
            };
            let layout = Action::OpenLayout { name: "dev".into() };
            let destination = resolve(&snapshot, &action, target, None);
            assert_eq!(resolve(&snapshot, &layout, target, None), destination);
            destination
        };
        let none = Target::default();
        let kept = single(3, Kind::Normal, false);
        assert_eq!(
            new_tab(&none, &[hidden.clone(), kept]),
            Ok(Destination::NewWindow)
        );
        let normal = single(1, Kind::Normal, true);
        assert_eq!(new_tab(&none, &[hidden.clone(), normal]), Ok(on_quick(1)));
        // Asked for, or from one of its panes.
        let current = Target {
            current: Some(Uuid::from_u128(200)),
            ..Target::default()
        };
        assert_eq!(
            new_tab(&current, std::slice::from_ref(&hidden)),
            Ok(on_quick(2))
        );
        let by_id = Target {
            window: Some(Uuid::from_u128(2)),
            ..Target::default()
        };
        assert_eq!(new_tab(&by_id, &[hidden]), Ok(on_quick(2)));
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

        let mut relays = Relays::default();
        relays.windows.push(waited(now + OPEN_TIMEOUT, false));
        assert_eq!(relays.timeout(now), Some(OPEN_TIMEOUT));
    }
}
