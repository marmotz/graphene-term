//! tmux control mode (`tmux -CC`): the protocol tmux writes instead of drawing its
//! screen, and the commands sent back. Checked against the sources of tmux 3.2a and 3.6.
//!
//! The pane `tmux -CC` runs in is the control pane. Its reader thread owns the
//! [`Gateway`], which reads the protocol; the UI thread sends the commands through the
//! [`GatewayHandle`] both share.
//!
//! The reader reads the protocol once it released the terminal of the control pane (see
//! [`OutputReader::dispatch_tmux`](super::pty::OutputReader::dispatch_tmux)), and never
//! waits for a command being written. Never call the handle with a terminal locked: the
//! locks are taken in the order routes, sink of the pane, then its terminal.

pub mod command;
pub(crate) mod detect;
pub mod layout;
pub mod pane;
pub(crate) mod protocol;
pub mod session;

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use uuid::Uuid;

use command::CapturePart;
pub use protocol::Notification;
use protocol::{Message, Parser, Reply};

/// How long the closing of control panes waits for tmux to leave them. Past it, tmux is not
/// told: it notices that its terminal is gone, and keeps the session all the same.
const LEAVE_TIMEOUT: Duration = Duration::from_millis(500);

/// What tells the UI thread about the control mode of a pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TmuxEvent {
    /// The control mode starts: tmux takes commands.
    Started,
    /// Something happened in tmux. Never the output of a pane.
    Notification(Notification),
    /// The answer to a command, its lines or those of its error.
    Reply {
        request: Request,
        result: Result<Vec<String>, Vec<String>>,
    },
    /// The control mode is over, with the reason if tmux gave one.
    Exited(Option<String>),
    /// `tmux -CC` was started in this pane, which is itself one of tmux.
    Nested,
}

/// What the reply to a command is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// The version of tmux.
    Version,
    /// What the card of the control pane shows.
    Summary,
    /// The windows of the session.
    Windows,
    /// A part of what a pane shows, for its [`PaneSink`].
    Capture { pane: u32, part: CapturePart },
    /// The window just opened, read by [`command::window_id`].
    NewWindow,
    /// Only an error matters, and is logged.
    Done,
    /// The session is left: no command follows, unless this one fails.
    Detach,
}

/// One tmux pane, as the reader thread of the control pane drives it.
pub trait PaneSink: Send {
    fn output(&mut self, bytes: &[u8]);

    /// The lines of a part of its capture, `None` when tmux refused it. The parts come in
    /// the order of [`command::capture`], and the output that follows the last one is to be
    /// added to it.
    fn captured(&mut self, part: CapturePart, lines: Option<Vec<Vec<u8>>>);

    /// tmux gave the pane this size: the output that follows is written for it.
    fn resized(&mut self, columns: usize, lines: usize);

    /// When its synchronized update in progress, if any, times out.
    fn sync_deadline(&self) -> Option<Instant>;

    /// Ends the synchronized update that timed out at `now`, if any.
    fn end_sync(&mut self, now: Instant);
}

pub type Sink = Arc<Mutex<dyn PaneSink>>;

/// Writes to the program of the control pane.
type Writer = Box<dyn Fn(Vec<u8>) + Send + Sync>;

#[derive(Default)]
struct State {
    /// The user forced the exit: the reader has yet to leave the control mode.
    forced: bool,
    /// A `detach-client` was sent.
    leaving: bool,
    /// What the replies to come are for, in the order the commands were written.
    pending: VecDeque<Request>,
    /// What the reply to [`GatewayHandle::greet`] starts with, until it comes. The ones before
    /// answer commands of a window that is gone, which had the pane before this one.
    marker: Option<String>,
}

#[derive(Default)]
struct Shared {
    /// The pane is in control mode. Written with `state` locked.
    active: AtomicBool,
    state: Mutex<State>,
    /// Told when the control mode is over, with `state`.
    left: Condvar,
    /// Held from queueing a request to writing its command, so that both orders are the
    /// same. Taken before `state`, and never by the reader thread, which must not wait
    /// for a write.
    turn: Mutex<()>,
    writer: OnceLock<Writer>,
    /// Where the output of each tmux pane goes. The one of a pane that is not here is
    /// dropped: its screen is captured once it is registered.
    routes: Mutex<HashMap<u32, Sink>>,
}

/// The control mode of a pane, as the UI thread and the reader thread share it. Every
/// terminal has one, inactive until `tmux -CC` runs in it.
#[derive(Clone, Default)]
pub struct GatewayHandle {
    shared: Arc<Shared>,
}

impl GatewayHandle {
    /// Gives the way to write to the program of the pane, once it is started.
    pub fn connect(&self, writer: impl Fn(Vec<u8>) + Send + Sync + 'static) {
        if self.shared.writer.set(Box::new(writer)).is_err() {
            log::warn!("the tmux gateway of a pane is connected twice");
        }
    }

    /// Whether the pane is in control mode: what is written to its program is read as
    /// tmux commands.
    pub fn active(&self) -> bool {
        self.shared.active.load(Ordering::Acquire)
    }

    /// Sends the first command, which asks for the version of tmux: the replies read before
    /// its own, those of a window that had the pane before this one, are not for this one.
    pub fn greet(&self) -> bool {
        let marker = lock(&self.shared.state).marker.clone().unwrap_or_default();
        self.send(&command::version(&marker), Request::Version)
    }

    /// Asks tmux to detach, once: nothing is sent when it was already asked, nor when the
    /// control mode is off.
    fn detach(&self) {
        self.send(command::DETACH, Request::Detach);
    }

    /// Waits for the control mode to end, until `deadline`. Whether it did.
    fn wait_left(&self, deadline: Instant) -> bool {
        let mut state = lock(&self.shared.state);
        while self.active() {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            state = self
                .shared
                .left
                .wait_timeout(state, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        true
    }

    /// Sends `command`, a single one: tmux replies to each command of a line apart.
    /// `false` when it is not sent, the control mode being over or about to be.
    pub fn send(&self, command: &str, request: Request) -> bool {
        self.send_all(&[(command, request)])
    }

    /// Sends `commands` in one write, for tmux to run them in a row. All of them or none.
    pub fn send_all<C: AsRef<str>>(&self, commands: &[(C, Request)]) -> bool {
        let mut lines = String::new();
        for (command, _) in commands {
            let command = command.as_ref();
            // An empty line detaches the client.
            if command.is_empty() || command.contains('\n') {
                log::warn!("not a tmux command: {command:?}");
                return false;
            }
            lines.push_str(command);
            lines.push('\n');
        }
        if lines.is_empty() {
            return true;
        }
        let Some(writer) = self.shared.writer.get() else {
            log::warn!("no program to send a tmux command to");
            return false;
        };
        let _turn = lock(&self.shared.turn);
        {
            let mut state = lock(&self.shared.state);
            if !self.active() || state.leaving {
                return false;
            }
            for (_, request) in commands {
                state.leaving |= *request == Request::Detach;
                state.pending.push_back(*request);
            }
        }
        writer(lines.into_bytes());
        true
    }

    /// Leaves the control mode without telling tmux, which may no longer answer: what it
    /// writes next goes to the terminal, as is. `false` when the mode is already over.
    pub fn force_exit(&self) -> bool {
        let mut state = lock(&self.shared.state);
        if !self.active() {
            return false;
        }
        self.close(&mut state);
        state.forced = true;
        true
    }

    /// Whether the exit was forced since the last call.
    pub(super) fn take_forced(&self) -> bool {
        std::mem::take(&mut lock(&self.shared.state).forced)
    }

    /// Sends the output of the tmux pane `pane` to `sink` from now on. What came before is
    /// lost: the pane is to be captured.
    pub fn register(&self, pane: u32, sink: Sink) {
        lock(&self.shared.routes).insert(pane, sink);
    }

    /// Drops `sink`, the one of the tmux pane `pane`, unless another one replaced it.
    pub fn unregister(&self, pane: u32, sink: &Sink) {
        let mut routes = lock(&self.shared.routes);
        if routes
            .get(&pane)
            .is_some_and(|current| Arc::ptr_eq(current, sink))
        {
            routes.remove(&pane);
        }
    }

    /// The sink of a pane, to lock once the routes are released.
    fn sink(&self, pane: u32) -> Option<Sink> {
        lock(&self.shared.routes).get(&pane).cloned()
    }

    fn sinks(&self) -> Vec<Sink> {
        lock(&self.shared.routes).values().cloned().collect()
    }

    /// The earliest timeout of a synchronized update in the panes of tmux.
    pub(super) fn sync_deadline(&self) -> Option<Instant> {
        self.sinks()
            .iter()
            .filter_map(|sink| lock(sink).sync_deadline())
            .min()
    }

    /// Ends the synchronized updates that timed out at `now`.
    pub(super) fn end_syncs(&self, now: Instant) {
        for sink in self.sinks() {
            lock(&sink).end_sync(now);
        }
    }

    fn open(&self) {
        let mut state = lock(&self.shared.state);
        *state = State {
            marker: Some(Uuid::now_v7().simple().to_string()),
            ..State::default()
        };
        lock(&self.shared.routes).clear();
        self.shared.active.store(true, Ordering::Release);
    }

    fn close(&self, state: &mut State) {
        self.shared.active.store(false, Ordering::Release);
        state.pending.clear();
        lock(&self.shared.routes).clear();
        self.shared.left.notify_all();
    }

    /// What the reply just read is for, `None` when no command of this window waits for one.
    /// Takes the marker out of the one to [`GatewayHandle::greet`].
    fn replied(&self, result: &mut Result<Vec<Vec<u8>>, Vec<Vec<u8>>>) -> Option<Request> {
        let mut state = lock(&self.shared.state);
        if let Some(marker) = &state.marker {
            let line = result.as_mut().ok()?.first_mut()?;
            *line = line.strip_prefix(marker.as_bytes())?.trim_ascii().to_vec();
            state.marker = None;
        }
        let request = state.pending.pop_front();
        if request == Some(Request::Detach) && result.is_err() {
            state.leaving = false;
        }
        request
    }
}

/// Detaches the control panes of `gateways` before they are closed, and waits for tmux to
/// leave them, [`LEAVE_TIMEOUT`] at most: closing a pane kills its program, which may not
/// have read the command yet. No program of tmux ends.
pub fn leave<'a>(gateways: impl IntoIterator<Item = &'a GatewayHandle>) {
    leave_within(gateways, LEAVE_TIMEOUT);
}

/// [`leave`], waiting `timeout` at most.
fn leave_within<'a>(gateways: impl IntoIterator<Item = &'a GatewayHandle>, timeout: Duration) {
    let gateways: Vec<_> = gateways.into_iter().filter(|g| g.active()).collect();
    for gateway in &gateways {
        gateway.detach();
    }
    let deadline = Instant::now() + timeout;
    for gateway in gateways {
        if !gateway.wait_left(deadline) {
            log::warn!("tmux did not leave its control pane in time");
        }
    }
}

pub(super) fn lock<T: ?Sized>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Tells the UI thread about the control mode of a pane.
type EventSink = Box<dyn Fn(TmuxEvent) + Send>;

/// Reads the protocol of a control pane, on its reader thread.
pub struct Gateway {
    handle: GatewayHandle,
    events: EventSink,
    parser: Parser,
    /// The reason of the `%exit` line read, if it gave one.
    reason: Option<String>,
}

impl Gateway {
    pub fn new(handle: GatewayHandle, events: impl Fn(TmuxEvent) + Send + 'static) -> Self {
        Self {
            handle,
            events: Box::new(events),
            parser: Parser::default(),
            reason: None,
        }
    }

    pub(super) fn handle(&self) -> &GatewayHandle {
        &self.handle
    }

    /// The protocol starts. While the output of the pane is replayed, it is only read to
    /// know where its lines and replies end: [`Gateway::start`] comes after.
    pub(super) fn enter(&mut self, replaying: bool) {
        self.parser = Parser::default();
        self.reason = None;
        if !replaying {
            self.start();
        }
    }

    /// Opens the control mode: commands are taken from now on.
    pub(super) fn start(&self) {
        self.handle.open();
        (self.events)(TmuxEvent::Started);
    }

    /// Bytes at the end of the protocol read so far that make no whole message yet.
    pub(super) fn unfinished(&self) -> usize {
        self.parser.unfinished()
    }

    /// Reads `bytes` of the protocol.
    pub(super) fn feed(&mut self, bytes: &[u8]) {
        for message in self.parser.feed(bytes) {
            // Always false while the output is replayed: what it says is no longer true.
            // Read again for each message, the user may force the exit meanwhile.
            if !self.handle.active() {
                continue;
            }
            match message {
                Message::Reply(reply) => self.reply(reply),
                Message::Notification(notification) => self.notification(notification),
            }
        }
    }

    /// The protocol is over.
    pub(super) fn exit(&mut self) {
        let reason = self.reason.take();
        {
            let mut state = lock(&self.handle.shared.state);
            if !self.handle.active() {
                return;
            }
            self.handle.close(&mut state);
        }
        (self.events)(TmuxEvent::Exited(reason));
    }

    fn reply(&self, mut reply: Reply) {
        if !reply.requested {
            return;
        }
        let Some(request) = self.handle.replied(&mut reply.result) else {
            log::debug!("tmux replied to a command that is not waited for");
            return;
        };
        if let Request::Capture { pane, part } = request {
            let lines = reply
                .result
                // The pane may have closed meanwhile.
                .inspect_err(|error| {
                    log::debug!("%{pane} not captured: {}", texts(error.clone()).join(" "));
                })
                .ok();
            if let Some(sink) = self.handle.sink(pane) {
                lock(&sink).captured(part, lines);
            }
            return;
        }
        let result = reply.result.map(texts).map_err(texts);
        if let Err(error) = &result {
            log::warn!("tmux refused a command ({request:?}): {}", error.join(" "));
        }
        if request != Request::Done {
            (self.events)(TmuxEvent::Reply { request, result });
        }
    }

    fn notification(&mut self, notification: Notification) {
        match notification {
            Notification::Output { pane, data }
            | Notification::ExtendedOutput { pane, data, .. } => {
                if let Some(sink) = self.handle.sink(pane) {
                    lock(&sink).output(&data);
                }
            }
            Notification::Exit(reason) => self.reason = reason,
            Notification::Unknown(line) => log::debug!("tmux notification not used: {line}"),
            notification => {
                if let Notification::LayoutChange { visible, .. } = &notification {
                    self.resize(visible);
                }
                (self.events)(TmuxEvent::Notification(notification));
            }
        }
    }

    /// Tells the panes their size in the layout `visible`, before the output written for it.
    /// The UI thread, which reads the layout too, says when it cannot.
    fn resize(&self, visible: &str) {
        let Ok(root) = layout::parse(visible) else {
            return;
        };
        for (pane, cell) in root.panes() {
            if let Some(sink) = self.handle.sink(pane) {
                lock(&sink).resized(cell.width as usize, cell.height as usize);
            }
        }
    }
}

fn texts(lines: Vec<Vec<u8>>) -> Vec<String> {
    lines
        .iter()
        .map(|line| String::from_utf8_lossy(line).into_owned())
        .collect()
}

#[cfg(test)]
mod tests;
