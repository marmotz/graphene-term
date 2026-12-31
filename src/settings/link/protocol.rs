//! The messages between the settings process and the terminals, over the socket of each
//! terminal: one line of JSON each. Unknown messages and fields are ignored, so that
//! versions can differ after an update.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::HelpRequest;
use crate::i18n::SettingsField;
use crate::settings::trigger_editor::{Preview, TriggerQuery};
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
    Colors {
        palette: Box<Palette>,
        /// Whether to keep them over the reloads: those of an imported theme.
        #[serde(default)]
        held: bool,
    },
    /// A theme was picked: it replaces the high contrast one.
    ThemePicked,
    /// Looks for a trigger pattern in the output of the active pane, answered with
    /// [`ToSettings::TriggerPreview`].
    PreviewTriggers { query: TriggerQuery },
    /// Saves the window as a layout under this name, answered with
    /// [`ToSettings::LayoutsSaved`].
    SaveLayout { name: String },
    /// Shows a page of the help panel.
    OpenHelp(HelpMessage),
    /// The settings window got or lost the keyboard focus.
    SettingsFocus { focused: bool },
}

/// A [`HelpRequest`] as sent, its names being checked by the terminal.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HelpMessage {
    /// The name of the setting.
    pub setting: Option<String>,
    pub changelog: bool,
    /// The page and the anchor of a section of the guide.
    pub section: Option<(String, String)>,
}

impl From<&HelpRequest> for HelpMessage {
    fn from(request: &HelpRequest) -> Self {
        Self {
            setting: request.setting.map(|field| format!("{field:?}")),
            changelog: request.changelog,
            section: request
                .section
                .map(|(page, anchor)| (page.to_owned(), anchor.to_owned())),
        }
    }
}

impl HelpMessage {
    /// The request, without what this version does not know.
    pub fn request(&self) -> HelpRequest {
        HelpRequest {
            setting: self.setting.as_deref().and_then(|name| {
                SettingsField::ALL
                    .into_iter()
                    .find(|field| format!("{field:?}") == name)
            }),
            changelog: self.changelog,
            section: self.section.as_ref().and_then(|(page, anchor)| {
                super::GUIDE_SECTIONS
                    .into_iter()
                    .find(|section| section.0 == page && section.1 == anchor)
            }),
        }
    }
}

/// What a terminal sends to the settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToSettings {
    State(TerminalState),
    /// What the pattern of [`ToTerminal::PreviewTriggers`] finds.
    TriggerPreview {
        preview: Preview,
    },
    /// The window was saved as a layout: the layouts are to be read again.
    LayoutsSaved,
}

/// Where the window of a terminal stands.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TerminalState {
    /// Whether it counts to keep the settings open: not a hidden quick terminal.
    pub visible: bool,
    /// When it last got the keyboard focus, in milliseconds since the Unix epoch; 0
    /// when it never did.
    pub focused_at: u64,
    /// The current directory of each local pane, sorted, the projects of the snippets
    /// are found from.
    pub pane_dirs: Vec<PathBuf>,
    /// That of the active pane.
    pub active_dir: Option<PathBuf>,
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
