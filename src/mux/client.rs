//! The window side of the multiplexing [`server`](super::server): one connection per
//! window, over which every pane of the window runs.
//!
//! [`Connection::open`] reaches the server of the runtime folder, starting it when none
//! runs, and greets it. The window then creates its server window
//! ([`Connection::create_window`]), or takes back a detached one
//! ([`Connection::attach`]). A reader thread takes the frames of the socket: the output
//! of each pane is parsed as [`crate::terminal::pty::PtyLoop`] parses the output of a local PTY
//! ([`OutputReader`]), the ends of programs become the same `ChildExit` and `Exit`
//! events, and the answers to the requests reach the thread waiting for them.
//!
//! A pane taken back is first given its whole journal ([`ServerMessage::Replay`]),
//! parsed into its fresh terminal while its [`ReplayGate`] holds back the events whose
//! effects already happened when the bytes were first written (answers to the program,
//! clipboard, bell).

use std::collections::HashMap;
use std::ffi::OsString;
use std::fmt;
use std::io::{self, Read};
use std::net::Shutdown;
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::UnixStream;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::term::{Term, TermMode};
use semver::Version;

use uuid::Uuid;

use super::control::events::{Change, Event as ControlEvent};
use super::control::{Action, ControlError, Reply, Target};
use super::layout::BookmarkLayout;
use super::protocol::{
    AttachedPane, ClientMessage, DetachedWindow, ForegroundProgram, FrameDecoder, Hello,
    KEEP_HANDOFF_FORMAT, MOVE_HANDOFF_FORMAT, OtherWindow, ProtocolError, PtySize, ServerMessage,
    ServerPaneId, Spawn, WindowId, read_frame, write_frame,
};
use super::server::{HANDOFF_FORMAT, socket_path};
use crate::terminal::pty::{OutputPatch, OutputReader};
use crate::terminal::tmux::detect::starts_inside;
use crate::timeline::Timeline;
use crate::timeline::ssh::Link;

/// How long a window waits for a server it started to listen.
pub const CONNECT_WAIT: Duration = if cfg!(test) {
    Duration::from_millis(200)
} else {
    Duration::from_secs(1)
};
/// How long the greeting, the creation of the window or its attachment may take.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(1);
/// How long a server handing over to the binary of this window may take to close the
/// connection, and the new binary to greet the window: it reads back every journal.
const UPGRADE_TIMEOUT: Duration = Duration::from_secs(5);
/// How long the observation connection of [`restart_server`] may take to show that the
/// server ran its new binary, once the command connection closed.
const RESTART_GRACE: Duration = if cfg!(test) {
    Duration::from_millis(200)
} else {
    Duration::from_millis(500)
};
/// The full reset that starts the replay of a journal cut by its size cap.
const FULL_RESET: &[u8] = b"\x1bc";
/// Leaves the alternate screen, at the end of a replayed range that did not.
const LEAVE_ALTERNATE_SCREEN: &[u8] = b"\x1b[?1049l";
/// How long a window waits for the server to move panes, or to give it those moved: long,
/// as giving up on a move the server then does would lose track of the panes.
const MOVE_TIMEOUT: Duration = Duration::from_secs(5);
/// Why a move is refused without asking: the server would drop a connection that asks.
const NO_MOVES: &str = "the multiplexing server is too old to move panes";
/// How long a window waits for a pane to start.
const SPAWN_TIMEOUT: Duration = Duration::from_secs(5);
/// How long a window waits for the answer to a query.
const QUERY_TIMEOUT: Duration = Duration::from_millis(500);
/// How long the current directory read for a title stays fresh.
const DIR_FRESHNESS: Duration = Duration::from_millis(250);
/// Bytes parsed while holding the `Term` lock, as for a local PTY.
const MAX_LOCKED_READ: usize = u16::MAX as usize;
/// Bytes read from the socket at once.
const READ_CHUNK: usize = 64 * 1024;
/// Variables of a desktop launch that must not reach the programs (as alacritty does).
pub const STARTUP_VARIABLES: [&str; 2] = ["XDG_ACTIVATION_TOKEN", "DESKTOP_STARTUP_ID"];

/// Why a window runs its panes itself rather than on the server.
#[derive(Debug)]
pub enum ConnectError {
    /// No runtime folder to hold the socket.
    NoRuntimeDir(io::Error),
    /// The server could not be reached, nor started.
    Unreachable(io::Error),
    /// The server did not greet or create the window as expected.
    Protocol(ProtocolError),
    /// The server is of a newer version than this window: it is left alone.
    Newer(String),
}

impl fmt::Display for ConnectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoRuntimeDir(error) => write!(f, "no runtime folder: {error}"),
            Self::Unreachable(error) => write!(f, "server unreachable: {error}"),
            Self::Protocol(error) => write!(f, "unexpected answer of the server: {error}"),
            Self::Newer(version) => write!(f, "the server is newer ({version})"),
        }
    }
}

impl std::error::Error for ConnectError {}

impl From<ProtocolError> for ConnectError {
    fn from(error: ProtocolError) -> Self {
        Self::Protocol(error)
    }
}

/// How to start the server: `program --mux`, with `env` added to its environment.
#[derive(Debug, Clone)]
pub struct Launcher {
    pub program: PathBuf,
    pub env: Vec<(String, String)>,
}

impl Launcher {
    /// The installed binary of Graphene.
    pub fn current() -> io::Result<Self> {
        Ok(Self {
            program: crate::update::installed::executable()?.to_owned(),
            env: Vec::new(),
        })
    }

    /// Starts the server, detached from this process: a double fork reparents it to
    /// `init`, `setsid` takes it out of the session of the window (a terminal closing
    /// does not hang it up), and its standard streams go to `/dev/null`. Returns once it
    /// runs its binary, or with the error of `exec`.
    pub fn launch(&self) -> io::Result<()> {
        let mut command = Command::new(&self.program);
        command
            .arg("--mux")
            .envs(self.env.iter().map(|(key, value)| (key, value)))
            .current_dir("/")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        for variable in STARTUP_VARIABLES {
            command.env_remove(variable);
        }
        // SAFETY: the closure only makes async-signal-safe calls (`fork`, `_exit`,
        // `setsid`), as required between `fork` and `exec`.
        unsafe {
            command.pre_exec(|| {
                match libc::fork() {
                    -1 => return Err(io::Error::last_os_error()),
                    // The intermediate process: its end hands the server to `init`.
                    // `exec` errors still reach the window: the pipe that reports them
                    // is shared with the grandchild.
                    0 => {}
                    _ => libc::_exit(0),
                }
                if libc::setsid() < 0 {
                    return Err(io::Error::last_os_error());
                }
                close_on_exec_from(3);
                Ok(())
            });
        }
        let mut intermediate = command.spawn()?;
        intermediate.wait()?;
        Ok(())
    }

    /// Starts `program` with `args`, a window, in a session of its own: it outlives this
    /// process and its terminal. The caller waits for it, or leaves it to `init`.
    pub fn open_window(&self, args: &[OsString]) -> io::Result<Child> {
        let mut command = Command::new(&self.program);
        command
            .args(args)
            .envs(self.env.iter().map(|(key, value)| (key, value)))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        // SAFETY: `setsid` is async-signal-safe, as `pre_exec` requires.
        unsafe {
            command.pre_exec(|| {
                if libc::setsid() == -1 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        command.spawn()
    }
}

/// Marks every descriptor from `first` on as closed on `exec`, so that the server never
/// keeps a descriptor of the window opened without `O_CLOEXEC` by a library (the
/// display connection, a GPU device): the server outlives the window. Only makes
/// async-signal-safe calls, for `pre_exec`.
pub(super) fn close_on_exec_from(first: libc::c_int) {
    #[cfg(target_os = "linux")]
    {
        const CLOSE_RANGE_CLOEXEC: libc::c_uint = 1 << 2;
        // SAFETY: `close_range` only changes the flags of descriptors.
        let done = unsafe {
            libc::syscall(
                libc::SYS_close_range,
                first as libc::c_uint,
                libc::c_uint::MAX,
                CLOSE_RANGE_CLOEXEC,
            )
        } == 0;
        if done {
            return;
        }
    }
    // Before Linux 5.11, and on macOS: one descriptor at a time, up to the limit.
    // SAFETY: `getdtablesize` has no precondition.
    let limit = unsafe { libc::getdtablesize() }.min(65_536);
    for fd in first..limit {
        // SAFETY: `fcntl` on any number only fails for a descriptor that is not open.
        unsafe {
            let flags = libc::fcntl(fd, libc::F_GETFD);
            if flags >= 0 {
                libc::fcntl(fd, libc::F_SETFD, flags | libc::FD_CLOEXEC);
            }
        }
    }
}

/// Connects to the server of the runtime folder `dir`, starting it with `launcher` when
/// none listens, then waiting up to [`CONNECT_WAIT`] for it.
pub fn connect(dir: &Path, launcher: &Launcher) -> io::Result<UnixStream> {
    let socket = socket_path(dir);
    if let Ok(stream) = UnixStream::connect(&socket) {
        return Ok(stream);
    }
    launcher.launch()?;
    let deadline = Instant::now() + CONNECT_WAIT;
    loop {
        std::thread::sleep(Duration::from_millis(5));
        match UnixStream::connect(&socket) {
            Ok(stream) => return Ok(stream),
            Err(error) if Instant::now() >= deadline => return Err(error),
            Err(_) => {}
        }
    }
}

/// Whether a server listens in the runtime folder `dir`. It keeps its socket while it
/// hands over to another binary.
pub fn listens(dir: &Path) -> bool {
    UnixStream::connect(socket_path(dir)).is_ok()
}

/// Which server process lineage listens in a runtime folder: the socket file of the
/// server. A handover passes the listener on, so the file stays the same, where a server
/// that crashed and a new one that bound again leave another file (another inode, or
/// the same inode reused at another time).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServerIdentity {
    dev: u64,
    ino: u64,
    mtime_s: i64,
    mtime_ns: i64,
}

impl ServerIdentity {
    /// The identity of the server of `dir`. `None` when the socket is absent or cannot
    /// be read: the identity is unknown, so it differs from every other.
    pub fn read(dir: &Path) -> Option<Self> {
        let meta = std::fs::metadata(socket_path(dir))
            .inspect_err(|error| log::debug!("cannot read the server socket: {error}"))
            .ok()?;
        Some(Self {
            dev: meta.dev(),
            ino: meta.ino(),
            mtime_s: meta.mtime(),
            mtime_ns: meta.mtime_nsec(),
        })
    }

    /// Whether `then` and `now` are known and the same.
    fn same(then: Option<Self>, now: Option<Self>) -> bool {
        then.is_some() && then == now
    }
}

/// Connects to the server of `dir` (see [`connect`]) and reads its `Hello` within
/// `timeout`. A server newer than this window is left alone.
fn greet(
    dir: &Path,
    launcher: &Launcher,
    timeout: Duration,
) -> Result<(UnixStream, Hello), ConnectError> {
    let stream = connect(dir, launcher).map_err(ConnectError::Unreachable)?;
    greet_on(stream, timeout)
}

/// Reads the `Hello` of the server on `stream`, an open connection, within `timeout`
/// (the part of [`greet`] after the connection: it never starts a server). A server
/// newer than this window is left alone.
fn greet_on(
    mut stream: UnixStream,
    timeout: Duration,
) -> Result<(UnixStream, Hello), ConnectError> {
    stream
        .set_read_timeout(Some(timeout))
        .map_err(ConnectError::Unreachable)?;
    let hello = match receive(&mut stream)? {
        ServerMessage::Hello(hello) => hello,
        other => return Err(unexpected(&other)),
    };
    if newer(&hello.version, &crate::update::current_version()) {
        return Err(ConnectError::Newer(hello.version));
    }
    Ok((stream, hello))
}

/// Sends the `Hello` of this window, the first message a server takes.
fn say_hello(stream: &mut UnixStream) -> Result<(), ConnectError> {
    send(
        stream,
        &ClientMessage::Hello(Hello {
            version: crate::VERSION.to_owned(),
            handoff_format: HANDOFF_FORMAT,
        }),
    )
}

/// Asks the server of `stream` to hand over to the binary `exe`, then waits for the
/// connection to close: it does once the server runs `exe`, or gave up and goes on.
fn hand_over(mut stream: UnixStream, exe: &Path) -> Result<(), ConnectError> {
    // Set before the server can close its end: macOS refuses the option on a socket
    // whose peer is gone.
    stream
        .set_read_timeout(Some(UPGRADE_TIMEOUT))
        .map_err(ConnectError::Unreachable)?;
    say_hello(&mut stream)?;
    send(
        &mut stream,
        &ClientMessage::Upgrade {
            exe: exe.to_owned(),
        },
    )?;
    let mut buf = [0u8; 1024];
    loop {
        match stream.read(&mut buf) {
            Ok(0) => return Ok(()),
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            // A reset connection is closed too.
            Err(error) if error.kind() == io::ErrorKind::ConnectionReset => return Ok(()),
            Err(error) => return Err(ConnectError::Unreachable(error)),
        }
    }
}

/// What [`restart_server`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestartOutcome {
    /// No server listens in the runtime folder: nothing was started nor changed.
    NoServer,
    /// The server handed over to this binary, and listens again.
    Done,
}

/// Connects to the server of `dir` only if one listens: `None` when the socket is
/// absent or nobody listens on it any more.
fn connect_existing(dir: &Path) -> io::Result<Option<UnixStream>> {
    match UnixStream::connect(socket_path(dir)) {
        Ok(stream) => Ok(Some(stream)),
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
            ) =>
        {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

/// Connects to the server of `dir` for `graphene ctl` and greets it. When none runs, it is
/// started if `start`, else `None`. A server of an older version is first handed over to
/// the binary of `launcher`, as [`Connection::open`] does; one that cannot be is used as it is.
pub(super) fn open_running(
    dir: &Path,
    launcher: impl Fn() -> io::Result<Launcher>,
    start: bool,
) -> Result<Option<(UnixStream, Hello)>, ConnectError> {
    let reach = || {
        let stream = match connect_existing(dir) {
            Ok(None) if start => launcher().and_then(|launcher| connect(dir, &launcher).map(Some)),
            stream => stream,
        };
        stream.map_err(ConnectError::Unreachable)
    };
    let Some(stream) = reach()? else {
        return Ok(None);
    };
    // It may be handing over already, and greets once the new binary runs.
    let (mut stream, mut hello) = greet_on(stream, UPGRADE_TIMEOUT)?;
    if upgradable(&hello, &crate::update::current_version()) {
        let launcher = launcher().map_err(ConnectError::Unreachable)?;
        hand_over(stream, &launcher.program)?;
        let Some(again) = reach()? else {
            return Ok(None);
        };
        (stream, hello) = greet_on(again, UPGRADE_TIMEOUT)?;
    }
    say_hello(&mut stream)?;
    Ok(Some((stream, hello)))
}

/// Hands the server of `dir` over to the binary of `launcher`, whatever its version,
/// and checks that the same server listens again. Never starts a server.
///
/// Two connections tell the outcome apart: the command connection sends `Upgrade`, and
/// closes in both cases (the server then runs the new binary, or gave up and goes on);
/// the observation connection, accepted and greeted before it, closes only when the
/// server ran the new binary, since `exec` closes every connection. Once it did, the
/// restart waits for the server to greet again and compares its [`ServerIdentity`] with
/// the one read at the start.
pub fn restart_server(dir: &Path, launcher: &Launcher) -> Result<RestartOutcome, String> {
    let Some(observer) =
        connect_existing(dir).map_err(|error| format!("server unreachable: {error}"))?
    else {
        return Ok(RestartOutcome::NoServer);
    };
    let before = ServerIdentity::read(dir);
    // The `Hello` of the server proves that it accepted this connection.
    let (mut observer, hello) =
        greet_on(observer, HANDSHAKE_TIMEOUT).map_err(|error| error.to_string())?;
    if !(1..=HANDOFF_FORMAT).contains(&hello.handoff_format) {
        return Err("the server writes a handover state this binary cannot read".to_owned());
    }
    say_hello(&mut observer).map_err(|error| error.to_string())?;
    // Set while the server holds its end open: macOS refuses the option once it closed.
    observer
        .set_read_timeout(Some(RESTART_GRACE))
        .map_err(|error| error.to_string())?;

    let command = connect_existing(dir)
        .map_err(|error| format!("server unreachable: {error}"))?
        .ok_or("the server stopped listening")?;
    if let Err(error) = hand_over(command, &launcher.program) {
        log::debug!("restart: the command connection failed: {error}");
        return Err(NOT_HANDED_OVER.to_owned());
    }
    if !closed_within(&mut observer, RESTART_GRACE) {
        return Err(NOT_HANDED_OVER.to_owned());
    }

    // The new binary reads the state back, then greets: it keeps the same socket file.
    let deadline = Instant::now() + UPGRADE_TIMEOUT;
    let came_back = || "the server did not come back after the handover".to_owned();
    let stream = loop {
        match connect_existing(dir) {
            Ok(Some(stream)) => break stream,
            Ok(None) | Err(_) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Ok(None) | Err(_) => return Err(came_back()),
        }
    };
    let remaining = deadline
        .saturating_duration_since(Instant::now())
        .max(Duration::from_millis(1));
    if let Err(error) = greet_on(stream, remaining) {
        log::debug!("restart: the new server did not greet: {error}");
        return Err(came_back());
    }
    if !ServerIdentity::same(before, ServerIdentity::read(dir)) {
        return Err(came_back());
    }
    Ok(RestartOutcome::Done)
}

/// The error of a restart whose server went on with its old binary.
const NOT_HANDED_OVER: &str = "the server did not hand over";

/// Whether the peer of `stream` closed it within `grace`. Whatever it sends meanwhile
/// is dropped. The read timeout of `stream` is set by the caller, to at most `grace`
/// (the option cannot be set once the peer has closed on macOS).
fn closed_within(stream: &mut UnixStream, grace: Duration) -> bool {
    let deadline = Instant::now() + grace;
    let mut buf = [0u8; 1024];
    loop {
        if Instant::now() >= deadline {
            return false;
        }
        match stream.read(&mut buf) {
            Ok(0) => return true,
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            // A reset connection is closed too.
            Err(error) if error.kind() == io::ErrorKind::ConnectionReset => return true,
            Err(_) => return false,
        }
    }
}

/// Whether the server that greeted with `hello` is older than this window, whose
/// version is `own`, and writes a handover state this binary reads: the window then
/// hands it over to its own binary.
fn upgradable(hello: &Hello, own: &Version) -> bool {
    let older = Version::parse(&hello.version).is_ok_and(|version| version < *own);
    older && (1..=HANDOFF_FORMAT).contains(&hello.handoff_format)
}

/// Whether a server of `version` is newer than this window, whose version is `own`: the
/// window then leaves it alone. A version that does not parse is not newer.
fn newer(version: &str, own: &Version) -> bool {
    Version::parse(version).is_ok_and(|version| version > *own)
}

/// What to do with an event of a pane while its journal is replayed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Replayed {
    /// Passed on: it only changes how the pane looks.
    Kept,
    /// Only the last one counts: passed on once the replay ends.
    Last,
    /// Dropped: it was handled when the bytes were first written (an answer to the
    /// program, the clipboard, the bell), or a redraw that the end of the replay asks.
    Dropped,
}

/// What happens to `event` during a replay (see [`Replayed`]).
pub fn replayed(event: &Event) -> Replayed {
    match event {
        Event::CursorBlinkingChange => Replayed::Kept,
        Event::Title(_) | Event::ResetTitle => Replayed::Last,
        _ => Replayed::Dropped,
    }
}

/// Holds back the events of a pane while its journal is replayed. Shared by the
/// listener of the pane's terminal, which asks [`ReplayGate::filter`] for each event,
/// and the reader thread, which opens and closes the replay.
#[derive(Clone, Default)]
pub struct ReplayGate {
    replaying: Arc<AtomicBool>,
    /// The last title event of the replay.
    title: Arc<Mutex<Option<Event>>>,
}

impl ReplayGate {
    /// `event` when it goes on now, `None` when the replay holds it back or drops it.
    pub fn filter(&self, event: Event) -> Option<Event> {
        if !self.replaying.load(Ordering::Acquire) {
            return Some(event);
        }
        match replayed(&event) {
            Replayed::Kept => Some(event),
            Replayed::Last => {
                *lock(&self.title) = Some(event);
                None
            }
            Replayed::Dropped => None,
        }
    }

    fn begin(&self) {
        self.replaying.store(true, Ordering::Release);
    }

    /// Ends the replay: the last title event held back, to pass on.
    fn end(&self) -> Option<Event> {
        self.replaying.store(false, Ordering::Release);
        lock(&self.title).take()
    }
}

/// What the window sends back to the server once a pane's output is parsed.
#[derive(Debug, Default)]
pub(super) struct Parsed {
    /// The kitty graphics replies, for the program.
    replies: Vec<u8>,
    /// The images rewritten in line, for the journal: sent before `trim`, whose offset
    /// counts them.
    patches: Vec<OutputPatch>,
    /// Where to trim the journal at, when blocks were evicted.
    trim: Option<u64>,
}

/// What a pane of a remote terminal parses its output into.
pub struct PaneOutput<L: EventListener> {
    pub term: Arc<FairMutex<Term<L>>>,
    pub timeline: Arc<Mutex<Timeline>>,
    pub reader: OutputReader,
    /// Gets the `Wakeup`, `ChildExit` and `Exit` events of the pane.
    pub listener: L,
    /// Consulted by `listener` for each event.
    pub gate: ReplayGate,
    /// Size of the pane, sent again once a replay is parsed.
    pub size: WindowSize,
    /// Size the server recorded the journal at, `None` when it does not know
    /// it: a replay parses the journal in a grid of that size first, then
    /// resizes the term to `size`, so that what programs redraw in place stays
    /// faithful (issue #461).
    pub recorded: Option<WindowSize>,
    /// Offsets of the blocks to fold once the journal is replayed.
    pub folds: Vec<u64>,
    /// Bookmarks of the blocks the replay gives back.
    pub bookmarks: Vec<BookmarkLayout>,
    /// `tmux -CC` ran in the pane when its layout was saved: a journal whose beginning was
    /// cut may start inside its protocol.
    pub tmux_control: bool,
    /// The `ssh` connections of the pane, given back to the timeline before the replay.
    pub links: Vec<Link>,
}

impl<L: EventListener> PaneOutput<L> {
    /// Parses `bytes`, holding the lock of `term` for at most [`MAX_LOCKED_READ`]
    /// bytes at once.
    fn parse(&mut self, bytes: &[u8]) -> Parsed {
        let mut parsed = Parsed::default();
        for chunk in bytes.chunks(MAX_LOCKED_READ) {
            let mut term = self.term.lock();
            // Lock order: `Term`, then `Timeline`.
            let mut timeline = lock(&self.timeline);
            if let Some(reply) = self
                .reader
                .parse(&mut term, &mut timeline, chunk, Instant::now())
            {
                parsed.replies.extend(reply);
            }
            parsed.trim = timeline.take_trim().or(parsed.trim);
            drop(timeline);
            drop(term);
            self.reader.dispatch_tmux();
        }
        self.reader.forget_tmux();
        parsed.patches = self.reader.take_patches();
        if self.reader.shows(bytes.len()) {
            self.listener.send_event(Event::Wakeup);
        }
        parsed
    }

    /// Opens the replay of the journal, at its first message: the events whose effects
    /// already happened are held back (see [`ReplayGate`]), the terminal takes the
    /// recorded size of the pane when the server told it ([`PaneOutput::recorded`]),
    /// and the timeline is given the saved bookmarks and `ssh` connections, before the
    /// first byte.
    fn begin_replay(&mut self) {
        self.gate.begin();
        let mut term = self.term.lock();
        let mut timeline = lock(&self.timeline);
        if let Some(recorded) = self.recorded {
            // The journal was written at that size: parsing it into the grid of the
            // pane, of any other size, piles up what programs redraw in place. The
            // kitty placements are sized for the cells of that grid too.
            term.resize(TermSize::new(
                recorded.num_cols as usize,
                recorded.num_lines as usize,
            ));
            self.reader
                .set_cell_size(recorded.cell_width, recorded.cell_height);
        }
        timeline.restore_bookmarks(
            self.bookmarks
                .iter()
                .map(|bookmark| (bookmark.opened, bookmark.name.clone())),
        );
        timeline.restore_links(self.links.clone());
        timeline.set_replaying(true);
    }

    /// Parses `bytes`, a range the server kept of output its journal dropped, which
    /// starts at the absolute offset `start`. The ranges come oldest first, before
    /// [`PaneOutput::replay`].
    pub(super) fn replay_kept(&mut self, start: u64, bytes: &[u8]) {
        if !lock(&self.timeline).is_replaying() {
            self.begin_replay();
        }
        let now = Instant::now();
        // The server does not patch a kept range: rewriting an image would shift the
        // offsets of the blocks away from the ones of the range.
        let inline = self.reader.inline_images();
        self.reader.set_inline_images(false);
        self.reader.seek(start);
        lock(&self.timeline).start_at(start);
        for chunk in bytes.chunks(MAX_LOCKED_READ) {
            let mut term = self.term.lock();
            let mut timeline = lock(&self.timeline);
            let _ = self.reader.parse(&mut term, &mut timeline, chunk, now);
        }
        let end = self.reader.received();
        let mut term = self.term.lock();
        let mut timeline = lock(&self.timeline);
        if self.reader.sync_deadline().is_some() {
            self.reader.stop_sync(&mut term, &mut timeline);
        }
        if term.mode().contains(TermMode::ALT_SCREEN) {
            let _ = self
                .reader
                .parse(&mut term, &mut timeline, LEAVE_ALTERNATE_SCREEN, now);
        }
        timeline.close_unfinished(&mut term, end);
        timeline.end_kept_range();
        // The range may stop in the middle of a tmux session.
        self.reader.leave_tmux();
        self.reader.set_inline_images(inline);
    }

    /// Parses the journal `bytes`, which starts at the absolute offset `from_offset`,
    /// into the terminal of the pane, after the kept ranges if any: from a full reset
    /// when the start of the journal was cut (`truncated`) and no range was replayed,
    /// the terminal being fresh then, and a reset dropping the images of the ranges.
    /// The journal is parsed at the recorded size of the pane, and the term resized to
    /// its current size once the content is in: one reflow of a faithful screen,
    /// whatever the shape of the window at that moment. The events whose effects
    /// already happened are dropped (see [`ReplayGate`]), and so are the answers to
    /// the program and the notices (the commands replayed ended long ago). The saved
    /// folds are applied. An image sent by file while no window was attached is
    /// rewritten in line if its source is still there. Returns what to send back: no
    /// replies, the program does not wait for them any more.
    pub(super) fn replay(&mut self, from_offset: u64, truncated: bool, bytes: &[u8]) -> Parsed {
        let kept = lock(&self.timeline).is_replaying();
        if !kept {
            self.begin_replay();
        }
        let now = Instant::now();
        {
            let mut term = self.term.lock();
            let mut timeline = lock(&self.timeline);
            if truncated && !kept {
                let _ = self.reader.parse(&mut term, &mut timeline, FULL_RESET, now);
            }
            self.reader.seek(from_offset);
            timeline.start_at(from_offset);
        }
        if truncated && self.tmux_control && starts_inside(bytes) {
            self.reader.start_in_tmux();
        }
        let mut parsed = Parsed::default();
        for chunk in bytes.chunks(MAX_LOCKED_READ) {
            let mut term = self.term.lock();
            let mut timeline = lock(&self.timeline);
            let _ = self.reader.parse(&mut term, &mut timeline, chunk, now);
            parsed.trim = timeline.take_trim().or(parsed.trim);
            drop(timeline);
            drop(term);
            self.reader.replay_tmux();
        }
        self.reader.forget_tmux();
        parsed.patches = self.reader.take_patches();
        if self.recorded.is_some() {
            // The content is faithful now: one reflow to the current size of
            // the pane, as a window that resized while the program ran.
            let dims = TermSize::new(self.size.num_cols as usize, self.size.num_lines as usize);
            self.term.lock().resize(dims);
            // The cells of the window are the ones the images that follow are
            // sized for, not those the journal was recorded at.
            self.reader
                .set_cell_size(self.size.cell_width, self.size.cell_height);
        }
        {
            let _term = self.term.lock();
            let mut timeline = lock(&self.timeline);
            timeline.set_replaying(false);
            timeline.take_notices();
            // Nothing waits for an answer to a replayed request any more.
            timeline.take_ssh_events();
            timeline.fold_opened(&self.folds);
        }
        if let Some(title) = self.gate.end() {
            self.listener.send_event(title);
        }
        self.reader.end_tmux_replay();
        self.listener.send_event(Event::Wakeup);
        parsed
    }

    /// Ends a synchronized update that timed out.
    fn stop_sync(&mut self) {
        let mut term = self.term.lock();
        self.reader.stop_sync(&mut term, &mut lock(&self.timeline));
        drop(term);
        self.listener.send_event(Event::Wakeup);
    }

    /// The program ended, with the exit code `status` when it exited normally.
    fn exited(&mut self, status: Option<i32>) {
        if let Some(code) = status {
            self.listener
                .send_event(Event::ChildExit(ExitStatus::from_raw(code << 8)));
        }
        self.term.lock().exit();
        self.listener.send_event(Event::Wakeup);
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The current directory of a pane last read for its title, refreshed in the
/// background (see [`Connection::cached_dir`]).
#[derive(Default)]
pub struct DirCache {
    value: Mutex<(Option<Instant>, Option<PathBuf>)>,
    asked: AtomicBool,
}

/// The foreground program of a pane last read for its rules, refreshed in the
/// background (see [`Connection::cached_foreground`]).
#[derive(Default)]
pub struct ForegroundCache {
    /// `None` until the server first answered.
    value: Mutex<(Option<Instant>, Option<Option<ForegroundProgram>>)>,
    asked: AtomicBool,
}

/// A request waiting for its answer.
enum Pending<L: EventListener> {
    /// The pane starts with this output; it is registered as soon as the server says
    /// so, before any of its output.
    Spawn {
        output: Arc<Mutex<PaneOutput<L>>>,
        reply: SyncSender<Result<ServerPaneId, String>>,
    },
    Foreground(SyncSender<Option<ForegroundProgram>>),
    Cwd(SyncSender<Option<PathBuf>>),
    /// A read for the rules: the cache is updated and the pane woken when it changed.
    ForegroundCache {
        cache: Arc<ForegroundCache>,
        listener: L,
    },
    /// A title refresh: the cache is updated and the pane woken when it changed.
    DirCache {
        cache: Arc<DirCache>,
        listener: L,
    },
}

/// An action of the remote control the server asks the window for, to answer with
/// [`Connection::command_done`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlCommand {
    pub request: u64,
    pub action: Action,
    pub target: Target,
}

/// Takes the actions of the remote control, on the reader thread.
type CommandHandler = Box<dyn Fn(ControlCommand) + Send>;

/// Whether the server wants the events of the window ([`ServerMessage::Watching`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Watching {
    pub on: bool,
    /// The window just opened: the focus it has is news too.
    pub opened: bool,
}

/// Takes a window offered to this one ([`Connection::on_offered`]), on the reader thread.
type OfferHandler = Box<dyn Fn(DetachedWindow) + Send>;

/// Takes what [`Watching`] says, on the reader thread.
type WatchingHandler = Box<dyn Fn(Watching) + Send>;

/// The last [`Watching`] received, and who takes it.
#[derive(Default)]
struct WatchingSlot {
    last: Option<Watching>,
    handler: Option<WatchingHandler>,
}

/// What the window and its reader thread share.
struct Inner<L: EventListener> {
    writer: Mutex<UnixStream>,
    /// The server window of the connection, once created or attached.
    window: Mutex<Option<WindowId>>,
    /// Where the answer to the control request in progress goes (`ListDetached`,
    /// `CreateWindow`, `Attach`, `ListWindows`, `MovePanes`, `Merge`), which carry no
    /// request number: one at a time.
    control: Mutex<Option<SyncSender<ServerMessage>>>,
    /// Held for the whole of a control request.
    control_turn: Mutex<()>,
    next_request: AtomicU64,
    panes: Mutex<HashMap<ServerPaneId, Arc<Mutex<PaneOutput<L>>>>>,
    /// The id shown to the user of each pane, kept once its program ended: the window
    /// may still show it.
    uuids: Mutex<HashMap<ServerPaneId, Uuid>>,
    /// `None` until the window can take them.
    commands: Mutex<Option<CommandHandler>>,
    watching: Mutex<WatchingSlot>,
    /// `None` until the window can take them.
    offers: Mutex<Option<OfferHandler>>,
    pending: Mutex<HashMap<u64, Pending<L>>>,
    /// The server takes [`ClientMessage::Keep`].
    keeps: bool,
    /// The server can move panes between windows.
    moves: bool,
    /// Held from reading the ranges a pane keeps to sending them, so that an older list
    /// never replaces a newer one. Taken before the lock of the timeline.
    keep_turn: Mutex<()>,
    /// The connection ended: nothing is sent any more and every pane has ended.
    closed: AtomicBool,
    /// It ended while programs of the window ran.
    interrupted: AtomicBool,
    /// The server the connection was opened to, read when it greeted.
    server: Option<ServerIdentity>,
}

/// A window's connection to the server. Dropping it closes the socket.
pub struct Connection<L: EventListener> {
    inner: Arc<Inner<L>>,
}

impl<L: EventListener + Clone + Send + 'static> Connection<L> {
    /// Connects to the server of `dir` (see [`connect`]), greets it and creates the
    /// window of this connection, with `token` (see [`Connection::create_window`]).
    pub fn open_window(
        dir: &Path,
        launcher: &Launcher,
        token: Option<Uuid>,
    ) -> Result<Self, ConnectError> {
        let connection = Self::open(dir, launcher)?;
        connection.create_window(token)?;
        Ok(connection)
    }

    /// Connects to the server of `dir` (see [`connect`]) and greets it. The window of
    /// the connection is yet to be created or attached.
    ///
    /// A server of an older version is first handed over to the binary of this window
    /// (`Upgrade`, see [`super::server`]), and the window connects again. A server that
    /// cannot hand over, or is still older afterwards, is used as it is.
    pub fn open(dir: &Path, launcher: &Launcher) -> Result<Self, ConnectError> {
        Self::open_within(dir, launcher, HANDSHAKE_TIMEOUT)
    }

    /// Connects as [`Connection::open`] does, for a window left on the server: it may be
    /// handing over to another binary, and greets once that one runs.
    pub fn reopen(dir: &Path, launcher: &Launcher) -> Result<Self, ConnectError> {
        Self::open_within(dir, launcher, UPGRADE_TIMEOUT)
    }

    /// Connects (see [`Connection::open`]) to a server that greets within `timeout`.
    fn open_within(
        dir: &Path,
        launcher: &Launcher,
        timeout: Duration,
    ) -> Result<Self, ConnectError> {
        let own = crate::update::current_version();
        let (mut stream, mut hello) = greet(dir, launcher, timeout)?;
        let server = ServerIdentity::read(dir);
        if upgradable(&hello, &own) {
            log::info!(
                "handing the multiplexing server {} over to this binary",
                hello.version
            );
            hand_over(stream, &launcher.program)?;
            let (again, greeted) = greet(dir, launcher, UPGRADE_TIMEOUT)?;
            hello = greeted;
            if upgradable(&hello, &own) {
                log::warn!(
                    "the multiplexing server is still of version {}",
                    hello.version
                );
            }
            stream = again;
        }
        stream
            .set_read_timeout(Some(HANDSHAKE_TIMEOUT))
            .map_err(ConnectError::Unreachable)?;
        say_hello(&mut stream)?;
        let reader = stream.try_clone().map_err(ConnectError::Unreachable)?;
        let inner = Arc::new(Inner {
            writer: Mutex::new(stream),
            window: Mutex::new(None),
            control: Mutex::new(None),
            control_turn: Mutex::new(()),
            next_request: AtomicU64::new(0),
            panes: Mutex::new(HashMap::new()),
            uuids: Mutex::new(HashMap::new()),
            commands: Mutex::new(None),
            watching: Mutex::new(WatchingSlot::default()),
            offers: Mutex::new(None),
            pending: Mutex::new(HashMap::new()),
            keeps: hello.handoff_format >= KEEP_HANDOFF_FORMAT,
            moves: hello.handoff_format >= MOVE_HANDOFF_FORMAT,
            keep_turn: Mutex::new(()),
            closed: AtomicBool::new(false),
            interrupted: AtomicBool::new(false),
            server,
        });
        let thread = inner.clone();
        alacritty_terminal::thread::spawn_named("mux reader", move || thread.run(reader));
        Ok(Self { inner })
    }

    /// Creates the server window of this connection, empty. `token` is the one given by
    /// the `graphene ctl` that started this window.
    pub fn create_window(&self, token: Option<Uuid>) -> Result<WindowId, ConnectError> {
        match self.inner.control(&ClientMessage::CreateWindow { token })? {
            ServerMessage::WindowCreated { window, .. } => {
                *lock(&self.inner.window) = Some(window);
                Ok(window)
            }
            other => Err(unexpected(&other)),
        }
    }

    /// The server windows no window is attached to, most recently detached first.
    pub fn list_detached(&self) -> Result<Vec<DetachedWindow>, ConnectError> {
        match self.inner.control(&ClientMessage::ListDetached)? {
            ServerMessage::Windows { windows } => Ok(windows),
            other => Err(unexpected(&other)),
        }
    }

    /// Takes `output` for the output of `pane`, a pane of a detached window about to be
    /// attached: its journal is replayed into it.
    pub fn adopt(&self, pane: ServerPaneId, output: PaneOutput<L>) {
        lock(&self.inner.panes).insert(pane, Arc::new(Mutex::new(output)));
    }

    /// Attaches this connection to the detached `window`, whose panes were adopted
    /// (see [`Connection::adopt`]). Returns the panes still running, whose journals
    /// follow; the other adopted panes are forgotten. The error says why the window
    /// cannot be attached (taken by another window meanwhile, gone): every adopted pane
    /// is forgotten then.
    pub fn attach(&self, window: WindowId) -> Result<Vec<ServerPaneId>, String> {
        let answer = self
            .inner
            .control(&ClientMessage::Attach { window })
            .map_err(|error| error.to_string());
        let result = match answer {
            Ok(ServerMessage::Attached {
                window: attached,
                result,
            }) if attached == window => result,
            Ok(other) => Err(format!("unexpected answer {other:?}")),
            Err(error) => Err(error),
        };
        // Each pane answers with the size its output was recorded at: the reader
        // thread keeps it in the pane output while the answer passes by, since the
        // replays follow on that thread (issue #461); only the panes are kept here.
        let result = result.map(|attached| {
            attached
                .panes
                .into_iter()
                .map(|pane| pane.pane)
                .collect::<Vec<_>>()
        });
        let mut panes = lock(&self.inner.panes);
        match &result {
            Ok(running) => {
                panes.retain(|pane, _| running.contains(pane));
                *lock(&self.inner.window) = Some(window);
            }
            Err(_) => panes.clear(),
        }
        result
    }

    /// Whether the server can move panes between windows: the moves are not offered
    /// otherwise.
    pub fn can_move(&self) -> bool {
        self.inner.moves
    }

    /// The other attached windows that panes can be moved to, none when the server
    /// cannot move them (see [`Connection::can_move`]).
    pub fn list_windows(&self) -> Result<Vec<OtherWindow>, ConnectError> {
        if !self.inner.moves {
            return Ok(Vec::new());
        }
        match self.inner.control(&ClientMessage::ListWindows)? {
            ServerMessage::OtherWindows { windows } => Ok(windows),
            other => Err(unexpected(&other)),
        }
    }

    /// Moves `panes` of this window into a new detached window of layout blob `layout`,
    /// offered to the window `to` when given, and returns it: without `to`, it is for a
    /// new window to attach. The programs go on. The terminals of the panes are then to
    /// be released ([`Connection::release`]), never closed. The error says why nothing
    /// moved.
    pub fn move_panes(
        &self,
        panes: Vec<ServerPaneId>,
        layout: String,
        to: Option<WindowId>,
    ) -> Result<WindowId, String> {
        if !self.inner.moves {
            return Err(NO_MOVES.to_owned());
        }
        let message = ClientMessage::MovePanes { panes, layout, to };
        match self.inner.control_within(&message, MOVE_TIMEOUT) {
            Ok(ServerMessage::Moved { result }) => result,
            Ok(other) => Err(format!("unexpected answer {other:?}")),
            Err(error) => Err(error.to_string()),
        }
    }

    /// Takes the `panes` of the offered `window` into the window of this connection,
    /// once each was adopted (see [`Connection::adopt`]). Returns those still running,
    /// whose journals follow; the others are forgotten. The error says why the window
    /// cannot be taken (gone, or attached meanwhile): `panes` are forgotten then, and
    /// their terminals are to be released, not closed. The panes this window already
    /// had are left alone either way.
    pub fn merge(
        &self,
        window: WindowId,
        panes: &[ServerPaneId],
    ) -> Result<Vec<ServerPaneId>, String> {
        let answer = if self.inner.moves {
            self.inner
                .control_within(&ClientMessage::Merge { window }, MOVE_TIMEOUT)
                .map_err(|error| error.to_string())
        } else {
            Err(NO_MOVES.to_owned())
        };
        let result = match answer {
            Ok(ServerMessage::Merged {
                window: merged,
                result,
            }) if merged == window => result,
            Ok(other) => Err(format!("unexpected answer {other:?}")),
            Err(error) => Err(error),
        };
        let result: Result<Vec<_>, _> =
            result.map(|merged| merged.panes.into_iter().map(|pane| pane.pane).collect());
        let mut outputs = lock(&self.inner.panes);
        for pane in panes {
            if !result.as_ref().is_ok_and(|running| running.contains(pane)) {
                outputs.remove(pane);
            }
        }
        result
    }

    /// Forgets the output of `pane`, moved to another window, without stopping its
    /// program.
    pub fn release(&self, pane: ServerPaneId) {
        lock(&self.inner.panes).remove(&pane);
        lock(&self.inner.uuids).remove(&pane);
    }

    /// Has `handler` take the windows that others offer to this one, to merge them
    /// ([`Connection::merge`]). One offered before stays detached.
    pub fn on_offered(&self, handler: impl Fn(DetachedWindow) + Send + 'static) {
        *lock(&self.inner.offers) = Some(Box::new(handler));
    }

    /// Sends the ranges of output `pane` keeps for a later replay when those of its
    /// `timeline` changed, for a server that takes them.
    pub fn sync_keep(&self, pane: ServerPaneId, timeline: &Mutex<Timeline>) {
        self.inner.sync_keep(pane, timeline);
    }

    /// Writes the layout blob of the window, given back with it once detached.
    pub fn set_layout(&self, layout: String) {
        self.inner.send(&ClientMessage::SetLayout { layout });
    }

    /// Leaves the window to the server: its programs go on, for a later window to
    /// attach it.
    pub fn detach(&self) {
        self.inner.send(&ClientMessage::Detach);
    }

    /// Leaves the window to the server, as [`Connection::detach`] does, with its last
    /// `layout`, for the process that takes its place. `false` when the server cannot be
    /// told: it is gone, and the window with it. A connection the server already closed
    /// counts as left: the server detached the window itself.
    pub fn leave(&self, layout: String) -> bool {
        self.inner.closed.load(Ordering::Acquire)
            || (self.inner.send(&ClientMessage::SetLayout { layout })
                && self.inner.send(&ClientMessage::Detach))
    }

    /// Whether the server closed the connection while programs of the window ran: it
    /// handed over to another binary, or it is gone. Already known when the panes end
    /// for this reason.
    pub fn interrupted(&self) -> bool {
        self.inner.interrupted.load(Ordering::Acquire)
    }

    /// Whether the server of `dir` is the one this connection was opened to, which a
    /// handover to another binary leaves in place. `false` when it is another one (it
    /// crashed and a new one started) or when either identity is unknown.
    pub fn same_server(&self, dir: &Path) -> bool {
        ServerIdentity::same(self.inner.server, ServerIdentity::read(dir))
    }

    /// Asks the server to hand over to the binary `exe`, on the connection of this
    /// window, and does not wait for an answer: the server closes the connection either
    /// way, `exec` when it hands over, and the connection of the asker only when it
    /// gives up. The panes then end with the connection (see [`Connection::interrupted`]),
    /// and the window follows the server. Returns whether the request was written.
    pub fn upgrade(&self, exe: &Path) -> bool {
        self.inner.send(&ClientMessage::Upgrade {
            exe: exe.to_owned(),
        })
    }

    /// Has `handler` take the actions of the remote control. Those that came before are
    /// refused.
    pub fn on_command(&self, handler: impl Fn(ControlCommand) + Send + 'static) {
        *lock(&self.inner.commands) = Some(Box::new(handler));
    }

    /// Answers the [`ControlCommand`] numbered `request`.
    pub fn command_done(&self, request: u64, result: Result<Reply, ControlError>) {
        self.inner
            .send(&ClientMessage::CommandDone { request, result });
    }

    /// Has `handler` told whether the server wants the events of the window, at once when
    /// it already said so: the window is created before it can take them.
    pub fn on_watching(&self, handler: impl Fn(Watching) + Send + 'static) {
        let mut slot = lock(&self.inner.watching);
        if let Some(last) = slot.last {
            handler(last);
        }
        slot.handler = Some(Box::new(handler));
    }

    /// Tells the server what happened in the window, which it asked for
    /// ([`Connection::on_watching`]).
    pub fn tell(&self, change: Change) {
        let window = Uuid::nil();
        self.inner
            .send(&ClientMessage::Event(ControlEvent { change, window }));
    }

    /// The id of `pane` shown to the user, `None` when the server is too old to tell.
    pub fn pane_uuid(&self, pane: ServerPaneId) -> Option<Uuid> {
        lock(&self.inner.uuids).get(&pane).copied()
    }

    /// The server window of this connection, once created or attached.
    pub fn window(&self) -> Option<WindowId> {
        *lock(&self.inner.window)
    }

    /// Starts `program` with `args`, the variables `env`, in `cwd`, on a PTY of `size`,
    /// its output parsed into `output`. The error says why it did not start.
    pub fn spawn(
        &self,
        program: String,
        args: Vec<String>,
        env: Vec<(String, String)>,
        cwd: Option<PathBuf>,
        size: WindowSize,
        output: PaneOutput<L>,
    ) -> Result<ServerPaneId, String> {
        let Some(window) = self.window() else {
            return Err("the window is not open on the multiplexing server".to_owned());
        };
        let (reply, answer) = mpsc::sync_channel(1);
        let request = self.inner.request(Pending::Spawn {
            output: Arc::new(Mutex::new(output)),
            reply,
        });
        self.inner.send(&ClientMessage::Spawn(Spawn {
            request,
            window,
            program,
            args,
            env,
            cwd,
            size: pty_size(size),
        }));
        let result = answer.recv_timeout(SPAWN_TIMEOUT);
        lock(&self.inner.pending).remove(&request);
        result.unwrap_or_else(|_| Err("the multiplexing server did not answer".to_owned()))
    }

    /// Sends `bytes` to the program of `pane`.
    pub fn input(&self, pane: ServerPaneId, bytes: Vec<u8>) {
        self.inner.send(&ClientMessage::Input { pane, bytes });
    }

    /// Resizes the PTY of `pane`; the kitty placements follow the new cell size.
    pub fn resize(&self, pane: ServerPaneId, size: WindowSize) {
        if let Some(output) = self.inner.pane(pane) {
            let mut output = lock(&output);
            output.size = size;
            output
                .reader
                .set_cell_size(size.cell_width, size.cell_height);
        }
        self.inner.send(&ClientMessage::Resize {
            pane,
            size: pty_size(size),
        });
    }

    /// Stops the program of `pane` and forgets its output.
    pub fn close_pane(&self, pane: ServerPaneId) {
        lock(&self.inner.panes).remove(&pane);
        lock(&self.inner.uuids).remove(&pane);
        self.inner.send(&ClientMessage::ClosePane { pane });
    }

    /// Stops every program of the window: the window closes for good.
    pub fn close_window(&self) {
        self.inner.send(&ClientMessage::CloseWindow);
    }

    /// The program in the foreground of `pane`, `None` when it is the shell, or when the
    /// server does not answer in time.
    pub fn foreground(&self, pane: ServerPaneId) -> Option<ForegroundProgram> {
        let (reply, answer) = mpsc::sync_channel(1);
        let request = self.inner.request(Pending::Foreground(reply));
        self.inner
            .send(&ClientMessage::QueryForeground { request, pane });
        self.inner.answer(request, &answer).flatten()
    }

    /// The foreground program of `pane` last read into `cache`, without waiting, as
    /// [`Connection::cached_dir`] does: `None` until the server answered, then
    /// `Some(None)` when it is the shell.
    pub fn cached_foreground(
        &self,
        pane: ServerPaneId,
        cache: &Arc<ForegroundCache>,
        listener: &L,
    ) -> Option<Option<ForegroundProgram>> {
        let (read_at, value) = lock(&cache.value).clone();
        let stale = read_at.is_none_or(|at| at.elapsed() >= DIR_FRESHNESS);
        if stale && !cache.asked.swap(true, Ordering::AcqRel) {
            let request = self.inner.request(Pending::ForegroundCache {
                cache: cache.clone(),
                listener: listener.clone(),
            });
            self.inner
                .send(&ClientMessage::QueryForeground { request, pane });
        }
        value
    }

    /// The current directory of the program of `pane`, asked now.
    pub fn current_dir(&self, pane: ServerPaneId) -> Option<PathBuf> {
        let (reply, answer) = mpsc::sync_channel(1);
        let request = self.inner.request(Pending::Cwd(reply));
        self.inner.send(&ClientMessage::QueryCwd { request, pane });
        self.inner.answer(request, &answer).flatten()
    }

    /// The current directory of `pane` last read into `cache`, without waiting: when
    /// it is older than [`DIR_FRESHNESS`], it is asked again in the background and
    /// `listener` gets a `Wakeup` once the answer changes it.
    pub fn cached_dir(
        &self,
        pane: ServerPaneId,
        cache: &Arc<DirCache>,
        listener: &L,
    ) -> Option<PathBuf> {
        let (read_at, value) = lock(&cache.value).clone();
        let stale = read_at.is_none_or(|at| at.elapsed() >= DIR_FRESHNESS);
        if stale && !cache.asked.swap(true, Ordering::AcqRel) {
            let request = self.inner.request(Pending::DirCache {
                cache: cache.clone(),
                listener: listener.clone(),
            });
            self.inner.send(&ClientMessage::QueryCwd { request, pane });
        }
        value
    }
}

impl<L: EventListener> Drop for Connection<L> {
    fn drop(&mut self) {
        // Ends the reader thread, which holds the other half of the socket.
        #[expect(
            clippy::let_underscore_must_use,
            reason = "the socket may already be closed"
        )]
        let _ = lock(&self.inner.writer).shutdown(Shutdown::Both);
    }
}

impl<L: EventListener + Clone> Inner<L> {
    /// Sends `message`; returns whether it was written.
    fn send(&self, message: &ClientMessage) -> bool {
        if self.closed.load(Ordering::Acquire) {
            return false;
        }
        match write_frame(&mut *lock(&self.writer), &message.to_frame()) {
            Ok(()) => true,
            Err(error) => {
                log::warn!("multiplexing server gone: {error}");
                false
            }
        }
    }

    /// Sends the control request `message` and waits for its answer.
    fn control(&self, message: &ClientMessage) -> Result<ServerMessage, ConnectError> {
        self.control_within(message, HANDSHAKE_TIMEOUT)
    }

    /// [`Inner::control`], waiting `timeout` for the answer.
    fn control_within(
        &self,
        message: &ClientMessage,
        timeout: Duration,
    ) -> Result<ServerMessage, ConnectError> {
        let _turn = lock(&self.control_turn);
        let (reply, answer) = mpsc::sync_channel(1);
        *lock(&self.control) = Some(reply);
        self.send(message);
        let result = answer.recv_timeout(timeout);
        *lock(&self.control) = None;
        result.map_err(|_| ConnectError::Unreachable(io::ErrorKind::TimedOut.into()))
    }

    /// Hands `message`, the answer to a control request, to the thread waiting for it.
    fn control_answered(&self, message: ServerMessage) {
        match lock(&self.control).take() {
            Some(reply) => {
                #[expect(
                    clippy::let_underscore_must_use,
                    reason = "the requester may have given up after its timeout"
                )]
                let _ = reply.try_send(message);
            }
            None => log::debug!("unexpected message of the multiplexing server: {message:?}"),
        }
    }

    fn request(&self, pending: Pending<L>) -> u64 {
        let request = self.next_request.fetch_add(1, Ordering::Relaxed) + 1;
        lock(&self.pending).insert(request, pending);
        request
    }

    /// Waits for the answer to `request`, `None` when it does not come in time.
    fn answer<T>(&self, request: u64, answer: &mpsc::Receiver<T>) -> Option<T> {
        let value = answer
            .recv_timeout(QUERY_TIMEOUT)
            .inspect_err(|error| {
                log::debug!("no answer of the multiplexing server to request {request}: {error}");
            })
            .ok();
        lock(&self.pending).remove(&request);
        value
    }

    fn pane(&self, pane: ServerPaneId) -> Option<Arc<Mutex<PaneOutput<L>>>> {
        lock(&self.panes).get(&pane).cloned()
    }

    /// The reader thread: handles the frames of the server until the socket closes.
    fn run(self: Arc<Self>, mut stream: UnixStream) {
        let mut decoder = FrameDecoder::new();
        let mut buf = vec![0u8; READ_CHUNK];
        'read: loop {
            // Wakes up when a synchronized update must be flushed.
            let timeout = self.sync_deadline().map(|deadline| {
                deadline
                    .saturating_duration_since(Instant::now())
                    .max(Duration::from_millis(1))
            });
            if let Err(error) = stream.set_read_timeout(timeout) {
                log::warn!("multiplexing socket: {error}");
                break;
            }
            match stream.read(&mut buf) {
                Ok(0) => break,
                Ok(read) => decoder.push(&buf[..read]),
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) => {}
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => {
                    log::warn!("multiplexing socket: {error}");
                    break;
                }
            }
            loop {
                match decoder.next_frame().and_then(|frame| {
                    frame
                        .map(|frame| ServerMessage::from_frame(&frame))
                        .transpose()
                }) {
                    Ok(Some(message)) => self.handle(message),
                    Ok(None) => break,
                    Err(error) => {
                        log::warn!("invalid message of the multiplexing server: {error}");
                        break 'read;
                    }
                }
            }
            self.flush_timed_out_syncs();
        }
        self.disconnected();
    }

    /// See [`Connection::sync_keep`].
    fn sync_keep(&self, pane: ServerPaneId, timeline: &Mutex<Timeline>) {
        if !self.keeps {
            return;
        }
        let _turn = lock(&self.keep_turn);
        let ranges = lock(timeline).take_keep();
        if let Some(ranges) = ranges {
            self.send(&ClientMessage::Keep { pane, ranges });
        }
    }

    /// Sends back what parsing the output of `pane` gave: the replies to the program,
    /// then the images rewritten in line, then the ranges to keep, then the trim, whose
    /// offsets count the images.
    fn send_parsed(&self, pane: ServerPaneId, timeline: &Mutex<Timeline>, parsed: Parsed) {
        if !parsed.replies.is_empty() {
            self.send(&ClientMessage::Input {
                pane,
                bytes: parsed.replies,
            });
        }
        for OutputPatch { start, end, bytes } in parsed.patches {
            self.send(&ClientMessage::Patch {
                pane,
                start,
                end,
                bytes,
            });
        }
        self.sync_keep(pane, timeline);
        if let Some(offset) = parsed.trim {
            self.send(&ClientMessage::Trim { pane, offset });
        }
    }

    #[expect(clippy::too_many_lines, reason = "one arm per protocol message")]
    fn handle(&self, message: ServerMessage) {
        match message {
            ServerMessage::Output { pane, bytes } => {
                let Some(output) = self.pane(pane) else {
                    return;
                };
                let (parsed, timeline) = {
                    let mut output = lock(&output);
                    (output.parse(&bytes), output.timeline.clone())
                };
                self.send_parsed(pane, &timeline, parsed);
            }
            ServerMessage::Replay {
                pane,
                from_offset,
                truncated,
                bytes,
            } => {
                let Some(output) = self.pane(pane) else {
                    return;
                };
                let mut output = lock(&output);
                let parsed = output.replay(from_offset, truncated, &bytes);
                // The real size, and a `SIGWINCH` from the server: full-screen programs
                // draw their screen again.
                let size = pty_size(output.size);
                let timeline = output.timeline.clone();
                drop(output);
                self.send(&ClientMessage::Resize { pane, size });
                self.send_parsed(pane, &timeline, parsed);
            }
            ServerMessage::ReplayKept { pane, start, bytes } => {
                if let Some(output) = self.pane(pane) {
                    lock(&output).replay_kept(start, &bytes);
                }
            }
            message @ (ServerMessage::Windows { .. }
            | ServerMessage::WindowCreated { .. }
            | ServerMessage::OtherWindows { .. }
            | ServerMessage::Moved { .. }) => {
                self.control_answered(message);
            }
            ServerMessage::Offered { window } => match &*lock(&self.offers) {
                Some(handler) => handler(window),
                None => log::warn!("cannot take the window offered: {}", window.id.0),
            },
            ServerMessage::Merged { window, result } => {
                if let Ok(merged) = &result {
                    self.attached(&merged.panes);
                }
                self.control_answered(ServerMessage::Merged { window, result });
            }
            ServerMessage::Attached { window, result } => {
                if let Ok(attached) = &result {
                    self.attached(&attached.panes);
                }
                self.control_answered(ServerMessage::Attached { window, result });
            }
            ServerMessage::PaneExited { pane, status } => {
                let output = lock(&self.panes).remove(&pane);
                if let Some(output) = output {
                    lock(&output).exited(status);
                }
            }
            ServerMessage::Spawned { request, result } => {
                let pending = lock(&self.pending).remove(&request);
                if let Ok(spawned) = &result {
                    self.identify(spawned.pane, spawned.uuid);
                }
                let result = result.map(|spawned| spawned.pane);
                if let Some(Pending::Spawn { output, reply }) = pending {
                    if let Ok(pane) = result {
                        lock(&self.panes).insert(pane, output);
                    }
                    #[expect(
                        clippy::let_underscore_must_use,
                        reason = "the requester may have given up after its timeout"
                    )]
                    let _ = reply.try_send(result);
                }
            }
            ServerMessage::Foreground { request, program } => {
                let pending = lock(&self.pending).remove(&request);
                match pending {
                    Some(Pending::Foreground(reply)) => {
                        #[expect(
                            clippy::let_underscore_must_use,
                            reason = "the requester may have given up after its timeout"
                        )]
                        let _ = reply.try_send(program);
                    }
                    Some(Pending::ForegroundCache { cache, listener }) => {
                        let changed = {
                            let mut value = lock(&cache.value);
                            let program = Some(program);
                            let changed = value.1 != program;
                            *value = (Some(Instant::now()), program);
                            changed
                        };
                        cache.asked.store(false, Ordering::Release);
                        if changed {
                            listener.send_event(Event::Wakeup);
                        }
                    }
                    _ => {}
                }
            }
            ServerMessage::Cwd { request, path } => {
                let pending = lock(&self.pending).remove(&request);
                self.dir_answered(pending, path);
            }
            ServerMessage::Command {
                request,
                action,
                target,
            } => match &*lock(&self.commands) {
                Some(handler) => handler(ControlCommand {
                    request,
                    action,
                    target,
                }),
                None => {
                    self.send(&ClientMessage::CommandDone {
                        request,
                        result: Err(ControlError::Unsupported),
                    });
                }
            },
            ServerMessage::Watching { on, opened } => {
                let watching = Watching { on, opened };
                let mut slot = lock(&self.watching);
                slot.last = Some(watching);
                if let Some(handler) = &slot.handler {
                    handler(watching);
                }
            }
            other => log::debug!("unexpected message of the multiplexing server: {other:?}"),
        }
    }

    /// Records what the server tells of each of `panes` this window takes, before their
    /// answer wakes the thread that asked for them: the replays follow on the reader
    /// thread and would race it otherwise. The size a journal was recorded at goes to
    /// the pane output; a size the server does not know (`cols = 0`, or an old server
    /// that sends none) reads as no recorded size, and the replay runs in the grid of
    /// the pane as before (issue #461).
    fn attached(&self, panes: &[AttachedPane]) {
        for AttachedPane { pane, uuid, .. } in panes {
            self.identify(*pane, *uuid);
        }
        let outputs = lock(&self.panes);
        for AttachedPane { pane, size, .. } in panes {
            if let Some(output) = outputs.get(pane) {
                lock(output).recorded = (size.cols != 0).then(|| window_size(*size));
            }
        }
    }

    /// Records the id of `pane` shown to the user, nil from a server too old to tell.
    fn identify(&self, pane: ServerPaneId, uuid: Uuid) {
        if !uuid.is_nil() {
            lock(&self.uuids).insert(pane, uuid);
        }
    }

    /// Hands the current directory `path` to the request that asked for it.
    fn dir_answered(&self, pending: Option<Pending<L>>, path: Option<PathBuf>) {
        match pending {
            Some(Pending::Cwd(reply)) => {
                #[expect(
                    clippy::let_underscore_must_use,
                    reason = "the requester may have given up after its timeout"
                )]
                let _ = reply.try_send(path);
            }
            Some(Pending::DirCache { cache, listener }) => {
                let changed = {
                    let mut value = lock(&cache.value);
                    let changed = value.1 != path;
                    *value = (Some(Instant::now()), path);
                    changed
                };
                cache.asked.store(false, Ordering::Release);
                if changed {
                    listener.send_event(Event::Wakeup);
                }
            }
            _ => {}
        }
    }

    /// The earliest timeout of a synchronized update in progress.
    fn sync_deadline(&self) -> Option<Instant> {
        let panes: Vec<_> = lock(&self.panes).values().cloned().collect();
        panes
            .iter()
            .flat_map(|output| {
                let reader = &lock(output).reader;
                [reader.sync_deadline(), reader.tmux_sync_deadline()]
            })
            .flatten()
            .min()
    }

    fn flush_timed_out_syncs(&self) {
        let now = Instant::now();
        let panes: Vec<_> = lock(&self.panes)
            .iter()
            .map(|(pane, output)| (*pane, output.clone()))
            .collect();
        for (pane, output) in panes {
            let mut output = lock(&output);
            output.reader.end_tmux_syncs(now);
            if output
                .reader
                .sync_deadline()
                .is_some_and(|deadline| deadline <= now)
            {
                output.stop_sync();
                // The bytes released may have ended a command.
                let timeline = output.timeline.clone();
                drop(output);
                self.sync_keep(pane, &timeline);
            }
        }
    }

    /// The server is gone, and with it every program, or it handed over to another
    /// binary: the panes end.
    fn disconnected(&self) {
        self.closed.store(true, Ordering::Release);
        lock(&self.pending).clear();
        lock(&self.control).take();
        let panes: Vec<_> = lock(&self.panes)
            .drain()
            .map(|(_, output)| output)
            .collect();
        if !panes.is_empty() {
            log::warn!("the multiplexing server closed the connection");
            self.interrupted.store(true, Ordering::Release);
        }
        for output in panes {
            lock(&output).exited(None);
        }
    }
}

fn pty_size(size: WindowSize) -> PtySize {
    PtySize {
        cols: size.num_cols,
        rows: size.num_lines,
        cell_width: size.cell_width,
        cell_height: size.cell_height,
    }
}

/// The [`WindowSize`] of the size a pane's PTY had when its output was recorded,
/// the inverse of [`pty_size`].
fn window_size(size: PtySize) -> WindowSize {
    WindowSize {
        num_cols: size.cols,
        num_lines: size.rows,
        cell_width: size.cell_width,
        cell_height: size.cell_height,
    }
}

pub(super) fn send(stream: &mut UnixStream, message: &ClientMessage) -> Result<(), ConnectError> {
    write_frame(stream, &message.to_frame()).map_err(ConnectError::Unreachable)
}

pub(super) fn receive(stream: &mut UnixStream) -> Result<ServerMessage, ConnectError> {
    match read_frame(stream)? {
        Some(frame) => Ok(ServerMessage::from_frame(&frame)?),
        None => Err(ConnectError::Unreachable(
            io::ErrorKind::UnexpectedEof.into(),
        )),
    }
}

pub(super) fn unexpected(message: &ServerMessage) -> ConnectError {
    ConnectError::Protocol(ProtocolError::Io(io::Error::other(format!(
        "unexpected {message:?}"
    ))))
}

#[cfg(test)]
mod tests;

/// A pane on the server without window, for the integration tests of the remote
/// backend. Not a stable API.
pub mod testing;
