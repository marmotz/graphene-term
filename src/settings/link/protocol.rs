//! The messages between the settings process and the terminals, over the socket of each
//! terminal: one line of JSON each. Unknown messages and fields are ignored, so that
//! versions can differ after an update.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::theme::palette::Palette;

/// The longest line read.
const LINE_LIMIT: u64 = 1 << 20;
/// Time a write waits for a peer which no longer reads, on the UI thread.
const WRITE_TIMEOUT: Duration = Duration::from_secs(1);

/// What the settings send to a terminal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToTerminal {
    /// The colors to show until the next reload: the color being picked, then the
    /// theme again.
    Colors { palette: Box<Palette> },
    /// A theme was picked: it replaces the high contrast one.
    ThemePicked,
}

/// What a terminal sends to the settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToSettings {
    State(TerminalState),
}

/// Where the window of a terminal stands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TerminalState {
    /// Whether it counts to keep the settings open: not a hidden quick terminal.
    pub visible: bool,
    /// When it last got the keyboard focus, in milliseconds since the Unix epoch; 0
    /// when it never did.
    pub focused_at: u64,
}

/// The folder of the sockets of the terminals in the runtime folder `runtime`.
pub fn windows_dir(runtime: &Path) -> PathBuf {
    runtime.join("windows")
}

/// Socket of the terminal process `pid` in the folder `dir`.
pub fn socket_path(dir: &Path, pid: u32) -> PathBuf {
    dir.join(format!("term-{pid}.sock"))
}

/// Lock file held by the terminal process `pid` for its whole life.
pub fn lock_path(dir: &Path, pid: u32) -> PathBuf {
    dir.join(format!("term-{pid}.lock"))
}

/// The process of the terminal socket named `name`.
pub fn socket_pid(name: &str) -> Option<u32> {
    name.strip_prefix("term-")?
        .strip_suffix(".sock")?
        .parse()
        .ok()
}

/// The line sending `message`.
pub fn line<T: Serialize>(message: &T) -> String {
    // Numbers and strings only: it cannot fail.
    let json = serde_json::to_string(message).unwrap_or_else(|_| "{}".to_owned());
    format!("{json}\n")
}

/// Writes `message` to `stream`.
pub fn write<T: Serialize>(mut stream: &UnixStream, message: &T) -> io::Result<()> {
    stream.set_write_timeout(Some(WRITE_TIMEOUT))?;
    stream.write_all(line(message).as_bytes())
}

/// Hands each message of `stream` to `on_message` until the peer closes it, or
/// `on_message` returns `false`.
pub fn read<T: DeserializeOwned>(
    stream: UnixStream,
    mut on_message: impl FnMut(T) -> bool,
) -> io::Result<()> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    loop {
        line.clear();
        if (&mut reader).take(LINE_LIMIT).read_line(&mut line)? == 0 {
            return Ok(());
        }
        match serde_json::from_str(line.trim()) {
            Ok(message) => {
                if !on_message(message) {
                    return Ok(());
                }
            }
            Err(error) => log::debug!("settings link: unknown message: {error}"),
        }
    }
}

#[cfg(test)]
mod tests;
