//! The server windows: which panes each one groups, its layout blob, and the client
//! attached to it. Pure bookkeeping, apart from the PTYs and the sockets, so that the
//! attach and detach rules are tested on their own.

use std::collections::{BTreeMap, BTreeSet};

use uuid::Uuid;

use crate::mux::protocol::{DetachedWindow, ServerPaneId, WindowId};

/// A connection of the server, unique for the life of the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ClientId(pub u64);

/// One server window.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Window {
    /// The id shown to the user, drawn when the window is created and kept until it is
    /// forgotten, whoever is attached to it.
    pub uuid: Uuid,
    /// Panes in creation order.
    pub panes: Vec<ServerPaneId>,
    /// The blob last written by `SetLayout`.
    pub layout: String,
    /// The client attached to the window, `None` once it is detached.
    pub client: Option<ClientId>,
    /// When the window was last detached, in milliseconds since the Unix epoch.
    pub detached_at_ms: u64,
}

/// Why an `Attach` was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachError {
    /// No window has this id.
    Unknown,
    /// Another client is attached to the window.
    Taken,
}

/// Why a move of panes between windows was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveError {
    /// The client is attached to no window.
    NoWindow,
    /// No pane was given, one twice, or one the window of the client does not hold.
    NotOwned,
    /// No window has this id.
    Unknown,
    /// A client is attached to the window to take.
    Taken,
}

/// The server windows by id.
#[derive(Debug, Default)]
pub struct Registry {
    windows: BTreeMap<WindowId, Window>,
    next_window: u64,
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registry of `windows`, the next window created taking the id after
    /// `last_window`: the state a server handed over to the binary that replaces it.
    pub fn restore(windows: BTreeMap<WindowId, Window>, last_window: u64) -> Self {
        Self {
            windows,
            next_window: last_window,
        }
    }

    /// Every window, by id.
    pub fn windows(&self) -> &BTreeMap<WindowId, Window> {
        &self.windows
    }

    /// The id of the last window created, `0` before the first.
    pub fn last_window(&self) -> u64 {
        self.next_window
    }

    pub fn get(&self, window: WindowId) -> Option<&Window> {
        self.windows.get(&window)
    }

    /// The window `client` is attached to. A client is attached to one window at most.
    pub fn window_of(&self, client: ClientId) -> Option<WindowId> {
        self.windows
            .iter()
            .find_map(|(id, window)| (window.client == Some(client)).then_some(*id))
    }

    /// The window that groups `pane`.
    pub fn window_of_pane(&self, pane: ServerPaneId) -> Option<WindowId> {
        self.windows
            .iter()
            .find_map(|(id, window)| window.panes.contains(&pane).then_some(*id))
    }

    /// The client attached to the window of `pane`.
    pub fn client_of_pane(&self, pane: ServerPaneId) -> Option<ClientId> {
        self.window_of_pane(pane)
            .and_then(|window| self.windows[&window].client)
    }

    /// Creates an empty window attached to `client`, after detaching the window
    /// `client` was attached to (at `now_ms`).
    pub fn create(&mut self, client: ClientId, now_ms: u64) -> WindowId {
        self.detach(client, now_ms);
        self.next_window += 1;
        let id = WindowId(self.next_window);
        self.windows.insert(
            id,
            Window {
                uuid: Uuid::now_v7(),
                client: Some(client),
                ..Window::default()
            },
        );
        id
    }

    /// Attaches `client` to the detached window `window`, after detaching the window
    /// `client` was attached to (at `now_ms`). Attaching a client to its own window
    /// changes nothing.
    pub fn attach(
        &mut self,
        window: WindowId,
        client: ClientId,
        now_ms: u64,
    ) -> Result<(), AttachError> {
        match self.windows.get(&window).map(|window| window.client) {
            None => return Err(AttachError::Unknown),
            Some(Some(owner)) if owner == client => return Ok(()),
            Some(Some(_)) => return Err(AttachError::Taken),
            Some(None) => {}
        }
        self.detach(client, now_ms);
        // `detach` drops empty windows, but never `window`, which had no client.
        if let Some(target) = self.windows.get_mut(&window) {
            target.client = Some(client);
        }
        Ok(())
    }

    /// Detaches the window of `client` at `now_ms`, when the client sends `Detach` or
    /// its connection ends. A window without panes has nothing to keep and is dropped.
    pub fn detach(&mut self, client: ClientId, now_ms: u64) {
        let Some(id) = self.window_of(client) else {
            return;
        };
        let Some(window) = self.windows.get_mut(&id) else {
            return;
        };
        if window.panes.is_empty() {
            self.windows.remove(&id);
        } else {
            window.client = None;
            window.detached_at_ms = now_ms;
        }
    }

    /// Moves `panes` of the window of `client` into a new detached window of layout
    /// `layout`, detached at `now_ms`. The window of the client stays attached, even
    /// left empty. Nothing changes when refused.
    pub fn split_off(
        &mut self,
        client: ClientId,
        panes: &[ServerPaneId],
        layout: String,
        now_ms: u64,
    ) -> Result<WindowId, MoveError> {
        let source = self
            .window_of(client)
            .and_then(|id| self.windows.get_mut(&id))
            .ok_or(MoveError::NoWindow)?;
        let distinct: BTreeSet<_> = panes.iter().collect();
        if panes.is_empty()
            || distinct.len() != panes.len()
            || !panes.iter().all(|pane| source.panes.contains(pane))
        {
            return Err(MoveError::NotOwned);
        }
        source.panes.retain(|pane| !distinct.contains(pane));
        self.next_window += 1;
        let id = WindowId(self.next_window);
        self.windows.insert(
            id,
            Window {
                uuid: Uuid::now_v7(),
                panes: panes.to_vec(),
                layout,
                client: None,
                detached_at_ms: now_ms,
            },
        );
        Ok(id)
    }

    /// Adds the panes of the detached window `source` to the window of `client`, which
    /// stays attached, and forgets `source`. Returns the panes moved.
    pub fn merge(
        &mut self,
        source: WindowId,
        client: ClientId,
    ) -> Result<Vec<ServerPaneId>, MoveError> {
        let target = self.window_of(client).ok_or(MoveError::NoWindow)?;
        match self.windows.get(&source) {
            None => return Err(MoveError::Unknown),
            Some(window) if window.client.is_some() => return Err(MoveError::Taken),
            Some(_) => {}
        }
        let panes = self.close(source);
        if let Some(target) = self.windows.get_mut(&target) {
            target.panes.extend_from_slice(&panes);
        }
        Ok(panes)
    }

    /// Adds `pane` to `window`. `false` when the window does not exist.
    pub fn add_pane(&mut self, window: WindowId, pane: ServerPaneId) -> bool {
        match self.windows.get_mut(&window) {
            Some(window) => {
                window.panes.push(pane);
                true
            }
            None => false,
        }
    }

    /// Removes `pane` from its window. A detached window left without panes is dropped;
    /// an attached one stays, empty, for its client.
    pub fn remove_pane(&mut self, pane: ServerPaneId) {
        let Some(id) = self.window_of_pane(pane) else {
            return;
        };
        let Some(window) = self.windows.get_mut(&id) else {
            return;
        };
        window.panes.retain(|&other| other != pane);
        if window.panes.is_empty() && window.client.is_none() {
            self.windows.remove(&id);
        }
    }

    /// Stores the layout blob of the window of `client`. `false` when the client is
    /// attached to no window.
    pub fn set_layout(&mut self, client: ClientId, layout: String) -> bool {
        let Some(id) = self.window_of(client) else {
            return false;
        };
        let Some(window) = self.windows.get_mut(&id) else {
            return false;
        };
        window.layout = layout;
        true
    }

    /// Replaces the layout blob of the detached window `window`.
    pub fn replace_layout(&mut self, window: WindowId, layout: String) {
        if let Some(window) = self.windows.get_mut(&window)
            && window.client.is_none()
        {
            window.layout = layout;
        }
    }

    /// Forgets `window` and returns its panes, for `CloseWindow`.
    pub fn close(&mut self, window: WindowId) -> Vec<ServerPaneId> {
        self.windows
            .remove(&window)
            .map(|window| window.panes)
            .unwrap_or_default()
    }

    /// How many windows are detached: the icon shows while there is one.
    pub fn detached_count(&self) -> usize {
        self.windows
            .values()
            .filter(|window| window.client.is_none())
            .count()
    }

    /// Forgets every detached window and returns their panes, for "Stop all" in the
    /// menu of the icon. The attached windows are left alone.
    pub fn close_detached(&mut self) -> Vec<ServerPaneId> {
        let detached: Vec<_> = self
            .windows
            .iter()
            .filter(|(_, window)| window.client.is_none())
            .map(|(id, _)| *id)
            .collect();
        detached
            .into_iter()
            .flat_map(|window| self.close(window))
            .collect()
    }

    /// The detached windows, most recently detached first.
    pub fn detached(&self) -> Vec<DetachedWindow> {
        let mut windows: Vec<_> = self
            .windows
            .iter()
            .filter(|(_, window)| window.client.is_none())
            .map(|(id, window)| DetachedWindow {
                id: *id,
                detached_at_ms: window.detached_at_ms,
                layout: window.layout.clone(),
                panes: window.panes.clone(),
            })
            .collect();
        // Most recent first; the newest id wins a tie (two windows detached in the same
        // millisecond).
        windows.sort_by(|a, b| {
            b.detached_at_ms
                .cmp(&a.detached_at_ms)
                .then(b.id.cmp(&a.id))
        });
        windows
    }
}

#[cfg(test)]
mod tests;
