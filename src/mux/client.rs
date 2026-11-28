//! The window side of the multiplexing [`server`](super::server): one connection per
//! window, over which every pane of the window runs.
//!
//! [`Connection::open`] reaches the server of the runtime folder, starting it when none
//! runs, greets it and creates the server window. A reader thread then takes the frames
//! of the socket: the output of each pane is parsed as [`crate::pty::PtyLoop`] parses
//! the output of a local PTY ([`OutputReader`]), the ends of programs become the same
//! `ChildExit` and `Exit` events, and the answers to the requests reach the thread
//! waiting for them.

use std::collections::HashMap;
use std::fmt;
use std::io::{self, Read};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::Term;
use semver::Version;

use super::protocol::{
    ClientMessage, ForegroundProgram, FrameDecoder, Hello, ProtocolError, PtySize, ServerMessage,
    ServerPaneId, Spawn, WindowId, read_frame, write_frame,
};
use super::server::{HANDOFF_FORMAT, socket_path};
use crate::pty::OutputReader;
use crate::timeline::Timeline;

/// How long a window waits for a server it started to listen.
pub const CONNECT_WAIT: Duration = Duration::from_secs(1);
/// How long the greeting and the creation of the window may take.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(1);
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
    /// This binary.
    pub fn current() -> io::Result<Self> {
        Ok(Self {
            program: std::env::current_exe()?,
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
}

/// Marks every descriptor from `first` on as closed on `exec`, so that the server never
/// keeps a descriptor of the window opened without `O_CLOEXEC` by a library (the
/// display connection, a GPU device): the server outlives the window. Only makes
/// async-signal-safe calls, for `pre_exec`.
fn close_on_exec_from(first: libc::c_int) {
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

/// Whether a server of `version` is newer than this window, whose version is `own`: the
/// window then leaves it alone. A version that does not parse is not newer.
fn newer(version: &str, own: &Version) -> bool {
    Version::parse(version).is_ok_and(|version| version > *own)
}

/// What a pane of a remote terminal parses its output into.
pub struct PaneOutput<L: EventListener> {
    pub term: Arc<FairMutex<Term<L>>>,
    pub timeline: Arc<Mutex<Timeline>>,
    pub reader: OutputReader,
    /// Gets the `Wakeup`, `ChildExit` and `Exit` events of the pane.
    pub listener: L,
}

impl<L: EventListener> PaneOutput<L> {
    /// Parses `bytes`, holding the lock of `term` for at most [`MAX_LOCKED_READ`]
    /// bytes at once. Returns the kitty graphics replies to send back.
    fn parse(&mut self, bytes: &[u8]) -> Vec<u8> {
        let mut replies = Vec::new();
        for chunk in bytes.chunks(MAX_LOCKED_READ) {
            let mut term = self.term.lock();
            // Lock order: `Term`, then `Timeline`.
            let mut timeline = lock(&self.timeline);
            if let Some(reply) = self
                .reader
                .parse(&mut term, &mut timeline, chunk, Instant::now())
            {
                replies.extend(reply);
            }
        }
        if self.reader.shows(bytes.len()) {
            self.listener.send_event(Event::Wakeup);
        }
        replies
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
    /// A title refresh: the cache is updated and the pane woken when it changed.
    DirCache {
        cache: Arc<DirCache>,
        listener: L,
    },
}

/// What the window and its reader thread share.
struct Inner<L: EventListener> {
    writer: Mutex<UnixStream>,
    window: WindowId,
    next_request: AtomicU64,
    panes: Mutex<HashMap<ServerPaneId, Arc<Mutex<PaneOutput<L>>>>>,
    pending: Mutex<HashMap<u64, Pending<L>>>,
    /// The connection ended: nothing is sent any more and every pane has ended.
    closed: AtomicBool,
}

/// A window's connection to the server. Dropping it closes the socket.
pub struct Connection<L: EventListener> {
    inner: Arc<Inner<L>>,
}

impl<L: EventListener + Clone + Send + 'static> Connection<L> {
    /// Connects to the server of `dir` (see [`connect`]), greets it and creates the
    /// window of this connection.
    pub fn open(dir: &Path, launcher: &Launcher) -> Result<Self, ConnectError> {
        let mut stream = connect(dir, launcher).map_err(ConnectError::Unreachable)?;
        stream
            .set_read_timeout(Some(HANDSHAKE_TIMEOUT))
            .map_err(ConnectError::Unreachable)?;
        let hello = match receive(&mut stream)? {
            ServerMessage::Hello(hello) => hello,
            other => return Err(unexpected(&other)),
        };
        if newer(&hello.version, &crate::update::current_version()) {
            return Err(ConnectError::Newer(hello.version));
        }
        send(
            &mut stream,
            &ClientMessage::Hello(Hello {
                version: crate::VERSION.to_owned(),
                handoff_format: HANDOFF_FORMAT,
            }),
        )?;
        send(&mut stream, &ClientMessage::CreateWindow)?;
        let window = match receive(&mut stream)? {
            ServerMessage::WindowCreated { window } => window,
            other => return Err(unexpected(&other)),
        };
        let reader = stream.try_clone().map_err(ConnectError::Unreachable)?;
        let inner = Arc::new(Inner {
            writer: Mutex::new(stream),
            window,
            next_request: AtomicU64::new(0),
            panes: Mutex::new(HashMap::new()),
            pending: Mutex::new(HashMap::new()),
            closed: AtomicBool::new(false),
        });
        let thread = inner.clone();
        alacritty_terminal::thread::spawn_named("mux reader", move || thread.run(reader));
        Ok(Self { inner })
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
        let (reply, answer) = mpsc::sync_channel(1);
        let request = self.inner.request(Pending::Spawn {
            output: Arc::new(Mutex::new(output)),
            reply,
        });
        self.inner.send(&ClientMessage::Spawn(Spawn {
            request,
            window: self.inner.window,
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
            lock(&output)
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
        let _ = lock(&self.inner.writer).shutdown(Shutdown::Both);
    }
}

impl<L: EventListener + Clone> Inner<L> {
    fn send(&self, message: &ClientMessage) {
        if self.closed.load(Ordering::Acquire) {
            return;
        }
        if let Err(error) = write_frame(&mut *lock(&self.writer), &message.to_frame()) {
            log::warn!("multiplexing server gone: {error}");
        }
    }

    fn request(&self, pending: Pending<L>) -> u64 {
        let request = self.next_request.fetch_add(1, Ordering::Relaxed) + 1;
        lock(&self.pending).insert(request, pending);
        request
    }

    /// Waits for the answer to `request`, `None` when it does not come in time.
    fn answer<T>(&self, request: u64, answer: &mpsc::Receiver<T>) -> Option<T> {
        let value = answer.recv_timeout(QUERY_TIMEOUT).ok();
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

    fn handle(&self, message: ServerMessage) {
        match message {
            ServerMessage::Output { pane, bytes } => {
                let Some(output) = self.pane(pane) else {
                    return;
                };
                let replies = lock(&output).parse(&bytes);
                if !replies.is_empty() {
                    self.send(&ClientMessage::Input {
                        pane,
                        bytes: replies,
                    });
                }
            }
            ServerMessage::PaneExited { pane, status } => {
                let output = lock(&self.panes).remove(&pane);
                if let Some(output) = output {
                    lock(&output).exited(status);
                }
            }
            ServerMessage::Spawned { request, result } => {
                let pending = lock(&self.pending).remove(&request);
                if let Some(Pending::Spawn { output, reply }) = pending {
                    if let Ok(pane) = result {
                        lock(&self.panes).insert(pane, output);
                    }
                    let _ = reply.try_send(result);
                }
            }
            ServerMessage::Foreground { request, program } => {
                let pending = lock(&self.pending).remove(&request);
                if let Some(Pending::Foreground(reply)) = pending {
                    let _ = reply.try_send(program);
                }
            }
            ServerMessage::Cwd { request, path } => {
                let pending = lock(&self.pending).remove(&request);
                self.dir_answered(pending, path);
            }
            other => log::debug!("unexpected message of the multiplexing server: {other:?}"),
        }
    }

    /// Hands the current directory `path` to the request that asked for it.
    fn dir_answered(&self, pending: Option<Pending<L>>, path: Option<PathBuf>) {
        match pending {
            Some(Pending::Cwd(reply)) => {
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
            .filter_map(|output| lock(output).reader.sync_deadline())
            .min()
    }

    fn flush_timed_out_syncs(&self) {
        let now = Instant::now();
        let panes: Vec<_> = lock(&self.panes).values().cloned().collect();
        for output in panes {
            let mut output = lock(&output);
            if output
                .reader
                .sync_deadline()
                .is_some_and(|deadline| deadline <= now)
            {
                output.stop_sync();
            }
        }
    }

    /// The server is gone, and with it every program: the panes end.
    fn disconnected(&self) {
        self.closed.store(true, Ordering::Release);
        lock(&self.pending).clear();
        let panes: Vec<_> = lock(&self.panes)
            .drain()
            .map(|(_, output)| output)
            .collect();
        if !panes.is_empty() {
            log::warn!("the multiplexing server closed the connection");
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

fn send(stream: &mut UnixStream, message: &ClientMessage) -> Result<(), ConnectError> {
    write_frame(stream, &message.to_frame()).map_err(ConnectError::Unreachable)
}

fn receive(stream: &mut UnixStream) -> Result<ServerMessage, ConnectError> {
    match read_frame(stream)? {
        Some(frame) => Ok(ServerMessage::from_frame(&frame)?),
        None => Err(ConnectError::Unreachable(
            io::ErrorKind::UnexpectedEof.into(),
        )),
    }
}

fn unexpected(message: &ServerMessage) -> ConnectError {
    ConnectError::Protocol(ProtocolError::Io(io::Error::other(format!(
        "unexpected {message:?}"
    ))))
}

#[cfg(test)]
mod tests {
    use super::*;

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
        // Starts, ignores `--mux` and exits: nothing ever listens.
        let launcher = Launcher {
            program: PathBuf::from("/bin/true"),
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

    #[test]
    fn exit_codes_become_exit_statuses() {
        assert_eq!(ExitStatus::from_raw(3 << 8).code(), Some(3));
        assert!(ExitStatus::from_raw(0).success());
    }
}

/// A pane on the server without window, for the integration tests of the remote
/// backend. Not a stable API.
pub mod testing {
    use std::sync::mpsc::{Receiver, Sender};

    use alacritty_terminal::index::{Column, Line, Point};
    use alacritty_terminal::term::Config;
    use alacritty_terminal::term::test::TermSize;

    use super::*;
    use crate::graphics::ImageStore;

    const SIZE: WindowSize = WindowSize {
        num_lines: 5,
        num_cols: 40,
        cell_width: 8,
        cell_height: 16,
    };

    /// Forwards the events of the pane to the test.
    #[derive(Clone)]
    pub struct Events(Sender<Event>);

    impl EventListener for Events {
        fn send_event(&self, event: Event) {
            let _ = self.0.send(event);
        }
    }

    /// `argv` running on the server of `dir`, on a 40×5 grid.
    pub struct RemoteShell {
        connection: Connection<Events>,
        pane: ServerPaneId,
        term: Arc<FairMutex<Term<Events>>>,
        events: Receiver<Event>,
    }

    impl RemoteShell {
        pub fn start(dir: &Path, launcher: &Launcher, argv: &[&str]) -> Result<Self, String> {
            let connection = Connection::open(dir, launcher).map_err(|error| error.to_string())?;
            let (sender, events) = mpsc::channel();
            let listener = Events(sender);
            let dims = TermSize::new(SIZE.num_cols as usize, SIZE.num_lines as usize);
            let term = Arc::new(FairMutex::new(Term::new(
                Config::default(),
                &dims,
                listener.clone(),
            )));
            let images = Arc::new(Mutex::new(ImageStore::new()));
            let output = PaneOutput {
                term: term.clone(),
                timeline: Arc::new(Mutex::new(Timeline::new(100))),
                reader: OutputReader::new("0123456789abcdef0123456789abcdef", images, SIZE),
                listener,
            };
            let pane = connection.spawn(
                argv[0].to_owned(),
                argv[1..].iter().map(|arg| (*arg).to_owned()).collect(),
                vec![("TERM".to_owned(), "xterm-256color".to_owned())],
                None,
                SIZE,
                output,
            )?;
            Ok(Self {
                connection,
                pane,
                term,
                events,
            })
        }

        pub fn write(&self, bytes: &[u8]) {
            self.connection.input(self.pane, bytes.to_vec());
        }

        /// The text of the grid, one line per row.
        pub fn screen(&self) -> String {
            let term = self.term.lock();
            let mut text = String::new();
            for line in 0..SIZE.num_lines as i32 {
                for column in 0..SIZE.num_cols as usize {
                    text.push(term.grid()[Point::new(Line(line), Column(column))].c);
                }
                text.push('\n');
            }
            text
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
    }
}
