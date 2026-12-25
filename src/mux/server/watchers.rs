//! The events told to `graphene ctl watch`.
//!
//! The windows tell what happens in them ([`ClientMessage::Event`]), only while someone
//! watches ([`ServerMessage::Watching`]). The server tells what it sees itself: the
//! windows that open, detach and close, found by comparing them at the end of each turn
//! of the loop, the programs that end, and what closes in a detached window.
//!
//! [`ClientMessage::Event`]: crate::mux::protocol::ClientMessage::Event

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use uuid::Uuid;

use super::Server;
use super::registry::ClientId;
use crate::mux::control::events::{Change, Event, EventKind, Shape, changes};
use crate::mux::control::{ControlError, Reply};
use crate::mux::protocol::{ServerMessage, WindowId};

/// Events queued for a command that does not read them, beyond which it is given up.
const BACKLOG: usize = 1024 * 1024;
/// How long the events may go on after `window.remote_control` was turned off.
const SETTING_FRESHNESS: Duration = Duration::from_secs(1);

/// What a `graphene ctl watch` asked.
pub(super) struct Watch {
    request: u64,
    /// The types of the events to tell, all of them when empty.
    kinds: Vec<EventKind>,
}

impl Watch {
    fn wants(&self, kind: EventKind) -> bool {
        self.kinds.is_empty() || self.kinds.contains(&kind)
    }
}

/// The windows by id, with the id shown to the user and the client attached.
type Windows = BTreeMap<WindowId, (Uuid, Option<ClientId>)>;

/// What the events are drawn from.
#[derive(Default)]
pub(super) struct Watched {
    /// The windows at the end of the last turn, `None` while nobody watches.
    windows: Option<Windows>,
    /// When `window.remote_control` was last read.
    checked: Option<Instant>,
}

/// What happened to the windows between two turns.
fn window_events(before: &Windows, after: &Windows) -> Vec<Event> {
    let mut events = Vec::new();
    for (id, (window, client)) in before {
        let change = match after.get(id) {
            None => Change::WindowClosed,
            Some((_, now)) if client.is_some() && now != client => Change::WindowDetached,
            Some(_) => continue,
        };
        events.push(Event {
            change,
            window: *window,
        });
    }
    events.extend(opened(before, after).map(|(window, _)| Event {
        change: Change::WindowOpened,
        window,
    }));
    events
}

/// The windows of `after` that a client created or attached since `before`.
fn opened<'a>(
    before: &'a Windows,
    after: &'a Windows,
) -> impl Iterator<Item = (Uuid, ClientId)> + 'a {
    after.iter().filter_map(|(id, (window, client))| {
        let client = (*client)?;
        let same = before
            .get(id)
            .is_some_and(|(_, before)| *before == Some(client));
        (!same).then_some((*window, client))
    })
}

impl Server {
    /// Has the `graphene ctl` of `id` told the events of these `kinds` from now on.
    pub(super) fn watch(&mut self, id: ClientId, request: u64, kinds: Vec<EventKind>) {
        // Its setting was just read.
        self.watched.checked = Some(Instant::now());
        self.reply(id, request, Ok(Reply::Done));
        if let Some(client) = self.clients.get_mut(&id) {
            client.watch = Some(Watch { request, kinds });
        }
    }

    pub(super) fn is_watched(&self) -> bool {
        self.clients.values().any(|client| client.watch.is_some())
    }

    /// Takes `event`, which the window of `id` tells about itself.
    pub(super) fn window_event(&mut self, id: ClientId, event: Event) {
        let window = self
            .registry
            .window_of(id)
            .and_then(|window| self.registry.get(window))
            .map(|window| window.uuid);
        match window {
            Some(window) if event.change.is_of_window() => self.tell(event.change, window),
            _ => log::debug!("ignored an event: {:?}", event.change),
        }
    }

    /// Tells what happened in `window` to those who watch it. One that does not read them
    /// is given up rather than missing some without knowing.
    pub(super) fn tell(&mut self, change: Change, window: Uuid) {
        let Some(kind) = change.kind() else {
            return;
        };
        if !self.is_watched() {
            return;
        }
        let now = Instant::now();
        if self
            .watched
            .checked
            .is_none_or(|checked| now.duration_since(checked) >= SETTING_FRESHNESS)
        {
            self.watched.checked = Some(now);
            if !crate::config::load().0.window.remote_control {
                for client in self.clients.values_mut() {
                    if let Some(watch) = client.watch.take() {
                        client.send(&ServerMessage::ControlReply {
                            request: watch.request,
                            result: Err(ControlError::Disabled),
                        });
                    }
                }
                return;
            }
        }
        let message = ServerMessage::ControlEvent(Event { change, window });
        for client in self.clients.values_mut() {
            let Some(watch) = client.watch.as_ref().filter(|watch| watch.wants(kind)) else {
                continue;
            };
            if client.out.len() <= BACKLOG {
                client.send(&message);
                continue;
            }
            log::warn!("gave up on a command that does not read the events it watches");
            let request = watch.request;
            client.watch = None;
            client.send(&ServerMessage::ControlReply {
                request,
                result: Err(ControlError::EventsLost),
            });
        }
    }

    /// Does `change` to the window `window`, and tells which of its panes and tabs it
    /// closed when it is detached: nobody else would. A window left without panes is told
    /// closed with the others.
    pub(super) fn change_window(&mut self, window: WindowId, change: impl FnOnce(&mut Self)) {
        let detached = self
            .registry
            .get(window)
            .is_some_and(|window| window.client.is_none());
        if !detached || !self.is_watched() {
            return change(self);
        }
        let before = self.describe_detached(window);
        change(self);
        let after = self.describe_detached(window);
        if let (Some(before), Some(after)) = (before, after) {
            let shape = |tabs| Shape::detached(tabs);
            for change in changes(&shape(&before.tabs), &shape(&after.tabs)) {
                self.tell(change, after.id);
            }
        }
    }

    /// Tells what happened to the windows during this turn of the loop, and tells the
    /// windows whether someone watches them. Called once the clients gone are dropped.
    pub(super) fn settle_events(&mut self) {
        let before = self.watched.windows.take();
        if !self.is_watched() {
            if before.is_some() {
                self.tell_watching(false);
            }
            return;
        }
        let after: Windows = self
            .registry
            .windows()
            .iter()
            .map(|(id, window)| (*id, (window.uuid, window.client)))
            .collect();
        match before {
            None => self.tell_watching(true),
            Some(before) => {
                for (_, client) in opened(&before, &after) {
                    if self.is_controllable(client) {
                        let message = ServerMessage::Watching {
                            on: true,
                            opened: true,
                        };
                        self.send(client, &message);
                    }
                }
                for event in window_events(&before, &after) {
                    self.tell(event.change, event.window);
                }
            }
        }
        self.watched.windows = Some(after);
    }

    /// Tells every window whether someone watches, those too old to know apart.
    fn tell_watching(&mut self, on: bool) {
        let clients: Vec<_> = self
            .registry
            .windows()
            .values()
            .filter_map(|window| window.client)
            .filter(|client| self.is_controllable(*client))
            .collect();
        for client in clients {
            self.send(client, &ServerMessage::Watching { on, opened: false });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn windows(windows: &[(u64, Option<u64>)]) -> Windows {
        windows
            .iter()
            .map(|&(id, client)| {
                (
                    WindowId(id),
                    (Uuid::from_u128(id.into()), client.map(ClientId)),
                )
            })
            .collect()
    }

    fn told(before: &[(u64, Option<u64>)], after: &[(u64, Option<u64>)]) -> Vec<(u128, Change)> {
        window_events(&windows(before), &windows(after))
            .into_iter()
            .map(|event| (event.window.as_u128(), event.change))
            .collect()
    }

    #[test]
    fn a_window_opens_detaches_and_closes_once() {
        let open = [(1, Some(1))];
        let detached = [(1, None)];
        assert_eq!(told(&[], &open), [(1, Change::WindowOpened)]);
        assert_eq!(told(&open, &open), []);
        assert_eq!(told(&open, &detached), [(1, Change::WindowDetached)]);
        assert_eq!(told(&detached, &detached), []);
        assert_eq!(told(&detached, &open), [(1, Change::WindowOpened)]);
        assert_eq!(told(&open, &[]), [(1, Change::WindowClosed)]);
        assert_eq!(told(&detached, &[]), [(1, Change::WindowClosed)]);
    }

    #[test]
    fn a_window_taken_back_during_the_turn_is_told_detached_then_opened() {
        assert_eq!(
            told(&[(1, Some(1))], &[(1, Some(2))]),
            [(1, Change::WindowDetached), (1, Change::WindowOpened)]
        );
    }

    #[test]
    fn a_watch_wants_the_types_it_asked_or_all_of_them() {
        let watch = |kinds| Watch { request: 1, kinds };
        assert!(watch(vec![]).wants(EventKind::TabOpened));
        assert!(watch(vec![EventKind::TabOpened]).wants(EventKind::TabOpened));
        assert!(!watch(vec![EventKind::TabOpened]).wants(EventKind::TabClosed));
    }
}
