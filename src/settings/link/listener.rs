//! The terminal side of the link: each terminal process listens on
//! `<runtime>/windows/term-<pid>.sock`, holding `term-<pid>.lock`, for the settings
//! process to connect to.

use std::fs::File;
use std::io;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::protocol::{self, TerminalState, ToSettings, ToTerminal};
use crate::quick_terminal::control::try_lock;

/// What the listener hands to the event loop of the terminal.
#[derive(Debug, Clone, PartialEq)]
pub enum Incoming {
    /// A settings process connected: the state may now hold more.
    Connected,
    Message(ToTerminal),
    /// A settings process closed its connection, or ended.
    Closed,
}

#[derive(Default)]
struct Published {
    /// The state last sent, sent again to each new connection.
    last: Option<TerminalState>,
    /// The connections, by the order they came in.
    clients: Vec<(u64, UnixStream)>,
}

/// The listening socket of a terminal, removed with its lock file when dropped.
pub struct TerminalListener {
    published: Arc<Mutex<Published>>,
    socket: PathBuf,
    lock_file: PathBuf,
    _lock: File,
}

impl TerminalListener {
    /// Listens for the terminal process `pid` in the runtime folder `runtime`. What the
    /// connections send is handed to `on_incoming`, from their threads.
    pub fn bind(
        runtime: &Path,
        pid: u32,
        on_incoming: impl Fn(Incoming) + Clone + Send + 'static,
    ) -> io::Result<Self> {
        let dir = protocol::windows_dir(runtime);
        std::fs::create_dir_all(&dir)?;
        let lock_file = protocol::lock_path(&dir, pid);
        let lock = try_lock(&lock_file)?.ok_or(io::ErrorKind::AddrInUse)?;
        let socket = protocol::socket_path(&dir, pid);
        // Left by a process of the same identifier which died.
        remove(&socket)?;
        let listener = UnixListener::bind(&socket)?;
        let published = Arc::new(Mutex::new(Published::default()));
        let shared = published.clone();
        std::thread::Builder::new()
            .name("settings-link".into())
            .spawn(move || serve(&listener, &shared, on_incoming))?;
        Ok(Self {
            published,
            socket,
            lock_file,
            _lock: lock,
        })
    }

    /// Whether a settings process is connected.
    pub fn connected(&self) -> bool {
        !locked(&self.published).clients.is_empty()
    }

    /// Sends `state` to the settings, when it changed.
    pub fn publish(&self, state: TerminalState) {
        let mut published = locked(&self.published);
        if published.last.as_ref() == Some(&state) {
            return;
        }
        published.last = Some(state.clone());
        published.write(&ToSettings::State(state));
    }

    /// Sends `message` to the settings.
    pub fn send(&self, message: &ToSettings) {
        locked(&self.published).write(message);
    }
}

impl Published {
    /// Writes `message` to every connection, dropping those which fail.
    fn write(&mut self, message: &ToSettings) {
        self.clients
            .retain(|(_, stream)| match protocol::write(stream, message) {
                Ok(()) => true,
                Err(error) => {
                    log::debug!("settings link: {error}");
                    false
                }
            });
    }
}

impl Drop for TerminalListener {
    fn drop(&mut self) {
        for file in [&self.socket, &self.lock_file] {
            if let Err(error) = remove(file) {
                log::debug!("cannot remove {}: {error}", file.display());
            }
        }
    }
}

fn remove(file: &Path) -> io::Result<()> {
    match std::fs::remove_file(file) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn locked(published: &Mutex<Published>) -> MutexGuard<'_, Published> {
    published.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Accepts the connections of `listener`, each read in a thread of its own.
fn serve(
    listener: &UnixListener,
    published: &Arc<Mutex<Published>>,
    on_incoming: impl Fn(Incoming) + Clone + Send + 'static,
) {
    for (id, stream) in (0..).zip(listener.incoming()) {
        let accepted = stream.and_then(|stream| {
            let reading = stream.try_clone()?;
            {
                let mut published = locked(published);
                if let Some(state) = published.last.clone() {
                    protocol::write(&stream, &ToSettings::State(state))?;
                }
                published.clients.push((id, stream));
            }
            let published = published.clone();
            let on_incoming = on_incoming.clone();
            std::thread::Builder::new()
                .name("settings-link-read".into())
                .spawn(move || {
                    on_incoming(Incoming::Connected);
                    let read = protocol::read(reading, |message| {
                        on_incoming(Incoming::Message(message));
                        true
                    });
                    if let Err(error) = read {
                        log::debug!("settings link: {error}");
                    }
                    locked(&published)
                        .clients
                        .retain(|(client, _)| *client != id);
                    on_incoming(Incoming::Closed);
                })
        });
        if let Err(error) = accepted {
            log::warn!("settings link: {error}");
        }
    }
}

#[cfg(test)]
mod tests;
