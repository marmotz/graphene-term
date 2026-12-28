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
fn unknown_values_are_reported_and_keep_the_previous_one() {
    let mut previous = Config::default();
    previous.ssh.integration = SshMode::Off;
    let (config, errors) = parse(
        "[ssh]\nintegration = \"always\"\nsize = 1\n[ssh.hosts]\n\"a.b\" = \"never\"\n\"c\" = \"off\"\n",
        &previous,
    );
    assert_eq!(config.ssh.integration, SshMode::Off);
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
