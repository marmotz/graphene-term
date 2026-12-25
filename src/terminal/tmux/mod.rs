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

mod command;
pub(super) mod detect;
mod layout;
mod protocol;
pub mod session;

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

pub use protocol::Notification;
use protocol::{Message, Parser, Reply};

/// Most output kept for a tmux pane the UI thread has not registered yet.
const MAX_WAITING: usize = 0x10_0000;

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
}

/// What the reply to a command is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// The version of tmux.
    Version,
    /// What the card of the control pane shows.
    Summary,
    /// The session is left: no command follows, unless this one fails.
    Detach,
}

/// Takes the output of one tmux pane, on the reader thread of the control pane.
pub trait PaneSink: Send {
    fn output(&mut self, bytes: &[u8]);
}

/// Where the output of a tmux pane goes.
enum Route {
    /// Kept until the pane is registered.
    Waiting {
        bytes: Vec<u8>,
        /// It went over [`MAX_WAITING`]: all of it was dropped, and so is what follows.
        lost: bool,
    },
    Pane(Arc<Mutex<dyn PaneSink>>),
}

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
}

#[derive(Default)]
struct Shared {
    /// The pane is in control mode. Written with `state` locked.
    active: AtomicBool,
    state: Mutex<State>,
    /// Held from queueing a request to writing its command, so that both orders are the
    /// same. Taken before `state`, and never by the reader thread, which must not wait
    /// for a write.
    turn: Mutex<()>,
    writer: OnceLock<Writer>,
    routes: Mutex<HashMap<u32, Route>>,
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

    /// Sends `command`, a single one: tmux replies to each command of a line apart.
    /// `false` when it is not sent, the control mode being over or about to be.
    pub fn send(&self, command: &str, request: Request) -> bool {
        // An empty line detaches the client.
        if command.is_empty() || command.contains('\n') {
            log::warn!("not a tmux command: {command:?}");
            return false;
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
            state.leaving = request == Request::Detach;
            state.pending.push_back(request);
        }
        writer(format!("{command}\n").into_bytes());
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

    /// Sends the output of the tmux pane `pane` to `sink`, what came before included.
    /// `false` when some of it was lost: the screen of the pane is to be captured.
    pub fn register(&self, pane: u32, sink: Arc<Mutex<dyn PaneSink>>) -> bool {
        // Held while the sink takes what waited: the reader cannot send it more before.
        let mut routes = lock(&self.shared.routes);
        let mut whole = true;
        if let Some(Route::Waiting { bytes, lost }) = routes.get(&pane) {
            whole = !lost;
            if !bytes.is_empty() {
                lock(&sink).output(bytes);
            }
        }
        routes.insert(pane, Route::Pane(sink));
        whole
    }

    /// Drops the sink of the tmux pane `pane`, which was closed.
    pub fn unregister(&self, pane: u32) {
        lock(&self.shared.routes).remove(&pane);
    }

    fn output(&self, pane: u32, bytes: &[u8]) {
        let sink = {
            let mut routes = lock(&self.shared.routes);
            let route = routes.entry(pane).or_insert_with(|| Route::Waiting {
                bytes: Vec::new(),
                lost: false,
            });
            match route {
                Route::Pane(sink) => sink.clone(),
                Route::Waiting { lost: true, .. } => return,
                Route::Waiting {
                    bytes: waiting,
                    lost,
                } => {
                    if waiting.len() + bytes.len() > MAX_WAITING {
                        *waiting = Vec::new();
                        *lost = true;
                    } else {
                        waiting.extend_from_slice(bytes);
                    }
                    return;
                }
            }
        };
        lock(&sink).output(bytes);
    }

    fn open(&self) {
        let mut state = lock(&self.shared.state);
        *state = State::default();
        lock(&self.shared.routes).clear();
        self.shared.active.store(true, Ordering::Release);
    }

    fn close(&self, state: &mut State) {
        self.shared.active.store(false, Ordering::Release);
        state.pending.clear();
        lock(&self.shared.routes).clear();
    }

    /// What the reply just read is for, `None` when no command waits for one. `failed`
    /// says that it is an error.
    fn replied(&self, failed: bool) -> Option<Request> {
        let mut state = lock(&self.shared.state);
        let request = state.pending.pop_front();
        if request == Some(Request::Detach) && failed {
            state.leaving = false;
        }
        request
    }
}

fn lock<T: ?Sized>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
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

    fn reply(&self, reply: Reply) {
        if !reply.requested {
            return;
        }
        let Some(request) = self.handle.replied(reply.result.is_err()) else {
            log::debug!("tmux replied to a command that is not waited for");
            return;
        };
        let result = reply.result.map(texts).map_err(texts);
        if let Err(error) = &result {
            log::warn!("tmux refused a command ({request:?}): {}", error.join(" "));
        }
        (self.events)(TmuxEvent::Reply { request, result });
    }

    fn notification(&mut self, notification: Notification) {
        match notification {
            Notification::Output { pane, data }
            | Notification::ExtendedOutput { pane, data, .. } => self.handle.output(pane, &data),
            Notification::Exit(reason) => self.reason = reason,
            Notification::Unknown(line) => log::debug!("tmux notification not used: {line}"),
            notification => (self.events)(TmuxEvent::Notification(notification)),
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
mod tests {
    use super::*;
    use std::sync::mpsc::{Receiver, channel};

    #[derive(Default)]
    struct Recorder(Vec<u8>);

    impl PaneSink for Recorder {
        fn output(&mut self, bytes: &[u8]) {
            self.0.extend_from_slice(bytes);
        }
    }

    struct Fixture {
        gateway: Gateway,
        handle: GatewayHandle,
        events: Receiver<TmuxEvent>,
        written: Arc<Mutex<Vec<u8>>>,
    }

    impl Fixture {
        /// A gateway in control mode, its `Started` read.
        fn new() -> Self {
            let handle = GatewayHandle::default();
            let written = Arc::new(Mutex::new(Vec::new()));
            let writes = written.clone();
            handle.connect(move |bytes| lock(&writes).extend(bytes));
            let (sender, events) = channel();
            let gateway = Gateway::new(handle.clone(), move |event| sender.send(event).unwrap());
            let mut fixture = Self {
                gateway,
                handle,
                events,
                written,
            };
            fixture.gateway.enter(false);
            assert_eq!(fixture.events(), [TmuxEvent::Started]);
            fixture
        }

        fn events(&self) -> Vec<TmuxEvent> {
            self.events.try_iter().collect()
        }

        fn written(&self) -> String {
            String::from_utf8(std::mem::take(&mut *lock(&self.written))).unwrap()
        }

        fn recorder(&self, pane: u32) -> (Arc<Mutex<Recorder>>, bool) {
            let recorder = Arc::new(Mutex::new(Recorder::default()));
            let whole = self.handle.register(pane, recorder.clone());
            (recorder, whole)
        }
    }

    fn reply(request: Request, lines: &[&str]) -> TmuxEvent {
        TmuxEvent::Reply {
            request,
            result: Ok(lines.iter().map(|&line| line.to_owned()).collect()),
        }
    }

    #[test]
    fn a_recorded_session_gives_its_replies_in_order_then_its_exit() {
        let mut f = Fixture::new();
        assert!(f.handle.send("display-message -p a", Request::Version));
        assert!(f.handle.send("display-message -p b", Request::Summary));
        assert_eq!(f.written(), "display-message -p a\ndisplay-message -p b\n");
        // The first block is the one of the command tmux was started with.
        f.gateway
            .feed(b"%begin 1 1 0\r\n%end 1 1 0\r\n%window-add @1\r\n%sessions-changed\r\n%be");
        f.gateway
            .feed(b"gin 2 2 1\r\n3.4\r\n%end 2 2 1\r\n%begin 3 3 1\r\nx y\r\n%end 3 3 1\r\n");
        assert_eq!(
            f.events(),
            [
                TmuxEvent::Notification(Notification::WindowAdd(1)),
                reply(Request::Version, &["3.4"]),
                reply(Request::Summary, &["x y"]),
            ]
        );
        f.gateway.feed(b"%exit server exited\r\n");
        assert!(f.events().is_empty() && f.handle.active());
        f.gateway.exit();
        assert_eq!(
            f.events(),
            [TmuxEvent::Exited(Some("server exited".into()))]
        );
        assert!(!f.handle.active());
        assert!(!f.handle.send("display-message", Request::Summary));
        assert_eq!(f.written(), "");
    }

    #[test]
    fn a_reply_nobody_waits_for_is_ignored() {
        let mut f = Fixture::new();
        f.gateway.feed(b"%begin 1 1 1\nold\n%end 1 1 1\n");
        assert!(f.events().is_empty());
        f.handle.send("display-message", Request::Version);
        f.gateway.feed(b"%begin 2 2 1\n3.5\n%end 2 2 1\n");
        assert_eq!(f.events(), [reply(Request::Version, &["3.5"])]);
    }

    #[test]
    fn nothing_is_sent_after_a_detach_unless_it_failed() {
        let mut f = Fixture::new();
        assert!(f.handle.send("detach-client", Request::Detach));
        assert!(!f.handle.send("display-message", Request::Summary));
        assert_eq!(f.written(), "detach-client\n");
        f.gateway.feed(b"%begin 1 1 1\nno client\n%error 1 1 1\n");
        assert_eq!(
            f.events(),
            [TmuxEvent::Reply {
                request: Request::Detach,
                result: Err(vec!["no client".into()]),
            }]
        );
        assert!(f.handle.send("display-message", Request::Summary));
    }

    #[test]
    fn a_line_that_is_not_one_command_is_refused() {
        let f = Fixture::new();
        assert!(!f.handle.send("", Request::Summary));
        assert!(!f.handle.send("a\nb", Request::Summary));
        assert_eq!(f.written(), "");
    }

    #[test]
    fn the_output_of_a_pane_waits_for_it_to_be_registered() {
        let mut f = Fixture::new();
        f.gateway
            .feed(b"%output %1 a\\033[1m\n%output %2 z\n%extended-output %1 0 : b\n");
        assert!(f.events().is_empty());
        let (pane, whole) = f.recorder(1);
        assert!(whole);
        assert_eq!(lock(&pane).0, b"a\x1b[1mb");
        f.gateway.feed(b"%output %1 c\n%output %2 y\n");
        assert_eq!(lock(&pane).0, b"a\x1b[1mbc");
        f.handle.unregister(1);
        f.gateway.feed(b"%output %1 d\n");
        assert_eq!(lock(&pane).0, b"a\x1b[1mbc");
    }

    #[test]
    fn too_much_waiting_output_is_dropped_whole() {
        let mut f = Fixture::new();
        let line = [b"%output %1 ", &[b'x'; 0x8_0000][..], b"\n"].concat();
        for _ in 0..3 {
            f.gateway.feed(&line);
        }
        f.gateway.feed(b"%output %1 end\n");
        let (pane, whole) = f.recorder(1);
        assert!(!whole);
        assert!(lock(&pane).0.is_empty());
        f.gateway.feed(b"%output %1 new\n");
        assert_eq!(lock(&pane).0, b"new");
    }

    #[test]
    fn a_forced_exit_says_nothing_to_tmux_and_silences_the_protocol() {
        let mut f = Fixture::new();
        f.handle.send("display-message", Request::Version);
        f.written();
        assert!(f.handle.force_exit());
        assert!(!f.handle.force_exit());
        assert!(!f.handle.active());
        f.gateway
            .feed(b"%begin 1 1 1\n3.5\n%end 1 1 1\n%window-add @1\n");
        f.gateway.exit();
        assert!(f.events().is_empty());
        assert_eq!(f.written(), "");
        assert!(f.handle.take_forced());
        assert!(!f.handle.take_forced());
        // A later session starts afresh.
        f.gateway.enter(false);
        assert_eq!(f.events(), [TmuxEvent::Started]);
        assert!(f.handle.active());
    }

    #[test]
    fn concurrent_senders_queue_and_write_in_the_same_order() {
        let mut f = Fixture::new();
        std::thread::scope(|scope| {
            for (command, request) in [("v", Request::Version), ("s", Request::Summary)] {
                let handle = f.handle.clone();
                scope.spawn(move || {
                    for _ in 0..200 {
                        assert!(handle.send(command, request));
                    }
                });
            }
        });
        let written = f.written();
        for (index, _) in written.lines().enumerate() {
            f.gateway
                .feed(format!("%begin 1 {index} 1\n%end 1 {index} 1\n").as_bytes());
        }
        let expected: Vec<_> = written
            .lines()
            .map(|command| match command {
                "v" => reply(Request::Version, &[]),
                _ => reply(Request::Summary, &[]),
            })
            .collect();
        assert_eq!(expected.len(), 400);
        assert_eq!(f.events(), expected);
    }
}
