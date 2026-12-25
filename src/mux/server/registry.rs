//! The server windows: which panes each one groups, its layout blob, and the client
//! attached to it. Pure bookkeeping, apart from the PTYs and the sockets, so that the
//! attach and detach rules are tested on their own.

use std::collections::BTreeMap;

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
mod tests {
    use super::*;

    const A: ClientId = ClientId(1);
    const B: ClientId = ClientId(2);

    fn pane(id: u64) -> ServerPaneId {
        ServerPaneId(id)
    }

    /// A window of `client` holding `panes`.
    fn window_with(registry: &mut Registry, client: ClientId, panes: &[u64]) -> WindowId {
        let window = registry.create(client, 0);
        for &id in panes {
            assert!(registry.add_pane(window, pane(id)));
        }
        window
    }

    #[test]
    fn created_windows_are_attached_to_their_client_with_new_ids() {
        let mut registry = Registry::new();
        let first = registry.create(A, 0);
        let second = registry.create(B, 0);
        assert_ne!(first, second);
        assert_eq!(registry.window_of(A), Some(first));
        assert_eq!(registry.window_of(B), Some(second));
        assert!(registry.detached().is_empty());
    }

    #[test]
    fn detaching_keeps_a_window_with_panes() {
        let mut registry = Registry::new();
        let window = window_with(&mut registry, A, &[1, 2]);
        registry.set_layout(A, "{\"tabs\":1}".into());
        registry.detach(A, 42);
        assert_eq!(registry.window_of(A), None);
        assert_eq!(
            registry.detached(),
            vec![DetachedWindow {
                id: window,
                detached_at_ms: 42,
                layout: "{\"tabs\":1}".into(),
                panes: vec![pane(1), pane(2)],
            }]
        );
    }

    #[test]
    fn a_window_keeps_its_uuid_when_detached_then_attached() {
        let mut registry = Registry::new();
        let window = window_with(&mut registry, A, &[1]);
        let other = window_with(&mut registry, B, &[2]);
        let uuid = registry.get(window).unwrap().uuid;
        assert_eq!(uuid.get_version_num(), 7);
        assert_ne!(uuid, registry.get(other).unwrap().uuid);
        registry.detach(A, 10);
        assert_eq!(registry.get(window).unwrap().uuid, uuid);
        assert_eq!(registry.attach(window, A, 20), Ok(()));
        assert_eq!(registry.get(window).unwrap().uuid, uuid);
    }

    #[test]
    fn detaching_drops_an_empty_window() {
        let mut registry = Registry::new();
        let window = registry.create(A, 0);
        registry.detach(A, 42);
        assert_eq!(registry.get(window), None);
        assert!(registry.detached().is_empty());
    }

    #[test]
    fn detaching_a_client_without_window_changes_nothing() {
        let mut registry = Registry::new();
        let window = window_with(&mut registry, A, &[1]);
        registry.detach(B, 42);
        assert_eq!(registry.window_of(A), Some(window));
    }

    #[test]
    fn detached_windows_come_most_recent_first() {
        let mut registry = Registry::new();
        let old = window_with(&mut registry, A, &[1]);
        registry.detach(A, 10);
        let new = window_with(&mut registry, A, &[2]);
        registry.detach(A, 20);
        let tie = window_with(&mut registry, A, &[3]);
        registry.detach(A, 20);
        let order: Vec<_> = registry.detached().iter().map(|window| window.id).collect();
        assert_eq!(order, vec![tie, new, old]);
    }

    #[test]
    fn a_detached_window_can_be_attached_by_one_client() {
        let mut registry = Registry::new();
        let window = window_with(&mut registry, A, &[1]);
        registry.detach(A, 10);
        assert_eq!(registry.attach(window, B, 20), Ok(()));
        assert_eq!(registry.window_of(B), Some(window));
        assert_eq!(registry.attach(window, A, 30), Err(AttachError::Taken));
        assert_eq!(registry.attach(window, B, 30), Ok(()));
        assert_eq!(
            registry.attach(WindowId(99), A, 30),
            Err(AttachError::Unknown)
        );
    }

    #[test]
    fn attaching_or_creating_detaches_the_previous_window() {
        let mut registry = Registry::new();
        let first = window_with(&mut registry, A, &[1]);
        registry.detach(A, 10);
        let second = window_with(&mut registry, A, &[2]);
        assert_eq!(registry.attach(first, A, 20), Ok(()));
        assert_eq!(registry.window_of(A), Some(first));
        assert_eq!(registry.get(second).unwrap().client, None);
        assert_eq!(registry.get(second).unwrap().detached_at_ms, 20);
        let third = registry.create(A, 30);
        assert_eq!(registry.window_of(A), Some(third));
        assert_eq!(registry.get(first).unwrap().client, None);
    }

    #[test]
    fn panes_are_found_with_their_window_and_client() {
        let mut registry = Registry::new();
        let window = window_with(&mut registry, A, &[1, 2]);
        assert_eq!(registry.window_of_pane(pane(2)), Some(window));
        assert_eq!(registry.client_of_pane(pane(2)), Some(A));
        assert_eq!(registry.window_of_pane(pane(3)), None);
        registry.detach(A, 10);
        assert_eq!(registry.client_of_pane(pane(2)), None);
        assert!(!registry.add_pane(WindowId(99), pane(3)));
    }

    #[test]
    fn removing_the_last_pane_drops_a_detached_window_only() {
        let mut registry = Registry::new();
        let attached = window_with(&mut registry, A, &[1]);
        registry.remove_pane(pane(1));
        assert_eq!(registry.get(attached).unwrap().panes, vec![]);
        let detached = window_with(&mut registry, B, &[2, 3]);
        registry.detach(B, 10);
        registry.remove_pane(pane(2));
        assert_eq!(registry.get(detached).unwrap().panes, vec![pane(3)]);
        registry.remove_pane(pane(3));
        assert_eq!(registry.get(detached), None);
    }

    #[test]
    fn closing_forgets_the_window_and_returns_its_panes() {
        let mut registry = Registry::new();
        let window = window_with(&mut registry, A, &[1, 2]);
        assert_eq!(registry.close(window), vec![pane(1), pane(2)]);
        assert_eq!(registry.window_of(A), None);
        assert_eq!(registry.close(window), vec![]);
    }

    #[test]
    fn a_layout_needs_an_attached_window() {
        let mut registry = Registry::new();
        assert!(!registry.set_layout(A, "x".into()));
        let window = registry.create(A, 0);
        assert!(registry.set_layout(A, "x".into()));
        assert_eq!(registry.get(window).unwrap().layout, "x");
    }

    #[test]
    fn the_detached_windows_are_counted() {
        let mut registry = Registry::new();
        assert_eq!(registry.detached_count(), 0);
        window_with(&mut registry, A, &[1]);
        window_with(&mut registry, B, &[2]);
        assert_eq!(registry.detached_count(), 0);
        registry.detach(A, 1);
        assert_eq!(registry.detached_count(), 1);
        registry.detach(B, 2);
        assert_eq!(registry.detached_count(), 2);
    }

    #[test]
    fn stopping_all_closes_the_detached_windows_only() {
        let mut registry = Registry::new();
        let kept = window_with(&mut registry, A, &[1]);
        window_with(&mut registry, B, &[2, 3]);
        registry.detach(B, 1);
        let other = window_with(&mut registry, ClientId(3), &[4]);
        registry.detach(ClientId(3), 2);
        assert_eq!(registry.detached_count(), 2);

        let mut panes = registry.close_detached();
        panes.sort();
        assert_eq!(panes, vec![pane(2), pane(3), pane(4)]);
        assert_eq!(registry.detached_count(), 0);
        assert!(registry.get(other).is_none());
        assert_eq!(registry.window_of(A), Some(kept));
        assert_eq!(registry.get(kept).unwrap().panes, vec![pane(1)]);
        assert!(registry.close_detached().is_empty());
    }
}
