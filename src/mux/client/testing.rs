use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::term::{Config, Term};
use uuid::Uuid;

use super::{
    Connection, ControlCommand, HANDSHAKE_TIMEOUT, Launcher, PaneOutput, ReplayGate,
    RestartOutcome, Watching, greet, hand_over, lock, restart_server,
};
use crate::mux::control::events::Change;
use crate::mux::control::{PaneInfo, Reply, TabInfo, WindowInfo};
use crate::mux::layout::Layout;
use crate::mux::protocol::{ServerPaneId, WindowId};
use crate::renderer::graphics::ImageStore;
use crate::state::window_state::WindowState;
use crate::terminal::pty::OutputReader;
use crate::terminal::tmux::{self, Gateway, GatewayHandle, Request, TmuxEvent};
use crate::timeline::Timeline;

/// The session token of the panes started by [`RemoteShell::start`].
pub const TOKEN: &str = "0123456789abcdef0123456789abcdef";

/// The grid the programs of [`RemoteShell::start`] run on, and the size
/// [`RemoteShell::reattach`] takes windows back at.
pub const SIZE: WindowSize = WindowSize {
    num_lines: 5,
    num_cols: 40,
    cell_width: 8,
    cell_height: 16,
};

/// Forwards the events of the pane to the test, through its replay gate.
#[derive(Clone)]
pub struct Events {
    sender: Sender<Event>,
    gate: ReplayGate,
}

impl EventListener for Events {
    fn send_event(&self, event: Event) {
        if let Some(event) = self.gate.filter(event) {
            #[expect(
                clippy::let_underscore_must_use,
                reason = "the test may already be over"
            )]
            let _ = self.sender.send(event);
        }
    }
}

/// `argv` running on the server of `dir`, on the grid of its pane.
pub struct RemoteShell {
    connection: Arc<Connection<Events>>,
    pane: ServerPaneId,
    term: Arc<FairMutex<Term<Events>>>,
    timeline: Arc<Mutex<Timeline>>,
    events: Receiver<Event>,
    images: Arc<Mutex<ImageStore>>,
    /// The control mode of the pane, when `tmux -CC` runs in it.
    tmux: GatewayHandle,
    tmux_events: Receiver<TmuxEvent>,
    /// The size of the pane, the grid [`RemoteShell::screen`] reads.
    size: WindowSize,
}

/// A pane output for the test, with its terminal, timeline, events and images.
type Output = (
    PaneOutput<Events>,
    Arc<FairMutex<Term<Events>>>,
    Arc<Mutex<Timeline>>,
    Receiver<Event>,
    Arc<Mutex<ImageStore>>,
    GatewayHandle,
    Receiver<TmuxEvent>,
);

/// A fresh pane output of `size` for the test, with its terminal and events.
fn output(size: WindowSize) -> Output {
    let (sender, events) = mpsc::channel();
    let gate = ReplayGate::default();
    let listener = Events {
        sender,
        gate: gate.clone(),
    };
    let dims = TermSize::new(size.num_cols as usize, size.num_lines as usize);
    let config = Config {
        scrolling_history: 100,
        ..Config::default()
    };
    let term = Arc::new(FairMutex::new(Term::new(config, &dims, listener.clone())));
    let timeline = Arc::new(Mutex::new(Timeline::new(100)));
    let images = Arc::new(Mutex::new(ImageStore::new()));
    let tmux = GatewayHandle::default();
    let (tmux_sender, tmux_events) = mpsc::channel();
    let gateway = Gateway::new(tmux.clone(), move |event| {
        #[expect(
            clippy::let_underscore_must_use,
            reason = "the test may already be over"
        )]
        let _ = tmux_sender.send(event);
    });
    let mut reader = OutputReader::new(TOKEN, images.clone(), size).with_tmux(gateway);
    reader.set_inline_images(true);
    let output = PaneOutput {
        term: term.clone(),
        timeline: timeline.clone(),
        reader,
        listener,
        gate,
        size,
        recorded: None,
        folds: Vec::new(),
        bookmarks: Vec::new(),
        tmux_control: false,
        links: Vec::new(),
    };
    (output, term, timeline, events, images, tmux, tmux_events)
}

/// Lets the control mode of `pane` write to it, as the terminal of a window does.
fn connect_tmux(tmux: &GatewayHandle, connection: &Arc<Connection<Events>>, pane: ServerPaneId) {
    let connection = Arc::downgrade(connection);
    tmux.connect(move |bytes| {
        if let Some(connection) = connection.upgrade() {
            connection.input(pane, bytes);
        }
    });
}

impl RemoteShell {
    pub fn start(dir: &Path, launcher: &Launcher, argv: &[&str]) -> Result<Self, String> {
        let connection = Arc::new(
            Connection::open_window(dir, launcher, None).map_err(|error| error.to_string())?,
        );
        let (output, term, timeline, events, images, tmux, tmux_events) = output(SIZE);
        let pane = connection.spawn(
            argv[0].to_owned(),
            argv[1..].iter().map(|arg| (*arg).to_owned()).collect(),
            vec![("TERM".to_owned(), "xterm-256color".to_owned())],
            None,
            SIZE,
            output,
        )?;
        connect_tmux(&tmux, &connection, pane);
        Ok(Self {
            connection,
            pane,
            term,
            timeline,
            events,
            images,
            tmux,
            tmux_events,
            size: SIZE,
        })
    }

    /// Takes back the most recently detached window of the server of `dir`, whose
    /// first pane runs `argv` as [`RemoteShell::start`] started it: its journal is
    /// replayed into a fresh terminal.
    pub fn reattach(dir: &Path, launcher: &Launcher) -> Result<Self, String> {
        Self::take_back(dir, launcher, None, SIZE)
    }

    /// Takes back the most recently detached window of the server of `dir`, as
    /// [`RemoteShell::reattach`] does, into a pane of `size`: a window whose
    /// shape differs from the one its program ran at, as one taken back before
    /// its maximizing arrived. The journal the server recorded at another size
    /// replays at that size first, then flows to the pane.
    pub fn reattach_sized(
        dir: &Path,
        launcher: &Launcher,
        size: WindowSize,
    ) -> Result<Self, String> {
        Self::take_back(dir, launcher, None, size)
    }

    /// Takes back the detached window `window`, as [`RemoteShell::reattach`] does
    /// the most recent one (`--attach`).
    pub fn attach(dir: &Path, launcher: &Launcher, window: u64) -> Result<Self, String> {
        Self::take_back(dir, launcher, Some(window), SIZE)
    }

    /// Hands the server of `dir` over to the binary of `launcher`, as the first
    /// window of a newer version does: every connection closes.
    pub fn upgrade(dir: &Path, launcher: &Launcher) -> Result<(), String> {
        let (stream, _) =
            greet(dir, launcher, HANDSHAKE_TIMEOUT).map_err(|error| error.to_string())?;
        hand_over(stream, &launcher.program).map_err(|error| error.to_string())
    }

    /// Restarts the server of `dir` on the binary of `launcher`
    /// ([`restart_server`]).
    pub fn restart(dir: &Path, launcher: &Launcher) -> Result<RestartOutcome, String> {
        restart_server(dir, launcher)
    }

    /// Asks the server to hand over to the binary `exe` on the connection of this
    /// window, as the palette does ([`Connection::upgrade`]).
    pub fn request_upgrade(&self, exe: &Path) -> bool {
        self.connection.upgrade(exe)
    }

    /// Whether a server listens in `dir`.
    pub fn server_listens(dir: &Path) -> bool {
        super::listens(dir)
    }

    /// Whether the server of `dir` is the one this window connected to.
    pub fn same_server(&self, dir: &Path) -> bool {
        self.connection.same_server(dir)
    }

    /// Whether the server closed the connection while the program ran.
    pub fn interrupted(&self) -> bool {
        self.connection.interrupted()
    }

    /// Has the window take the actions of the remote control, which it refuses until
    /// then.
    pub fn take_commands(&self) -> Receiver<ControlCommand> {
        let (sender, commands) = mpsc::channel();
        self.connection.on_command(move |command| {
            #[expect(
                clippy::let_underscore_must_use,
                reason = "the test may already be over"
            )]
            let _ = sender.send(command);
        });
        commands
    }

    /// Takes whether the server wants the events of the window.
    pub fn take_watching(&self) -> Receiver<Watching> {
        let (sender, watching) = mpsc::channel();
        self.connection.on_watching(move |told| {
            #[expect(
                clippy::let_underscore_must_use,
                reason = "the test may already be over"
            )]
            let _ = sender.send(told);
        });
        watching
    }

    /// Tells the server that the tab `tab` opened.
    pub fn tell_tab_opened(&self, tab: Uuid) {
        self.connection.tell(Change::TabOpened { tab });
    }

    /// Answers `command` with a window of one tab, `title`, holding the pane.
    pub fn describe(&self, command: &ControlCommand, title: &str) {
        let pane = PaneInfo {
            id: self.connection.pane_uuid(self.pane).unwrap_or_default(),
            active: true,
            ..PaneInfo::default()
        };
        let tab = TabInfo {
            title: title.to_owned(),
            active: true,
            panes: vec![pane],
            ..TabInfo::default()
        };
        let window = WindowInfo {
            tabs: vec![tab],
            ..WindowInfo::default()
        };
        self.connection
            .command_done(command.request, Ok(Reply::Described(window)));
    }

    /// Writes the layout of the window, of one tab titled `title` holding the pane,
    /// which the server needs to list it.
    pub fn set_layout(&self, title: &str) {
        self.connection.set_layout(self.layout(title));
    }

    /// Whether the server can move panes between windows.
    pub fn can_move(&self) -> bool {
        self.connection.can_move()
    }

    /// The other windows the pane can be moved to: id, title and number of tabs.
    pub fn other_windows(&self) -> Result<Vec<(u64, String, usize)>, String> {
        let windows = self
            .connection
            .list_windows()
            .map_err(|error| error.to_string())?;
        Ok(windows
            .into_iter()
            .map(|window| (window.window.0, window.title, window.tabs))
            .collect())
    }

    /// Takes the windows offered to this one: the id of each and of its first pane.
    pub fn take_offers(&self) -> Receiver<(u64, u64)> {
        let (sender, offers) = mpsc::channel();
        self.connection.on_offered(move |window| {
            let Some(pane) = window.panes.first() else {
                return;
            };
            #[expect(
                clippy::let_underscore_must_use,
                reason = "the test may already be over"
            )]
            let _ = sender.send((window.id.0, pane.0));
        });
        offers
    }

    /// Moves the pane, in a tab titled `title`, to a new detached window, offered to
    /// the window `to` when given, then releases it. Returns the new window.
    pub fn move_away(&self, to: Option<u64>, title: &str) -> Result<u64, String> {
        let window =
            self.connection
                .move_panes(vec![self.pane], self.layout(title), to.map(WindowId))?;
        self.connection.release(self.pane);
        Ok(window.0)
    }

    /// Takes `pane` of the offered `window` into the window of this one, over the same
    /// connection: its journal is replayed into a fresh terminal.
    pub fn merge(&self, window: u64, pane: u64) -> Result<Self, String> {
        let pane = ServerPaneId(pane);
        let connection = self.connection.clone();
        let (output, term, timeline, events, images, tmux, tmux_events) = output(SIZE);
        connect_tmux(&tmux, &connection, pane);
        connection.adopt(pane, output);
        let running = connection.merge(WindowId(window), &[pane])?;
        if !running.contains(&pane) {
            return Err("the pane is gone".to_owned());
        }
        Ok(Self {
            connection,
            pane,
            term,
            timeline,
            events,
            images,
            tmux,
            tmux_events,
            size: SIZE,
        })
    }

    fn layout(&self, title: &str) -> String {
        let state = WindowState {
            width: 800,
            height: 600,
            maximized: false,
        };
        let mut layout = Layout::fallback(&[self.pane], state);
        for tab in &mut layout.window.tabs {
            tab.title = Some(title.to_owned());
        }
        layout.to_blob()
    }

    /// The id of the window on the server.
    pub fn window(&self) -> Option<u64> {
        self.connection.window().map(|WindowId(id)| id)
    }

    fn take_back(
        dir: &Path,
        launcher: &Launcher,
        wanted: Option<u64>,
        size: WindowSize,
    ) -> Result<Self, String> {
        let connection =
            Arc::new(Connection::open(dir, launcher).map_err(|error| error.to_string())?);
        let window = connection
            .list_detached()
            .map_err(|error| error.to_string())?
            .into_iter()
            .find(|window| wanted.is_none_or(|wanted| window.id.0 == wanted))
            .ok_or("no detached window")?;
        let pane = *window.panes.first().ok_or("no pane")?;
        let (output, term, timeline, events, images, tmux, tmux_events) = output(size);
        connect_tmux(&tmux, &connection, pane);
        connection.adopt(pane, output);
        let running = connection.attach(window.id)?;
        if !running.contains(&pane) {
            return Err("the pane is gone".to_owned());
        }
        Ok(Self {
            connection,
            pane,
            term,
            timeline,
            events,
            images,
            tmux,
            tmux_events,
            size,
        })
    }

    pub fn write(&self, bytes: &[u8]) {
        self.connection.input(self.pane, bytes.to_vec());
    }

    /// The text of the grid, one line per row.
    pub fn screen(&self) -> String {
        let term = self.term.lock();
        let mut text = String::new();
        for line in 0..self.size.num_lines as i32 {
            for column in 0..self.size.num_cols as usize {
                text.push(term.grid()[Point::new(Line(line), Column(column))].c);
            }
            text.push('\n');
        }
        text
    }

    /// The commands of the finished blocks, oldest first.
    pub fn commands(&self) -> Vec<String> {
        let _term = self.term.lock();
        lock(&self.timeline)
            .blocks()
            .iter()
            .map(|block| block.command.clone())
            .collect()
    }

    /// Whether the kitty image `id` is stored.
    pub fn has_image(&self, id: u32) -> bool {
        lock(&self.images).get(id).is_some()
    }

    /// The events received so far, without waiting.
    pub fn events(&self) -> Vec<Event> {
        self.events.try_iter().collect()
    }

    /// Waits for the control mode of `tmux -CC`, then for the version of tmux.
    pub fn greet_tmux(&self, timeout: Duration) -> Result<String, String> {
        let started = self.tmux_events.recv_timeout(timeout);
        if started != Ok(TmuxEvent::Started) || !self.tmux.greet() {
            return Err(format!("no control mode: {started:?}"));
        }
        let lines = self.tmux_reply(Request::Version, timeout)?;
        Ok(lines.join("\n"))
    }

    /// Sends `command` to the tmux that controls the pane, without waiting for its reply.
    pub fn send_tmux(&self, command: &str) -> bool {
        self.tmux.send(command, Request::Summary)
    }

    /// Sends `command` to the tmux that controls the pane: the lines it replies.
    pub fn ask_tmux(&self, command: &str, timeout: Duration) -> Result<Vec<String>, String> {
        if !self.send_tmux(command) {
            return Err("not in control mode".to_owned());
        }
        self.tmux_reply(Request::Summary, timeout)
    }

    /// The next reply of tmux, which has to be the one to `wanted`.
    fn tmux_reply(&self, wanted: Request, timeout: Duration) -> Result<Vec<String>, String> {
        let deadline = Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.tmux_events.recv_timeout(left) {
                Ok(TmuxEvent::Reply { request, result }) if request == wanted => {
                    return result.map_err(|error| error.join("\n"));
                }
                Ok(TmuxEvent::Notification(_)) => {}
                other => return Err(format!("no reply to {wanted:?}: {other:?}")),
            }
        }
    }

    /// Whether the pane is in the control mode of tmux.
    pub fn in_tmux(&self) -> bool {
        self.tmux.active()
    }

    /// Detaches the tmux session of the pane, as a window does before its programs stop.
    pub fn leave_tmux(&self) {
        tmux::leave([&self.tmux]);
    }

    /// Waits for the program to end: its exit code, `None` without `ChildExit`.
    pub fn wait_exit(&self, timeout: Duration) -> Result<Option<i32>, String> {
        let deadline = Instant::now() + timeout;
        let mut code = None;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.events.recv_timeout(left) {
                Ok(Event::ChildExit(status)) => code = status.code(),
                Ok(Event::Exit) => return Ok(code),
                Ok(_) => {}
                Err(error) => return Err(format!("no exit: {error}")),
            }
        }
    }

    pub fn current_dir(&self) -> Option<PathBuf> {
        self.connection.current_dir(self.pane)
    }

    /// The name of the program in the foreground, `None` for the pane's own one.
    pub fn foreground(&self) -> Option<String> {
        self.connection
            .foreground(self.pane)
            .map(|program| program.name)
    }

    /// Stops the program of the pane.
    pub fn close_pane(&self) {
        self.connection.close_pane(self.pane);
    }

    /// Stops every program of the window.
    pub fn close_window(&self) {
        self.connection.close_window();
    }

    /// Leaves the window to the server, its programs running, and closes the
    /// connection.
    pub fn detach(self) {
        self.connection.detach();
    }

    /// Leaves the window with its last `layout` to the process that takes its place,
    /// and closes the connection.
    pub fn leave(self, layout: &str) -> bool {
        self.connection.leave(layout.to_owned())
    }

    /// The layout of the detached window `window` of the server of `dir`.
    pub fn detached_layout(dir: &Path, launcher: &Launcher, window: u64) -> Option<String> {
        Connection::<Events>::open(dir, launcher)
            .ok()?
            .list_detached()
            .ok()?
            .into_iter()
            .find(|detached| detached.id.0 == window)
            .map(|detached| detached.layout)
    }
}
