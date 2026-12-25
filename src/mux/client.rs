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
    KEEP_HANDOFF_FORMAT, ProtocolError, PtySize, ServerMessage, ServerPaneId, Spawn, WindowId,
    read_frame, write_frame,
};
use super::server::{HANDOFF_FORMAT, socket_path};
use crate::terminal::pty::{OutputPatch, OutputReader};
use crate::terminal::tmux::detect::starts_inside;
use crate::timeline::Timeline;

/// How long a window waits for a server it started to listen.
pub const CONNECT_WAIT: Duration = Duration::from_secs(1);
/// How long the greeting, the creation of the window or its attachment may take.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(1);
/// How long a server handing over to the binary of this window may take to close the
/// connection, and the new binary to greet the window: it reads back every journal.
const UPGRADE_TIMEOUT: Duration = Duration::from_secs(5);
/// How long the observation connection of [`restart_server`] may take to show that the
/// server ran its new binary, once the command connection closed.
const RESTART_GRACE: Duration = Duration::from_millis(500);
/// The full reset that starts the replay of a journal cut by its size cap.
const FULL_RESET: &[u8] = b"\x1bc";
/// Leaves the alternate screen, at the end of a replayed range that did not.
const LEAVE_ALTERNATE_SCREEN: &[u8] = b"\x1b[?1049l";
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
    /// and the timeline is given the saved bookmarks, before the first byte.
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
    /// `CreateWindow`, `Attach`), which carry no request number: one at a time.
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
    pending: Mutex<HashMap<u64, Pending<L>>>,
    /// The server takes [`ClientMessage::Keep`].
    keeps: bool,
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
            pending: Mutex::new(HashMap::new()),
            keeps: hello.handoff_format >= KEEP_HANDOFF_FORMAT,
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
        let _turn = lock(&self.control_turn);
        let (reply, answer) = mpsc::sync_channel(1);
        *lock(&self.control) = Some(reply);
        self.send(message);
        let result = answer.recv_timeout(HANDSHAKE_TIMEOUT);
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
            message @ (ServerMessage::Windows { .. } | ServerMessage::WindowCreated { .. }) => {
                self.control_answered(message);
            }
            ServerMessage::Attached { window, result } => {
                // The size each pane's journal was recorded at, kept before the
                // answer wakes the thread that asked for it: the replays follow
                // on this same reader thread and would race it otherwise. A
                // size the server does not know (`cols = 0`, or an old server
                // that sends none) reads as no recorded size, and the replay
                // runs in the grid of the pane as before (issue #461).
                if let Ok(attached) = &result {
                    for AttachedPane { pane, uuid, .. } in &attached.panes {
                        self.identify(*pane, *uuid);
                    }
                    let outputs = lock(&self.panes);
                    for AttachedPane { pane, size, .. } in &attached.panes {
                        if let Some(output) = outputs.get(pane) {
                            lock(output).recorded = (size.cols != 0).then(|| window_size(*size));
                        }
                    }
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
mod tests {
    use super::*;

    fn identity(ino: u64, mtime_ns: i64) -> Option<ServerIdentity> {
        Some(ServerIdentity {
            dev: 1,
            ino,
            mtime_s: 10,
            mtime_ns,
        })
    }

    #[test]
    fn a_server_identity_needs_both_sides_known_and_equal() {
        assert!(ServerIdentity::same(identity(5, 1), identity(5, 1)));
        // A reused inode, bound again at another time.
        assert!(!ServerIdentity::same(identity(5, 1), identity(5, 2)));
        assert!(!ServerIdentity::same(identity(5, 1), identity(6, 1)));
        assert!(!ServerIdentity::same(None, identity(5, 1)));
        assert!(!ServerIdentity::same(identity(5, 1), None));
        assert!(!ServerIdentity::same(None, None));
    }

    #[test]
    fn no_socket_means_an_unknown_server_identity() {
        let dir = std::env::temp_dir().join(format!("graphene-identity-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(ServerIdentity::read(&dir), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn only_a_newer_server_is_left_alone() {
        let own = Version::parse("0.12.0-dev.20261128120000").unwrap();
        assert!(newer("0.12.0-dev.20261128130000", &own));
        assert!(newer("0.13.0", &own));
        assert!(!newer("0.12.0-dev.20261128120000", &own));
        assert!(!newer("0.12.0-dev.20261127120000", &own));
        assert!(!newer("not a version", &own));
    }

    #[test]
    fn only_an_older_server_that_can_hand_over_is_upgraded() {
        let own = Version::parse("0.12.0").unwrap();
        let hello = |version: &str, handoff_format| Hello {
            version: version.into(),
            handoff_format,
        };
        assert!(upgradable(&hello("0.11.0", 1), &own));
        assert!(upgradable(&hello("0.12.0-dev.20261128120000", 1), &own));
        // Same version, newer, or not a version.
        assert!(!upgradable(&hello("0.12.0", 1), &own));
        assert!(!upgradable(&hello("0.13.0", 1), &own));
        assert!(!upgradable(&hello("not a version", 1), &own));
        // A server that cannot hand over, or writes a format this binary cannot read.
        assert!(!upgradable(&hello("0.11.0", 0), &own));
        assert!(!upgradable(&hello("0.11.0", HANDOFF_FORMAT + 1), &own));
    }

    /// A fake server of version `version` on the socket of `dir`: it greets, takes the
    /// `Hello` and the `Upgrade` of the window, then closes the connection and greets
    /// the next one as `then`. Returns the messages the window sent.
    fn old_server(
        dir: &Path,
        version: &'static str,
        then: &'static str,
    ) -> std::thread::JoinHandle<Vec<ClientMessage>> {
        let listener = std::os::unix::net::UnixListener::bind(socket_path(dir)).unwrap();
        std::thread::spawn(move || {
            let mut received = Vec::new();
            for version in [version, then] {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                write_frame(
                    &mut stream,
                    &ServerMessage::Hello(Hello {
                        version: version.into(),
                        handoff_format: HANDOFF_FORMAT,
                    })
                    .to_frame(),
                )
                .unwrap();
                let hello = read_frame(&mut stream).unwrap().unwrap();
                received.push(ClientMessage::from_frame(&hello).unwrap());
                if version == then {
                    return received;
                }
                let upgrade = read_frame(&mut stream).unwrap().unwrap();
                received.push(ClientMessage::from_frame(&upgrade).unwrap());
            }
            received
        })
    }

    #[test]
    fn a_server_that_cannot_keep_ranges_is_not_told_any() {
        #[derive(Clone)]
        struct Nothing;
        impl EventListener for Nothing {
            fn send_event(&self, _: Event) {}
        }
        for (handoff_format, told) in [
            (KEEP_HANDOFF_FORMAT - 1, false),
            (KEEP_HANDOFF_FORMAT, true),
        ] {
            let dir = fake_dir(&format!("keep-{handoff_format}"));
            let listener = std::os::unix::net::UnixListener::bind(socket_path(&dir)).unwrap();
            let server = std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                write_frame(
                    &mut stream,
                    &ServerMessage::Hello(Hello {
                        version: crate::VERSION.to_owned(),
                        handoff_format,
                    })
                    .to_frame(),
                )
                .unwrap();
                assert!(matches!(read_message(&mut stream), ClientMessage::Hello(_)));
                read_message(&mut stream)
            });
            let connection = Connection::<Nothing>::open(&dir, &launcher()).unwrap();
            let timeline = Mutex::new(Timeline::new(10));
            {
                let mut timeline = lock(&timeline);
                timeline.set_replaying(true);
                timeline.set_replaying(false);
            }
            connection.sync_keep(ServerPaneId(1), &timeline);
            connection.detach();
            let message = server.join().unwrap();
            assert_eq!(
                matches!(message, ClientMessage::Keep { .. }),
                told,
                "{message:?}"
            );
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }

    #[test]
    fn an_older_server_is_handed_over_to_the_binary_of_the_window() {
        let dir = std::env::temp_dir().join(format!("gmux-upgrade-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let server = old_server(&dir, "0.0.1", crate::VERSION);
        let launcher = Launcher {
            program: PathBuf::from("/opt/graphene/new"),
            env: Vec::new(),
        };
        #[derive(Clone)]
        struct Quiet;
        impl EventListener for Quiet {
            fn send_event(&self, _: Event) {}
        }
        let connection = Connection::<Quiet>::open(&dir, &launcher).unwrap();
        let received = server.join().unwrap();
        let hello = ClientMessage::Hello(Hello {
            version: crate::VERSION.to_owned(),
            handoff_format: HANDOFF_FORMAT,
        });
        assert_eq!(
            received,
            vec![
                hello.clone(),
                ClientMessage::Upgrade {
                    exe: PathBuf::from("/opt/graphene/new"),
                },
                hello,
            ]
        );
        drop(connection);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_window_asks_the_server_to_hand_over_on_its_own_connection() {
        #[derive(Clone)]
        struct Quiet;
        impl EventListener for Quiet {
            fn send_event(&self, _: Event) {}
        }
        let dir = fake_dir("window-upgrade");
        let listener = std::os::unix::net::UnixListener::bind(socket_path(&dir)).unwrap();
        let server = std::thread::spawn(move || {
            let mut stream = accept_greeting(&listener, crate::VERSION);
            // The window greets once to read the version, then again for good.
            read_frame(&mut stream).unwrap().unwrap();
            let upgrade = read_frame(&mut stream).unwrap().unwrap();
            ClientMessage::from_frame(&upgrade).unwrap()
        });
        let connection = Connection::<Quiet>::open(&dir, &launcher()).unwrap();
        assert!(connection.upgrade(Path::new("/opt/graphene/new")));
        assert_eq!(
            server.join().unwrap(),
            ClientMessage::Upgrade {
                exe: PathBuf::from("/opt/graphene/new"),
            }
        );
        // No answer is waited for, and a closed connection reports that nothing was sent.
        connection.inner.closed.store(true, Ordering::Release);
        assert!(!connection.upgrade(Path::new("/opt/graphene/new")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A fresh runtime folder for a fake server.
    fn fake_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gmux-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn launcher() -> Launcher {
        Launcher {
            program: PathBuf::from("/opt/graphene/new"),
            env: Vec::new(),
        }
    }

    /// Accepts a connection of the fake server, greets as `version` and reads the
    /// `Hello` of the window.
    fn accept_greeting(listener: &std::os::unix::net::UnixListener, version: &str) -> UnixStream {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        write_frame(
            &mut stream,
            &ServerMessage::Hello(Hello {
                version: version.into(),
                handoff_format: HANDOFF_FORMAT,
            })
            .to_frame(),
        )
        .unwrap();
        stream
    }

    fn read_message(stream: &mut UnixStream) -> ClientMessage {
        let frame = read_frame(stream).unwrap().unwrap();
        ClientMessage::from_frame(&frame).unwrap()
    }

    #[test]
    fn a_restart_without_server_starts_nothing() {
        let dir = fake_dir("restart-none");
        // Neither a socket, nor a server: nothing is started.
        assert_eq!(
            restart_server(&dir, &launcher()),
            Ok(RestartOutcome::NoServer)
        );
        // A socket file nobody listens on is no server either.
        drop(std::os::unix::net::UnixListener::bind(socket_path(&dir)).unwrap());
        assert_eq!(
            restart_server(&dir, &launcher()),
            Ok(RestartOutcome::NoServer)
        );
        let names: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, [std::ffi::OsString::from("mux.sock")]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_server_that_runs_the_new_binary_closes_both_connections() {
        let dir = fake_dir("restart-done");
        let listener = std::os::unix::net::UnixListener::bind(socket_path(&dir)).unwrap();
        let server = std::thread::spawn(move || {
            let mut observer = accept_greeting(&listener, crate::VERSION);
            let hello = read_message(&mut observer);
            let mut command = accept_greeting(&listener, crate::VERSION);
            let received = vec![
                hello,
                read_message(&mut command),
                read_message(&mut command),
            ];
            // `exec` closes every connection, and the listener goes on.
            drop((observer, command));
            let _again = accept_greeting(&listener, crate::VERSION);
            received
        });
        assert_eq!(restart_server(&dir, &launcher()), Ok(RestartOutcome::Done));
        let hello = ClientMessage::Hello(Hello {
            version: crate::VERSION.to_owned(),
            handoff_format: HANDOFF_FORMAT,
        });
        assert_eq!(
            server.join().unwrap(),
            vec![
                hello.clone(),
                hello,
                ClientMessage::Upgrade {
                    exe: PathBuf::from("/opt/graphene/new"),
                },
            ]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_server_that_refuses_the_handover_leaves_the_observation_open() {
        let dir = fake_dir("restart-refused");
        let listener = std::os::unix::net::UnixListener::bind(socket_path(&dir)).unwrap();
        let server = std::thread::spawn(move || {
            let mut observer = accept_greeting(&listener, crate::VERSION);
            read_message(&mut observer);
            let mut command = accept_greeting(&listener, crate::VERSION);
            read_message(&mut command);
            read_message(&mut command);
            // The server closes the connection of the requester and goes on.
            drop(command);
            // The observation stays open until the window gives up.
            let mut buf = [0u8; 8];
            observer.read(&mut buf).unwrap()
        });
        assert_eq!(
            restart_server(&dir, &launcher()),
            Err("the server did not hand over".to_owned())
        );
        // The window closed its side, nobody else did before.
        assert_eq!(server.join().unwrap(), 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_observation_that_never_greeted_is_not_a_success() {
        let dir = fake_dir("restart-silent");
        let listener = std::os::unix::net::UnixListener::bind(socket_path(&dir)).unwrap();
        let server = std::thread::spawn(move || {
            // A connection closed without a `Hello` could be mistaken for an `exec`.
            drop(listener.accept().unwrap());
            // Nothing else must connect: no command connection was opened.
            listener.set_nonblocking(true).unwrap();
            std::thread::sleep(Duration::from_millis(100));
            listener.accept().is_err()
        });
        assert!(restart_server(&dir, &launcher()).is_err());
        assert!(server.join().unwrap());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_server_newer_than_the_binary_is_not_restarted() {
        let dir = fake_dir("restart-newer");
        let listener = std::os::unix::net::UnixListener::bind(socket_path(&dir)).unwrap();
        let server = std::thread::spawn(move || {
            let mut observer = accept_greeting(&listener, "999.0.0");
            // The window leaves without saying `Hello`, nor connecting again.
            let mut buf = [0u8; 8];
            let closed = observer.read(&mut buf).unwrap() == 0;
            listener.set_nonblocking(true).unwrap();
            closed && listener.accept().is_err()
        });
        let error = restart_server(&dir, &launcher()).unwrap_err();
        assert!(error.contains("newer"), "{error}");
        assert!(server.join().unwrap());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_server_that_writes_an_unreadable_handover_state_is_not_restarted() {
        let dir = fake_dir("restart-format");
        let listener = std::os::unix::net::UnixListener::bind(socket_path(&dir)).unwrap();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            write_frame(
                &mut stream,
                &ServerMessage::Hello(Hello {
                    version: crate::VERSION.into(),
                    handoff_format: HANDOFF_FORMAT + 1,
                })
                .to_frame(),
            )
            .unwrap();
            let mut buf = [0u8; 8];
            stream.read(&mut buf).unwrap()
        });
        let error = restart_server(&dir, &launcher()).unwrap_err();
        assert!(error.contains("cannot read"), "{error}");
        assert_eq!(server.join().unwrap(), 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_server_that_cannot_start_is_unreachable_at_once() {
        let dir = std::env::temp_dir().join(format!("gmux-client-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let launcher = Launcher {
            program: PathBuf::from("/nonexistent/graphene"),
            env: Vec::new(),
        };
        let started = Instant::now();
        let error = connect(&dir, &launcher).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert!(started.elapsed() < CONNECT_WAIT);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_server_that_never_listens_is_given_up_after_the_wait() {
        let dir = std::env::temp_dir().join(format!("gmux-client-wait-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // Starts, ignores `--mux` and exits: nothing ever listens. Found in `PATH`, as it
        // is `/bin/true` on Linux and `/usr/bin/true` on macOS.
        let launcher = Launcher {
            program: PathBuf::from("true"),
            env: Vec::new(),
        };
        let started = Instant::now();
        assert!(connect(&dir, &launcher).is_err());
        assert!(started.elapsed() >= CONNECT_WAIT);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn descriptors_are_closed_on_exec_from_the_first_one_given() {
        // A pipe opened by `libc::pipe`, without `O_CLOEXEC`, as a library could.
        let mut fds = [0; 2];
        // SAFETY: `fds` holds two descriptors.
        assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
        let cloexec = |fd| {
            // SAFETY: `fd` is open.
            let flags = unsafe { libc::fcntl(fd, libc::F_GETFD) };
            flags & libc::FD_CLOEXEC != 0
        };
        assert!(!cloexec(fds[0]) && !cloexec(fds[1]));
        close_on_exec_from(fds[1]);
        assert!(!cloexec(fds[0]));
        assert!(cloexec(fds[1]));
        // SAFETY: both are open and owned here.
        unsafe {
            libc::close(fds[0]);
            libc::close(fds[1]);
        }
    }

    use alacritty_terminal::term::Config;
    use alacritty_terminal::term::test::TermSize;

    use crate::mux::journal::Journal;
    use crate::renderer::graphics::ImageStore;
    use crate::terminal::tmux::command::CapturePart;
    use crate::terminal::tmux::{Gateway, GatewayHandle, Notification, PaneSink, TmuxEvent};
    use crate::timeline::PaneNotice;
    use crate::timeline::testing::{TOKEN, end, prompt, start, texts};

    /// Keeps the events of a pane, through its replay gate.
    #[derive(Clone)]
    struct Recorder {
        events: Arc<Mutex<Vec<String>>>,
        gate: ReplayGate,
    }

    impl EventListener for Recorder {
        fn send_event(&self, event: Event) {
            if let Some(event) = self.gate.filter(event) {
                lock(&self.events).push(format!("{event:?}"));
            }
        }
    }

    const SIZE: WindowSize = WindowSize {
        num_lines: 5,
        num_cols: 20,
        cell_width: 8,
        cell_height: 16,
    };

    /// A size wider than [`SIZE`]: the grid a journal was recorded in, wider
    /// than the pane that replays it.
    const WIDE: WindowSize = WindowSize {
        num_lines: 5,
        num_cols: 30,
        cell_width: 8,
        cell_height: 16,
    };

    type Images = Arc<Mutex<ImageStore>>;

    /// A fresh pane output keeping `scrollback` rows, with its events.
    fn pane(scrollback: usize) -> (PaneOutput<Recorder>, Arc<Mutex<Vec<String>>>) {
        let (output, events, _) = pane_of_size(scrollback, SIZE);
        (output, events)
    }

    /// [`pane`], with its images.
    fn pane_with_images(
        scrollback: usize,
    ) -> (PaneOutput<Recorder>, Arc<Mutex<Vec<String>>>, Images) {
        pane_of_size(scrollback, SIZE)
    }

    /// A fresh pane output of `size`, keeping `scrollback` rows, with its events
    /// and images.
    fn pane_of_size(
        scrollback: usize,
        size: WindowSize,
    ) -> (PaneOutput<Recorder>, Arc<Mutex<Vec<String>>>, Images) {
        let images = Arc::new(Mutex::new(ImageStore::new()));
        let events = Arc::new(Mutex::new(Vec::new()));
        let gate = ReplayGate::default();
        let listener = Recorder {
            events: events.clone(),
            gate: gate.clone(),
        };
        let config = Config {
            scrolling_history: scrollback,
            ..Config::default()
        };
        let dims = TermSize::new(size.num_cols as usize, size.num_lines as usize);
        let term = Term::new(config, &dims, listener.clone());
        let output = PaneOutput {
            term: Arc::new(FairMutex::new(term)),
            timeline: Arc::new(Mutex::new(Timeline::new(scrollback))),
            reader: OutputReader::new(TOKEN, images.clone(), size),
            listener,
            gate,
            size,
            recorded: None,
            folds: Vec::new(),
            bookmarks: Vec::new(),
            tmux_control: false,
        };
        (output, events, images)
    }

    /// What the pane shows: the commands, header and output texts of the finished
    /// blocks, then the live grid.
    fn shown(output: &PaneOutput<Recorder>) -> Vec<String> {
        let term = output.term.lock();
        let timeline = lock(&output.timeline);
        let mut shown = Vec::new();
        for block in timeline.blocks() {
            shown.push(format!("[{}]", block.command));
            shown.extend(texts(&block.header));
            shown.extend(texts(&block.output));
        }
        shown.extend(texts(&*term));
        shown
    }

    /// A session with blocks, an answer asked by the program (`DA`), a bell, a kitty
    /// image sent in line, the alternate screen and a title.
    fn session() -> String {
        format!(
            "{p}$ ls\r\n{}file-a\r\n{}{p}$ vim\r\n{}\x1b[?1049h\x1b[cfull\x1b[?1049l{}\
             \x1b]0;my title\x07{p}$ img\r\n{}\x1b_Ga=T,i=5,f=24,s=1,v=1;AAAA\x1b\\\x07\r\n{}{p}$ ",
            start("ls"),
            end(0),
            start("vim"),
            end(0),
            start("img"),
            end(1),
            p = prompt(),
        )
    }

    /// A stream that redraws one line in place, as a progress bar does: three
    /// frames of 30 columns, each written over the previous one.
    fn frames() -> String {
        let mut stream = String::from("$ run\r\n");
        for (fill, percent) in [(8, "33"), (16, "66"), (24, "99")] {
            stream += &format!("\r[{:<25}] {percent}", "#".repeat(fill));
        }
        stream
    }

    #[test]
    fn a_replayed_journal_rebuilds_the_remote_levels_and_drops_the_requests() {
        use crate::timeline::testing::{base64, enter, signal};

        let host = base64(b"me@prod");
        let stream = format!(
            "{}{}{}",
            signal(&format!("ssh-mode;1;{host}")),
            "$ ssh prod\r\n",
            start("ssh prod") + &enter(1, "me@prod"),
        );
        let (mut replayed, _) = pane(100);
        replayed.replay(0, false, stream.as_bytes());
        let mut timeline = lock(&replayed.timeline);
        assert!(timeline.take_ssh_events().is_empty());
        assert_eq!(timeline.current().host.as_deref(), Some("me@prod"));
    }

    #[test]
    fn a_replayed_journal_times_commands_from_the_shell_only() {
        use crate::timeline::testing::signal;

        let timed = start("a") + &signal("duration;1500") + &end(0);
        let untimed = start("b") + &end(0);
        let stream = format!("{timed}{untimed}{}", start("c"));
        let (mut replayed, _) = pane(100);
        replayed.replay(0, false, stream.as_bytes());
        // Started before the window came back, ended after.
        replayed.parse(end(0).as_bytes());
        // Run entirely live.
        replayed.parse((start("d") + &end(0)).as_bytes());

        let timeline = lock(&replayed.timeline);
        let durations: Vec<_> = timeline
            .blocks()
            .iter()
            .map(|block| block.duration)
            .collect();
        assert_eq!(
            durations[..3],
            [Some(Duration::from_millis(1500)), None, None]
        );
        assert!(durations[3].is_some());
    }

    #[test]
    fn a_replayed_match_is_never_notified_again() {
        let (configs, errors) = crate::config::parse_triggers(
            "[[trigger]]\nname = \"t\"\npattern = \"boom\"\nnotify = true\n",
        );
        assert!(errors.is_empty());
        let triggers = crate::timeline::triggers::Triggers::default()
            .updated(&configs, crate::i18n::Lang::EnUs);
        let stream = format!("{}boom\r\n", start("a"));
        let (mut replayed, _) = pane(100);
        lock(&replayed.timeline).set_triggers(triggers);
        replayed.replay(0, false, stream.as_bytes());
        replayed.parse(b"boom\r\n");
        replayed.parse(end(0).as_bytes());
        let notices = lock(&replayed.timeline).take_notices();
        assert!(
            matches!(notices[..], [PaneNotice::CommandFinished { .. }]),
            "{notices:?}"
        );
    }

    #[test]
    fn a_replayed_journal_shows_the_same_without_answering_the_program_again() {
        let stream = session();
        let (mut live, live_events) = pane(100);
        let replies = live.parse(stream.as_bytes()).replies;
        // The program got its answers the first time.
        assert!(!replies.is_empty(), "kitty reply");
        assert!(lock(&live_events).iter().any(|e| e.starts_with("PtyWrite")));
        assert!(lock(&live_events).iter().any(|e| e.starts_with("Bell")));

        let (mut replayed, recorded, images) = pane_with_images(100);
        assert_eq!(replayed.replay(0, false, stream.as_bytes()).trim, None);
        assert_eq!(shown(&replayed), shown(&live));
        assert_eq!(shown(&replayed)[0], "[ls]");
        assert!(lock(&images).get(5).is_some());
        let events = lock(&recorded).clone();
        assert!(
            !events.iter().any(|e| e.starts_with("PtyWrite")),
            "{events:?}"
        );
        assert!(!events.iter().any(|e| e.starts_with("Bell")), "{events:?}");
        let titles: Vec<_> = events.iter().filter(|e| e.starts_with("Title")).collect();
        assert_eq!(titles, ["Title(my title)"]);
        assert_eq!(events.last().map(String::as_str), Some("Wakeup"));
        // The commands replayed ended long ago: no notice of them.
        assert!(lock(&replayed.timeline).take_notices().is_empty());
        // After the replay, events go through again.
        replayed.parse(b"\x07");
        assert!(lock(&recorded).iter().any(|e| e.starts_with("Bell")));
    }

    #[test]
    fn a_journal_replayed_at_its_recorded_size_is_the_one_parsed_live_then_resized() {
        let stream = frames();
        // The same stream parsed live at the recorded size, then resized to the
        // narrower pane, as a window that shrank while the program ran.
        let (mut live, _, _) = pane_of_size(100, WIDE);
        live.parse(stream.as_bytes());
        let dims = TermSize::new(SIZE.num_cols as usize, SIZE.num_lines as usize);
        live.term.lock().resize(dims);

        // Replayed into the narrower pane, at the recorded size: no frame piles
        // up, one reflow of the faithful content.
        let (mut replayed, _) = pane(100);
        replayed.recorded = Some(WIDE);
        replayed.replay(0, false, stream.as_bytes());
        assert_eq!(shown(&replayed), shown(&live));
        let shown = shown(&replayed);
        assert_eq!(shown.iter().filter(|line| line.starts_with('[')).count(), 1);
        // Only the last frame is left: the intermediate ones did not pile up.
        assert!(shown.iter().any(|line| line.contains("99")));
        assert!(!shown.iter().any(|line| line.contains("33")));
        assert!(!shown.iter().any(|line| line.contains("66")));
    }

    #[test]
    fn without_a_recorded_size_a_replay_stacks_the_redrawn_frames_as_before() {
        let stream = frames();
        // The guard of the fix: an old server answers with no size, and the
        // replay runs in the grid of the pane, as it always did. The three
        // frames pile up, one under the other.
        let (mut replayed, _) = pane(100);
        replayed.replay(0, false, stream.as_bytes());
        let shown = shown(&replayed);
        let heads = shown.iter().filter(|line| line.starts_with('[')).count();
        assert_eq!(heads, 3, "{shown:?}");
    }

    #[test]
    fn the_cells_of_the_pane_size_the_images_that_follow_a_replay() {
        use base64::Engine as _;
        use base64::engine::general_purpose::STANDARD;

        // Recorded with cells twice as big as those of the pane (8x16).
        let big_cells = WindowSize {
            cell_width: 16,
            cell_height: 32,
            ..WIDE
        };
        let (mut output, _, images) = pane_with_images(100);
        output.reader.set_inline_images(true);
        output.recorded = Some(big_cells);
        output.replay(0, false, b"$ ");
        // A live image of 16x32 pixels: 2x2 cells at the cells of the pane, 1x1
        // at the recorded ones.
        let data = STANDARD.encode(vec![7u8; 16 * 32 * 4]);
        output.parse(format!("\x1b_Ga=T,f=32,s=16,v=32,i=9;{data}\x1b\\").as_bytes());
        let images = lock(&images);
        let (_, placement) = images.placements_of(9).next().unwrap();
        assert_eq!((placement.cols, placement.rows), (2, 2));
    }

    #[test]
    fn a_replay_at_the_recorded_size_of_an_unchanged_pane_stays_faithful() {
        let stream = session();
        let (mut live, _) = pane(100);
        live.parse(stream.as_bytes());
        // The recorded size is the size of the pane: the resize around the
        // replay changes nothing.
        let (mut replayed, _) = pane(100);
        replayed.recorded = Some(SIZE);
        replayed.replay(0, false, stream.as_bytes());
        assert_eq!(shown(&replayed), shown(&live));
    }

    #[test]
    fn an_image_sent_by_temp_file_comes_back_in_a_replay_once_patched() {
        let pixels = [4u8; 4];
        let (path, data) = crate::renderer::graphics::testing::temp_image_file("replay", &pixels);
        let stream = format!(
            "{p}$ icat\r\n{}\x1b_Ga=T,f=32,s=1,v=1,i=7,t=t;{data}\x1b\\\r\n{}{p}$ ",
            start("icat"),
            end(0),
            p = prompt(),
        );
        let (mut live, _, live_images) = pane_with_images(100);
        live.reader.set_inline_images(true);
        let parsed = live.parse(stream.as_bytes());
        assert!(lock(&live_images).get(7).is_some());
        assert!(!path.exists(), "the source is gone");
        assert_eq!(parsed.patches.len(), 1);

        // What the server keeps: the journal as received, then patched.
        let mut journal = Journal::new();
        journal.append(stream.as_bytes());
        let unpatched = journal.replay();
        for patch in &parsed.patches {
            journal.patch(patch.start, patch.end, &patch.bytes).unwrap();
        }
        assert_eq!(journal.end(), live.reader.received());

        let replayed_journal = journal.replay();
        let (mut replayed, _, images) = pane_with_images(100);
        replayed.reader.set_inline_images(true);
        let parsed = replayed.replay(0, false, &replayed_journal.bytes);
        assert_eq!(lock(&images).get(7).unwrap().frames[0].rgba, pixels);
        assert_eq!(shown(&replayed), shown(&live));
        assert_eq!(replayed.reader.received(), live.reader.received());
        // In line already: nothing left to rewrite.
        assert!(parsed.patches.is_empty());

        // Not patched (sent while no window was attached) and its source gone: the
        // image is lost.
        let (mut lost, _, lost_images) = pane_with_images(100);
        lost.reader.set_inline_images(true);
        assert!(lost.replay(0, false, &unpatched.bytes).patches.is_empty());
        assert!(lock(&lost_images).get(7).is_none());
    }

    #[test]
    fn a_replay_rewrites_an_image_sent_while_detached_whose_source_is_still_there() {
        let pixels = [6u8; 4];
        let (path, data) = crate::renderer::graphics::testing::temp_image_file("detached", &pixels);
        let stream = format!("a\x1b_Ga=T,f=32,s=1,v=1,i=8,t=t;{data}\x1b\\b");
        let (mut replayed, _, images) = pane_with_images(100);
        replayed.reader.set_inline_images(true);
        let parsed = replayed.replay(100, false, stream.as_bytes());
        assert!(lock(&images).get(8).is_some());
        assert!(!path.exists());
        let [patch] = &parsed.patches[..] else {
            panic!("{:?}", parsed.patches);
        };
        assert_eq!(
            (patch.start, patch.end),
            (101, 100 + stream.len() as u64 - 1)
        );
        // Patched, the journal replays the image again.
        let mut journal = Journal::new();
        journal.append(&[b'.'; 100]);
        journal.append(stream.as_bytes());
        journal.patch(patch.start, patch.end, &patch.bytes).unwrap();
        assert_eq!(journal.end(), replayed.reader.received());
        let (mut again, _, again_images) = pane_with_images(100);
        again.replay(100, false, &journal.read_from(100).bytes);
        assert!(lock(&again_images).get(8).is_some());
    }

    #[test]
    fn a_journal_replayed_from_its_trim_offset_gives_back_the_blocks_kept() {
        let mut stream = String::new();
        for name in ["a", "b", "c", "d", "e"] {
            stream += &format!(
                "{p}$ {name}\r\n{}1\r\n2\r\n{}",
                start(name),
                end(0),
                p = prompt()
            );
        }
        stream += &format!("{}$ ", prompt());
        let (mut live, _) = pane(10);
        let trim = live.parse(stream.as_bytes()).trim;
        let trim = trim.expect("blocks evicted");
        let kept: Vec<_> = lock(&live.timeline)
            .blocks()
            .iter()
            .map(|block| block.command.clone())
            .collect();
        assert_eq!(kept, ["c", "d", "e"]);

        let (mut replayed, _) = pane(10);
        let journal = &stream.as_bytes()[trim as usize..];
        replayed.replay(trim, false, journal);
        assert_eq!(shown(&replayed), shown(&live));
        let opened = |output: &PaneOutput<Recorder>| -> Vec<u64> {
            lock(&output.timeline)
                .blocks()
                .iter()
                .map(|b| b.opened)
                .collect()
        };
        assert_eq!(opened(&replayed), opened(&live));
    }

    /// A pane whose reader has a tmux gateway, its handle and its events.
    fn tmux_pane() -> (
        PaneOutput<Recorder>,
        GatewayHandle,
        std::sync::mpsc::Receiver<TmuxEvent>,
    ) {
        let (mut output, _) = pane(100);
        let handle = GatewayHandle::default();
        let (sender, events) = std::sync::mpsc::channel();
        let gateway = Gateway::new(handle.clone(), move |event| sender.send(event).unwrap());
        output.reader = OutputReader::new(TOKEN, Arc::default(), SIZE).with_tmux(gateway);
        (output, handle, events)
    }

    #[test]
    fn a_tmux_session_over_in_the_journal_leaves_no_trace() {
        let (mut output, handle, events) = tmux_pane();
        output.replay(
            0,
            false,
            b"$ \x1bP1000p%window-add @1\r\n%exit\r\n\x1b\\back",
        );
        assert_eq!(events.try_iter().count(), 0);
        assert!(!handle.active());
        assert_eq!(texts(&*output.term.lock())[0], "$ back");
    }

    #[test]
    fn a_tmux_session_still_on_at_the_end_of_the_journal_starts_after_the_replay() {
        let (mut output, handle, events) = tmux_pane();
        // The journal stops in the middle of a reply.
        output.replay(
            0,
            false,
            b"$ \x1bP1000p%window-add @1\r\n%begin 1 1 1\r\n%window-a",
        );
        assert_eq!(events.try_iter().collect::<Vec<_>>(), [TmuxEvent::Started]);
        assert!(handle.active());
        output.parse(b"dd @2\r\n%end 1 1 1\r\n%window-add @3\r\n");
        assert_eq!(
            events.try_iter().collect::<Vec<_>>(),
            [TmuxEvent::Notification(Notification::WindowAdd(3))]
        );
        assert_eq!(texts(&*output.term.lock())[0], "$");
    }

    #[test]
    fn a_kept_range_cut_in_a_tmux_session_does_not_hide_the_journal() {
        let (mut output, handle, events) = tmux_pane();
        output.replay_kept(0, b"a\r\n\x1bP1000p%window-add @1\r\n");
        output.replay(4096, true, b"b\r\n");
        assert_eq!(events.try_iter().count(), 0);
        assert!(!handle.active());
        assert!(shown(&output).iter().any(|line| line == "b"));
    }

    /// What the server keeps of a control pane: its output, then the changes the window
    /// sends back.
    struct Recorded {
        journal: Journal,
        output: PaneOutput<Recorder>,
        handle: GatewayHandle,
        events: std::sync::mpsc::Receiver<TmuxEvent>,
    }

    impl Recorded {
        /// A window on `journal`, which it replays.
        fn window(journal: Journal, tmux_control: bool) -> Self {
            let (mut output, handle, events) = tmux_pane();
            output.reader.set_inline_images(true);
            output.tmux_control = tmux_control;
            let mut window = Self {
                journal,
                output,
                handle,
                events,
            };
            let replay = window.journal.replay();
            let parsed = window
                .output
                .replay(replay.from_offset, replay.truncated, &replay.bytes);
            window.apply(parsed);
            window
        }

        fn read(&mut self, bytes: &[u8]) {
            self.journal.append(bytes);
            let parsed = self.output.parse(bytes);
            self.apply(parsed);
        }

        fn apply(&mut self, parsed: Parsed) {
            for patch in parsed.patches {
                self.journal
                    .patch(patch.start, patch.end, &patch.bytes)
                    .unwrap();
            }
            if let Some(trim) = parsed.trim {
                self.journal.trim(trim);
            }
            assert_eq!(self.journal.end(), self.output.reader.received());
        }

        fn kept(&self) -> Vec<u8> {
            self.journal.replay().bytes
        }

        fn opened(&self) -> Vec<u64> {
            let timeline = lock(&self.output.timeline);
            timeline.blocks().iter().map(|block| block.opened).collect()
        }
    }

    /// The parts of a pane where a command runs, then a tmux session, then another command.
    fn control_session() -> [String; 3] {
        let p = prompt();
        [
            format!(
                "{p}$ ls\r\n{}a\r\n{}{p}$ tmux -CC\r\n{}",
                start("ls"),
                end(0),
                start("tmux -CC")
            ),
            "%begin 1 1 0\r\n%end 1 1 0\r\n%window-add @1\r\n%output %1 x\\033\r\n\
             %begin 1 2 1\r\n\x1b]8;;a\x1b\\l\r\n%end 1 2 1\r\n%exit\r\n"
                .to_owned(),
            format!("{}{p}$ pwd\r\n{}/\r\n{}{p}$ ", end(0), start("pwd"), end(0)),
        ]
    }

    const ENTER: &str = "\x1bP1000p";
    const EXIT: &str = "\x1b\\";

    #[test]
    fn the_journal_forgets_the_protocol_read_wherever_the_reads_stop() {
        let [before, protocol, after] = control_session();
        let stream = [&before, ENTER, &protocol, EXIT, &after].concat();
        let expected = [&before, ENTER, EXIT, &after].concat();
        let mut opened = None;
        for at in 0..=stream.len() {
            let (first, second) = stream.as_bytes().split_at(at);
            let mut window = Recorded::window(Journal::new(), false);
            window.read(first);
            // At most the message in progress is left of the protocol.
            let inside = at.saturating_sub(before.len() + ENTER.len());
            if (1..protocol.len()).contains(&inside) {
                let read = &protocol.as_bytes()[..inside];
                let kept = window.kept();
                let left = kept.strip_prefix([&before, ENTER].concat().as_bytes());
                let left = left.unwrap_or_else(|| panic!("cut at {at}"));
                assert!(read.ends_with(left), "cut at {at}");
                assert!(left.len() < 40, "cut at {at}");
            }

            // The window crashes, its last changes to the journal lost with it or not.
            let mut lost = Journal::new();
            lost.append(first);
            for journal in [window.journal.clone(), lost] {
                let mut next = Recorded::window(journal, true);
                assert_eq!(next.handle.active(), window.handle.active(), "cut at {at}");
                next.read(second);
                assert_eq!(next.kept(), expected.as_bytes(), "cut at {at}");
                let again = Recorded::window(next.journal.clone(), false);
                assert_eq!(shown(&again.output), shown(&next.output), "cut at {at}");
                assert_eq!(again.opened(), next.opened(), "cut at {at}");
            }

            window.read(second);
            assert_eq!(window.kept(), expected.as_bytes(), "cut at {at}");
            assert!(!window.handle.active());
            let again = Recorded::window(window.journal.clone(), false);
            assert_eq!(shown(&again.output), shown(&window.output), "cut at {at}");
            assert_eq!(again.opened(), window.opened(), "cut at {at}");
            // The offsets do not depend on the reads.
            let opened = opened.get_or_insert_with(|| window.opened());
            assert_eq!(*opened, window.opened(), "cut at {at}");
        }
    }

    #[test]
    fn a_block_after_a_tmux_session_is_trimmed_at_its_place() {
        let [before, protocol, after] = control_session();
        let mut window = Recorded::window(Journal::new(), false);
        window.read(
            [&before, ENTER, &protocol, EXIT, &after]
                .concat()
                .as_bytes(),
        );
        // The last finished block.
        let opened = *window.opened().last().unwrap();
        window.journal.trim(opened);
        let kept = window.kept();
        assert!(
            String::from_utf8(kept).unwrap().contains("$ pwd\r\n"),
            "{opened}"
        );
        let again = Recorded::window(window.journal.clone(), false);
        assert_eq!(again.opened(), [opened]);
        assert_eq!(
            lock(&again.output.timeline).blocks()[0].command,
            "pwd".to_owned()
        );
    }

    #[test]
    fn an_image_and_a_tmux_session_are_both_rewritten_in_the_journal() {
        let (_, data) = crate::renderer::graphics::testing::temp_image_file("tmux", &[7u8; 4]);
        let image = format!("\x1b_Ga=T,f=32,s=1,v=1,i=8,t=t;{data}\x1b\\");
        let mut window = Recorded::window(Journal::new(), false);
        let stream = ["a", &image, ENTER, "%window-add @1\r\n%exit\r\n", EXIT, "b"].concat();
        window.read(stream.as_bytes());
        let kept = String::from_utf8(window.kept()).unwrap();
        assert!(
            kept.starts_with("a\x1b_G") && kept.contains("t=d"),
            "{kept:?}"
        );
        assert!(kept.ends_with(&[ENTER, EXIT, "b"].concat()), "{kept:?}");
    }

    #[test]
    fn a_forced_exit_takes_the_session_out_of_the_journal() {
        let mut window = Recorded::window(Journal::new(), false);
        window.read(
            ["$ ", ENTER, "%window-add @1\r\n%begin 1 1 1\r\na"]
                .concat()
                .as_bytes(),
        );
        assert!(window.handle.force_exit());
        window.read(b"%window-add @2\r\n$ ");
        assert_eq!(window.kept(), b"$ %window-add @2\r\n$ ");
        let again = Recorded::window(window.journal, true);
        assert!(!again.handle.active());
    }

    #[test]
    fn a_journal_cut_inside_a_tmux_session_is_still_in_control_mode() {
        let mut journal = Journal::with_cap(200);
        journal.append(["$ tmux -CC\r\n", ENTER].concat().as_bytes());
        for line in 0..40 {
            journal.append(format!("%output %1 line {line}\r\n").as_bytes());
        }
        journal.append(b"%output %1 par");
        assert!(journal.is_truncated());
        // Not known to have been in control mode: shown as any output.
        assert!(!Recorded::window(journal.clone(), false).handle.active());

        let mut window = Recorded::window(journal, true);
        assert!(window.handle.active());
        assert_eq!(window.events.try_iter().count(), 1);
        assert!(shown(&window.output).iter().all(String::is_empty));
        // The journal tells it again by itself.
        assert_eq!(window.kept(), [ENTER, "%output %1 par"].concat().as_bytes());
        window.read(b"tial\r\n%window-add @3\r\n");
        assert_eq!(
            window.events.try_iter().collect::<Vec<_>>(),
            [TmuxEvent::Notification(Notification::WindowAdd(3))]
        );
        let mut next = Recorded::window(window.journal, false);
        assert!(next.handle.active());
        next.read(b"%exit\r\n\x1b\\$ ");
        assert!(!next.handle.active());
        assert_eq!(texts(&*next.output.term.lock())[0], "$");
    }

    #[test]
    fn a_cut_journal_of_a_pane_that_left_tmux_shows_its_shell() {
        // tmux ended while no window was there: the layout still tells it was on.
        let mut journal = Journal::with_cap(100);
        journal.append(
            [ENTER, "%window-add @1\r\n%exit\r\n", EXIT]
                .concat()
                .as_bytes(),
        );
        for line in 0..20 {
            journal.append(format!("line {line}\r\n").as_bytes());
        }
        let window = Recorded::window(journal.clone(), true);
        assert!(!window.handle.active());
        assert!(shown(&window.output).iter().any(|line| line == "line 19"));
        assert_eq!(window.kept(), journal.replay().bytes);
        // Cut just before the end of the session.
        let mut journal = Journal::with_cap(30);
        journal.append(
            [
                ENTER,
                "%window-add @1\r\n%exit\r\n",
                EXIT,
                "$ ls\r\na\r\n$ ",
            ]
            .concat()
            .as_bytes(),
        );
        assert!(journal.is_truncated());
        let window = Recorded::window(journal, true);
        assert!(!window.handle.active());
        assert_eq!(texts(&*window.output.term.lock())[..3], ["$ ls", "a", "$"]);
    }

    /// The server cut the journal further than the window knows.
    #[test]
    fn the_offsets_stay_right_when_the_server_forgets_the_protocol_first() {
        let mut window = Recorded::window(Journal::with_cap(60), false);
        window.read(["$ ", ENTER].concat().as_bytes());
        for line in 0..20 {
            window.read(format!("%output %1 a long line of tmux {line}\r\n%output").as_bytes());
            window.read(b" %1 x\r\n");
        }
        // Cut in one go, before the window read it.
        let long = "%output %1 a long line of tmux\r\n".repeat(10);
        window.read(long.as_bytes());
        window.read(b"%exit\r\n\x1b\\$ ");
        assert!(window.kept().ends_with(b"\x1b\\$ "));
    }

    /// The sink of a tmux pane, which needs the terminal of the control pane: it is
    /// released while the output of the tmux panes is parsed.
    #[test]
    fn the_control_terminal_is_free_while_a_tmux_pane_takes_its_output() {
        struct Sink(Arc<FairMutex<Term<Recorder>>>, bool);
        impl PaneSink for Sink {
            fn output(&mut self, _: &[u8]) {
                self.1 = self.0.try_lock_unfair().is_some();
            }
            fn captured(&mut self, _: CapturePart, _: Option<Vec<Vec<u8>>>) {}
            fn resized(&mut self, _: usize, _: usize) {}
            fn sync_deadline(&self) -> Option<Instant> {
                None
            }
            fn end_sync(&mut self, _: Instant) {}
        }
        let (mut output, handle, _events) = tmux_pane();
        output.parse(b"\x1bP1000p");
        let sink = Arc::new(Mutex::new(Sink(output.term.clone(), false)));
        handle.register(1, sink.clone());
        output.parse(b"%output %1 a\r\n");
        assert!(lock(&sink).1);
    }

    #[test]
    fn a_journal_cut_by_its_cap_is_replayed_from_a_full_reset() {
        let (mut replayed, _) = pane(100);
        // Left by the bytes cut: a color and the cursor away from the origin.
        replayed.parse(b"\x1b[31m\x1b[3;5H");
        replayed.replay(4096, true, b"line\r\n$ ");
        let term = replayed.term.lock();
        assert_eq!(texts(&*term)[..2], ["line", "$"]);
        drop(term);
        assert_eq!(lock(&replayed.timeline).current().opened, 4096);
        assert_eq!(replayed.reader.received(), 4096 + 8);
    }

    #[test]
    fn the_folds_saved_with_the_layout_are_applied_after_the_replay() {
        let stream = session();
        let (mut live, _) = pane(100);
        live.parse(stream.as_bytes());
        let second = lock(&live.timeline).blocks()[1].opened;
        let (mut replayed, _) = pane(100);
        replayed.folds = vec![second];
        replayed.replay(0, false, stream.as_bytes());
        let timeline = lock(&replayed.timeline);
        let folded: Vec<_> = timeline.blocks().iter().map(|b| b.folded).collect();
        assert_eq!(folded[..3], [false, true, false]);
    }

    /// The commands of [`session_with_gaps`], two output rows each.
    fn commands(names: &[&str]) -> String {
        names
            .iter()
            .map(|name| {
                format!(
                    "{}$ {name}\r\n{}1\r\n2\r\n{}",
                    prompt(),
                    start(name),
                    end(0)
                )
            })
            .collect()
    }

    /// A live pane of 10 rows of scrollback where `a` and `c` are marked then left far
    /// behind, the output it was fed, and what it asked the server: the ranges to keep
    /// and the offset to trim at.
    fn session_with_gaps() -> (PaneOutput<Recorder>, String, Vec<(u64, u64)>, u64) {
        let (mut live, _) = pane(10);
        let mut stream = commands(&["a", "b", "c"]);
        live.parse(stream.as_bytes());
        {
            let mut timeline = lock(&live.timeline);
            let ids: Vec<_> = timeline.blocks().iter().map(|block| block.id).collect();
            timeline.add_bookmark(ids[0]);
            timeline.name_bookmark(ids[2], "build");
        }
        let rest = commands(&["d", "e", "f", "g", "h"]) + &prompt() + "$ ";
        let trim = live.parse(rest.as_bytes()).trim.expect("blocks evicted");
        stream += &rest;
        let ranges = lock(&live.timeline).take_keep().expect("a changed list");
        (live, stream, ranges, trim)
    }

    /// Commands, bookmarks and offsets of the finished blocks.
    fn marks(output: &PaneOutput<Recorder>) -> Vec<(String, Option<Option<String>>, u64, u64)> {
        lock(&output.timeline)
            .blocks()
            .iter()
            .map(|block| {
                (
                    block.command.clone(),
                    block.bookmark.as_ref().map(|b| b.name.clone()),
                    block.opened,
                    block.closed,
                )
            })
            .collect()
    }

    fn saved_bookmarks(output: &PaneOutput<Recorder>) -> Vec<BookmarkLayout> {
        lock(&output.timeline)
            .saved_bookmarks()
            .into_iter()
            .map(|(opened, name)| BookmarkLayout { opened, name })
            .collect()
    }

    fn replay_ranges(
        output: &mut PaneOutput<Recorder>,
        stream: &str,
        ranges: &[(u64, u64)],
        trim: u64,
    ) {
        for &(start, end) in ranges.iter().filter(|(start, _)| *start < trim) {
            output.replay_kept(start, &stream.as_bytes()[start as usize..end as usize]);
        }
        output.replay(trim, true, &stream.as_bytes()[trim as usize..]);
    }

    #[test]
    fn a_timeline_with_gaps_comes_back_with_its_bookmarks() {
        let (live, stream, ranges, trim) = session_with_gaps();
        let kept = marks(&live);
        let names: Vec<_> = kept.iter().map(|block| block.0.as_str()).collect();
        assert_eq!(names, ["a", "c", "f", "g", "h"]);
        assert_eq!(ranges.len(), 2, "one range for each block before the gap");

        let (mut replayed, events) = pane(10);
        replayed.bookmarks = saved_bookmarks(&live);
        replay_ranges(&mut replayed, &stream, &ranges, trim);

        assert_eq!(marks(&replayed), kept);
        assert_eq!(shown(&replayed), shown(&live));
        assert_eq!(replayed.reader.received(), stream.len() as u64);
        assert!(!lock(&replayed.timeline).is_replaying());
        assert_eq!(lock(&replayed.timeline).take_keep(), Some(ranges));
        assert_eq!(lock(&events).iter().filter(|e| *e == "Wakeup").count(), 1);
    }

    #[test]
    fn a_block_unmarked_behind_the_gap_is_kept_until_it_is_evicted() {
        let (live, stream, ranges, trim) = session_with_gaps();
        {
            let mut timeline = lock(&live.timeline);
            let first = timeline.blocks()[0].id;
            timeline.remove_bookmark(first);
            // Still shown: a window taking it back needs its range.
            assert_eq!(timeline.take_keep(), Some(ranges.clone()));
        }
        // Without its bookmark, the caps of the replay evict it as the next command
        // would have.
        let (mut replayed, _) = pane(10);
        replayed.bookmarks = saved_bookmarks(&live);
        replay_ranges(&mut replayed, &stream, &ranges, trim);
        assert_eq!(marks(&replayed)[0].0, "c");
        assert_eq!(
            lock(&replayed.timeline).take_keep(),
            Some(ranges[1..].to_vec())
        );
    }

    #[test]
    fn nothing_is_told_to_keep_while_a_replay_is_in_progress() {
        let (live, stream, ranges, _) = session_with_gaps();
        let (mut replayed, _) = pane(10);
        replayed.bookmarks = saved_bookmarks(&live);
        let (start, end) = ranges[0];
        replayed.replay_kept(start, &stream.as_bytes()[start as usize..end as usize]);
        assert_eq!(lock(&replayed.timeline).take_keep(), None);
    }

    #[test]
    fn a_line_abandoned_before_a_range_comes_back_as_cancelled() {
        // The `prompt` of `typed` closed the block before it: it is not in the range.
        let range = format!("$ typed^C\r\n\x1b]6973;{TOKEN};cancel\x07");
        let (mut replayed, _) = pane(100);
        replayed.bookmarks = vec![BookmarkLayout {
            opened: 100,
            name: None,
        }];
        replayed.replay_kept(100, range.as_bytes());
        replayed.replay(1000, false, format!("{}$ ", prompt()).as_bytes());
        let timeline = lock(&replayed.timeline);
        let blocks = timeline.blocks();
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].status, crate::timeline::Status::Cancelled);
        assert_eq!(
            (blocks[0].opened, blocks[0].closed),
            (100, 100 + range.len() as u64)
        );
        assert!(blocks[0].bookmark.is_some());
        assert_eq!(timeline.current().opened, 1000);
    }

    #[test]
    fn a_range_left_on_the_alternate_screen_is_closed_on_the_main_one() {
        let range = format!("{}$ vi\r\n{}\x1b[?1049hfull", prompt(), start("vi"));
        let (mut replayed, _) = pane(100);
        replayed.replay_kept(100, range.as_bytes());
        replayed.replay(1000, false, format!("{}$ ", prompt()).as_bytes());
        assert!(!replayed.term.lock().mode().contains(TermMode::ALT_SCREEN));
        let timeline = lock(&replayed.timeline);
        assert_eq!(timeline.blocks().len(), 1);
        assert_eq!(timeline.blocks()[0].command, "vi");
        assert_eq!(
            timeline.blocks()[0].status,
            crate::timeline::Status::Cancelled
        );
    }

    #[test]
    fn only_titles_and_cursor_blinking_survive_a_replay() {
        assert_eq!(replayed(&Event::CursorBlinkingChange), Replayed::Kept);
        assert_eq!(replayed(&Event::Title("t".into())), Replayed::Last);
        assert_eq!(replayed(&Event::ResetTitle), Replayed::Last);
        for event in [
            Event::PtyWrite("x".into()),
            Event::Bell,
            Event::Wakeup,
            Event::ClipboardStore(
                alacritty_terminal::term::ClipboardType::Clipboard,
                "x".into(),
            ),
        ] {
            assert_eq!(replayed(&event), Replayed::Dropped, "{event:?}");
        }
    }

    #[test]
    fn exit_codes_become_exit_statuses() {
        assert_eq!(ExitStatus::from_raw(3 << 8).code(), Some(3));
        assert!(ExitStatus::from_raw(0).success());
    }
}

/// A pane on the server without window, for the integration tests of the remote
/// backend. Not a stable API.
pub mod testing {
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
    use crate::mux::protocol::{ServerPaneId, WindowId};
    use crate::renderer::graphics::ImageStore;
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
        };
        (output, term, timeline, events, images, tmux, tmux_events)
    }

    /// Lets the control mode of `pane` write to it, as the terminal of a window does.
    fn connect_tmux(
        tmux: &GatewayHandle,
        connection: &Arc<Connection<Events>>,
        pane: ServerPaneId,
    ) {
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
}
