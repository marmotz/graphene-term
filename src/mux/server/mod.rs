//! The `graphene --mux` server: one per user, without GPU or window. It owns the PTYs
//! of every pane and keeps their raw output in a [`Journal`], so that a window that
//! closes or crashes never stops its programs; a window that attaches again replays the
//! journal.
//!
//! One thread runs a `poll` loop over the listening socket, the clients, the PTY masters
//! and a wake-up pipe ([`wake`]) written on `SIGCHLD` and when the session bus closes.
//! Everything is non-blocking: what a client cannot take yet waits in its output queue,
//! and the PTYs of a window whose client lags behind are not read until it catches up,
//! which holds their programs back as a slow terminal would.
//!
//! While a window is detached, the server shows an icon ([`tray`]) whose menu reopens
//! Graphene or stops the programs of the detached windows.
//!
//! `graphene ctl` connects too, to list the windows and act on them ([`control`]). The
//! panes of the detached ones are read in a thread ([`replays`]), and what happens in the
//! windows is told to those who watch it ([`watchers`]).

mod control;
mod handoff;
mod pty;
mod registry;
mod replays;
mod tray;
mod wake;
mod watchers;

use std::collections::{BTreeMap, VecDeque};
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Seek, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use uuid::Uuid;

use self::control::{Relays, Role};
use self::handoff::{Header, KeptState, PaneState, WindowState};
use self::pty::{PanePty, pty_size};
use self::registry::{ClientId, Registry, Window};
use self::replays::Replays;
use self::tray::Tray;
use self::wake::Wake;
use self::watchers::{Watch, Watched};
use super::client::close_on_exec_from;
use super::control::PANE_ID_VAR;
use super::control::events::Change;
use super::journal::{Journal, Segment};
use super::protocol::{
    AttachedPane, AttachedWindow, ClientMessage, FrameDecoder, Hello, KEEP_HANDOFF_FORMAT, PtySize,
    ServerMessage, ServerPaneId, Spawn, SpawnedPane, WindowId,
};

/// Newest handover state format this server writes and reads (see [`handoff`]); a
/// window hands a server over to its own binary only when it reads the server's format.
pub const HANDOFF_FORMAT: u32 = handoff::FORMAT;

/// How long a server started for a window waits for its first client before it gives
/// up, when it has no pane.
const STARTUP_GRACE: Duration = Duration::from_secs(10);
/// How long a new server waits for an exiting one to release the lock.
const LOCK_WAIT: Duration = Duration::from_secs(2);
/// Output queued for a client beyond which the PTYs of its window are no longer read.
const CLIENT_BACKLOG: usize = 4 * 1024 * 1024;
/// Bytes read from one PTY or client per turn of the loop, so that none starves the
/// others.
const READ_CHUNK: usize = 64 * 1024;

/// Socket of the server in the runtime folder `dir` (`config::runtime_dir`, mode
/// `0700`).
pub fn socket_path(dir: &Path) -> PathBuf {
    dir.join("mux.sock")
}

/// Lock file held by the running server for its whole life, so that two windows
/// starting at the same time never start two servers.
pub fn lock_path(dir: &Path) -> PathBuf {
    dir.join("mux.lock")
}

/// Runs the server of the runtime folder `dir` until it has nothing left to keep. Returns
/// at once when another server holds the lock.
pub fn run(dir: &Path) -> io::Result<()> {
    let Some(lock) = claim(dir)? else {
        log::info!("another multiplexing server runs");
        return Ok(());
    };
    let listener = bind(dir)?;
    serve(Server::new(dir, listener, lock)?)
}

/// Runs the server whose state the server of an older version handed over through the
/// descriptor `fd` before running this binary in its process (see [`handoff`]).
pub fn resume(dir: &Path, fd: RawFd) -> io::Result<()> {
    if !is_open(fd) {
        return Err(io::Error::other(format!("no handed over state on {fd}")));
    }
    // SAFETY: the descriptor is open, and the server this process ran before `execve`
    // passed it on to this binary alone.
    let mut file = unsafe { File::from_raw_fd(fd) };
    let state = handoff::read(&mut BufReader::new(&mut file))?;
    drop(file);
    let mut server = Server::resume(dir, state)?;
    // The runtime of an AppImage leaves descriptors open across its `exec`, one of which
    // keeps its mount process alive. That process holds the descriptors handed over: a
    // program that inherits it and outlives the server would keep its lock taken.
    close_on_exec_from(3);
    // A program that ended during the handover sent its `SIGCHLD` to no handler.
    server.reap();
    log::info!(
        "multiplexing server resumed with {} panes",
        server.panes.len()
    );
    serve(server)
}

/// Runs `server` until it stops, then removes its socket file: under the lock, it is
/// this server's. On macOS the loop runs beside the icon (see [`tray::run_server`]).
fn serve(server: Server) -> io::Result<()> {
    tray::run_server(move || {
        let socket = socket_path(&server.dir);
        let result = server.run();
        if let Err(error) = std::fs::remove_file(&socket) {
            log::debug!("cannot remove {}: {error}", socket.display());
        }
        result
    })
}

/// Whether `fd` is an open descriptor.
fn is_open(fd: RawFd) -> bool {
    // SAFETY: `fcntl` on any number only fails for a descriptor that is not open.
    fd >= 0 && unsafe { libc::fcntl(fd, libc::F_GETFD) } >= 0
}

/// Takes the open descriptor `fd` of a handed over state.
fn adopt(fd: RawFd) -> io::Result<OwnedFd> {
    if !is_open(fd) {
        return Err(io::Error::other(format!(
            "descriptor {fd} handed over closed"
        )));
    }
    // SAFETY: the descriptor is open and was handed over to this process alone.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

/// An anonymous file for the state of a handover, kept open across `exec` once its
/// `FD_CLOEXEC` is cleared: a `memfd`.
#[cfg(target_os = "linux")]
fn state_file(_dir: &Path) -> io::Result<File> {
    // SAFETY: the name is a valid C string; the descriptor returned is owned here.
    let fd = unsafe { libc::memfd_create(c"graphene-mux-handoff".as_ptr(), libc::MFD_CLOEXEC) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `memfd_create` succeeded, so the descriptor is open and owned by nobody
    // else.
    Ok(unsafe { File::from_raw_fd(fd) })
}

/// An anonymous file for the state of a handover, kept open across `exec` once its
/// `FD_CLOEXEC` is cleared: a `0600` file of the runtime folder, removed at once.
#[cfg(not(target_os = "linux"))]
fn state_file(dir: &Path) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    let path = dir.join(format!("mux-handoff-{}", std::process::id()));
    #[expect(
        clippy::let_underscore_must_use,
        reason = "the file is normally missing; one that stays makes `create_new` fail"
    )]
    let _ = std::fs::remove_file(&path);
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?;
    std::fs::remove_file(&path)?;
    Ok(file)
}

/// Takes the lock of `dir`, waiting a little for a server that is exiting.
fn claim(dir: &Path) -> io::Result<Option<std::fs::File>> {
    let deadline = Instant::now() + LOCK_WAIT;
    loop {
        if let Some(lock) = crate::quick_terminal::control::try_lock(&lock_path(dir))? {
            return Ok(Some(lock));
        }
        if Instant::now() >= deadline {
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Listens on the socket of `dir`. Only the lock holder calls it, so a socket file left
/// there belongs to a server that died and is replaced.
fn bind(dir: &Path) -> io::Result<UnixListener> {
    let socket = socket_path(dir);
    match std::fs::remove_file(&socket) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let listener = UnixListener::bind(socket)?;
    listener.set_nonblocking(true)?;
    Ok(listener)
}

/// The user id of the process at the other end of `stream`.
#[cfg(target_os = "linux")]
fn peer_uid(stream: &UnixStream) -> io::Result<libc::uid_t> {
    // SAFETY: `ucred` is plain data, valid when zeroed.
    let mut cred: libc::ucred = unsafe { std::mem::zeroed() };
    let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: `cred` is writable for `len` bytes and the descriptor is open.
    let result = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&mut cred as *mut libc::ucred).cast(),
            &mut len,
        )
    };
    if result < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(cred.uid)
}

/// The user id of the process at the other end of `stream`.
#[cfg(target_os = "macos")]
fn peer_uid(stream: &UnixStream) -> io::Result<libc::uid_t> {
    let mut uid: libc::uid_t = 0;
    let mut gid: libc::gid_t = 0;
    // SAFETY: both out pointers are valid and the descriptor is open.
    if unsafe { libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(uid)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0)
}

/// The exit code of a `waitpid` status, `None` when a signal ended the process.
fn exit_code(status: libc::c_int) -> Option<i32> {
    libc::WIFEXITED(status).then(|| libc::WEXITSTATUS(status))
}

/// Opens Graphene, which takes the detached windows back, for "Reopen" in the menu of
/// the icon. The process is reaped with the panes' ones.
fn reopen() {
    let exe = std::env::current_exe()
        .inspect_err(|error| log::debug!("cannot find the running binary: {error}"))
        .ok();
    let program = tray::reopen_program(exe);
    let dir = tray::reopen_dir(std::env::var_os("HOME").as_deref().map(Path::new));
    let spawned = Command::new(&program)
        .current_dir(dir)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .process_group(0)
        .spawn();
    match spawned {
        Ok(child) => log::info!("reopened Graphene (process {})", child.id()),
        Err(error) => log::warn!("cannot run {}: {error}", program.display()),
    }
}

/// A connection of a window, or of a `graphene ctl`.
struct Client {
    role: Role,
    /// The events a `graphene ctl` watches, if any.
    watch: Option<Watch>,
    stream: UnixStream,
    decoder: FrameDecoder,
    /// The newest handover format the binary of the window reads, from its `Hello`.
    handoff_format: u32,
    /// Encoded frames not yet taken by the socket.
    out: VecDeque<u8>,
    /// Whether the client sent its `Hello`; nothing else is accepted before it.
    greeted: bool,
    /// The window no longer takes output. What it sent before it left is still to be
    /// read, such as the `CloseWindow` that ends its programs: only the end of the
    /// socket, found by [`Client::read`], closes the client.
    output_closed: bool,
    /// The connection ended or broke: the client is dropped at the end of the turn.
    closed: bool,
}

impl Client {
    /// A client on `stream`, which must be non-blocking.
    fn new(stream: UnixStream) -> Self {
        Self {
            role: Role::default(),
            watch: None,
            stream,
            decoder: FrameDecoder::new(),
            handoff_format: 0,
            out: VecDeque::new(),
            greeted: false,
            output_closed: false,
            closed: false,
        }
    }

    /// Reads once what the window sent, at most `buf.len()` bytes: `poll` reports what is
    /// left on the next turn.
    fn read(&mut self, buf: &mut [u8]) {
        match self.stream.read(buf) {
            Ok(0) => self.closed = true,
            Ok(read) => self.decoder.push(&buf[..read]),
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) => {}
            Err(error) => {
                log::debug!("client gone: {error}");
                self.closed = true;
            }
        }
    }

    /// Queues `message`, unless the window no longer takes output.
    fn send(&mut self, message: &ServerMessage) {
        if !self.output_closed {
            self.out.extend(message.to_frame().to_bytes());
        }
    }

    /// Writes what the socket takes of the queued output.
    fn flush(&mut self) {
        while !self.out.is_empty() {
            let (front, _) = self.out.as_slices();
            match self.stream.write(front) {
                Ok(0) => {
                    self.closed = true;
                    return;
                }
                Ok(written) => {
                    self.out.drain(..written);
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => return,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset
                    ) =>
                {
                    log::debug!("client takes no more output: {error}");
                    self.output_closed = true;
                    self.out = VecDeque::new();
                    return;
                }
                Err(error) => {
                    log::debug!("client gone: {error}");
                    self.closed = true;
                    return;
                }
            }
        }
    }
}

/// A pane: its PTY, its journal and the input the PTY has not taken yet.
struct Pane {
    /// The id shown to the user, drawn when the pane starts and kept until it ends.
    uuid: Uuid,
    pty: PanePty,
    journal: Journal,
    input: VecDeque<u8>,
    /// The PTY reported its end; the pane waits for its process to be reaped.
    eof: bool,
}

impl Pane {
    /// Writes what the PTY takes of the pending input.
    fn flush_input(&mut self) {
        while !self.input.is_empty() {
            let (front, _) = self.input.as_slices();
            match self.pty.write(front) {
                Ok(written) => {
                    self.input.drain(..written);
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => return,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => {
                    log::debug!("pane input dropped: {error}");
                    self.input.clear();
                    return;
                }
            }
        }
    }
}

/// What a polled descriptor stands for.
#[derive(Clone, Copy)]
enum Slot {
    Wake,
    Listener,
    Client(ClientId),
    Pane(ServerPaneId),
}

struct Server {
    /// The runtime folder.
    dir: PathBuf,
    listener: UnixListener,
    /// The lock of the runtime folder, held for the life of the server and handed over
    /// with it.
    lock: File,
    wake: Wake,
    /// The icon of the detached windows.
    tray: Tray,
    uid: libc::uid_t,
    clients: BTreeMap<ClientId, Client>,
    panes: BTreeMap<ServerPaneId, Pane>,
    registry: Registry,
    /// What `graphene ctl` waits for the windows to answer.
    relays: Relays,
    /// What it waits for in the detached panes.
    replays: Replays,
    /// What the events told to `graphene ctl watch` are drawn from.
    watched: Watched,
    next_client: u64,
    next_pane: u64,
    started: Instant,
    /// Whether a client ever connected: from then on, the server exits as soon as it
    /// has neither pane nor client.
    seen_client: bool,
}

impl Server {
    /// A server without panes on `listener`, holding `lock`. Routes `SIGCHLD` and the end
    /// of the session to its loop.
    fn new(dir: &Path, listener: UnixListener, lock: File) -> io::Result<Self> {
        let wake = Wake::install()?;
        wake::watch_session(wake.notifier()?);
        let tray = Tray::start(wake.notifier()?);
        Ok(Self {
            dir: dir.to_owned(),
            listener,
            lock,
            wake,
            tray,
            // SAFETY: `getuid` has no precondition and cannot fail.
            uid: unsafe { libc::getuid() },
            clients: BTreeMap::new(),
            panes: BTreeMap::new(),
            registry: Registry::new(),
            relays: Relays::default(),
            replays: Replays::default(),
            watched: Watched::default(),
            next_client: 0,
            next_pane: 0,
            started: Instant::now(),
            seen_client: false,
        })
    }

    /// The server of a handed over `state`. Every window is detached: the windows
    /// connected to the previous binary lost their connection with `execve`, and the one
    /// that asked for the handover connects again. Until a window connects, the server
    /// waits as one just started does.
    fn resume(dir: &Path, state: handoff::State) -> io::Result<Self> {
        let header = state.header;
        let listener = UnixListener::from(adopt(header.listener)?);
        pty::set_cloexec(listener.as_raw_fd())?;
        listener.set_nonblocking(true)?;
        let lock = File::from(adopt(header.lock)?);
        pty::set_cloexec(lock.as_raw_fd())?;
        let mut server = Self::new(dir, listener, lock)?;
        for (pane, bytes) in header.panes.iter().zip(state.panes) {
            let pty = match adopt(pane.master).and_then(|master| PanePty::resume(master, pane.pid))
            {
                Ok(pty) => pty,
                Err(error) => {
                    log::warn!("pane {} lost in the handover: {error}", pane.id);
                    continue;
                }
            };
            let mut journal = Journal::restore(pane.journal_start, pane.truncated, bytes.journal);
            let kept = pane
                .kept
                .iter()
                .zip(bytes.kept)
                .map(|(segment, bytes)| Segment {
                    start: segment.start,
                    bytes,
                })
                .collect();
            journal.restore_kept(pane.protected.clone(), kept);
            server.panes.insert(
                ServerPaneId(pane.id),
                Pane {
                    uuid: pane.uuid,
                    pty,
                    journal,
                    input: bytes.input.into(),
                    eof: pane.eof,
                },
            );
        }
        let windows = header
            .windows
            .into_iter()
            .map(|window| {
                let panes: Vec<_> = window
                    .panes
                    .into_iter()
                    .map(ServerPaneId)
                    .filter(|pane| server.panes.contains_key(pane))
                    .collect();
                (
                    WindowId(window.id),
                    Window {
                        uuid: window.uuid,
                        panes,
                        layout: window.layout,
                        client: None,
                        detached_at_ms: window.detached_at_ms,
                    },
                )
            })
            .filter(|(_, window)| !window.panes.is_empty())
            .collect();
        server.registry = Registry::restore(windows, header.last_window);
        server.next_pane = header.last_pane;
        Ok(server)
    }

    fn run(mut self) -> io::Result<()> {
        loop {
            self.tray.update(self.registry.detached_count());
            if self.idle() {
                // A window may have connected right before: serve it rather than leave
                // it with a closed socket.
                self.accept();
                if self.clients.is_empty() {
                    log::info!("nothing left to keep, the multiplexing server stops");
                    return Ok(());
                }
            }
            let (mut fds, slots) = self.poll_set();
            let timeout = self.poll_timeout(Instant::now());
            // SAFETY: `fds` is a valid array of `fds.len()` entries.
            let ready = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, timeout) };
            if ready < 0 {
                let error = io::Error::last_os_error();
                if error.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(error);
            }
            for (fd, slot) in fds.iter().zip(slots) {
                if fd.revents == 0 {
                    continue;
                }
                match slot {
                    Slot::Wake => {
                        let events = self.wake.drain();
                        if events.child {
                            self.reap();
                        }
                        if events.session_end {
                            log::info!("the session ended, the multiplexing server stops");
                            self.stop_all();
                            return Ok(());
                        }
                        if events.tray {
                            for action in self.tray.actions() {
                                self.take(action);
                            }
                        }
                    }
                    Slot::Listener => self.accept(),
                    Slot::Client(id) => {
                        if fd.revents & libc::POLLOUT != 0
                            && let Some(client) = self.clients.get_mut(&id)
                        {
                            client.flush();
                        }
                        if fd.revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR) != 0 {
                            self.read_client(id);
                        }
                    }
                    Slot::Pane(id) => {
                        if fd.revents & libc::POLLOUT != 0
                            && let Some(pane) = self.panes.get_mut(&id)
                        {
                            pane.flush_input();
                        }
                        if fd.revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR) != 0 {
                            self.read_pane(id);
                        }
                    }
                }
            }
            self.drop_closed_clients();
            self.settle_controls(Instant::now());
            self.settle_events();
        }
    }

    /// How long the loop may sleep at `now`, in milliseconds, `-1` for ever: until a
    /// request of `graphene ctl` is due, or the server may give up on its first client.
    fn poll_timeout(&self, now: Instant) -> libc::c_int {
        let startup = (!self.seen_client).then_some(Duration::from_secs(1));
        startup
            .into_iter()
            .chain(self.relays.timeout(now))
            .chain(self.replays.timeout(now))
            .min()
            // Rounded up, not to wake right before the deadline.
            .map_or(-1, |wait| {
                libc::c_int::try_from(wait.as_millis() + 1).unwrap_or(libc::c_int::MAX)
            })
    }

    /// Whether the server has nothing left to keep and no one to serve.
    fn idle(&self) -> bool {
        self.panes.is_empty()
            && self.clients.is_empty()
            && (self.seen_client || self.started.elapsed() >= STARTUP_GRACE)
    }

    /// The descriptors to poll this turn, and what each stands for.
    fn poll_set(&self) -> (Vec<libc::pollfd>, Vec<Slot>) {
        let entry = |fd: RawFd, events: libc::c_short| libc::pollfd {
            fd,
            events,
            revents: 0,
        };
        let mut fds = vec![
            entry(self.wake.fd(), libc::POLLIN),
            entry(self.listener.as_raw_fd(), libc::POLLIN),
        ];
        let mut slots = vec![Slot::Wake, Slot::Listener];
        for (id, client) in &self.clients {
            let mut events = libc::POLLIN;
            if !client.out.is_empty() {
                events |= libc::POLLOUT;
            }
            fds.push(entry(client.stream.as_raw_fd(), events));
            slots.push(Slot::Client(*id));
        }
        for (id, pane) in &self.panes {
            let mut events = 0;
            if !pane.eof && !self.backlogged(*id) {
                events |= libc::POLLIN;
            }
            if !pane.input.is_empty() {
                events |= libc::POLLOUT;
            }
            if events != 0 {
                fds.push(entry(pane.pty.fd(), events));
                slots.push(Slot::Pane(*id));
            }
        }
        (fds, slots)
    }

    /// Whether the client attached to `pane` has too much output queued to take more.
    fn backlogged(&self, pane: ServerPaneId) -> bool {
        self.registry
            .client_of_pane(pane)
            .and_then(|client| self.clients.get(&client))
            .is_some_and(|client| client.out.len() > CLIENT_BACKLOG)
    }

    /// Accepts the pending connections of processes of the same user.
    fn accept(&mut self) {
        loop {
            let stream = match self.listener.accept() {
                Ok((stream, _)) => stream,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => return,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => {
                    log::warn!("multiplexing socket: {error}");
                    return;
                }
            };
            match peer_uid(&stream) {
                Ok(uid) if uid == self.uid => {}
                Ok(uid) => {
                    log::warn!("refused a connection of user {uid}");
                    continue;
                }
                Err(error) => {
                    log::warn!("refused a connection of an unknown user: {error}");
                    continue;
                }
            }
            if let Err(error) = stream.set_nonblocking(true) {
                log::warn!("multiplexing socket: {error}");
                continue;
            }
            self.next_client += 1;
            let id = ClientId(self.next_client);
            let mut client = Client::new(stream);
            client.send(&ServerMessage::Hello(Hello {
                version: crate::VERSION.to_owned(),
                handoff_format: HANDOFF_FORMAT,
            }));
            client.flush();
            self.clients.insert(id, client);
            self.seen_client = true;
        }
    }

    /// Reads once what `id` sent and handles the messages it completes.
    fn read_client(&mut self, id: ClientId) {
        let Some(client) = self.clients.get_mut(&id) else {
            return;
        };
        client.read(&mut vec![0u8; READ_CHUNK]);
        loop {
            let Some(client) = self.clients.get_mut(&id) else {
                return;
            };
            let message = match client.decoder.next_frame() {
                Ok(Some(frame)) => ClientMessage::from_frame(&frame),
                Ok(None) => break,
                Err(error) => Err(error),
            };
            match message {
                Ok(message) => self.handle(id, message),
                Err(error) => {
                    log::warn!("dropped a client that sent an invalid message: {error}");
                    client.closed = true;
                    break;
                }
            }
        }
        if let Some(client) = self.clients.get_mut(&id) {
            client.flush();
        }
    }

    fn send(&mut self, id: ClientId, message: &ServerMessage) {
        if let Some(client) = self.clients.get_mut(&id) {
            client.send(message);
        }
    }

    /// Whether `pane` belongs to the window `client` is attached to.
    fn owns(&self, client: ClientId, pane: ServerPaneId) -> bool {
        self.registry.client_of_pane(pane) == Some(client)
    }

    fn handle(&mut self, id: ClientId, message: ClientMessage) {
        let greeted = self.clients.get(&id).is_some_and(|client| client.greeted);
        if !greeted {
            match message {
                ClientMessage::Hello(hello) => {
                    log::debug!("client of version {} connected", hello.version);
                    if let Some(client) = self.clients.get_mut(&id) {
                        client.greeted = true;
                        client.handoff_format = hello.handoff_format;
                    }
                }
                _ => {
                    log::warn!("dropped a client that did not start with Hello");
                    if let Some(client) = self.clients.get_mut(&id) {
                        client.closed = true;
                    }
                }
            }
            return;
        }
        let is_control = self
            .clients
            .get(&id)
            .is_some_and(|client| matches!(client.role, Role::Control { .. }));
        if is_control && !matches!(message, ClientMessage::Hello(_) | ClientMessage::Control(_)) {
            log::warn!("dropped a remote control client that acted as a window");
            if let Some(client) = self.clients.get_mut(&id) {
                client.closed = true;
            }
            return;
        }
        match message {
            ClientMessage::Hello(_) => {}
            ClientMessage::ListDetached => {
                let windows = self.registry.detached();
                self.send(id, &ServerMessage::Windows { windows });
            }
            ClientMessage::CreateWindow { token } => {
                let window = self.registry.create(id, now_ms());
                let uuid = self
                    .registry
                    .get(window)
                    .map(|window| window.uuid)
                    .unwrap_or_default();
                self.send(id, &ServerMessage::WindowCreated { window, uuid });
                if let Some(token) = token {
                    self.window_opened(id, window, token);
                }
            }
            ClientMessage::Attach { window } => match self.registry.attach(window, id, now_ms()) {
                Ok(()) => {
                    let (uuid, panes) = self
                        .registry
                        .get(window)
                        .map(|window| (window.uuid, window.panes.clone()))
                        .unwrap_or_default();
                    // Each pane answers with the size its PTY holds, the size its
                    // recorded output belongs to. A pane gone from the map, or whose
                    // size cannot be read, answers with the default: an unknown size.
                    let panes = panes
                        .into_iter()
                        .map(|pane| {
                            let running = self.panes.get(&pane);
                            let size = match running.map(|pane| pane.pty.size()) {
                                Some(Ok(winsize)) => pty_size(winsize),
                                Some(Err(error)) => {
                                    log::debug!("cannot read the size of pane {}: {error}", pane.0);
                                    PtySize::default()
                                }
                                None => PtySize::default(),
                            };
                            AttachedPane {
                                pane,
                                uuid: running.map(|pane| pane.uuid).unwrap_or_default(),
                                size,
                            }
                        })
                        .collect::<Vec<_>>();
                    self.send(
                        id,
                        &ServerMessage::Attached {
                            window,
                            result: Ok(AttachedWindow { uuid, panes }),
                        },
                    );
                    self.replay(id, window);
                }
                Err(error) => {
                    log::warn!("cannot attach window {}: {error:?}", window.0);
                    let error = match error {
                        registry::AttachError::Unknown => "no such window",
                        registry::AttachError::Taken => "the window is attached to another one",
                    };
                    self.send(
                        id,
                        &ServerMessage::Attached {
                            window,
                            result: Err(error.to_owned()),
                        },
                    );
                }
            },
            ClientMessage::Spawn(spawn) => self.spawn(id, spawn),
            ClientMessage::Input { pane, bytes } => {
                if self.owns(id, pane)
                    && let Some(pane) = self.panes.get_mut(&pane)
                {
                    pane.input.extend(bytes);
                    pane.flush_input();
                }
            }
            ClientMessage::Resize { pane, size } => {
                if self.owns(id, pane)
                    && let Some(pane) = self.panes.get(&pane)
                    && let Err(error) = pane.pty.resize(size)
                {
                    log::warn!("cannot resize a pane: {error}");
                }
            }
            ClientMessage::Trim { pane, offset } => {
                if self.owns(id, pane)
                    && let Some(pane) = self.panes.get_mut(&pane)
                {
                    pane.journal.trim(offset);
                }
            }
            ClientMessage::Patch {
                pane,
                start,
                end,
                bytes,
            } => {
                if self.owns(id, pane)
                    && let Some(pane) = self.panes.get_mut(&pane)
                    && let Err(error) = pane.journal.patch(start, end, &bytes)
                {
                    log::warn!("cannot patch a pane journal: {error:?}");
                }
            }
            ClientMessage::Keep { pane, ranges } => {
                if self.owns(id, pane)
                    && let Some(pane) = self.panes.get_mut(&pane)
                {
                    pane.journal.keep(ranges);
                }
            }
            ClientMessage::SetLayout { layout } => {
                self.registry.set_layout(id, layout);
            }
            ClientMessage::Detach => self.registry.detach(id, now_ms()),
            ClientMessage::CloseWindow => {
                if let Some(window) = self.registry.window_of(id) {
                    for pane in self.registry.close(window) {
                        self.close_pane(pane);
                    }
                }
            }
            ClientMessage::ClosePane { pane } => {
                if self.owns(id, pane) {
                    self.registry.remove_pane(pane);
                    self.close_pane(pane);
                }
            }
            ClientMessage::QueryForeground { request, pane } => {
                let program = self
                    .panes
                    .get(&pane)
                    .filter(|_| self.owns(id, pane))
                    .and_then(|pane| pane.pty.foreground());
                self.send(id, &ServerMessage::Foreground { request, program });
            }
            ClientMessage::QueryCwd { request, pane } => {
                let path = self
                    .panes
                    .get(&pane)
                    .filter(|_| self.owns(id, pane))
                    .and_then(|pane| pane.pty.current_dir());
                self.send(id, &ServerMessage::Cwd { request, path });
            }
            ClientMessage::Control(request) => self.control(id, request),
            ClientMessage::CommandDone { request, result } => {
                self.command_done(id, request, result);
            }
            ClientMessage::Event(event) => self.window_event(id, event),
            ClientMessage::Upgrade { exe } => self.upgrade(id, &exe),
        }
    }

    /// Hands the server over to the binary `exe` that the window of `id` runs, in the
    /// same process. Only returns when the handover failed: this server then goes on,
    /// and the connection of `id` is closed, so that its window connects to it again
    /// and finds the same version.
    fn upgrade(&mut self, id: ClientId, exe: &Path) {
        let readable = self
            .clients
            .get(&id)
            .is_some_and(|client| client.handoff_format >= HANDOFF_FORMAT);
        if readable {
            log::info!("the multiplexing server hands over to {}", exe.display());
            let error = self.hand_over(exe);
            log::warn!("cannot hand over to {}: {error}", exe.display());
        } else {
            log::warn!("handover refused: the binary of the window cannot read this server");
        }
        if let Some(client) = self.clients.get_mut(&id) {
            client.closed = true;
        }
    }

    /// Writes the state of the server, keeps its descriptors open across `exec` and runs
    /// `exe --mux --resume <fd>`. Returns the error when the binary did not start; the
    /// descriptors are then closed on `exec` again.
    fn hand_over(&mut self, exe: &Path) -> io::Error {
        let state = match self.write_state() {
            Ok(state) => state,
            Err(error) => return error,
        };
        let mut inherited = vec![
            self.listener.as_raw_fd(),
            self.lock.as_raw_fd(),
            state.as_raw_fd(),
        ];
        inherited.extend(self.panes.values().map(|pane| pane.pty.fd()));
        let kept = inherited
            .iter()
            .try_for_each(|&fd| pty::set_inherited(fd, true));
        let error = match kept {
            Ok(()) => Command::new(exe)
                .arg("--mux")
                .arg("--resume")
                .arg(state.as_raw_fd().to_string())
                .exec(),
            Err(error) => error,
        };
        for fd in inherited {
            if let Err(error) = pty::set_inherited(fd, false) {
                log::debug!("cannot close descriptor {fd} on exec again: {error}");
            }
        }
        error
    }

    /// The state of the server in a file read from its start, for [`handoff::read`].
    fn write_state(&self) -> io::Result<File> {
        let now = now_ms();
        let windows = self
            .registry
            .windows()
            .iter()
            .filter(|(_, window)| !window.panes.is_empty())
            .map(|(id, window)| WindowState {
                id: id.0,
                panes: window.panes.iter().map(|pane| pane.0).collect(),
                layout: window.layout.clone(),
                // The windows attached now detach with the handover.
                detached_at_ms: if window.client.is_some() {
                    now
                } else {
                    window.detached_at_ms
                },
                uuid: window.uuid,
            })
            .collect();
        let panes = self
            .panes
            .iter()
            .map(|(id, pane)| PaneState {
                id: id.0,
                master: pane.pty.fd(),
                pid: pane.pty.pid(),
                journal_start: pane.journal.start(),
                journal_len: pane.journal.len() as u64,
                truncated: pane.journal.is_truncated(),
                input_len: pane.input.len() as u64,
                eof: pane.eof,
                protected: pane.journal.protected().to_vec(),
                kept: pane
                    .journal
                    .kept()
                    .map(|segment| KeptState {
                        start: segment.start,
                        len: segment.bytes.len() as u64,
                    })
                    .collect(),
                uuid: pane.uuid,
            })
            .collect();
        let header = Header {
            listener: self.listener.as_raw_fd(),
            lock: self.lock.as_raw_fd(),
            last_pane: self.next_pane,
            last_window: self.registry.last_window(),
            windows,
            panes,
        };
        let bytes = self.panes.values().flat_map(|pane| {
            let (journal_front, journal_back) = pane.journal.as_slices();
            let (input_front, input_back) = pane.input.as_slices();
            [journal_front, journal_back]
                .into_iter()
                .chain(pane.journal.kept().map(|segment| segment.bytes.as_slice()))
                .chain([input_front, input_back])
        });
        let mut file = state_file(&self.dir)?;
        handoff::write(&mut BufWriter::new(&mut file), &header, bytes)?;
        file.rewind()?;
        Ok(file)
    }

    /// Starts the pane of `spawn` in the window of `id`, and answers with its ids. Its
    /// programs find its UUID in [`PANE_ID_VAR`], whatever the window set there: a window
    /// started from a pane has the one of that pane in its environment.
    fn spawn(&mut self, id: ClientId, mut spawn: Spawn) {
        let result = if self.registry.window_of(id) != Some(spawn.window) {
            Err(format!("window {} is not attached", spawn.window.0))
        } else {
            let uuid = Uuid::now_v7();
            // The last value given to a variable wins.
            spawn.env.push((PANE_ID_VAR.to_owned(), uuid.to_string()));
            match PanePty::spawn(&spawn) {
                Ok(pty) => {
                    self.next_pane += 1;
                    let pane = ServerPaneId(self.next_pane);
                    self.registry.add_pane(spawn.window, pane);
                    self.panes.insert(
                        pane,
                        Pane {
                            uuid,
                            pty,
                            journal: Journal::new(),
                            input: VecDeque::new(),
                            eof: false,
                        },
                    );
                    Ok(SpawnedPane { pane, uuid })
                }
                Err(error) => Err(pty::spawn_error(&spawn.program, &error)),
            }
        };
        let started = result.is_ok();
        self.send(
            id,
            &ServerMessage::Spawned {
                request: spawn.request,
                result,
            },
        );
        self.window_started(id, started);
    }

    /// Sends the journal of each pane of `window` to `id`, which just attached. The
    /// output that follows goes out after it, with no gap: both are queued in order.
    fn replay(&mut self, id: ClientId, window: WindowId) {
        let panes = self
            .registry
            .get(window)
            .map(|window| window.panes.clone())
            .unwrap_or_default();
        let reads_kept = self
            .clients
            .get(&id)
            .is_some_and(|client| client.handoff_format >= KEEP_HANDOFF_FORMAT);
        for pane in panes {
            let kept: Vec<Segment> = self
                .panes
                .get(&pane)
                .filter(|_| reads_kept)
                .map(|pane| pane.journal.kept().cloned().collect())
                .unwrap_or_default();
            for Segment { start, bytes } in kept {
                self.send(id, &ServerMessage::ReplayKept { pane, start, bytes });
            }
            let Some(slice) = self.panes.get(&pane).map(|pane| pane.journal.replay()) else {
                continue;
            };
            self.send(
                id,
                &ServerMessage::Replay {
                    pane,
                    from_offset: slice.from_offset,
                    truncated: slice.truncated,
                    bytes: slice.bytes,
                },
            );
        }
    }

    /// Reads what the program of `id` wrote, keeps it in the journal and passes it on
    /// to the attached client.
    fn read_pane(&mut self, id: ServerPaneId) {
        let client = self.registry.client_of_pane(id);
        let Some(pane) = self.panes.get_mut(&id) else {
            return;
        };
        let mut buf = vec![0u8; READ_CHUNK];
        let read = match pane.pty.read(&mut buf) {
            Ok(0) => {
                pane.eof = true;
                return;
            }
            Ok(read) => read,
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) =>
            {
                return;
            }
            Err(error) => {
                log::debug!("pane output ended: {error}");
                pane.eof = true;
                return;
            }
        };
        let bytes = &buf[..read];
        pane.journal.append(bytes);
        if let Some(client) = client.and_then(|client| self.clients.get_mut(&client)) {
            client.send(&ServerMessage::Output {
                pane: id,
                bytes: bytes.to_vec(),
            });
        }
    }

    /// Reaps the ended processes: the last output of each pane is read and the pane is
    /// gone.
    fn reap(&mut self) {
        loop {
            let mut status = 0;
            // SAFETY: `status` is a valid out pointer.
            let pid = unsafe { libc::waitpid(-1, &mut status, libc::WNOHANG) };
            if pid <= 0 {
                return;
            }
            let Some(pane) = self
                .panes
                .iter()
                .find_map(|(id, pane)| (pane.pty.pid() == pid).then_some(*id))
            else {
                // The process of a closed pane.
                continue;
            };
            self.drain_pane(pane);
            if libc::WIFSIGNALED(status) {
                let signal = libc::WTERMSIG(status);
                log::warn!("pane {pane:?}: process {pid} ended by signal {signal}");
            }
            if let Some(client) = self.registry.client_of_pane(pane) {
                self.send(
                    client,
                    &ServerMessage::PaneExited {
                        pane,
                        status: exit_code(status),
                    },
                );
            }
            let Some(window) = self.registry.window_of_pane(pane) else {
                self.panes.remove(&pane);
                continue;
            };
            let ids = self.registry.get(window).zip(self.panes.get(&pane));
            if let Some((window, pane)) = ids.map(|(window, pane)| (window.uuid, pane.uuid)) {
                let exit_code = exit_code(status);
                self.tell(Change::PaneExited { pane, exit_code }, window);
            }
            self.change_window(window, |server| {
                server.registry.remove_pane(pane);
                server.panes.remove(&pane);
            });
        }
    }

    /// Reads all the output left in the PTY of `id`.
    fn drain_pane(&mut self, id: ServerPaneId) {
        loop {
            let before = self.panes.get(&id).map(|pane| pane.journal.end());
            self.read_pane(id);
            let after = self.panes.get(&id).map(|pane| pane.journal.end());
            if before == after {
                return;
            }
        }
    }

    /// Stops the program of `pane` and forgets it; its process is reaped later.
    fn close_pane(&mut self, pane: ServerPaneId) {
        if let Some(pane) = self.panes.remove(&pane) {
            pane.pty.hang_up();
        }
    }

    /// Does what the user chose in the menu of the icon.
    fn take(&mut self, action: tray::Action) {
        match action {
            tray::Action::Reopen => reopen(),
            tray::Action::StopAll => {
                log::info!("stopping the programs of the detached windows");
                for pane in self.registry.close_detached() {
                    self.close_pane(pane);
                }
            }
        }
    }

    /// Stops every program, when the user's session ends.
    fn stop_all(&mut self) {
        for (_, pane) in std::mem::take(&mut self.panes) {
            pane.pty.hang_up();
        }
    }

    /// Drops the clients whose connection ended: their window is detached.
    fn drop_closed_clients(&mut self) {
        let closed: Vec<_> = self
            .clients
            .iter()
            .filter(|(_, client)| client.closed)
            .map(|(id, _)| *id)
            .collect();
        for id in closed {
            self.registry.detach(id, now_ms());
            self.clients.remove(&id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_codes_come_from_normal_exits_only() {
        // `waitpid` statuses: exit code in the second byte, signal in the low bits.
        assert_eq!(exit_code(3 << 8), Some(3));
        assert_eq!(exit_code(0), Some(0));
        assert_eq!(exit_code(libc::SIGHUP), None);
    }

    #[test]
    fn the_socket_and_the_lock_live_in_the_runtime_folder() {
        let dir = Path::new("/run/user/1000/graphene");
        assert_eq!(socket_path(dir), dir.join("mux.sock"));
        assert_eq!(lock_path(dir), dir.join("mux.lock"));
    }

    /// A client and the window at the other end of its socket.
    fn client_and_window() -> (Client, UnixStream) {
        let (stream, window) = UnixStream::pair().unwrap();
        stream.set_nonblocking(true).unwrap();
        (Client::new(stream), window)
    }

    /// An input message whose frame takes about 1 KiB.
    fn input(byte: u8) -> ClientMessage {
        ClientMessage::Input {
            pane: ServerPaneId(1),
            bytes: vec![byte; 1024],
        }
    }

    fn output() -> ServerMessage {
        ServerMessage::Output {
            pane: ServerPaneId(1),
            bytes: b"output".to_vec(),
        }
    }

    /// Checks that `client`, whose window left after it sent `sent`, gives up on its
    /// output but still reads every message before it closes.
    fn assert_reads_all_then_closes(mut client: Client, sent: &[ClientMessage]) {
        // The write may be accepted for a while: macOS refuses it only once the socket is
        // closed, not shut down, and a process that another test starts holds a copy of
        // the socket until its `exec`.
        let deadline = Instant::now() + Duration::from_secs(10);
        while !client.output_closed && !client.closed {
            assert!(Instant::now() < deadline, "the output is still accepted");
            client.send(&output());
            client.flush();
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(!client.closed, "closed before the last messages were read");
        assert!(client.out.is_empty());

        client.send(&output());
        assert!(
            client.out.is_empty(),
            "output queued for a window that left"
        );

        let mut received = Vec::new();
        let mut buf = [0u8; 512];
        while !client.closed {
            let pending = client.decoder.pending();
            client.read(&mut buf);
            assert!(
                client.closed || client.decoder.pending() > pending,
                "nothing read, and the client is still open"
            );
            while let Some(frame) = client.decoder.next_frame().unwrap() {
                received.push(ClientMessage::from_frame(&frame).unwrap());
            }
        }
        assert_eq!(received, sent);
    }

    #[test]
    fn a_turn_reads_no_more_than_its_buffer_from_a_window() {
        let (mut client, mut window) = client_and_window();
        window.write_all(&[0; 4096]).unwrap();

        let mut buf = [0u8; 1024];
        client.read(&mut buf);
        assert_eq!(client.decoder.pending(), 1024);
        client.read(&mut buf);
        assert_eq!(client.decoder.pending(), 2048);
        assert!(!client.closed);
    }

    #[test]
    fn a_window_with_nothing_to_read_stays_open() {
        let (mut client, _window) = client_and_window();
        client.read(&mut [0u8; 1024]);
        assert_eq!(client.decoder.pending(), 0);
        assert!(!client.closed);
    }

    #[test]
    fn the_last_messages_of_a_window_that_left_are_read() {
        let (client, mut window) = client_and_window();
        let sent = [input(b'a'), input(b'b'), ClientMessage::CloseWindow];
        for message in &sent {
            window.write_all(&message.to_frame().to_bytes()).unwrap();
        }
        // As `Connection` does.
        window.shutdown(std::net::Shutdown::Both).unwrap();
        drop(window);
        assert_reads_all_then_closes(client, &sent);
    }

    /// Linux reports a reset, not a broken pipe, when the window left output unread.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_last_messages_of_a_window_that_left_output_unread_are_read() {
        let (mut client, mut window) = client_and_window();
        client.send(&output());
        client.flush();
        let sent = [input(b'a'), input(b'b'), ClientMessage::CloseWindow];
        for message in &sent {
            window.write_all(&message.to_frame().to_bytes()).unwrap();
        }
        drop(window);
        // A process that another test starts holds a copy of the socket until its `exec`.
        let mut hang_up = libc::pollfd {
            fd: client.stream.as_raw_fd(),
            events: 0,
            revents: 0,
        };
        // SAFETY: `hang_up` is one valid entry.
        assert_eq!(unsafe { libc::poll(&mut hang_up, 1, 10_000) }, 1);
        assert_reads_all_then_closes(client, &sent);
    }
}
