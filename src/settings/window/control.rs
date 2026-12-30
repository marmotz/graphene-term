//! The single settings process: `settings.lock`, held by it for its whole life, and
//! `settings.sock`, where each connection sends one [`OpenRequest`] line. Both live in
//! the runtime folder (`config::runtime_dir`), whose `0700` mode protects the socket.

use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::quick_terminal::control::{timeout_set, try_lock};
use crate::settings::link::open::OpenRequest;

/// Time a second process waits for the first to listen, or to end.
pub const STARTUP_WAIT: Duration = Duration::from_secs(10);
/// Interval between two attempts.
const POLL_INTERVAL: Duration = Duration::from_millis(50);
/// Time the socket thread waits for the line of a connection.
const READ_TIMEOUT: Duration = Duration::from_secs(1);
/// The longest line read.
const LINE_LIMIT: u64 = 1 << 20;

/// Lock file of the settings process in the runtime folder `dir`.
pub fn lock_path(dir: &Path) -> PathBuf {
    dir.join("settings.lock")
}

/// Socket of the settings process in the runtime folder `dir`.
pub fn socket_path(dir: &Path) -> PathBuf {
    dir.join("settings.sock")
}

/// Takes the single instance lock of the runtime folder `dir`. `None` when another
/// process holds it and took `request`: this one must exit. A holder which neither
/// listens nor ends is retried for `wait`. The lock lasts as long as the returned file
/// is open.
pub fn claim(dir: &Path, request: &OpenRequest, wait: Duration) -> io::Result<Option<File>> {
    let deadline = Instant::now() + wait;
    loop {
        if let Some(lock) = try_lock(&lock_path(dir))? {
            return Ok(Some(lock));
        }
        match send(&socket_path(dir), request) {
            Ok(()) => return Ok(None),
            Err(error) if Instant::now() >= deadline => return Err(error),
            // It starts and does not listen yet, or it ends.
            Err(_) => std::thread::sleep(POLL_INTERVAL),
        }
    }
}

/// Sends `request` to the process listening on `socket`.
pub fn send(socket: &Path, request: &OpenRequest) -> io::Result<()> {
    let mut stream = UnixStream::connect(socket)?;
    stream.write_all(request.line().as_bytes())
}

/// Listens on the socket of the runtime folder `dir`. Only the lock holder calls it,
/// so a socket file left there belongs to a process that died and is replaced.
pub fn bind(dir: &Path) -> io::Result<UnixListener> {
    let socket = socket_path(dir);
    remove(&socket)?;
    UnixListener::bind(socket)
}

/// Removes the socket of the runtime folder `dir`, before its holder ends: the next
/// process then waits for the lock rather than talking to one which no longer answers.
pub fn close(dir: &Path) {
    if let Err(error) = remove(&socket_path(dir)) {
        log::debug!("cannot remove the settings socket: {error}");
    }
}

fn remove(socket: &Path) -> io::Result<()> {
    match std::fs::remove_file(socket) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Reads the requests of `listener` in a thread of its own and hands each to
/// `on_request`, until it returns `false` (the event loop is closed).
pub fn serve(
    listener: UnixListener,
    mut on_request: impl FnMut(OpenRequest) -> bool + Send + 'static,
) -> io::Result<std::thread::JoinHandle<()>> {
    std::thread::Builder::new()
        .name("settings-socket".into())
        .spawn(move || {
            for stream in listener.incoming() {
                match stream.and_then(read_request) {
                    Ok(Some(request)) => {
                        if !on_request(request) {
                            return;
                        }
                    }
                    Ok(None) => {}
                    Err(error) => log::debug!("settings socket: {error}"),
                }
            }
        })
}

/// The request of one connection; `None` for an empty or unknown one.
fn read_request(stream: UnixStream) -> io::Result<Option<OpenRequest>> {
    timeout_set(stream.set_read_timeout(Some(READ_TIMEOUT)))?;
    let mut line = String::new();
    BufReader::new(stream.take(LINE_LIMIT)).read_line(&mut line)?;
    let request = OpenRequest::parse(&line);
    if request.is_none() && !line.trim().is_empty() {
        log::warn!("settings socket: unknown request");
    }
    Ok(request)
}

#[cfg(test)]
mod tests;
