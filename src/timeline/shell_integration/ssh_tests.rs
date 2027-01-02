//! Tests of `shell-integration/ssh/`: the wrapper runs with a fake `ssh` in the `PATH`,
//! and the remote command it builds runs here, as the login shell of a host would.

use super::*;
use crate::timeline::signals::{Chunk, Origin, Scanner, Signal};
use alacritty_terminal::event::WindowSize;
use alacritty_terminal::tty::{self, EventedReadWrite};
use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(20);
const TOKEN: &str = "0123456789abcdef0123456789abcdef";

/// `-G` prints the configuration of the test; anything else records its arguments, and
/// runs the last one like a host would when the test asks for it.
const FAKE_SSH: &str = r#"#!/bin/sh
if [ "$1" = -G ]; then
  cat "$FAKE_DIR/config" 2>/dev/null
  exit 0
fi
printf '%s\0' "$@" >"$FAKE_DIR/args"
if [ -n "${FAKE_REMOTE_SHELL-}" ]; then
  for last in "$@"; do :; done
  unset ZDOTDIR ENV XDG_DATA_DIRS
  HOME=$FAKE_DIR/remote XDG_CACHE_HOME=$FAKE_DIR/remote/.cache \
    XDG_CONFIG_HOME=$FAKE_DIR/remote/.config XDG_DATA_HOME=$FAKE_DIR/remote/.data \
    SHELL=$FAKE_REMOTE_SHELL sh -c "$last"
  exit
fi
exit "${FAKE_STATUS:-0}"
"#;

/// Login shell of the fake host: records how it was started. `HUP_PARENT` drops the
/// connection.
const FAKE_SHELL: &str = r#"#!/bin/sh
{
  echo "args=$*"
  env
  [ -z "${GRAPHENE_INTEGRATION_DIR-}" ] || ls "$GRAPHENE_INTEGRATION_DIR/bash"
} >"$FAKE_DIR/shell"
[ -z "${HUP_PARENT-}" ] || kill -HUP "$PPID"
"#;

/// A folder with the installed scripts, a fake `ssh` and the home of a fake host.
struct Sandbox(PathBuf);

impl Sandbox {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("graphene-ssh-{name}-{}", std::process::id()));
        if dir.exists() {
            fs::remove_dir_all(&dir).unwrap();
        }
        fs::create_dir_all(dir.join("remote")).unwrap();
        fs::create_dir_all(dir.join("tmp")).unwrap();
        install(&dir.join("integration")).unwrap();
        let sandbox = Self(dir);
        sandbox.executable("bin/ssh", FAKE_SSH);
        sandbox
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.0.join(relative)
    }

    fn text(&self, relative: &str) -> String {
        self.path(relative).to_str().unwrap().to_owned()
    }

    fn executable(&self, relative: &str, content: &str) -> String {
        let path = self.path(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, content).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        self.text(relative)
    }

    /// Variables of a wrapper run.
    fn env(&self, extra: &[(&str, &str)]) -> Vec<(String, String)> {
        let path = std::env::var("PATH").unwrap();
        let mut env = vec![
            ("PATH".to_owned(), format!("{}:{path}", self.text("bin"))),
            ("FAKE_DIR".to_owned(), self.text("")),
            (TOKEN_VAR.to_owned(), TOKEN.to_owned()),
            (DIR_VAR.to_owned(), self.text("integration")),
        ];
        env.extend(
            extra
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned())),
        );
        env
    }

    /// Arguments of the last connection of the fake `ssh`.
    fn args(&self) -> Vec<String> {
        let raw = fs::read_to_string(self.path("args")).unwrap();
        raw.split_terminator('\0').map(str::to_owned).collect()
    }

    /// Runs the wrapper in a terminal. `replies` are the modes answered to `ssh-mode`,
    /// each after its delay. `on_cwd` is typed at the first `cwd` signal.
    fn run(
        &self,
        args: &[&str],
        extra: &[(&str, &str)],
        replies: &[(&str, Duration)],
        on_cwd: Option<&str>,
    ) -> Vec<Signal> {
        without_origins(self.run_with_origins(args, extra, replies, on_cwd))
    }

    /// [`Self::run`], each signal with its origin.
    fn run_with_origins(
        &self,
        args: &[&str],
        extra: &[(&str, &str)],
        replies: &[(&str, Duration)],
        on_cwd: Option<&str>,
    ) -> Vec<(Origin, Signal)> {
        let mut full = vec![self.text("integration/ssh/graphene-ssh")];
        full.extend(args.iter().map(|arg| (*arg).to_owned()));
        let options = tty::Options {
            shell: Some(tty::Shell::new("sh".to_owned(), full)),
            working_directory: Some(self.0.clone()),
            env: self.env(extra).into_iter().collect(),
            ..Default::default()
        };
        let size = WindowSize {
            num_lines: 24,
            num_cols: 80,
            cell_width: 8,
            cell_height: 16,
        };
        let mut pty = tty::new(&options, size, 0).unwrap();
        let mut scanner = Scanner::new(TOKEN);
        let mut signals = Vec::new();
        let mut typed = false;
        let deadline = Instant::now() + TIMEOUT;
        let mut buf = [0u8; 4096];
        loop {
            assert!(Instant::now() < deadline, "timeout: {signals:?}");
            let n = match pty.reader().read(&mut buf) {
                Ok(0) => break,
                Ok(n) => n,
                Err(err)
                    if matches!(err.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) =>
                {
                    std::thread::sleep(Duration::from_millis(5));
                    continue;
                }
                // EIO once the program has exited.
                Err(_) => break,
            };
            let read = &buf[..n];
            // fish waits for the primary device attributes.
            if read.windows(3).any(|w| w == b"\x1b[c") || read.windows(4).any(|w| w == b"\x1b[0c") {
                pty.writer().write_all(b"\x1b[?62c").unwrap();
            }
            for chunk in scanner.split(read) {
                let Chunk::Signal(origin, signal) = chunk else {
                    continue;
                };
                if let Signal::SshMode { id, .. } = &signal {
                    for (mode, delay) in replies {
                        std::thread::sleep(*delay);
                        write!(pty.writer(), "\x1b]6973;{id};{mode}\x1b\\").unwrap();
                    }
                }
                if let (Signal::Cwd { .. }, Some(text), false) = (&signal, on_cwd, typed) {
                    pty.writer().write_all(text.as_bytes()).unwrap();
                    typed = true;
                }
                signals.push((origin, signal));
            }
        }
        signals
    }

    /// The remote command of a connection in `mode`, and the token of the connection.
    fn remote_command(&self, mode: &str) -> (String, String) {
        let signals = self.run(&["prod"], &[], &[(mode, Duration::ZERO)], None);
        (self.args().pop().unwrap(), connection_token(&signals))
    }

    /// Runs `command` as the host would, with `shell` as the login shell of the user.
    /// Returns the signals it sent.
    fn on_host(
        &self,
        program: &str,
        command: &str,
        shell: &str,
        extra: &[(&str, &str)],
    ) -> Vec<Signal> {
        without_origins(self.on_host_with_origins(program, command, shell, extra))
    }

    /// [`Self::on_host`], each signal with its origin.
    fn on_host_with_origins(
        &self,
        program: &str,
        command: &str,
        shell: &str,
        extra: &[(&str, &str)],
    ) -> Vec<(Origin, Signal)> {
        let shell = self.executable(&format!("shells/{shell}"), FAKE_SHELL);
        let output = Command::new(program)
            .args(["-c", command])
            .env_remove("ZDOTDIR")
            .env_remove("XDG_DATA_DIRS")
            .env_remove("XDG_CACHE_HOME")
            .env("HOME", self.text("remote"))
            .env("TMPDIR", self.text("tmp"))
            .env("FAKE_DIR", self.text(""))
            .env("SHELL", shell)
            .envs(extra.iter().copied())
            .output()
            .unwrap();
        Scanner::new(TOKEN)
            .split(&output.stdout)
            .filter_map(|chunk| match chunk {
                Chunk::Signal(origin, signal) => Some((origin, signal)),
                _ => None,
            })
            .collect()
    }

    /// What the fake login shell recorded: its variables and `args`.
    fn shell_log(&self) -> Vec<String> {
        let log = fs::read_to_string(self.path("shell")).unwrap();
        log.lines().map(str::to_owned).collect()
    }

    fn cache(&self) -> PathBuf {
        self.path("remote/.cache/graphene/shell-integration")
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        if let Err(err) = fs::remove_dir_all(&self.0) {
            eprintln!("cannot remove {}: {err}", self.0.display());
        }
    }
}

fn find(shell: &str) -> Option<PathBuf> {
    std::env::var_os("PATH")
        .iter()
        .flat_map(std::env::split_paths)
        .map(|dir| dir.join(shell))
        .find(|path| path.is_file())
}

fn without_origins(signals: Vec<(Origin, Signal)>) -> Vec<Signal> {
    signals.into_iter().map(|(_, signal)| signal).collect()
}

/// The token announced by the `ssh-mode` of `signals`.
fn connection_token(signals: &[Signal]) -> String {
    match signals.first() {
        Some(Signal::SshMode {
            token: Some(token), ..
        }) => token.clone(),
        other => panic!("no announced token: {other:?}"),
    }
}

/// Id and host of the single `ssh-mode` of `signals`.
fn mode_request(signals: &[Signal]) -> (u64, String) {
    match signals.first() {
        Some(Signal::SshMode { id, host, .. }) => (*id, host.clone()),
        other => panic!("no ssh-mode: {other:?}"),
    }
}

#[test]
fn the_wrapper_announces_the_name_typed_for_the_host() {
    let sandbox = Sandbox::new("alias");
    fs::write(
        sandbox.path("config"),
        "user deploy\nhostname prod.example.com\n",
    )
    .unwrap();
    for (args, expected) in [
        (&["web"][..], "web"),
        (&["root@web"], "web"),
        (&["me@corp@web"], "web"),
        (&["-p", "2222", "--", "web"], "web"),
        (&["ssh://web"], "web"),
        (&["ssh://root@web:2222/"], "web"),
        (&["ssh://root@[::1]:2222"], "::1"),
        (&["fe80::1"], "fe80::1"),
    ] {
        let signals = sandbox.run(args, &[], &[("off", Duration::ZERO)], None);
        let Some(Signal::SshMode { host, alias, .. }) = signals.first() else {
            panic!("{args:?}: {signals:?}");
        };
        assert_eq!(host, "deploy@prod.example.com", "{args:?}");
        assert_eq!(alias.as_deref(), Some(expected), "{args:?}");
    }
}

#[test]
fn non_interactive_sessions_go_straight_to_ssh() {
    let sandbox = Sandbox::new("plain");
    for args in [
        &["-N", "prod"][..],
        &["-vT", "prod"],
        &["-W", "a:1", "prod"],
        &["prod", "ls"],
        &["-p", "22", "prod", "ls", "-l"],
        &["prod", "--", "ls"],
        &["-v"],
        &["prod", "-N"],
    ] {
        let signals = sandbox.run(args, &[], &[], None);
        assert_eq!(signals, [], "{args:?}");
        assert_eq!(sandbox.args(), args, "{args:?}");
    }
    for config in ["remotecommand tmux", "requesttty false", "requesttty no"] {
        fs::write(sandbox.path("config"), format!("{config}\n")).unwrap();
        let signals = sandbox.run(&["prod"], &[], &[], None);
        assert_eq!(signals, [], "{config}");
        assert_eq!(sandbox.args(), ["prod"], "{config}");
    }
}

#[test]
fn without_a_terminal_or_a_token_ssh_is_untouched() {
    let sandbox = Sandbox::new("pipe");
    let status = Command::new("sh")
        .arg(sandbox.path("integration/ssh/graphene-ssh"))
        .arg("prod")
        .envs(sandbox.env(&[("FAKE_STATUS", "3")]))
        .output()
        .unwrap();
    assert_eq!(status.status.code(), Some(3));
    assert!(status.stdout.is_empty());
    assert_eq!(sandbox.args(), ["prod"]);

    let signals = sandbox.run(&["prod"], &[(TOKEN_VAR, "")], &[], None);
    assert_eq!(signals, []);
    assert_eq!(sandbox.args(), ["prod"]);
}

#[test]
fn off_answer_runs_plain_ssh() {
    let sandbox = Sandbox::new("off");
    fs::write(
        sandbox.path("config"),
        "user deploy\nhostname prod.example.com\nrequesttty auto\n",
    )
    .unwrap();
    let args = ["-p", "22", "-oFoo=1", "-i", "-N", "prod", "-v"];
    let signals = sandbox.run(&args, &[], &[("off", Duration::ZERO)], None);
    assert_eq!(mode_request(&signals).1, "deploy@prod.example.com");
    assert_eq!(signals.len(), 1);
    assert_eq!(sandbox.args(), args);
}

#[test]
fn cache_answer_runs_the_bootstrap_and_signals_leave() {
    let sandbox = Sandbox::new("leave");
    let signals = sandbox.run(
        &["prod"],
        &[("FAKE_STATUS", "7")],
        &[("cache", Duration::ZERO)],
        None,
    );
    let (id, host) = mode_request(&signals);
    // `ssh -G` said nothing: the typed destination is the host.
    assert_eq!(host, "prod");
    assert_eq!(
        signals[1..],
        [Signal::Leave {
            id,
            status: Some(7)
        }]
    );

    let args = sandbox.args();
    assert_eq!(args[..2], ["-t", "prod"]);
    assert_eq!(args.len(), 3);
    let remote = &args[2];
    let quoted = remote
        .strip_prefix("exec sh -c '")
        .and_then(|rest| rest.strip_suffix('\''))
        .unwrap();
    assert!(!quoted.contains(['\'', '\\', '!', '\n']), "{quoted}");
    assert!(quoted.contains("graphene_mode=cache;"));
    // The host gets the token of the connection, never the one of this shell.
    let connection = connection_token(&signals);
    assert_eq!(connection.len(), 32, "{connection}");
    assert_ne!(connection, TOKEN);
    assert!(quoted.contains(&format!("graphene_token={connection};")));
    assert!(!quoted.contains(TOKEN), "{quoted}");
    // Well under the 128 KiB Linux allows one argument, on both ends.
    assert!(remote.len() < 96 * 1024, "{} bytes", remote.len());
    for (path, _) in SCRIPTS {
        assert!(quoted.contains(&format!("{path} ")), "{path}");
    }
    assert!(quoted.contains(&format!("{VERSION_FILE} ")));
}

#[test]
fn each_connection_has_its_own_token() {
    let sandbox = Sandbox::new("tokens");
    let connect = || {
        let replies = [("cache", Duration::ZERO)];
        sandbox.run_with_origins(&["prod"], &[], &replies, None)
    };
    let (first, second) = (connect(), connect());
    // `ssh-mode` and `leave` are signed by this shell.
    for signals in [&first, &second] {
        assert!(
            matches!(
                &signals[..],
                [
                    (Origin::Local, Signal::SshMode { .. }),
                    (Origin::Local, Signal::Leave { .. }),
                ]
            ),
            "{signals:?}"
        );
    }
    assert_ne!(
        connection_token(&without_origins(first)),
        connection_token(&without_origins(second))
    );
}

#[test]
fn ask_waits_for_the_answer_beyond_the_delay() {
    let sandbox = Sandbox::new("ask");
    let signals = sandbox.run(
        &["prod"],
        &[],
        &[
            ("ask", Duration::ZERO),
            ("ephemeral", Duration::from_millis(3500)),
        ],
        None,
    );
    assert_eq!(signals.len(), 2, "{signals:?}");
    assert!(sandbox.args()[2].contains("graphene_mode=ephemeral;"));
}

#[test]
fn no_answer_runs_plain_ssh() {
    let sandbox = Sandbox::new("silent");
    let started = Instant::now();
    let signals = sandbox.run(&["prod"], &[], &[], None);
    assert!(started.elapsed() >= Duration::from_millis(2900));
    assert_eq!(signals.len(), 1);
    assert_eq!(sandbox.args(), ["prod"]);
}

#[test]
fn cache_mode_injects_each_shell_and_reuses_the_folder() {
    let sandbox = Sandbox::new("cache");
    let (command, connection) = sandbox.remote_command("cache");
    let version = fingerprint(&SCRIPTS);
    let dir = sandbox.cache().join(&version);
    let shown = dir.to_str().unwrap();

    // A folder unused for long goes, a recent one stays.
    let old = sandbox.cache().join("0000000000000000");
    let recent = sandbox.cache().join("1111111111111111");
    for folder in [&old, &recent] {
        fs::create_dir_all(folder).unwrap();
        fs::write(folder.join(VERSION_FILE), "x").unwrap();
    }
    assert!(
        Command::new("touch")
            .args(["-t", "202001010000"])
            .arg(old.join(VERSION_FILE))
            .status()
            .unwrap()
            .success()
    );

    let signals =
        sandbox.on_host_with_origins("sh", &command, "zsh", &[("ZDOTDIR", "/home/me/.zsh")]);
    assert!(
        signals
            .iter()
            .all(|(origin, _)| *origin == Origin::Connection(connection.clone())),
        "{signals:?}"
    );
    let signals = without_origins(signals);
    assert!(
        matches!(&signals[..], [Signal::Enter { host, home, .. }]
            if host == "prod" && *home == sandbox.text("remote")),
        "{signals:?}"
    );
    let log = sandbox.shell_log();
    for line in [
        "args=-l".to_owned(),
        format!("ZDOTDIR={shown}/zsh"),
        "GRAPHENE_ZDOTDIR=/home/me/.zsh".to_owned(),
        format!("{DIR_VAR}={shown}"),
        format!("{TOKEN_VAR}={connection}"),
    ] {
        assert!(log.contains(&line), "{line}: {log:?}");
    }
    for (path, content) in SCRIPTS {
        assert_eq!(
            fs::read_to_string(dir.join(path)).unwrap(),
            without_comments(content)
        );
    }
    let mode = fs::metadata(&dir).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
    assert!(!old.exists());
    assert!(recent.exists());

    // Not written again.
    fs::write(dir.join("marker"), "").unwrap();
    sandbox.on_host("sh", &command, "bash", &[]);
    assert!(dir.join("marker").exists());
    let log = sandbox.shell_log();
    assert!(
        log.contains(&format!("args=--rcfile {shown}/bash/graphene.bash")),
        "{log:?}"
    );
    assert!(log.contains(&"GRAPHENE_BASH_LOGIN=1".to_owned()));

    sandbox.on_host("sh", &command, "fish", &[("XDG_DATA_DIRS", "/opt/share")]);
    let log = sandbox.shell_log();
    assert!(log.contains(&"args=-l".to_owned()), "{log:?}");
    assert!(log.contains(&format!("XDG_DATA_DIRS={shown}:/opt/share")));
    assert!(log.contains(&"GRAPHENE_XDG_DATA_DIRS=/opt/share".to_owned()));
    assert_eq!(fs::read_dir(sandbox.cache()).unwrap().count(), 2);
}

#[test]
fn other_login_shells_parse_the_remote_command() {
    let sandbox = Sandbox::new("login-shells");
    let (command, _) = sandbox.remote_command("cache");
    for shell in ["bash", "zsh", "fish", "tcsh"] {
        if find(shell).is_none() {
            eprintln!("{shell} not installed, skipped");
            continue;
        }
        let signals = sandbox.on_host(shell, &command, "zsh", &[]);
        assert!(
            matches!(&signals[..], [Signal::Enter { .. }]),
            "{shell}: {signals:?}"
        );
    }
}

#[test]
fn ephemeral_mode_leaves_nothing_behind() {
    let sandbox = Sandbox::new("ephemeral");
    let (command, _) = sandbox.remote_command("ephemeral");
    for extra in [&[][..], &[("HUP_PARENT", "1")]] {
        let signals = sandbox.on_host("sh", &command, "bash", extra);
        assert!(
            matches!(&signals[..], [Signal::Enter { .. }]),
            "{signals:?}"
        );
        // The scripts were there while the shell ran, in the temporary folder.
        let log = sandbox.shell_log();
        assert!(log.contains(&"graphene.bash".to_owned()), "{log:?}");
        let prefix = format!("{DIR_VAR}={}/graphene.", sandbox.text("tmp"));
        assert!(log.iter().any(|line| line.starts_with(&prefix)), "{log:?}");
        assert_eq!(fs::read_dir(sandbox.path("tmp")).unwrap().count(), 0);
        assert!(!sandbox.cache().exists());
    }
}

#[test]
fn unsupported_hosts_get_their_plain_shell() {
    let sandbox = Sandbox::new("unsupported");
    let (command, connection) = sandbox.remote_command("cache");
    let unsupported = |reason: &str| {
        [Signal::Unsupported {
            host: "prod".to_owned(),
            reason: reason.to_owned(),
        }]
    };
    let plain = |sandbox: &Sandbox| {
        let log = sandbox.shell_log();
        assert!(log.contains(&"args=-l".to_owned()), "{log:?}");
        let injected = format!("{TOKEN_VAR}={connection}");
        assert!(!log.contains(&injected), "{log:?}");
    };

    let signals = sandbox.on_host("sh", &command, "tcsh", &[]);
    assert_eq!(signals, unsupported("shell tcsh"));
    plain(&sandbox);

    fs::write(sandbox.path("file"), "").unwrap();
    let cache = sandbox.text("file");
    let signals = sandbox.on_host("sh", &command, "bash", &[("XDG_CACHE_HOME", &cache)]);
    assert_eq!(signals, unsupported("write"));
    plain(&sandbox);

    // A host without base64: only what the fake shell and the fallback need.
    fs::create_dir_all(sandbox.path("minimal")).unwrap();
    for program in ["sh", "awk", "env"] {
        symlink(
            find(program).unwrap(),
            sandbox.path(&format!("minimal/{program}")),
        )
        .unwrap();
    }
    let minimal = sandbox.text("minimal");
    let signals = sandbox.on_host("sh", &command, "zsh", &[("PATH", &minimal)]);
    assert_eq!(signals, unsupported("base64"));
}

/// The whole chain with the real shells: the wrapper, the bootstrap, then the hooks of
/// the remote shell.
#[test]
fn remote_shells_send_their_signals() {
    for shell in ["bash", "zsh", "fish"] {
        let Some(program) = find(shell) else {
            eprintln!("{shell} not installed, skipped");
            continue;
        };
        let sandbox = Sandbox::new(&format!("e2e-{shell}"));
        for name in [".zshrc", ".bash_profile"] {
            fs::write(sandbox.path("remote").join(name), "").unwrap();
        }
        let signals = sandbox.run_with_origins(
            &["prod"],
            &[
                ("FAKE_REMOTE_SHELL", program.to_str().unwrap()),
                ("LC_ALL", "C.UTF-8"),
            ],
            &[("cache", Duration::ZERO)],
            Some("exit\r"),
        );
        let host = signals.len() - 1;
        let remote = signals[1..host].iter().map(|(origin, _)| origin);
        let connection = match &signals[0].1 {
            Signal::SshMode {
                token: Some(token), ..
            } => Origin::Connection(token.clone()),
            other => panic!("{shell}: no announced token: {other:?}"),
        };
        assert!(
            remote.clone().all(|origin| *origin == connection),
            "{shell}: {signals:?}"
        );
        assert_eq!(signals[0].0, Origin::Local, "{shell}");
        assert_eq!(signals[host].0, Origin::Local, "{shell}");
        let signals = without_origins(signals);
        let (id, _) = mode_request(&signals);
        assert!(
            matches!(&signals[1], Signal::Enter { id: entered, .. } if *entered == id),
            "{shell}: {signals:?}"
        );
        assert!(
            signals
                .iter()
                .any(|signal| matches!(signal, Signal::Cwd { .. })),
            "{shell}: {signals:?}"
        );
        assert!(
            matches!(signals.last(), Some(Signal::Leave { id: left, .. }) if *left == id),
            "{shell}: {signals:?}"
        );
    }
}

#[test]
fn the_host_follows_the_sub_shell_setting() {
    let sandbox = Sandbox::new("subshells");
    let login = sandbox.executable("bin-host/bash", FAKE_SHELL);
    let off = sandbox.path("remote/.cache/graphene/shell-integration");
    let flags = || {
        fs::read_dir(&off)
            .unwrap()
            .filter(|entry| {
                entry
                    .as_ref()
                    .unwrap()
                    .path()
                    .join("subshells-off")
                    .exists()
            })
            .count()
    };
    for (enabled, expected) in [(false, 1), (true, 0)] {
        write_subshells(&sandbox.path("integration"), enabled).unwrap();
        let (command, _) = sandbox.remote_command("cache");
        sandbox.on_host("sh", &command, &login, &[]);
        assert_eq!(flags(), expected);
        // The command of a host is one argument: Linux refuses one of 128 KiB.
        assert!(command.len() < 112 * 1024, "{}", command.len());
    }
}
