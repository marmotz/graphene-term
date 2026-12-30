//! The request opening the settings window, sent to the settings process: one line of
//! JSON, whose unknown fields are ignored so that versions can differ after an update.

use serde::{Deserialize, Serialize};

use crate::i18n::SettingsSection;

/// What to show when the settings open, or come to the front.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OpenRequest {
    /// The section to show, by its key (`SettingsSection::from_key`); the one shown
    /// already without it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    /// The pattern of a new trigger, shown in the trigger editor.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
    /// The activation token letting the window come to the front (Wayland, startup
    /// notification).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
}

impl OpenRequest {
    /// Opens the settings on `section`.
    pub fn section(section: SettingsSection) -> Self {
        Self {
            section: Some(section.key().to_owned()),
            ..Self::default()
        }
    }

    /// Opens the trigger editor on a new trigger looking for `pattern`.
    pub fn new_trigger(pattern: String) -> Self {
        Self {
            pattern: Some(pattern),
            ..Self::default()
        }
    }

    /// The request of `line`, `None` when it is not one.
    pub fn parse(line: &str) -> Option<Self> {
        serde_json::from_str(line.trim()).ok()
    }

    /// The line sending this request.
    pub fn line(&self) -> String {
        // Strings only: it cannot fail.
        let json = serde_json::to_string(self).unwrap_or_else(|_| "{}".to_owned());
        format!("{json}\n")
    }
}

#[cfg(test)]
mod tests;
