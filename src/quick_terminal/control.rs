//! Processes of the quick terminal: the single resident instance, its command socket,
//! the `graphene --quick-toggle` client that talks to it or starts it, the
//! `graphene --quick-quit` one that ends it, and what `graphene ctl show` does when the
//! multiplexing server knows no quick terminal ([`show`]).
//!
//! Both files live in the runtime folder (`config::runtime_dir`), whose `0700` mode is
//! the only protection of the socket:
//!
//! - `quick.lock`, locked with `flock` by the resident process for its whole life, so
//!   that two simultaneous starts never open two quick terminals;
//! - `quick.sock`, where each connection sends one command line ([`QuickCommand`]).

use std::fmt;
use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::os::fd::AsRawFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use super::QuickCommand;

/// Exit code of a `--quick` process that cannot run because the session is Wayland and
/// has no X server (XWayland).
pub const WAYLAND_EXIT_CODE: i32 = 3;
/// Exit code of a `--quick` process that does not run because the quick terminal is
/// disabled (`quick_terminal.enabled = false`).
pub const DISABLED_EXIT_CODE: i32 = 4;
/// Option of `--quick`, internal: when another quick terminal runs, it is shown rather
/// than toggled.
pub const SHOW_OPTION: &str = "--show";
/// Time `--quick-toggle` waits for a new quick terminal process to answer, and a second
/// `--quick` process for the first to listen.
const STARTUP_WAIT: Duration = Duration::from_secs(5);
/// Interval between two checks of a process starting.
const POLL_INTERVAL: Duration = Duration::from_millis(50);
/// Time the socket thread waits for the command line of a connection.
const READ_TIMEOUT: Duration = Duration::from_secs(1);

/// Lock file of the resident process in the runtime folder `dir`.
pub fn lock_path(dir: &Path) -> PathBuf {
    dir.join("quick.lock")
}

/// Command socket of the resident process in the runtime folder `dir`.
pub fn socket_path(dir: &Path) -> PathBuf {
    dir.join("quick.sock")
}

/// Takes the single instance lock of the runtime folder `dir`. `None` when another
/// process holds it: that process is told `command`, if any, and this one must exit. The
/// lock lasts as long as the returned file is open.
pub fn claim(dir: &Path, command: Option<QuickCommand>) -> io::Result<Option<File>> {
    if let Some(lock) = try_lock(&lock_path(dir))? {
        return Ok(Some(lock));
    }
    if let Some(command) = command {
        send_retrying(&socket_path(dir), command, STARTUP_WAIT)?;
    }
    Ok(None)
}

/// Opens and locks `path` exclusively, `None` when another open file holds the lock.
/// The lock lasts as long as the returned file is open.
pub(crate) fn try_lock(path: &Path) -> io::Result<Option<File>> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)?;
    // SAFETY: the descriptor belongs to `file`, open for the whole call.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
        return Ok(Some(file));
    }
    let error = io::Error::last_os_error();
    match error.raw_os_error() {
        Some(libc::EWOULDBLOCK) => Ok(None),
        _ => Err(error),
    }
}

/// Listens on the socket of the runtime folder `dir`. Only the lock holder calls it,
/// so a socket file left there belongs to a process that died and is replaced.
pub fn bind(dir: &Path) -> io::Result<UnixListener> {
    let socket = socket_path(dir);
    match std::fs::remove_file(&socket) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    UnixListener::bind(socket)
}

/// Reads the commands of `listener` in a thread of its own and hands each to
/// `on_command`, until it returns `false` (the event loop is closed). A connection
/// sends one line; an unknown line is logged and dropped.
pub fn serve(
    listener: UnixListener,
    mut on_command: impl FnMut(QuickCommand) -> bool + Send + 'static,
) -> io::Result<std::thread::JoinHandle<()>> {
    std::thread::Builder::new()
        .name("quick-terminal-socket".into())
        .spawn(move || {
            for stream in listener.incoming() {
                let stream = match stream {
                    Ok(stream) => stream,
                    Err(error) => {
                        log::warn!("quick terminal socket: {error}");
                        continue;
                    }
                };
                match read_command(stream) {
                    Ok(Some(command)) => {
                        if !on_command(command) {
                            return;
                        }
                    }
                    Ok(None) => {}
                    Err(error) => log::debug!("quick terminal socket: {error}"),
                }
            }
        })
}

/// The result of setting the read timeout of a connection. macOS refuses it with
/// `EINVAL` once the peer has closed its end, which [`send`] does right after writing:
/// the line is then already there and reading it cannot block.
pub(crate) fn timeout_set(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(error) if error.raw_os_error() == Some(libc::EINVAL) => Ok(()),
        result => result,
    }
}

/// The command line of one connection; `None` for an empty or unknown one.
fn read_command(stream: UnixStream) -> io::Result<Option<QuickCommand>> {
    timeout_set(stream.set_read_timeout(Some(READ_TIMEOUT)))?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line)?;
    let command = QuickCommand::parse(&line);
    if command.is_none() && !line.trim().is_empty() {
        log::warn!("quick terminal socket: unknown command {:?}", line.trim());
    }
    Ok(command)
}

/// Whether a quick terminal listens on the socket of the runtime folder `dir`.
pub fn listens(dir: &Path) -> bool {
    answers(&socket_path(dir))
}

/// Whether a process listens on `socket`. A connection without a command line is dropped
/// by the socket thread.
fn answers(socket: &Path) -> bool {
    UnixStream::connect(socket).is_ok()
}

/// Sends `command` to the process listening on `socket`.
pub fn send(socket: &Path, command: QuickCommand) -> io::Result<()> {
    let mut stream = UnixStream::connect(socket)?;
    stream.write_all(format!("{}\n", command.as_str()).as_bytes())
}

/// Sends `command`, retrying for `wait` while the process holding the lock does not
/// listen yet.
fn send_retrying(socket: &Path, command: QuickCommand, wait: Duration) -> io::Result<()> {
    let deadline = Instant::now() + wait;
    loop {
        match send(socket, command) {
            Ok(()) => return Ok(()),
            Err(error) if Instant::now() >= deadline => return Err(error),
            Err(_) => std::thread::sleep(POLL_INTERVAL),
        }
    }
}

/// Why the quick terminal could not be toggled or shown.
#[derive(Debug, PartialEq, Eq)]
pub enum ToggleError {
    /// The session is Wayland without XWayland, which the quick terminal needs.
    Wayland,
    /// The quick terminal is disabled in the configuration.
    Disabled,
    /// It could not be started, for this reason.
    Failed(String),
}

impl fmt::Display for ToggleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Wayland => f.write_str(
                "the quick terminal needs XWayland under Wayland, and no X server is \
                 available (DISPLAY is empty)",
            ),
            Self::Disabled => f.write_str(
                "the quick terminal is disabled, set enabled = true in the [quick_terminal] \
                 section of config.toml, or turn it on in the settings",
            ),
            Self::Failed(reason) => write!(f, "cannot start the quick terminal: {reason}"),
        }
    }
}

/// `graphene --quick-toggle`: toggles the resident quick terminal of the runtime folder
/// `dir`, or starts it, shown, when there is none.
pub fn toggle(dir: &Path) -> Result<(), ToggleError> {
    let spawn = || spawn_quick(None);
    reach(&socket_path(dir), QuickCommand::Toggle, spawn, STARTUP_WAIT)
}

/// Shows the resident quick terminal of the runtime folder `dir`, or starts it, shown,
/// when there is none. Several calls at once show the same one and never hide it.
pub fn show(dir: &Path) -> Result<(), ToggleError> {
    let spawn = || spawn_quick(Some(SHOW_OPTION));
    reach(&socket_path(dir), QuickCommand::Show, spawn, STARTUP_WAIT)
}

/// Why a `--quick` process that ended with `code` opened no window, when the code tells.
pub fn refusal(code: i32) -> Option<ToggleError> {
    match code {
        WAYLAND_EXIT_CODE => Some(ToggleError::Wayland),
        DISABLED_EXIT_CODE => Some(ToggleError::Disabled),
        _ => None,
    }
}

/// `graphene --quick-quit`: asks the resident quick terminal of the runtime folder `dir`
/// to quit. Does nothing when there is none, and never starts one.
pub fn quit(dir: &Path) -> io::Result<()> {
    match send(&socket_path(dir), QuickCommand::Quit) {
        // No socket, or one left by a process that died.
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
            ) =>
        {
            Ok(())
        }
        result => result,
    }
}

/// Starts the quick terminal of the runtime folder `dir` hidden, for its global hotkey,
/// unless one already listens there or in `release_dir`, the runtime folder of an
/// installed release, which holds the same hotkey. Returns whether it started one; the call waits for that
/// process to end, so it runs in a thread of its own.
pub fn start_hidden(dir: &Path, release_dir: Option<&Path>) -> io::Result<bool> {
    let sockets: Vec<PathBuf> = std::iter::once(dir)
        .chain(release_dir)
        .map(socket_path)
        .collect();
    start_hidden_with(&sockets, || spawn_quick(Some("--hidden")))
}

/// Starts `spawn` unless a process listens on one of `sockets`, and waits for it to end: a
/// second process exits at once, the resident one at the end of the session.
fn start_hidden_with(
    sockets: &[PathBuf],
    spawn: impl FnOnce() -> io::Result<Child>,
) -> io::Result<bool> {
    if sockets.iter().any(|socket| answers(socket)) {
        return Ok(false);
    }
    let mut child = spawn()?;
    child.wait()?;
    Ok(true)
}

/// Sends `command` on `socket`; when nothing listens, starts the quick terminal, shown,
/// with `spawn` and waits up to `wait` for it to listen or exit.
fn reach(
    socket: &Path,
    command: QuickCommand,
    spawn: impl FnOnce() -> io::Result<Child>,
    wait: Duration,
) -> Result<(), ToggleError> {
    if send(socket, command).is_ok() {
        return Ok(());
    }
    let mut child = spawn().map_err(|error| ToggleError::Failed(error.to_string()))?;
    let deadline = Instant::now() + wait;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                // A second process that found the lock taken exits with 0 once it
                // sent its command to the first.
                return match status.code() {
                    Some(0) => Ok(()),
                    code => Err(code.and_then(refusal).unwrap_or_else(|| {
                        ToggleError::Failed(format!("the process stopped ({status})"))
                    })),
                };
            }
            Ok(None) => {}
            Err(error) => return Err(ToggleError::Failed(error.to_string())),
        }
        // The new process starts shown: it only has to listen.
        if answers(socket) {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(ToggleError::Failed(format!(
                "it did not start within {} s",
                wait.as_secs()
            )));
        }
        std::thread::sleep(POLL_INTERVAL);
    }
}

/// Starts `graphene --quick`, with `option` when given, in a session of its own, detached
/// from the terminal of the caller, so that it outlives it.
fn spawn_quick(option: Option<&str>) -> io::Result<Child> {
    use std::os::unix::process::CommandExt;
    let mut command = Command::new(crate::update::installed::executable()?);
    command.arg("--quick");
    command.args(option);
    command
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

#[cfg(test)]
mod tests;
