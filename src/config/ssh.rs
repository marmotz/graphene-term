//! The `[ssh]` section: how the shell integration reaches the hosts of `ssh`.

use std::collections::BTreeMap;
use std::path::Path;

use super::ConfigError;
use super::edit::{self, ConfigEdit};

/// Shell integration on a remote host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SshMode {
    /// The scripts are copied once on the host and reused.
    #[default]
    Cache,
    /// The scripts are sent at each connection and leave no file behind.
    Ephemeral,
    /// A dialog asks at the first connection to an unknown host.
    Ask,
    /// Plain ssh.
    Off,
}

impl SshMode {
    /// Accepted values, in the order shown to the user.
    pub const VALUES: [(&'static str, SshMode); 4] = [
        ("cache", SshMode::Cache),
        ("ephemeral", SshMode::Ephemeral),
        ("ask", SshMode::Ask),
        ("off", SshMode::Off),
    ];

    pub fn parse(value: &str) -> Option<Self> {
        Self::VALUES
            .iter()
            .find(|(name, _)| *name == value)
            .map(|&(_, mode)| mode)
    }

    /// The value of `config.toml`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Cache => "cache",
            Self::Ephemeral => "ephemeral",
            Self::Ask => "ask",
            Self::Off => "off",
        }
    }

    /// The accepted values, as listed in an error message.
    pub(super) fn expected() -> String {
        let names: Vec<_> = Self::VALUES
            .iter()
            .map(|(name, _)| format!("\"{name}\""))
            .collect();
        names.join(", ")
    }
}

/// The `[ssh]` section.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SshConfig {
    pub integration: SshMode,
    /// Exceptions of `[ssh.hosts]`, by `user@hostname` or `hostname`.
    pub hosts: BTreeMap<String, SshMode>,
}

impl SshConfig {
    /// The mode of `target`, a `user@hostname`: its own entry, then the one of its
    /// hostname, then `integration`.
    pub fn mode_for(&self, target: &str) -> SshMode {
        let hostname = target.rsplit_once('@').map_or(target, |(_, host)| host);
        self.hosts
            .get(target)
            .or_else(|| self.hosts.get(hostname))
            .copied()
            .unwrap_or(self.integration)
    }
}

/// Writes `mode` as the `[ssh.hosts]` entry of `target` in the configuration `file`,
/// keeping the rest of the file.
pub fn write_ssh_host(file: &Path, target: &str, mode: SshMode) -> Result<(), ConfigError> {
    edit::write(file, edit::default_file_text, |edit: &mut ConfigEdit| {
        edit.set(&["ssh", "hosts", target], mode.name())
    })
}

#[cfg(test)]
mod tests;
