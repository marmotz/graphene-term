//! Tests of `shell-integration/sub/`: real shells type a shell in a PTY, with a
//! temporary home, and their output builds the blocks of a timeline.

use super::*;
use crate::timeline::testing::{Session as Blocks, TOKEN};
use crate::timeline::{Phase, Status};
use alacritty_terminal::event::WindowSize;
use alacritty_terminal::tty::{self, EventedReadWrite};
use std::io::{ErrorKind, Read, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(20);
const SHELLS: [&str; 3] = ["bash", "zsh", "fish"];

fn installed(shell: &str) -> bool {
    std::env::var_os("PATH")
        .iter()
        .flat_map(std::env::split_paths)
        .any(|dir| dir.join(shell).is_file())
}

/// A home with the scripts installed and quiet user files.
struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("graphene-sub-{name}-{}", std::process::id()));
        if dir.exists() {
            fs::remove_dir_all(&dir).unwrap();
        }
        let home = Self(dir);
        home.write(".bashrc", "PS1='$ '\n");
        home.write(".zshrc", "PS1='%# '\n");
        home.write(".config/fish/config.fish", "set -g fish_greeting\n");
        home.write("elsewhere/script.sh", "echo script:$#\n");
        install(&home.path("integration")).unwrap();
        home
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.0.join(relative)
    }

    fn write(&self, relative: &str, content: &str) {
        let path = self.path(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        #[expect(clippy::let_underscore_must_use, reason = "cleanup of a test folder")]
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// An integrated shell in a PTY, and the timeline its output builds.
struct Terminal {
    pty: tty::Pty,
    blocks: Blocks,
    output: Vec<u8>,
}

impl Drop for Terminal {
    fn drop(&mut self) {
        // The PTY hangs up and waits for the shell, and bash can lose a `SIGHUP` which
        // comes between its prompt and the read of the line: the test would hang.
        // SAFETY: the shell is our child, not waited for before the PTY is dropped.
        unsafe {
            libc::kill(self.pty.child().id() as i32, libc::SIGKILL);
        }
    }
}

impl Terminal {
    fn spawn(shell: &str, home: &Home) -> Self {
        Self::spawn_with(shell, home, &[])
    }

    /// [`Self::spawn`] with more variables in the environment.
    fn spawn_with(shell: &str, home: &Home, variables: &[(&str, String)]) -> Self {
        let root = home.path("integration");
        let injection = injection(shell, &root, TOKEN, |_| None).unwrap();
        let folder = |relative: &str| home.path(relative).to_string_lossy().into_owned();
        let mut env: std::collections::HashMap<String, String> =
            injection.env.into_iter().collect();
        for (name, relative) in [
            ("HOME", ""),
            ("XDG_CONFIG_HOME", ".config"),
            ("XDG_DATA_HOME", ".data"),
            ("XDG_CACHE_HOME", ".cache"),
            ("TMPDIR", "tmp"),
        ] {
            fs::create_dir_all(home.path(relative)).unwrap();
            env.insert(name.to_owned(), folder(relative));
        }
        env.insert("TERM".to_owned(), "xterm-256color".to_owned());
        for (name, value) in variables {
            env.insert((*name).to_owned(), value.clone());
        }
        let options = tty::Options {
            shell: Some(tty::Shell::new(injection.program, injection.args)),
            working_directory: Some(home.0.clone()),
            env,
            ..Default::default()
        };
        let size = WindowSize {
            num_lines: 24,
            num_cols: 80,
            cell_width: 8,
            cell_height: 16,
        };
        let mut terminal = Self {
            pty: tty::new(&options, size, 0).unwrap(),
            blocks: Blocks::sized(80, 24, 1000),
            output: Vec::new(),
        };
        terminal.read_until("the first prompt", |t| t.at_prompt());
        terminal
    }

    fn at_prompt(&self) -> bool {
        let current = self.blocks.timeline.current();
        current.phase == Phase::Prompt && current.editing
    }

    fn read_until(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
        let deadline = Instant::now() + TIMEOUT;
        let mut buf = [0u8; 4096];
        while !done(self) {
            assert!(
                Instant::now() < deadline,
                "timeout waiting for {what}: {:?} {:?}",
                self.commands(),
                String::from_utf8_lossy(&self.output)
            );
            match self.pty.reader().read(&mut buf) {
                Ok(0) => panic!("the shell exited waiting for {what}"),
                Ok(n) => {
                    let read = &buf[..n];
                    // fish waits for the primary device attributes.
                    if read.windows(3).any(|w| w == b"\x1b[c")
                        || read.windows(4).any(|w| w == b"\x1b[0c")
                    {
                        self.pty.writer().write_all(b"\x1b[?62c").unwrap();
                    }
                    self.output.extend_from_slice(read);
                    self.blocks.feed_bytes(read);
                }
                Err(err)
                    if matches!(err.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) =>
                {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(err) => panic!("reading while waiting for {what}: {err}"),
            }
        }
    }

    fn write(&mut self, text: &str) {
        self.pty.writer().write_all(text.as_bytes()).unwrap();
    }

    /// Types `command`, which starts a plain shell, then `line` to that shell, and
    /// waits for the block of `command`.
    fn run_plain(&mut self, command: &str, line: &str) {
        let before = self.blocks.timeline.blocks().len();
        self.write(&format!("{command}\r"));
        self.read_until(command, |t| {
            t.blocks.timeline.current().phase == Phase::Running
        });
        // It says nothing when it is ready, and a line typed before may be lost.
        std::thread::sleep(Duration::from_secs(1));
        self.write(&format!("{line}; exit\r"));
        self.read_until(command, |t| {
            t.blocks.timeline.blocks().len() > before && t.at_prompt()
        });
    }

    /// Runs `command` and waits for the block it closes and the next prompt.
    fn run(&mut self, command: &str) {
        let before = self.blocks.timeline.blocks().len();
        self.write(&format!("{command}\r"));
        self.read_until(command, |t| {
            t.blocks.timeline.blocks().len() > before && t.at_prompt()
        });
    }

    fn commands(&self) -> Vec<&str> {
        self.blocks
            .timeline
            .blocks()
            .iter()
            .map(|block| block.command.as_str())
            .collect()
    }

    fn output_of(&self, index: usize) -> String {
        let block = &self.blocks.timeline.blocks()[index];
        crate::timeline::testing::texts(&block.output).join("\n")
    }

    fn last_output(&self) -> String {
        self.output_of(self.blocks.timeline.blocks().len() - 1)
    }
}

/// Each shell typed in each one: full blocks with their command, status and
/// directory, again one level deeper, and the outer shell back after.
fn check_typed(parent: &str) {
    if !installed(parent) {
        eprintln!("{parent} not installed, skipped");
        return;
    }
    for child in SHELLS {
        if !installed(child) {
            eprintln!("{child} not installed, skipped");
            continue;
        }
        let home = Home::new(&format!("{parent}-{child}"));
        let mut terminal = Terminal::spawn(parent, &home);
        terminal.run(child);
        terminal.run("cd elsewhere");
        terminal.run("echo in-child; false");
        terminal.run("bash");
        terminal.run("echo deeper");
        terminal.run("exit");
        terminal.run("echo back-in-child");
        terminal.run("exit");
        terminal.run("echo back");

        let commands = terminal.commands();
        assert_eq!(
            commands[..5],
            [
                child,
                "cd elsewhere",
                "echo in-child; false",
                "bash",
                "echo deeper"
            ],
            "{parent} > {child}"
        );
        assert_eq!(
            commands[commands.len() - 4..],
            ["exit", "echo back-in-child", "exit", "echo back"],
            "{parent} > {child}: {commands:?}"
        );
        assert_eq!(commands.len(), 9, "{parent} > {child}: {commands:?}");
        let blocks = terminal.blocks.timeline.blocks();
        assert_eq!(blocks[2].status, Status::Failure(1), "{parent} > {child}");
        assert_eq!(terminal.output_of(2), "in-child", "{parent} > {child}");
        assert_eq!(terminal.output_of(4), "deeper", "{parent} > {child}");
        let folder = fs::canonicalize(home.path("elsewhere")).unwrap();
        for index in [2, 4, 6] {
            let directory = blocks[index].directory.as_ref().unwrap();
            assert_eq!(fs::canonicalize(directory).unwrap(), folder);
        }
        assert!(blocks.iter().all(|block| block.host.is_none()));
        assert_eq!(terminal.blocks.timeline.marked_dir().get(), None);
    }
}

#[test]
fn shells_typed_in_bash_are_integrated() {
    check_typed("bash");
}

#[test]
fn shells_typed_in_zsh_are_integrated() {
    check_typed("zsh");
}

#[test]
fn shells_typed_in_fish_are_integrated() {
    check_typed("fish");
}

/// Anything but an interactive shell runs as typed, and so does everything with the
/// setting off.
fn check_untouched(parent: &str) {
    if !installed(parent) || !installed("bash") {
        eprintln!("{parent} or bash not installed, skipped");
        return;
    }
    let home = Home::new(&format!("{parent}-untouched"));
    let mut terminal = Terminal::spawn(parent, &home);
    for (command, output) in [
        ("bash -c 'echo direct'", "direct"),
        ("bash elsewhere/script.sh a b", "script:2"),
        ("echo 'echo piped' | bash", "piped"),
        ("bash -c 'echo captured' | cat", "captured"),
    ] {
        terminal.run(command);
        assert_eq!(terminal.last_output(), output, "{parent}: {command}");
    }
    assert!(!String::from_utf8_lossy(&terminal.output).contains(";shell-mode;"));

    // Plain shells: the outer command keeps running.
    for command in ["command bash --norc", "bash --norc"] {
        terminal.run_plain(command, "echo plain-$((40 + 2))");
        assert_eq!(terminal.commands().last(), Some(&command), "{parent}");
        assert!(terminal.last_output().contains("plain-42"), "{parent}");
    }

    // The setting is read at each command, by a shell already open.
    write_subshells(&home.path("integration"), false).unwrap();
    terminal.run_plain("bash", "echo off-$((40 + 2))");
    assert!(terminal.last_output().contains("off-42"), "{parent}");
    assert!(!String::from_utf8_lossy(&terminal.output).contains(";shell-mode;"));
    write_subshells(&home.path("integration"), true).unwrap();
    terminal.run("bash");
    terminal.run("exit");
    assert!(String::from_utf8_lossy(&terminal.output).contains(";shell-mode;"));
}

#[test]
fn bash_leaves_other_uses_of_a_shell_alone() {
    check_untouched("bash");
}

#[test]
fn zsh_leaves_other_uses_of_a_shell_alone() {
    check_untouched("zsh");
}

#[test]
fn fish_leaves_other_uses_of_a_shell_alone() {
    check_untouched("fish");
}

#[test]
fn a_function_of_the_user_wins() {
    let definitions = [
        (
            "bash",
            ".bashrc",
            "bash() { echo mine; }\nsudo() { echo mine; }\nsu() { echo mine; }\n\
             docker() { echo mine; }\npodman() { echo mine; }\n",
        ),
        (
            "zsh",
            ".zshrc",
            "bash() { echo mine }\nsudo() { echo mine }\nsu() { echo mine }\n\
             docker() { echo mine }\npodman() { echo mine }\n",
        ),
        (
            "fish",
            ".config/fish/config.fish",
            "function bash; echo mine; end\nfunction sudo; echo mine; end\n\
             function su; echo mine; end\nfunction docker; echo mine; end\n\
             function podman; echo mine; end\n",
        ),
    ];
    for (parent, file, definition) in definitions {
        if !installed(parent) {
            eprintln!("{parent} not installed, skipped");
            continue;
        }
        let home = Home::new(&format!("{parent}-function"));
        home.write(file, definition);
        let mut terminal = Terminal::spawn(parent, &home);
        for command in [
            "bash",
            "sudo -i",
            "su -",
            "docker exec -it box bash",
            "podman exec -it box bash",
        ] {
            terminal.run(command);
            assert_eq!(terminal.last_output(), "mine", "{parent}: {command}");
        }
    }
}

#[test]
fn a_typed_bash_keeps_the_exported_functions_and_its_history() {
    if !installed("bash") {
        eprintln!("bash not installed, skipped");
        return;
    }
    let home = Home::new("exported");
    home.write(".bash_history", "echo from-the-history\n");
    let mut terminal = Terminal::spawn("bash", &home);
    terminal.run("greet() { echo hello; }; export -f greet");
    terminal.run("bash");
    terminal.run("greet; history | grep -c from-the-histor[y]; echo $SHLVL");
    let output = terminal.last_output();
    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(lines[..2], ["hello", "1"], "{output}");
    terminal.run("exit");
    terminal.run("echo $SHLVL");
    let outer: u32 = terminal.last_output().parse().unwrap();
    assert_eq!(lines[2].parse(), Ok(outer + 1), "{output}");
}

/// What the wrappers of `sudo`, `su` and containers do: `sh -c` with the script of
/// `sub/common.sh`, in a home which has nothing of Graphene.
#[test]
fn a_shell_reached_through_sh_gets_the_integration() {
    let home = Home::new("script");
    home.write(
        "elsewhere/wrapper",
        r#"graphene_root=${0%/elsewhere/wrapper}/integration
. "$graphene_root/sub/common.sh"
graphene_wanted || exit 1
graphene_session
graphene_draw || exit 1
graphene_announce "$1" box
script=$(graphene_script "$2" 0) || exit 1
env -i PATH="$PATH" TERM="$TERM" HOME="${graphene_root%/*}/other" TMPDIR="${graphene_root%/*}/tmp" \
  sh -c "$script"
graphene_leave $?
"#,
    );
    fs::create_dir_all(home.path("other")).unwrap();
    for shell in SHELLS {
        if !installed(shell) || !installed("bash") {
            eprintln!("{shell} not installed, skipped");
            continue;
        }
        let mut terminal = Terminal::spawn("bash", &home);
        let wrapper = home.path("elsewhere/wrapper");
        let command = format!(
            "GRAPHENE_BLOCK_TOKEN=$_graphene_token sh {} container {shell}",
            wrapper.display()
        );
        terminal.run(&command);
        assert!(terminal.blocks.timeline.remote().is_some(), "{shell}");
        terminal.run("echo home:$HOME");
        assert!(terminal.last_output().ends_with("/other"), "{shell}");
        // The `ssh` function and the shells typed there follow.
        terminal.run("bash");
        terminal.run("echo deeper");
        terminal.run("exit");
        terminal.run("exit");
        let hosts: Vec<Option<&str>> = terminal
            .blocks
            .timeline
            .blocks()
            .iter()
            .map(|block| block.host.as_deref())
            .collect();
        assert_eq!(terminal.commands()[3], "echo deeper", "{shell}");
        assert_eq!(hosts[1..], [Some("box"); 5], "{shell}");
        assert!(terminal.blocks.timeline.remote().is_none(), "{shell}");
        // Its scripts are removed with it.
        let left = fs::read_dir(home.path("tmp"))
            .unwrap()
            .filter(|entry| {
                let name = entry.as_ref().unwrap().file_name();
                name.to_string_lossy().starts_with("graphene.")
            })
            .count();
        assert_eq!(left, 0, "{shell}");
    }
}

/// Stands for `sudo`: runs what the wrapper asks it to with a reset environment, as the
/// user of the machine running the tests. Anything else is printed.
const FAKE_SUDO: &str = r#"#!/bin/sh
printf '%s\n' "$*" >>"$FAKE_LOG"
case $* in
  *graphene_token=*) ;;
  *) for arg in "$@"; do printf '<%s>' "$arg"; done; echo; exit 0 ;;
esac
[ ! -e "$FAKE_DENY" ] || { echo 'sudo: 3 incorrect password attempts' >&2; exit 1; }
while :; do
  case $1 in
    -u | -g | -p) shift 2 ;;
    -* | *=*) shift ;;
    *) break ;;
  esac
done
if [ "$1" = su ]; then
  while [ "$1" != -- ]; do shift; done
  shift
  set -- "$FAKE_SHELL" "$@"
fi
exec env -i PATH="$PATH" TERM="$TERM" HOME="$HOME" "$@"
"#;

/// Stands for the `su` of util-linux: runs the shell of the user with the arguments
/// after `--`, moving to the home for a login. Anything else is printed.
const FAKE_SU: &str = r#"#!/bin/sh
[ "$1" != --version ] || { echo "su from ${FAKE_SU_VERSION:-util-linux 2.42}"; exit; }
printf '%s\n' "$*" >>"$FAKE_LOG"
case $* in
  *graphene_token=*) ;;
  *) for arg in "$@"; do printf '<%s>' "$arg"; done; echo; exit 0 ;;
esac
[ ! -e "$FAKE_DENY" ] || { echo 'su: Authentication failure' >&2; exit 1; }
[ "$1" != - ] || cd "$FAKE_HOME" || exit 1
while [ "$1" != -- ]; do shift; done
shift
exec env -i PATH="$PATH" TERM="$TERM" HOME="$FAKE_HOME" "$FAKE_SHELL" "$@"
"#;

/// Stands for `getent passwd`: every user has the same home and shell.
const FAKE_GETENT: &str = r#"#!/bin/sh
echo "$2:x:0:0::$FAKE_HOME:$FAKE_SHELL"
"#;

fn shell_path(shell: &str) -> String {
    std::env::var_os("PATH")
        .iter()
        .flat_map(std::env::split_paths)
        .map(|dir| dir.join(shell))
        .find(|path| path.is_file())
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

/// Stands for `docker` and `podman`: runs the command of the container with its own
/// environment and `PATH`. Anything else is printed.
const FAKE_DOCKER: &str = r#"#!/bin/sh
case " $* " in
  *" image inspect "*)
    printf '%s\n' "$*" >>"$FAKE_LOG"
    entry=$(cat "$FAKE_ENTRYPOINT" 2>/dev/null || echo null)
    [ "$entry" != missing ] || exit 1
    echo "$entry"
    exit
    ;;
esac
for arg in "$@"; do
  case $arg in
    *graphene_token=*) printf 'SCRIPT ' ;;
    *) printf '%s ' "$arg" ;;
  esac
done >>"$FAKE_LOG"
echo >>"$FAKE_LOG"
case $* in
  *graphene_token=*) ;;
  *) for arg in "$@"; do printf '<%s>' "$arg"; done; echo; exit 0 ;;
esac
while [ $# -gt 1 ]; do
  case ${1##*/} in
    bash | zsh | fish) [ "$2" != -c ] || break ;;
  esac
  shift
done
path=$(cat "$FAKE_CONTAINER_PATH" 2>/dev/null || echo "$PATH")
exec env -i PATH="$path" TERM="$TERM" HOME="$FAKE_HOME" "$@"
"#;

/// A terminal running `parent` with the fake `sudo`, `su`, `docker` and `podman`, whose
/// users log in with `target`.
fn sudo_terminal(parent: &str, target: &str, home: &Home) -> Terminal {
    use std::os::unix::fs::PermissionsExt;

    for (name, content) in [
        ("sudo", FAKE_SUDO),
        ("su", FAKE_SU),
        ("getent", FAKE_GETENT),
        ("docker", FAKE_DOCKER),
        ("podman", FAKE_DOCKER),
    ] {
        let path = format!("bin/{name}");
        home.write(&path, content);
        fs::set_permissions(home.path(&path), fs::Permissions::from_mode(0o755)).unwrap();
    }
    // A login shell (the one of macOS) puts the system folders back first in `PATH`.
    for (file, line) in [
        (".bashrc", "PATH=\"$HOME/bin:$PATH\""),
        (".bash_profile", ". ~/.bashrc"),
        (".zshrc", "PATH=\"$HOME/bin:$PATH\""),
        (".config/fish/config.fish", "set -gx PATH $HOME/bin $PATH"),
    ] {
        let content = fs::read_to_string(home.path(file)).unwrap_or_default();
        home.write(file, &format!("{content}{line}\n"));
    }
    home.write("root/.bashrc", "PS1='# '\n");
    home.write("root/.bash_profile", "PS1='# '\n");
    home.write("root/.zshrc", "PS1='# '\n");
    home.write("root/.config/fish/config.fish", "set -g fish_greeting\n");
    let folder = |relative: &str| home.path(relative).to_string_lossy().into_owned();
    let path = format!(
        "{}:{}",
        folder("bin"),
        std::env::var("PATH").unwrap_or_default()
    );
    Terminal::spawn_with(
        parent,
        home,
        &[
            ("PATH", path),
            ("SHELL", shell_path(target)),
            ("FAKE_SHELL", shell_path(target)),
            ("FAKE_HOME", folder("root")),
            ("FAKE_LOG", folder("sudo.log")),
            ("FAKE_DENY", folder("deny")),
            ("FAKE_ENTRYPOINT", folder("entrypoint")),
            ("FAKE_CONTAINER_PATH", folder("container-path")),
        ],
    )
}

/// The folders of /tmp which `sudo` or `su` was given, from what it was asked.
fn stages(home: &Home) -> Vec<PathBuf> {
    fs::read_to_string(home.path("sudo.log"))
        .unwrap_or_default()
        .split("graphene_source=")
        .skip(1)
        .map(|rest| PathBuf::from(rest.split(';').next().unwrap()))
        .collect()
}

/// A shell opened by `command`: full blocks, and the calling shell back after.
fn check_sudo(parent: &str, target: &str, command: &str, login: bool) {
    let case = format!("{parent} > {command} ({target})");
    let name: String = case.chars().filter(char::is_ascii_alphanumeric).collect();
    let home = Home::new(&name);
    let mut terminal = sudo_terminal(parent, target, &home);
    terminal.run(command);
    terminal.run("echo in-sudo; false");
    terminal.run("pwd");
    terminal.run("bash");
    terminal.run("echo deeper");
    terminal.run("exit");
    terminal.run("exit");
    terminal.run("echo back");

    assert_eq!(
        terminal.commands(),
        [
            command,
            "echo in-sudo; false",
            "pwd",
            "bash",
            "echo deeper",
            "exit",
            "exit",
            "echo back"
        ],
        "{case}"
    );
    assert_eq!(terminal.output_of(1), "in-sudo", "{case}");
    assert_eq!(
        terminal.blocks.timeline.blocks()[1].status,
        Status::Failure(1),
        "{case}"
    );
    let folder = if login {
        home.path("root")
    } else {
        home.0.clone()
    };
    assert_eq!(
        fs::canonicalize(terminal.output_of(2)).unwrap(),
        fs::canonicalize(folder).unwrap(),
        "{case}"
    );
    assert_eq!(terminal.output_of(4), "deeper", "{case}");
    assert!(
        terminal
            .blocks
            .timeline
            .blocks()
            .iter()
            .all(|block| block.host.is_none()),
        "{case}"
    );
    let stages = stages(&home);
    assert_eq!(stages.len(), 1, "{case}");
    assert!(!stages[0].exists(), "{case}: {}", stages[0].display());
}

fn check_sudo_login(parent: &str) {
    if !installed(parent) || !installed("bash") {
        eprintln!("{parent} or bash not installed, skipped");
        return;
    }
    for target in SHELLS {
        if installed(target) {
            check_sudo(parent, target, "sudo -i", true);
        }
    }
}

#[test]
fn sudo_i_is_integrated_from_bash() {
    check_sudo_login("bash");
}

#[test]
fn sudo_i_is_integrated_from_zsh() {
    check_sudo_login("zsh");
}

#[test]
fn sudo_i_is_integrated_from_fish() {
    check_sudo_login("fish");
}

#[test]
fn the_other_shells_of_sudo_are_integrated() {
    if !installed("bash") {
        eprintln!("bash not installed, skipped");
        return;
    }
    for (command, login) in [
        ("sudo -s", false),
        ("sudo -Hs", false),
        ("sudo bash", false),
        ("sudo -u alice -i", true),
        ("sudo -iualice", true),
        ("sudo --user=alice --login", true),
        ("sudo LANG=C -s", false),
    ] {
        check_sudo("bash", "bash", command, login);
    }
    // The arguments only reach the shell of `su` on Linux.
    if cfg!(target_os = "linux") {
        for command in ["sudo su", "sudo su -", "sudo su - alice"] {
            // The fake `su` does not move to the home of the user.
            check_sudo("bash", "bash", command, false);
        }
    }
}

/// Anything else than a shell reaches `sudo` as typed.
fn check_sudo_untouched(parent: &str) {
    if !installed(parent) || !installed("bash") {
        eprintln!("{parent} or bash not installed, skipped");
        return;
    }
    let home = Home::new(&format!("{parent}-sudo-untouched"));
    let mut terminal = sudo_terminal(parent, "bash", &home);
    for (command, output) in [
        ("sudo ls -l", "<ls><-l>"),
        ("sudo -l", "<-l>"),
        ("sudo -v", "<-v>"),
        ("sudo -k", "<-k>"),
        ("sudo -k -s", "<-k><-s>"),
        ("sudo -i ls 'a b'", "<-i><ls><a b>"),
        ("sudo -s ls", "<-s><ls>"),
        ("sudo -e file", "<-e><file>"),
        ("sudo -b -s", "<-b><-s>"),
        ("sudo -i -E", "<-i><-E>"),
        ("sudo --what -s", "<--what><-s>"),
        ("sudo bash -c true", "<bash><-c><true>"),
        ("sudo su -c true", "<su><-c><true>"),
        ("sudo -u alice su", "<-u><alice><su>"),
        ("sudo -s | cat", "<-s>"),
        ("echo x | sudo -s", "<-s>"),
        ("command sudo -s", "<-s>"),
    ] {
        terminal.run(command);
        assert_eq!(terminal.last_output(), output, "{parent}: {command}");
    }
    assert!(!String::from_utf8_lossy(&terminal.output).contains(";shell-mode;"));

    // A refused password: the block of `sudo` ends with its status.
    home.write("deny", "");
    terminal.run("sudo -i");
    assert_eq!(
        terminal.blocks.timeline.blocks().back().unwrap().status,
        Status::Failure(1),
        "{parent}"
    );
    assert!(
        terminal.last_output().contains("incorrect password"),
        "{parent}"
    );
    terminal.run("echo after");
    assert_eq!(terminal.last_output(), "after", "{parent}");
    assert!(
        stages(&home).iter().all(|stage| !stage.exists()),
        "{parent}"
    );

    // With the setting off, `sudo` gets the command line as typed.
    write_subshells(&home.path("integration"), false).unwrap();
    terminal.run("sudo -i");
    assert_eq!(terminal.last_output(), "<-i>", "{parent}");
}

#[test]
fn bash_leaves_other_uses_of_sudo_alone() {
    check_sudo_untouched("bash");
}

#[test]
fn zsh_leaves_other_uses_of_sudo_alone() {
    check_sudo_untouched("zsh");
}

#[test]
fn fish_leaves_other_uses_of_sudo_alone() {
    check_sudo_untouched("fish");
}

/// `alias sudo='sudo '`, which expands the aliases after `sudo`, keeps the integration.
#[test]
fn an_alias_of_sudo_to_itself_keeps_the_integration() {
    for (parent, file) in [("bash", ".bashrc"), ("zsh", ".zshrc")] {
        if !installed(parent) || !installed("bash") {
            eprintln!("{parent} or bash not installed, skipped");
            continue;
        }
        let home = Home::new(&format!("{parent}-alias"));
        home.write(file, "alias sudo='sudo '\n");
        let mut terminal = sudo_terminal(parent, "bash", &home);
        terminal.run("sudo -s");
        terminal.run("echo in-sudo");
        assert_eq!(terminal.last_output(), "in-sudo", "{parent}");
        terminal.run("exit");
    }
}

fn check_su_of(parent: &str) {
    if !installed(parent) || !installed("bash") {
        eprintln!("{parent} or bash not installed, skipped");
        return;
    }
    for target in SHELLS {
        if installed(target) {
            check_sudo(parent, target, "su", false);
            check_sudo(parent, target, "su -", true);
        }
    }
}

#[test]
fn su_is_integrated_from_bash() {
    check_su_of("bash");
}

#[test]
fn su_is_integrated_from_zsh() {
    check_su_of("zsh");
}

#[test]
fn su_is_integrated_from_fish() {
    check_su_of("fish");
}

#[test]
fn the_other_forms_of_su_are_integrated() {
    if !installed("bash") {
        eprintln!("bash not installed, skipped");
        return;
    }
    for (command, login) in [
        ("su alice", false),
        ("su - alice", true),
        ("su -l", true),
        ("su alice --login", true),
    ] {
        check_sudo("bash", "bash", command, login);
    }
}

/// Anything else than a shell reaches `su` as typed.
fn check_su_untouched(parent: &str) {
    if !installed(parent) || !installed("bash") {
        eprintln!("{parent} or bash not installed, skipped");
        return;
    }
    let home = Home::new(&format!("{parent}-su-untouched"));
    let mut terminal = sudo_terminal(parent, "bash", &home);
    for (command, output) in [
        ("su -c true", "<-c><true>"),
        ("su - alice -c 'a b'", "<-><alice><-c><a b>"),
        ("su -s /bin/sh", "<-s></bin/sh>"),
        ("su -p", "<-p>"),
        ("su --help", "<--help>"),
        ("su alice bob", "<alice><bob>"),
        ("su alice -", "<alice><->"),
        ("su -- alice", "<--><alice>"),
        ("su -c true | cat", "<-c><true>"),
        ("echo x | su -", "<->"),
        ("command su -", "<->"),
    ] {
        terminal.run(command);
        assert_eq!(terminal.last_output(), output, "{parent}: {command}");
    }
    assert!(!String::from_utf8_lossy(&terminal.output).contains(";shell-mode;"));

    // A refused password: the block of `su` ends with its status.
    home.write("deny", "");
    terminal.run("su -");
    assert_eq!(
        terminal.blocks.timeline.blocks().back().unwrap().status,
        Status::Failure(1),
        "{parent}"
    );
    assert!(
        terminal.last_output().contains("Authentication failure"),
        "{parent}"
    );
    terminal.run("echo after");
    assert_eq!(terminal.last_output(), "after", "{parent}");
    assert!(
        stages(&home).iter().all(|stage| !stage.exists()),
        "{parent}"
    );

    // With the setting off, `su` gets the command line as typed.
    write_subshells(&home.path("integration"), false).unwrap();
    terminal.run("su -");
    assert_eq!(terminal.last_output(), "<->", "{parent}");
}

#[test]
fn bash_leaves_other_uses_of_su_alone() {
    check_su_untouched("bash");
}

#[test]
fn zsh_leaves_other_uses_of_su_alone() {
    check_su_untouched("zsh");
}

#[test]
fn fish_leaves_other_uses_of_su_alone() {
    check_su_untouched("fish");
}

/// The `su` of busybox, shadow or BSD is left alone, also behind `sudo`.
#[test]
fn a_su_which_is_not_of_util_linux_is_left_alone() {
    if !installed("bash") {
        eprintln!("bash not installed, skipped");
        return;
    }
    let home = Home::new("other-su");
    let mut terminal = sudo_terminal("bash", "bash", &home);
    terminal.run("export FAKE_SU_VERSION=busybox");
    terminal.run("su -");
    assert_eq!(terminal.last_output(), "<->");
    terminal.run("sudo su -");
    assert_eq!(terminal.last_output(), "<su><->");
    assert!(!String::from_utf8_lossy(&terminal.output).contains(";shell-mode;"));
}

/// A shell in the container `name` opened by `command`: full blocks of that host, and
/// the calling shell back after.
fn check_container(parent: &str, command: &str, name: &str) {
    let case = format!("{parent} > {command}");
    let folder: String = case.chars().filter(char::is_ascii_alphanumeric).collect();
    let home = Home::new(&folder);
    let mut terminal = sudo_terminal(parent, "bash", &home);
    terminal.run(command);
    assert!(terminal.blocks.timeline.remote().is_some(), "{case}");
    terminal.run("echo in-box; false");
    terminal.run("basename \"$HOME\"");
    terminal.run("bash");
    terminal.run("echo deeper");
    terminal.run("exit");
    terminal.run("exit");
    assert!(terminal.blocks.timeline.remote().is_none(), "{case}");
    terminal.run("echo back");

    assert_eq!(
        terminal.commands(),
        [
            command,
            "echo in-box; false",
            "basename \"$HOME\"",
            "bash",
            "echo deeper",
            "exit",
            "exit",
            "echo back"
        ],
        "{case}"
    );
    assert_eq!(terminal.output_of(1), "in-box", "{case}");
    assert_eq!(
        terminal.blocks.timeline.blocks()[1].status,
        Status::Failure(1),
        "{case}"
    );
    assert_eq!(terminal.output_of(2), "root", "{case}");
    assert_eq!(terminal.output_of(4), "deeper", "{case}");
    let hosts: Vec<Option<&str>> = terminal
        .blocks
        .timeline
        .blocks()
        .iter()
        .map(|block| block.host.as_deref())
        .collect();
    assert_eq!(hosts[1..7], [Some(name); 6], "{case}");
    assert_eq!(hosts[7], None, "{case}");
}

fn check_exec(parent: &str) {
    if !installed(parent) || !installed("bash") {
        eprintln!("{parent} or bash not installed, skipped");
        return;
    }
    for target in SHELLS {
        if installed(target) {
            check_container(parent, &format!("docker exec -it box {target}"), "box");
        }
    }
}

#[test]
fn docker_exec_is_integrated_from_bash() {
    check_exec("bash");
}

#[test]
fn docker_exec_is_integrated_from_zsh() {
    check_exec("zsh");
}

#[test]
fn docker_exec_is_integrated_from_fish() {
    check_exec("fish");
}

#[test]
fn the_other_container_shells_are_integrated() {
    if !installed("bash") {
        eprintln!("bash not installed, skipped");
        return;
    }
    for (command, name) in [
        ("docker run -it debian bash", "debian"),
        (
            "docker run --rm -it --name box -e A=1 -v /a:/b debian bash",
            "box",
        ),
        ("docker run -ti --name=box debian /bin/bash -l", "box"),
        ("docker run -i -t -uroot -p 80:80 debian bash -i", "debian"),
        ("docker container exec -itu root box bash", "box"),
        (
            "docker container run --interactive --tty debian bash",
            "debian",
        ),
        (
            "docker --context other -H unix:///x.sock exec -it -w / box bash",
            "box",
        ),
        ("docker compose exec web bash", "web"),
        (
            "docker compose -f a.yml --project-name=p exec -u root web bash --login",
            "web",
        ),
        ("podman exec -it box bash", "box"),
        ("podman run --rm -it debian bash", "debian"),
        ("podman compose exec web bash", "web"),
    ] {
        check_container("bash", command, name);
    }
}

/// Anything else than a shell reaches the engine as typed.
fn check_docker_untouched(parent: &str) {
    if !installed(parent) || !installed("bash") {
        eprintln!("{parent} or bash not installed, skipped");
        return;
    }
    let home = Home::new(&format!("{parent}-docker-untouched"));
    let mut terminal = sudo_terminal(parent, "bash", &home);
    for command in [
        "docker ps -a",
        "docker exec -i box bash",
        "docker exec -t box bash",
        "docker exec box bash",
        "docker exec -itd box bash",
        "docker exec -it --detach box bash",
        "docker exec -it box sh",
        "docker exec -it box bash -c true",
        "docker exec -it box bash script.sh",
        "docker exec -it box ls bash",
        "docker exec -it --what box bash",
        "docker --what exec -it box bash",
        "docker exec -it -- box bash",
        "docker run -it debian",
        "docker run -it --entrypoint bash debian",
        "docker run -it --pull=always debian bash",
        "docker run -it --pull always debian bash",
        "docker run -it -a stdin debian bash",
        "docker run -itd debian bash",
        "docker compose exec -T web bash",
        "docker compose exec -d web bash",
        "docker compose run web bash",
        "docker start -ai box",
        "podman exec -l bash",
    ] {
        terminal.run(command);
        let words: Vec<String> = command
            .split(' ')
            .skip(1)
            .map(|w| format!("<{w}>"))
            .collect();
        assert_eq!(
            terminal.last_output(),
            words.concat(),
            "{parent}: {command}"
        );
    }
    for (command, output) in [
        ("docker exec -it box bash | cat", "<exec><-it><box><bash>"),
        (
            "echo x | docker exec -it box bash",
            "<exec><-it><box><bash>",
        ),
        ("command docker exec -it box bash", "<exec><-it><box><bash>"),
    ] {
        terminal.run(command);
        assert_eq!(terminal.last_output(), output, "{parent}: {command}");
    }
    // An image with an entrypoint, and one which is not there yet.
    for entrypoint in ["[\"/entry.sh\"]", "missing"] {
        home.write("entrypoint", entrypoint);
        terminal.run("docker run -it img bash");
        assert_eq!(
            terminal.last_output(),
            "<run><-it><img><bash>",
            "{parent}: {entrypoint}"
        );
    }
    assert!(!String::from_utf8_lossy(&terminal.output).contains(";shell-mode;"));

    // With the setting off, the engine gets the command line as typed.
    write_subshells(&home.path("integration"), false).unwrap();
    terminal.run("docker exec -it box bash");
    assert_eq!(terminal.last_output(), "<exec><-it><box><bash>", "{parent}");
}

#[test]
fn bash_leaves_other_uses_of_docker_alone() {
    check_docker_untouched("bash");
}

#[test]
fn zsh_leaves_other_uses_of_docker_alone() {
    check_docker_untouched("zsh");
}

#[test]
fn fish_leaves_other_uses_of_docker_alone() {
    check_docker_untouched("fish");
}

/// The image is read with the global options of the command.
#[test]
fn the_entrypoint_is_read_from_the_engine_of_the_command() {
    if !installed("bash") {
        eprintln!("bash not installed, skipped");
        return;
    }
    let home = Home::new("inspect");
    let mut terminal = sudo_terminal("bash", "bash", &home);
    terminal.run("docker --context far run -it debian bash");
    terminal.run("exit");
    let log = fs::read_to_string(home.path("sudo.log")).unwrap();
    assert!(
        log.contains("--context far image inspect --format {{json .Config.Entrypoint}} debian"),
        "{log}"
    );
}

/// A `PATH` for the fake container holding `tools` alone.
fn container_path(home: &Home, tools: &[&str]) {
    let bin = home.path("container-bin");
    fs::create_dir_all(&bin).unwrap();
    for tool in tools {
        if installed(tool) {
            std::os::unix::fs::symlink(shell_path(tool), bin.join(tool)).unwrap();
        }
    }
    home.write("container-path", bin.to_str().unwrap());
}

/// A container without `sh` or `base64` gets the plain shell, and one without the shell
/// typed fails as the command would. A plain fish marks its commands itself, which cuts
/// blocks of its own.
#[test]
fn a_container_lacking_tools_gets_the_plain_shell() {
    if !installed("bash") {
        eprintln!("bash not installed, skipped");
        return;
    }
    for shell in SHELLS {
        if !installed(shell) {
            continue;
        }
        for (missing, tools) in [("sh", vec![shell]), ("base64", vec![shell, "sh"])] {
            let home = Home::new(&format!("no-{missing}-{shell}"));
            container_path(&home, &tools);
            let mut terminal = sudo_terminal("bash", "bash", &home);
            let command = format!("docker exec -it box {shell}");
            terminal.run_plain(&command, "echo plain-box");
            let case = format!("{shell} without {missing}");
            assert!(
                String::from_utf8_lossy(&terminal.output).contains("plain-box"),
                "{case}"
            );
            if shell != "fish" {
                assert_eq!(
                    terminal.commands().last(),
                    Some(&command.as_str()),
                    "{case}"
                );
                assert!(terminal.last_output().contains("plain-box"), "{case}");
            }
            assert!(terminal.blocks.timeline.remote().is_none());
        }
    }

    let home = Home::new("no-shell");
    container_path(&home, &["sh"]);
    let mut terminal = sudo_terminal("bash", "bash", &home);
    terminal.run("docker exec -it box bash");
    assert_eq!(
        terminal.blocks.timeline.blocks().back().unwrap().status,
        Status::Failure(127)
    );
    terminal.run("echo after");
    assert_eq!(terminal.last_output(), "after");
}

/// The script of a container is one argument: Linux refuses one of 128 KiB or more.
#[test]
fn the_script_fits_in_one_argument() {
    const LIMIT: usize = 128 * 1024;
    let home = Home::new("script-size");
    let output = std::process::Command::new("sh")
        .arg("-c")
        .arg(
            r#"graphene_root=$1; . "$graphene_root/sub/common.sh"
graphene_connection=0123456789abcdef0123456789abcdef graphene_id=4294967295
graphene_script /usr/local/bin/bash 1"#,
        )
        .arg("sh")
        .arg(home.path("integration"))
        .output()
        .unwrap();
    assert!(output.status.success());
    let length = output.stdout.len();
    assert!(length > 10_000, "{length}");
    // Some room for the scripts to grow before the wrapper gives up.
    let wrapper = fs::read_to_string(home.path("integration/sub/graphene-docker")).unwrap();
    let limit: usize = wrapper
        .split("graphene_argument_limit=")
        .nth(1)
        .and_then(|rest| rest.lines().next())
        .unwrap()
        .parse()
        .unwrap();
    assert!(limit < LIMIT, "{limit}");
    assert!(length < 96 * 1024, "{length} bytes of {limit}");
}
