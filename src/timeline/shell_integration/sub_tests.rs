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

impl Terminal {
    fn spawn(shell: &str, home: &Home) -> Self {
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
        ("bash", ".bashrc", "bash() { echo mine; }\n"),
        ("zsh", ".zshrc", "bash() { echo mine }\n"),
        (
            "fish",
            ".config/fish/config.fish",
            "function bash; echo mine; end\n",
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
        terminal.run("bash");
        assert_eq!(terminal.last_output(), "mine", "{parent}");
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
