//! The settings side of the link: connects to the socket of every terminal, those
//! opening later included, and keeps where each of them stands.

use std::collections::{BTreeMap, HashSet};
use std::io;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use super::protocol::{self, TerminalState, ToSettings, ToTerminal};
use crate::quick_terminal::control::try_lock;
use crate::settings::trigger_editor::{Preview, TriggerQuery};

/// Interval between two looks for new terminals.
const SCAN_INTERVAL: Duration = Duration::from_millis(500);

/// What the connections hand to the event loop of the settings.
#[derive(Debug)]
pub enum TerminalEvent {
    /// A terminal of this process was reached; the stream writes to it.
    Connected(u32, UnixStream),
    State(u32, TerminalState),
    Preview(u32, Preview),
    LayoutsSaved,
    Disconnected(u32),
}

/// The processes connected, or being read.
type Known = Arc<Mutex<HashSet<u32>>>;

/// Connects to the terminals of the runtime folder `runtime`, from a thread of its own,
/// until `on_event` returns `false` (the event loop is closed).
pub fn watch(
    runtime: &Path,
    on_event: impl Fn(TerminalEvent) -> bool + Clone + Send + 'static,
) -> io::Result<()> {
    let dir = protocol::windows_dir(runtime);
    std::thread::Builder::new()
        .name("settings-terminals".into())
        .spawn(move || {
            let known = Known::default();
            while scan(&dir, &known, &on_event) {
                std::thread::sleep(SCAN_INTERVAL);
            }
        })?;
    Ok(())
}

/// Connects to the sockets of `dir` not connected yet. `false` when the event loop is
/// closed.
fn scan(
    dir: &Path,
    known: &Known,
    on_event: &(impl Fn(TerminalEvent) -> bool + Clone + Send + 'static),
) -> bool {
    // No folder until a first terminal listens.
    let Ok(entries) = std::fs::read_dir(dir) else {
        return true;
    };
    let sockets: Vec<(u32, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let pid = protocol::socket_pid(entry.file_name().to_str()?)?;
            Some((pid, entry.path()))
        })
        .collect();
    for (pid, socket) in sockets {
        if locked(known).contains(&pid) {
            continue;
        }
        match UnixStream::connect(&socket).and_then(|stream| Ok((stream.try_clone()?, stream))) {
            Ok((writer, reader)) => {
                if !on_event(TerminalEvent::Connected(pid, writer)) {
                    return false;
                }
                locked(known).insert(pid);
                if let Err(error) = follow(pid, reader, known.clone(), on_event.clone()) {
                    log::warn!("cannot follow a terminal: {error}");
                    locked(known).remove(&pid);
                    on_event(TerminalEvent::Disconnected(pid));
                }
            }
            Err(error) if error.kind() == io::ErrorKind::ConnectionRefused => {
                remove_stale(dir, pid);
            }
            Err(error) => log::debug!("cannot reach the terminal {pid}: {error}"),
        }
    }
    true
}

/// Reads the messages of the terminal `pid` in a thread of its own.
fn follow(
    pid: u32,
    stream: UnixStream,
    known: Known,
    on_event: impl Fn(TerminalEvent) -> bool + Send + 'static,
) -> io::Result<()> {
    std::thread::Builder::new()
        .name("settings-terminal".into())
        .spawn(move || {
            let read = protocol::read(stream, |message| {
                on_event(match message {
                    ToSettings::State(state) => TerminalEvent::State(pid, state),
                    ToSettings::TriggerPreview { preview } => TerminalEvent::Preview(pid, preview),
                    ToSettings::LayoutsSaved => TerminalEvent::LayoutsSaved,
                })
            });
            if let Err(error) = read {
                log::debug!("settings link: {error}");
            }
            on_event(TerminalEvent::Disconnected(pid));
            // After the event: a new connection is announced after this one ended.
            locked(&known).remove(&pid);
        })?;
    Ok(())
}

fn locked(known: &Known) -> std::sync::MutexGuard<'_, HashSet<u32>> {
    known.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Removes the files of the terminal `pid`, which died without doing it: its lock is
/// free.
fn remove_stale(dir: &Path, pid: u32) {
    let lock_file = protocol::lock_path(dir, pid);
    let Ok(Some(_lock)) = try_lock(&lock_file) else {
        return;
    };
    for file in [protocol::socket_path(dir, pid), lock_file] {
        if let Err(error) = std::fs::remove_file(&file) {
            log::debug!("cannot remove {}: {error}", file.display());
        }
    }
}

struct Terminal {
    stream: UnixStream,
    /// `None` until it says.
    state: Option<TerminalState>,
}

/// The connected terminals. What concerns one of them goes to the last focused, the
/// preview of the triggers and the focus of the settings following it when it changes.
#[derive(Default)]
pub struct Terminals {
    connected: BTreeMap<u32, Terminal>,
    /// Whether a visible terminal was ever connected.
    seen_visible: bool,
    /// The last preview asked for.
    query: Option<TriggerQuery>,
    /// The terminal it was asked of.
    asked: Option<u32>,
    /// Whether the settings window has the keyboard focus.
    focused: bool,
    /// The terminal told so.
    told_focused: Option<u32>,
}

impl Terminals {
    pub fn handle(&mut self, event: TerminalEvent) {
        match event {
            TerminalEvent::Connected(pid, stream) => {
                let terminal = Terminal {
                    stream,
                    state: None,
                };
                self.connected.insert(pid, terminal);
            }
            TerminalEvent::State(pid, state) => {
                if let Some(terminal) = self.connected.get_mut(&pid) {
                    self.seen_visible |= state.visible;
                    terminal.state = Some(state);
                }
            }
            // Read by the window.
            TerminalEvent::Preview(..) | TerminalEvent::LayoutsSaved => return,
            TerminalEvent::Disconnected(pid) => {
                self.connected.remove(&pid);
                self.asked = self.asked.filter(|asked| *asked != pid);
                self.told_focused = self.told_focused.filter(|told| *told != pid);
            }
        }
        self.follow_target();
    }

    /// The terminal which had the focus last, among those which said where they stand.
    fn target(&self) -> Option<u32> {
        self.connected
            .iter()
            .filter_map(|(pid, terminal)| Some((*pid, terminal.state.as_ref()?)))
            .max_by_key(|(_, state)| (state.focused_at, state.visible))
            .map(|(pid, _)| pid)
    }

    /// Hands the preview and the focus to the last focused terminal, when it changed.
    fn follow_target(&mut self) {
        let Some(target) = self.target() else {
            return;
        };
        if self.asked != Some(target)
            && let Some(query) = self.query.clone()
        {
            self.asked = Some(target);
            self.write(target, &ToTerminal::PreviewTriggers { query });
        }
        if self.focused && self.told_focused != Some(target) {
            if let Some(told) = self.told_focused.replace(target) {
                self.write(told, &ToTerminal::SettingsFocus { focused: false });
            }
            self.write(target, &ToTerminal::SettingsFocus { focused: true });
        }
    }

    /// Asks the last focused terminal what `query` finds, or the first to connect.
    pub fn preview_triggers(&mut self, query: TriggerQuery) {
        self.query = Some(query);
        self.asked = None;
        self.follow_target();
    }

    /// Whether the preview of the terminal `pid` is that of the terminal asked.
    pub fn answers(&self, pid: u32) -> bool {
        self.asked == Some(pid)
    }

    /// Tells the last focused terminal whether the settings window has the focus.
    pub fn settings_focus(&mut self, focused: bool) {
        self.focused = focused;
        if focused {
            self.follow_target();
        } else if let Some(told) = self.told_focused.take() {
            self.write(told, &ToTerminal::SettingsFocus { focused: false });
        }
    }

    /// The directories of the panes of the last focused terminal, and that of its
    /// active one.
    pub fn dirs(&self) -> Option<(Vec<PathBuf>, Option<PathBuf>)> {
        let state = self.connected.get(&self.target()?)?.state.as_ref()?;
        Some((state.pane_dirs.clone(), state.active_dir.clone()))
    }

    /// Sends `message` to the last focused terminal.
    pub fn send(&self, message: &ToTerminal) {
        match self.target() {
            Some(pid) => self.write(pid, message),
            None => log::warn!("no terminal to send the request of the settings to"),
        }
    }

    fn write(&self, pid: u32, message: &ToTerminal) {
        if let Some(terminal) = self.connected.get(&pid)
            && let Err(error) = protocol::write(&terminal.stream, message)
        {
            log::debug!("cannot send to the terminal {pid}: {error}");
        }
    }

    /// Sends `message` to every terminal.
    pub fn broadcast(&self, message: &ToTerminal) {
        for pid in self.connected.keys() {
            self.write(*pid, message);
        }
    }

    /// Whether the last visible terminal is gone: there was one, and every one still
    /// connected said it is hidden. The settings opened without any terminal stay.
    pub fn none_visible_left(&self) -> bool {
        self.seen_visible
            && self
                .connected
                .values()
                .all(|terminal| terminal.state.as_ref().is_some_and(|state| !state.visible))
    }
}

#[cfg(test)]
mod tests;
