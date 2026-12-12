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
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "read by the ssh-mode reply (#437)")
    )]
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
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the ssh mode dialog (#437)")
)]
pub fn write_ssh_host(file: &Path, target: &str, mode: SshMode) -> Result<(), ConfigError> {
    edit::write(file, edit::default_file_text, |edit: &mut ConfigEdit| {
        edit.set(&["ssh", "hosts", target], mode.name())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, ConfigErrorKind};

    fn parse(text: &str, previous: &Config) -> (Config, Vec<ConfigError>) {
        Config::parse(text, previous, Path::new("config.toml"))
    }

    #[test]
    fn reads_the_mode_and_the_hosts() {
        let (config, errors) = parse(
            "[ssh]\nintegration = \"ask\"\n[ssh.hosts]\n\"deploy@prod.example.com\" = \"ephemeral\"\n\"backup.example.com\" = \"off\"\n",
            &Config::default(),
        );
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(config.ssh.integration, SshMode::Ask);
        assert_eq!(
            config.ssh.hosts.get("deploy@prod.example.com"),
            Some(&SshMode::Ephemeral)
        );
        assert_eq!(
            config.ssh.hosts.get("backup.example.com"),
            Some(&SshMode::Off)
        );
    }

    #[test]
    fn looks_up_user_and_host_then_host_then_integration() {
        let ssh = SshConfig {
            integration: SshMode::Ask,
            hosts: BTreeMap::from([
                ("deploy@prod".to_owned(), SshMode::Ephemeral),
                ("prod".to_owned(), SshMode::Off),
            ]),
        };
        assert_eq!(ssh.mode_for("deploy@prod"), SshMode::Ephemeral);
        assert_eq!(ssh.mode_for("root@prod"), SshMode::Off);
        assert_eq!(ssh.mode_for("deploy@other"), SshMode::Ask);
        assert_eq!(SshConfig::default().mode_for("a@b"), SshMode::Cache);
    }

    #[test]
    fn unknown_values_are_reported_and_take_the_default() {
        let mut previous = Config::default();
        previous.ssh.integration = SshMode::Off;
        let (config, errors) = parse(
            "[ssh]\nintegration = \"always\"\nsize = 1\n[ssh.hosts]\n\"a.b\" = \"never\"\n\"c\" = \"off\"\n",
            &previous,
        );
        assert_eq!(config.ssh.integration, SshMode::Cache);
        assert_eq!(
            config.ssh.hosts,
            BTreeMap::from([("c".to_owned(), SshMode::Off)])
        );
        let found: Vec<_> = errors
            .iter()
            .map(|error| (error.key.clone().unwrap_or_default(), error.kind))
            .collect();
        assert_eq!(
            found,
            [
                ("ssh.integration".to_owned(), ConfigErrorKind::InvalidValue),
                ("ssh.size".to_owned(), ConfigErrorKind::UnknownKey),
                (
                    "ssh.hosts.\"a.b\"".to_owned(),
                    ConfigErrorKind::InvalidValue
                ),
            ]
        );
    }

    #[test]
    fn writes_a_host_and_keeps_the_comments() {
        let dir = std::env::temp_dir().join(format!("graphene-ssh-host-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("config.toml");
        std::fs::write(&file, "# mine\n[ssh]\nintegration = \"ask\" # why\n").unwrap();
        write_ssh_host(&file, "deploy@prod.example.com", SshMode::Ephemeral).unwrap();
        write_ssh_host(&file, "deploy@prod.example.com", SshMode::Off).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("# mine"), "{text}");
        assert!(text.contains("integration = \"ask\" # why"), "{text}");
        assert_eq!(text.matches("deploy@prod").count(), 1, "{text}");
        let (config, errors) = parse(&text, &Config::default());
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(config.ssh.mode_for("deploy@prod.example.com"), SshMode::Off);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
