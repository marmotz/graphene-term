//! What the assistant remembers between launches: `assistant.json` in the state
//! directory, with the provider and model used last. A missing or unreadable file means nothing
//! remembered: the unreadable one is logged.

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::config;
use crate::platform::atomic_file;

/// Name of the file inside the state directory.
pub const ASSISTANT_FILE: &str = "assistant.json";

/// The content of `assistant.json`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AssistantState {
    /// The provider the last request was sent to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_provider: Option<String>,
    /// Its model, `None` for the default one of the provider.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_model: Option<String>,
}

/// `assistant.json` in the state directory ([`config::state_dir`]).
pub fn path() -> Option<PathBuf> {
    config::state_dir().map(|dir| dir.join(ASSISTANT_FILE))
}

impl AssistantState {
    pub fn load(file: &Path) -> AssistantState {
        atomic_file::read_json(file).unwrap_or_default()
    }

    pub fn save(&self, file: &Path) -> io::Result<()> {
        atomic_file::write_json(file, self)
    }
}

#[cfg(test)]
mod tests;
