use super::*;
use std::collections::HashMap;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

/// Fresh folder under the system temp dir, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "graphene-shell-integration-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn vars(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let map: HashMap<String, String> = pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    move |name| map.get(name).cloned()
}

fn env_of(injection: &Injection) -> HashMap<&str, &str> {
    injection
        .env
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect()
}

const ROOT: &str = "/run/user/1000/graphene/shell-integration";
const TOKEN: &str = "0123456789abcdef0123456789abcdef";

#[test]
fn opt_out_only_on_zero() {
    assert!(enabled(None));
    assert!(enabled(Some("1")));
    assert!(enabled(Some("")));
    assert!(!enabled(Some("0")));
}

#[test]
fn login_shells_on_macos_only() {
    for shell in ["zsh", "fish"] {
        let linux = injection_for(shell, Path::new(ROOT), TOKEN, vars(&[]), false).unwrap();
        assert!(linux.args.is_empty(), "{shell}");
        let macos = injection_for(shell, Path::new(ROOT), TOKEN, vars(&[]), true).unwrap();
        assert_eq!(macos.args, ["-l"], "{shell}");
    }
}

#[test]
fn zsh_through_zdotdir() {
    // The macOS-specific login argument is covered by `login_shells_on_macos_only`.
    let inj = injection_for("/usr/bin/zsh", Path::new(ROOT), TOKEN, vars(&[]), false).unwrap();
    assert_eq!(inj.program, "/usr/bin/zsh");
    assert!(inj.args.is_empty());
    assert_eq!(
        env_of(&inj),
        HashMap::from([
            ("ZDOTDIR", "/run/user/1000/graphene/shell-integration/zsh"),
            (TOKEN_VAR, TOKEN),
            (DIR_VAR, ROOT),
        ])
    );

    let inj = injection_for(
        "zsh",
        Path::new(ROOT),
        TOKEN,
        vars(&[("ZDOTDIR", "/home/me/.zsh")]),
        false,
    )
    .unwrap();
    assert_eq!(env_of(&inj)["GRAPHENE_ZDOTDIR"], "/home/me/.zsh");
}

#[test]
fn bash_through_posix_env() {
    let inj = injection_for("/bin/bash", Path::new(ROOT), TOKEN, vars(&[]), false).unwrap();
    assert_eq!(inj.args, ["--posix"]);
    assert_eq!(
        env_of(&inj),
        HashMap::from([
            (
                "ENV",
                "/run/user/1000/graphene/shell-integration/bash/graphene.bash"
            ),
            (TOKEN_VAR, TOKEN),
            (DIR_VAR, ROOT),
        ])
    );

    let inj = injection_for(
        "bash",
        Path::new(ROOT),
        TOKEN,
        vars(&[("ENV", "/home/me/.shrc")]),
        false,
    )
    .unwrap();
    assert_eq!(env_of(&inj)["GRAPHENE_BASH_ENV"], "/home/me/.shrc");
}

#[test]
fn bash_uses_rcfile_and_login_files_on_macos() {
    let inj = injection_for("/bin/bash", Path::new(ROOT), TOKEN, vars(&[]), true).unwrap();
    assert_eq!(
        inj.args,
        [
            "--rcfile",
            "/run/user/1000/graphene/shell-integration/bash/graphene.bash"
        ]
    );
    assert_eq!(
        env_of(&inj),
        HashMap::from([(BASH_LOGIN_VAR, "1"), (TOKEN_VAR, TOKEN), (DIR_VAR, ROOT)])
    );
}

#[test]
fn fish_through_xdg_data_dirs() {
    // The macOS-specific login argument is covered by `login_shells_on_macos_only`.
    let inj = injection_for("/usr/bin/fish", Path::new(ROOT), TOKEN, vars(&[]), false).unwrap();
    assert!(inj.args.is_empty());
    assert_eq!(
        env_of(&inj),
        HashMap::from([
            (
                "XDG_DATA_DIRS",
                "/run/user/1000/graphene/shell-integration:/usr/local/share:/usr/share"
            ),
            (TOKEN_VAR, TOKEN),
            (DIR_VAR, ROOT),
        ])
    );

    let inj = injection_for(
        "fish",
        Path::new(ROOT),
        TOKEN,
        vars(&[("XDG_DATA_DIRS", "/opt/share")]),
        false,
    )
    .unwrap();
    let env = env_of(&inj);
    assert_eq!(
        env["XDG_DATA_DIRS"],
        "/run/user/1000/graphene/shell-integration:/opt/share"
    );
    assert_eq!(env["GRAPHENE_XDG_DATA_DIRS"], "/opt/share");
}

#[test]
fn other_shells_unchanged() {
    for shell in ["/bin/sh", "/usr/bin/nu", "/usr/bin/zsh-wrapper", "/", ""] {
        assert_eq!(
            injection(shell, Path::new(ROOT), TOKEN, vars(&[])),
            None,
            "{shell}"
        );
    }
}

#[test]
fn install_writes_every_script_in_a_private_folder() {
    let dir = TempDir::new("install");
    let root = dir.0.join("shell-integration");
    install(&root).unwrap();
    // A second start overwrites the files.
    install(&root).unwrap();

    for (relative, content) in SCRIPTS {
        assert_eq!(
            fs::read_to_string(root.join(relative)).unwrap(),
            without_comments(content)
        );
    }
    let mode = fs::metadata(&root).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
    let leftovers: Vec<_> = fs::read_dir(root.join("zsh"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(leftovers, [".zshenv"]);
    assert_eq!(
        fs::read_to_string(root.join(VERSION_FILE)).unwrap(),
        fingerprint(&SCRIPTS)
    );
}

#[test]
fn installed_scripts_lose_their_comment_lines_only() {
    let script = "# Header\nif true; then # why\n  # more\n  echo '#1' ${x#y}\nfi\n";
    assert_eq!(
        without_comments(script),
        "if true; then # why\n  echo '#1' ${x#y}\nfi\n"
    );
}

#[test]
fn fingerprint_follows_every_script() {
    let base = fingerprint(&[("a", "1"), ("b", "2")]);
    assert_eq!(base.len(), 16);
    assert_ne!(base, fingerprint(&[("a", "1"), ("b", "3")]));
    assert_ne!(base, fingerprint(&[("a", "12"), ("b", "")]));
    assert_ne!(base, fingerprint(&[("a", "1"), ("c", "2")]));
}

/// Every script binds every private sequence of the input editor table.
#[test]
fn scripts_bind_every_editor_sequence() {
    // Only the hooks bind them.
    let hooks = SCRIPTS
        .into_iter()
        .filter(|(path, _)| !path.starts_with("ssh/") && !path.starts_with("sub/"));
    for (relative, content) in hooks {
        for (sequence, bytes) in crate::input::input_editor::SEQUENCES {
            let code = std::str::from_utf8(&bytes[2..]).unwrap();
            assert!(content.contains(code), "{relative}: {sequence:?} ({code})");
        }
    }
}

/// Runs real shells with the integration: one test per case, skipped when the shell
/// is not installed.
mod shells {
    use super::*;
    use crate::input::paste_bytes;
    use crate::timeline::signals::{Chunk, EnvName, Scanner, Signal};
    use alacritty_terminal::event::WindowSize;
    use alacritty_terminal::event::{Event, EventListener};
    use alacritty_terminal::term::test::TermSize;
    use alacritty_terminal::term::{Config as TermConfig, Term, TermMode};
    use alacritty_terminal::tty::{self, EventedReadWrite};
    use alacritty_terminal::vte::ansi::Processor;
    use std::io::{ErrorKind, Read, Write};
    use std::process::Command;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant, SystemTime};

    const TIMEOUT: Duration = Duration::from_secs(10);

    /// Invisible OSC the test configurations print before each prompt, so the
    /// tests know when the shell waits for a command line.
    const READY: &[u8] = b"\x1b]7777;ready\x1b\\";
    const ZSH_READY: &str = "graphene_test_ready() { print -rn -- $'\\e]7777;ready\\e\\\\' }\n\
                                 precmd_functions+=(graphene_test_ready)\n";
    const BASH_READY: &str = "PROMPT_COMMAND+=$'\\n'\"printf '\\\\e]7777;ready\\\\e\\\\\\\\'\"\n";
    const FISH_READY: &str = "function graphene_test_ready --on-event fish_prompt; printf '\\e]7777;ready\\e\\\\'; end\n";

    fn find(shell: &str) -> Option<PathBuf> {
        std::env::var_os("PATH")
            .iter()
            .flat_map(std::env::split_paths)
            .map(|dir| dir.join(shell))
            .find(|path| path.is_file())
    }

    fn bash_supports_ps0() -> bool {
        let Some(bash) = find("bash") else {
            return false;
        };
        Command::new(bash)
            .args([
                "-c",
                "((BASH_VERSINFO[0] > 4 || (BASH_VERSINFO[0] == 4 && BASH_VERSINFO[1] >= 4)))",
            ])
            .status()
            .is_ok_and(|status| status.success())
    }

    fn bash_rich_input_available() -> bool {
        bash_supports_ps0() && std::env::var_os("GRAPHENE_TEST_BASH_DEBUG_FALLBACK").is_none()
    }

    /// A shell in a PTY, with the integration installed in `home` and `home` as
    /// `HOME` and XDG folders, so the user's real configuration stays out.
    struct Session {
        pty: tty::Pty,
        output: Vec<u8>,
        /// Block signals (`start`, `end`), in order.
        signals: Vec<Signal>,
        /// Each `duration`, with the number of `end` received before it.
        durations: Vec<(usize, Duration)>,
        /// Each `time`, with whether the `start` right after it was received.
        times: Vec<(SystemTime, bool)>,
        /// `prompt` signals received.
        prompt_signals: usize,
        /// The last one asked for the typed line to be put back.
        restore: bool,
        /// The last one offered to put the typed line aside.
        runs: bool,
        /// The last one offered to go to another directory for one command.
        rundir: bool,
        /// Directories of the `cwd` signals, kept apart from `signals`.
        cwds: Vec<String>,
        /// For each `start`, the directory of the `cwd` just before it.
        start_dirs: Vec<Option<String>>,
        /// The last signal read was a `cwd`.
        after_cwd: bool,
        /// The `env` signals, kept apart from `signals`.
        envs: Vec<(EnvName, String)>,
        /// For each `end`, the directory of a `cwd` received since its `start`.
        end_dirs: Vec<Option<String>>,
        /// `cwd` signals received when the last `start` came.
        cwds_at_start: usize,
        scanner: Scanner,
        /// Primary device attributes queries answered so far.
        answered: usize,
        /// Terminal that reads the output and answers its queries instead of the
        /// fixed primary device attributes reply, when the test needs a terminal
        /// supporting the kitty keyboard protocol.
        term: Option<KittyTerm>,
    }

    /// Collects the replies a [`Term`] writes back to the PTY.
    #[derive(Clone, Default)]
    struct Replies(Arc<Mutex<Vec<String>>>);

    impl EventListener for Replies {
        fn send_event(&self, event: Event) {
            if let Event::PtyWrite(text) = event {
                self.0.lock().unwrap().push(text);
            }
        }
    }

    /// A [`Term`] with `kitty_keyboard` on, as Graphene configures it.
    struct KittyTerm {
        term: Term<Replies>,
        parser: Processor,
        replies: Replies,
    }

    impl KittyTerm {
        fn new() -> Self {
            let replies = Replies::default();
            let config = TermConfig {
                kitty_keyboard: true,
                ..Default::default()
            };
            Self {
                term: Term::new(config, &TermSize::new(80, 24), replies.clone()),
                parser: Processor::new(),
                replies,
            }
        }

        /// Feeds `bytes` and returns the replies the terminal wrote.
        fn advance(&mut self, bytes: &[u8]) -> Vec<String> {
            self.parser.advance(&mut self.term, bytes);
            std::mem::take(&mut *self.replies.0.lock().unwrap())
        }
    }

    /// Occurrences of `needle` in `haystack`.
    fn count(haystack: &[u8], needle: &[u8]) -> usize {
        haystack
            .windows(needle.len())
            .filter(|w| *w == needle)
            .count()
    }

    /// Primary device attributes queries (`CSI c`, `CSI 0 c`) in `output`.
    fn count_da1(output: &[u8]) -> usize {
        count(output, b"\x1b[c") + count(output, b"\x1b[0c")
    }

    impl Drop for Session {
        fn drop(&mut self) {
            // A shell waiting for a terminal reply may defer the SIGHUP sent when the
            // PTY drops, which then waits for it.
            // SAFETY: kill has no memory precondition; the child is not reaped yet.
            unsafe {
                libc::kill(self.pty.child().id() as i32, libc::SIGKILL);
            }
            self.drain_until_exit();
        }
    }

    impl Session {
        fn spawn(shell: &str, home: &Path) -> Self {
            Self::spawn_as(shell, home, cfg!(target_os = "macos"))
        }

        /// [`Session::spawn`] started as on macOS when `macos` is set.
        fn spawn_as(shell: &str, home: &Path, macos: bool) -> Self {
            Self::spawn_with(shell, home, macos, None)
        }

        /// [`Session::spawn`] behind a terminal supporting the kitty keyboard
        /// protocol.
        fn spawn_kitty(shell: &str, home: &Path) -> Self {
            Self::spawn_with(
                shell,
                home,
                cfg!(target_os = "macos"),
                Some(KittyTerm::new()),
            )
        }

        fn spawn_with(shell: &str, home: &Path, macos: bool, term: Option<KittyTerm>) -> Self {
            let path = find(shell).expect("shell present");
            let root = home
                .join("runtime")
                .join("graphene")
                .join("shell-integration");
            install(&root).unwrap();
            let injection =
                injection_for(path.to_str().unwrap(), &root, TOKEN, vars(&[]), macos).unwrap();
            // Login bash reads ~/.bash_profile: like the usual setup, it loads the
            // .bashrc the tests write.
            let profile = home.join(".bash_profile");
            if shell == "bash" && !profile.exists() {
                fs::write(profile, ". ~/.bashrc\n").unwrap();
            }

            let home_str = home.to_string_lossy().into_owned();
            let mut env: HashMap<String, String> = injection.env.into_iter().collect();
            env.insert("HOME".to_owned(), home_str.clone());
            env.insert("TERM".to_owned(), "xterm-256color".to_owned());
            // The results must not depend on the locale of the machine.
            env.insert("LC_ALL".to_owned(), "C.UTF-8".to_owned());
            if shell == "bash" && std::env::var_os("GRAPHENE_TEST_BASH_DEBUG_FALLBACK").is_some() {
                env.insert("GRAPHENE_BASH_DEBUG_FALLBACK".to_owned(), "1".to_owned());
            }
            for (var, sub) in [
                ("XDG_CONFIG_HOME", ".config"),
                ("XDG_DATA_HOME", ".local/share"),
                ("XDG_STATE_HOME", ".local/state"),
                ("XDG_CACHE_HOME", ".cache"),
            ] {
                env.insert(var.to_owned(), format!("{home_str}/{sub}"));
            }
            let options = tty::Options {
                shell: Some(tty::Shell::new(injection.program, injection.args)),
                working_directory: Some(home.to_path_buf()),
                env,
                ..Default::default()
            };
            let size = WindowSize {
                num_lines: 24,
                num_cols: 80,
                cell_width: 8,
                cell_height: 16,
            };
            let mut session = Self {
                pty: tty::new(&options, size, 0).unwrap(),
                output: Vec::new(),
                signals: Vec::new(),
                durations: Vec::new(),
                times: Vec::new(),
                prompt_signals: 0,
                restore: false,
                runs: false,
                rundir: false,
                cwds: Vec::new(),
                start_dirs: Vec::new(),
                after_cwd: false,
                envs: Vec::new(),
                end_dirs: Vec::new(),
                cwds_at_start: 0,
                scanner: Scanner::new(TOKEN),
                answered: 0,
                term,
            };
            session.read_until("the first prompt", |s| s.prompts() >= 1);
            session
        }

        /// Reads what the killed shell left until it has exited: macOS holds a
        /// process in its exit while its terminal output is not read, and the wait
        /// of the PTY's drop would then never return.
        fn drain_until_exit(&mut self) {
            let pid = self.pty.child().id();
            let deadline = Instant::now() + TIMEOUT;
            let mut buf = [0u8; 4096];
            while Instant::now() < deadline {
                // SAFETY: `info` is a valid out-pointer; WNOWAIT leaves the child to
                // be reaped by the drop of the PTY.
                let exited = unsafe {
                    let mut info: libc::siginfo_t = std::mem::zeroed();
                    let options = libc::WEXITED | libc::WNOHANG | libc::WNOWAIT;
                    libc::waitid(libc::P_PID, pid, &mut info, options) != 0 || info.si_pid() != 0
                };
                if exited {
                    return;
                }
                if !matches!(self.pty.reader().read(&mut buf), Ok(n) if n > 0) {
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
        }

        fn prompts(&self) -> usize {
            count(&self.output, READY)
        }

        fn ends(&self) -> usize {
            self.signals
                .iter()
                .filter(|signal| matches!(signal, Signal::End { .. }))
                .count()
        }

        /// Reads the output until `done` holds, answering the primary device
        /// attributes query fish waits for.
        fn read_until(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
            let deadline = Instant::now() + TIMEOUT;
            let mut buf = [0u8; 4096];
            while !done(self) {
                assert!(
                    Instant::now() < deadline,
                    "timeout waiting for {what}: signals {:?}, output {:?}",
                    self.signals,
                    String::from_utf8_lossy(&self.output)
                );
                match self.pty.reader().read(&mut buf) {
                    Ok(0) => panic!("shell exited waiting for {what}"),
                    Ok(n) => {
                        let read = &buf[..n];
                        for chunk in self.scanner.split(read) {
                            if let Chunk::Signal(_, signal) = &chunk {
                                if matches!(signal, Signal::Start { .. })
                                    && let Some((_, started)) = self.times.last_mut()
                                {
                                    *started = true;
                                }
                                if matches!(signal, Signal::Start { .. }) {
                                    let dir = self.cwds.last().filter(|_| self.after_cwd);
                                    self.start_dirs.push(dir.cloned());
                                    self.cwds_at_start = self.cwds.len();
                                }
                                if matches!(signal, Signal::End { .. }) {
                                    let dir = self.cwds.get(self.cwds_at_start..);
                                    self.end_dirs.push(dir.and_then(<[_]>::last).cloned());
                                }
                                // The `time` of a command sits between them.
                                if !matches!(signal, Signal::Time { .. }) {
                                    self.after_cwd = matches!(signal, Signal::Cwd { .. });
                                }
                            }
                            match chunk {
                                Chunk::Signal(_, Signal::Cwd { path }) => self.cwds.push(path),
                                Chunk::Signal(_, Signal::Env { name, value }) => {
                                    self.envs.push((name, value))
                                }
                                // Kept apart: its value changes from run to run.
                                // Always just before its `end`.
                                Chunk::Signal(_, Signal::Duration { duration }) => {
                                    let ends = self
                                        .signals
                                        .iter()
                                        .filter(|s| matches!(s, Signal::End { .. }))
                                        .count();
                                    self.durations.push((ends, duration));
                                }
                                // Kept apart too: always just before its `start`.
                                Chunk::Signal(_, Signal::Time { time }) => {
                                    self.times.push((time, false));
                                }
                                Chunk::Signal(
                                    _,
                                    Signal::Prompt {
                                        run,
                                        restore,
                                        rundir,
                                        ..
                                    },
                                ) => {
                                    self.runs = run;
                                    self.rundir = rundir;
                                    self.prompt_signals += 1;
                                    self.restore = restore;
                                }
                                Chunk::Signal(_, signal) => self.signals.push(signal),
                                _ => {}
                            }
                        }
                        self.output.extend_from_slice(read);
                        if let Some(term) = &mut self.term {
                            for reply in term.advance(read) {
                                self.write(&reply);
                            }
                            continue;
                        }
                        // Queries may be split across reads: count them in the
                        // whole output.
                        let queries = count_da1(&self.output);
                        while self.answered < queries {
                            self.write("\x1b[?62;22c");
                            self.answered += 1;
                        }
                    }
                    Err(err) if err.kind() == ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    Err(err) => panic!("read error waiting for {what}: {err}"),
                }
            }
        }

        fn write(&mut self, text: &str) {
            let writer = self.pty.writer();
            let mut bytes = text.as_bytes();
            while !bytes.is_empty() {
                match writer.write(bytes) {
                    Ok(n) => bytes = &bytes[n..],
                    Err(err) if err.kind() == ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    Err(err) => panic!("write error: {err}"),
                }
            }
        }

        /// Writes `command` and waits for its command end and the next prompt.
        fn run(&mut self, command: &str) {
            let (ends, prompts) = (self.ends(), self.prompts());
            self.write(&format!("{command}\r"));
            self.read_until(command, |s| s.ends() > ends && s.prompts() > prompts);
        }

        /// Writes an empty command line and waits for the next prompt.
        fn empty_line(&mut self) {
            let prompts = self.prompts();
            self.write("\r");
            self.read_until("the prompt after an empty line", |s| s.prompts() > prompts);
        }

        /// Types `text`, abandons it with Ctrl+C and waits for the next prompt. Waits
        /// first for the line editor to read, which turns bracketed paste on after
        /// the last prompt: a Ctrl+C sent before only interrupts the prompt setup,
        /// with no new prompt.
        fn cancel_line(&mut self, text: &str) {
            const BRACKETED_PASTE_ON: &[u8] = b"\x1b[?2004h";
            let last_prompt = |s: &Self| {
                s.output
                    .windows(READY.len())
                    .rposition(|w| w == READY)
                    .map_or(0, |at| at + READY.len())
            };
            self.read_until("the line editor", |s| {
                count(&s.output[last_prompt(s)..], BRACKETED_PASTE_ON) > 0
            });
            let (prompts, from) = (self.prompts(), self.output.len());
            self.write(text);
            if !text.is_empty() {
                self.read_until(text, |s| count(&s.output[from..], text.as_bytes()) > 0);
            }
            self.write("\x03");
            self.read_until("the prompt after Ctrl+C", |s| s.prompts() > prompts);
        }
    }

    fn start(command: &str) -> Signal {
        Signal::Start {
            command: command.to_owned(),
        }
    }

    fn end(status: i32) -> Signal {
        Signal::End {
            status: Some(status),
        }
    }

    /// Whether `shell` sends the duration of its commands.
    fn times_commands(shell: &str) -> bool {
        shell != "bash"
            || (bash_rich_input_available()
                && Command::new(find("bash").expect("bash present"))
                    .args(["-c", "((BASH_VERSINFO[0] >= 5))"])
                    .status()
                    .is_ok_and(|status| status.success()))
    }

    /// One `time` for each command, holding the current time, then its `start`.
    fn check_times(session: &mut Session, shell: &str) {
        let bash_reads_the_clock = shell != "bash"
            || Command::new(find("bash").expect("bash present"))
                .args([
                    "-c",
                    "((BASH_VERSINFO[0] > 4 || (BASH_VERSINFO[0] == 4 && BASH_VERSINFO[1] >= 2)))",
                ])
                .status()
                .is_ok_and(|status| status.success());
        if !bash_reads_the_clock {
            assert_eq!(session.times, [], "{shell}");
            return;
        }
        let starts = session
            .signals
            .iter()
            .filter(|signal| matches!(signal, Signal::Start { .. }))
            .count();
        assert_eq!(session.times.len(), starts, "{shell}");
        let now = SystemTime::now();
        for &(time, started) in &session.times {
            assert!(started, "{shell}: a time without its start");
            // Whole seconds, taken during this test.
            let age = now.duration_since(time).expect("not in the future");
            assert!(age < TIMEOUT * 3, "{shell}: {age:?}");
        }
    }

    /// One `duration` just before each `end`, then a timed command.
    fn check_durations(session: &mut Session, shell: &str) {
        if !times_commands(shell) {
            session.run("sleep 0.3");
            assert_eq!(session.durations, [], "{shell}");
            return;
        }
        let ends = session.ends();
        let before: Vec<_> = session.durations.iter().map(|&(ends, _)| ends).collect();
        assert_eq!(before, (0..ends).collect::<Vec<_>>(), "{shell}");
        session.run("sleep 0.3");
        let (_, duration) = session.durations[ends];
        assert!(
            duration >= Duration::from_millis(290) && duration < TIMEOUT,
            "{shell}: {duration:?}"
        );
    }

    /// Each command sends its directory just before its `start`, with a space and a
    /// non ASCII character too.
    fn check_directories(shell: &str) {
        if find(shell).is_none() {
            eprintln!("{shell} not installed, skipped");
            return;
        }
        let home = TempDir::new(&format!("{shell}-cwd"));
        let folder = home.0.join("é d");
        fs::create_dir_all(&folder).unwrap();
        if shell == "zsh" {
            fs::write(home.0.join(".zshrc"), format!("PS1='%# '\n{ZSH_READY}")).unwrap();
        } else if shell == "bash" {
            fs::write(home.0.join(".bashrc"), format!("PS1='$ '\n{BASH_READY}")).unwrap();
        } else {
            let dir = home.0.join(".config").join("fish");
            fs::create_dir_all(&dir).unwrap();
            fs::write(
                dir.join("config.fish"),
                format!("function fish_prompt; echo -n '> '; end\n{FISH_READY}"),
            )
            .unwrap();
        }
        let mut session = Session::spawn(shell, &home.0);
        session.run("cd 'é d'");
        session.run("true");
        let dirs: Vec<_> = session
            .start_dirs
            .iter()
            .map(|dir| dir.as_ref().and_then(|dir| fs::canonicalize(dir).ok()))
            .collect();
        assert_eq!(
            dirs,
            [
                fs::canonicalize(&home.0).ok(),
                fs::canonicalize(&folder).ok()
            ],
            "{shell}"
        );
    }

    /// A command that leaves its directory sends the new one before its end; each
    /// command sends `PATH`, `VISUAL` and `EDITOR`, the raw values, empty when unset.
    fn check_end_context(shell: &str) {
        if find(shell).is_none() {
            eprintln!("{shell} not installed, skipped");
            return;
        }
        let home = TempDir::new(&format!("{shell}-env"));
        let folder = home.0.join("x");
        fs::create_dir_all(&folder).unwrap();
        let editor = "my é;ed -w";
        if shell == "zsh" {
            fs::write(
                home.0.join(".zshrc"),
                format!("EDITOR='{editor}'\nunset VISUAL\nPS1='%# '\n{ZSH_READY}"),
            )
            .unwrap();
        } else if shell == "bash" {
            fs::write(
                home.0.join(".bashrc"),
                format!("EDITOR='{editor}'\nunset VISUAL\nPS1='$ '\n{BASH_READY}"),
            )
            .unwrap();
        } else {
            let dir = home.0.join(".config").join("fish");
            fs::create_dir_all(&dir).unwrap();
            fs::write(
                    dir.join("config.fish"),
                    format!(
                        "set -g EDITOR '{editor}'\nset -e VISUAL\nfunction fish_prompt; echo -n '> '; end\n{FISH_READY}"
                    ),
                )
                .unwrap();
        }
        let mut session = Session::spawn(shell, &home.0);
        session.run("cd x && true");
        session.run("true");

        let ends: Vec<_> = session
            .end_dirs
            .iter()
            .map(|dir| dir.as_ref().and_then(|dir| fs::canonicalize(dir).ok()))
            .collect();
        assert_eq!(ends, [fs::canonicalize(&folder).ok(), None], "{shell}");
        let last = |name| {
            session
                .envs
                .iter()
                .rev()
                .find(|(n, _)| *n == name)
                .map(|(_, value)| value.as_str())
        };
        assert_eq!(last(EnvName::Editor), Some(editor), "{shell}");
        assert_eq!(last(EnvName::Visual), Some(""), "{shell}");
        let path = last(EnvName::Path).expect("PATH sent");
        assert!(path.contains(':'), "{shell}: {path}");
        assert_eq!(session.envs.len(), 6, "{shell}");
    }

    #[test]
    fn zsh_end_directory_and_variables() {
        check_end_context("zsh");
    }

    #[test]
    fn bash_end_directory_and_variables() {
        check_end_context("bash");
    }

    #[test]
    fn fish_end_directory_and_variables() {
        check_end_context("fish");
    }

    #[test]
    fn zsh_directory_before_each_command() {
        check_directories("zsh");
    }

    #[test]
    fn bash_directory_before_each_command() {
        check_directories("bash");
    }

    #[test]
    fn fish_directory_before_each_command() {
        check_directories("fish");
    }

    /// Runs `true`, an empty line, `false`, a command line holding `;` and quotes,
    /// then `probe`; checks one start (with the command line) and one end (with the
    /// status) per command, and that `probe` printed `expected`: the user's files
    /// were sourced, the injection variables restored and the token kept out of
    /// the environment.
    fn check(shell: &str, home: &Path, probe: &str, expected: &str) -> Session {
        let mut session = Session::spawn(shell, home);
        session.run("true");
        session.empty_line();
        session.run("false");
        session.run("echo 'a;b' \"c\"");
        session.run(probe);

        assert_eq!(
            session.signals,
            [
                start("true"),
                end(0),
                start("false"),
                end(1),
                start("echo 'a;b' \"c\""),
                end(0),
                start(probe),
                end(0),
            ],
            "{shell}: {:?}",
            String::from_utf8_lossy(&session.output)
        );
        // One `prompt` per prompt, the one after the empty line included.
        let prompt_signals = if shell == "bash" && !bash_rich_input_available() {
            0
        } else {
            session.prompts()
        };
        session.read_until("the prompt signals", |s| s.prompt_signals >= prompt_signals);
        assert_eq!(session.prompt_signals, prompt_signals, "{shell}");
        assert_eq!(session.prompts(), 6, "{shell}");
        // A `cwd` comes with each prompt.
        let cwd = session.cwds.last().map(fs::canonicalize);
        assert_eq!(
            cwd.and_then(Result::ok),
            fs::canonicalize(home).ok(),
            "{shell}"
        );
        let output = String::from_utf8_lossy(&session.output);
        assert!(output.contains(expected), "{shell}: {output:?}");
        check_durations(&mut session, shell);
        check_times(&mut session, shell);
        session
    }

    // `env | grep -c` counts the token variable in a command's environment.
    const ZSH_PROBE: &str = "echo rc:${GRAPHENE_TEST_RC}:${ZDOTDIR}:${GRAPHENE_ZDOTDIR}:$(env | grep -c GRAPHENE_BLOCK_TOKEN):end";
    const BASH_PROBE: &str = "echo rc:${GRAPHENE_TEST_RC}:${ENV}:${GRAPHENE_BASH_ENV}:$(set -o | grep -c 'posix *on'):$(env | grep -c GRAPHENE_BLOCK_TOKEN):end";
    // Quoted: in fish, an unset variable empties the whole unquoted word. System
    // vendor files (flatpak) may set XDG_DATA_DIRS again: only check that the
    // integration folder left it.
    const FISH_PROBE: &str = "echo \"rc:$GRAPHENE_TEST_RC:\"(count (string match '*/runtime/graphene/*' -- $XDG_DATA_DIRS))\":$GRAPHENE_XDG_DATA_DIRS:\"(env | grep -c GRAPHENE_BLOCK_TOKEN)\":end\"";

    #[test]
    fn zsh_signals_and_user_files() {
        if find("zsh").is_none() {
            eprintln!("zsh not installed, skipped");
            return;
        }
        let home = TempDir::new("zsh");
        fs::write(home.0.join(".zshenv"), "export GRAPHENE_TEST_ENV=yes\n").unwrap();
        fs::write(
            home.0.join(".zshrc"),
            format!(
                "export GRAPHENE_TEST_RC=$GRAPHENE_TEST_ENV\nPS1='%# '\nRPS1='[r]'\n{ZSH_READY}"
            ),
        )
        .unwrap();
        check("zsh", &home.0, ZSH_PROBE, "rc:yes:::0:end");
    }

    /// zsh prints its `PROMPT_SP` mark after an output without a final newline
    /// before running the precmd hooks: the mark stays in the command's output,
    /// before the end signal.
    #[test]
    fn zsh_prompt_sp_mark_before_the_end() {
        if find("zsh").is_none() {
            eprintln!("zsh not installed, skipped");
            return;
        }
        let home = TempDir::new("zsh-prompt-sp");
        // The default mark is `#` for root: set it so that the user does not matter.
        fs::write(
            home.0.join(".zshrc"),
            format!("PS1='%# '\nPROMPT_EOL_MARK='%B%S%%%s%b'\n{ZSH_READY}"),
        )
        .unwrap();
        let mut session = Session::spawn("zsh", &home.0);
        let from = session.output.len();
        session.run("printf nonl");
        let output = &session.output[from..];
        let end = format!("\x1b]6973;{TOKEN};end;0");
        let end_at = output
            .windows(end.len())
            .position(|w| w == end.as_bytes())
            .expect("end signal");
        let mark_at = output
            .windows(b"nonl\x1b[1m\x1b[7m%".len())
            .position(|w| w == b"nonl\x1b[1m\x1b[7m%")
            .expect("PROMPT_SP mark");
        assert!(mark_at < end_at, "{:?}", String::from_utf8_lossy(output));
    }

    /// Ctrl+C at the prompt sends `cancel` before the next prompt, every time; an
    /// empty command line and the first prompt send none.
    #[test]
    fn zsh_cancel_at_the_prompt() {
        if find("zsh").is_none() {
            eprintln!("zsh not installed, skipped");
            return;
        }
        let home = TempDir::new("zsh-cancel");
        // A zle-line-finish widget of the user's own stays in use.
        fs::write(
            home.0.join(".zshrc"),
            format!(
                "PS1='%# '\n\
                     user_finish() {{ GRAPHENE_TEST_FINISHED=yes }}\n\
                     zle -N zle-line-finish user_finish\n\
                     {ZSH_READY}"
            ),
        )
        .unwrap();
        let mut session = Session::spawn("zsh", &home.0);
        session.cancel_line("qsd");
        session.cancel_line("");
        session.empty_line();
        session.run("true");
        session.cancel_line("x");
        session.run("echo finished:$GRAPHENE_TEST_FINISHED");

        assert_eq!(
            session.signals,
            [
                Signal::Cancel,
                Signal::Cancel,
                start("true"),
                end(0),
                Signal::Cancel,
                start("echo finished:$GRAPHENE_TEST_FINISHED"),
                end(0),
            ],
            "{:?}",
            String::from_utf8_lossy(&session.output)
        );
        let output = String::from_utf8_lossy(&session.output);
        assert!(output.contains("finished:yes"), "{output:?}");
    }

    const P10K_THEME: &str = "/usr/share/zsh-theme-powerlevel10k/powerlevel10k.zsh-theme";

    /// powerlevel10k rebuilds the prompt and emits its own OSC 133 marks: the hooks
    /// do not depend on the prompt, so the signals are unchanged.
    #[test]
    fn zsh_powerlevel10k_signals() {
        if find("zsh").is_none() || !Path::new(P10K_THEME).is_file() {
            eprintln!("zsh or powerlevel10k not installed, skipped");
            return;
        }
        let home = TempDir::new("zsh-p10k");
        fs::write(
            home.0.join(".zshrc"),
            format!(
                "export GRAPHENE_TEST_RC=yes\n\
                     POWERLEVEL9K_DISABLE_CONFIGURATION_WIZARD=true\n\
                     POWERLEVEL9K_INSTANT_PROMPT=off\n\
                     POWERLEVEL9K_DISABLE_GITSTATUS=true\n\
                     POWERLEVEL9K_LEFT_PROMPT_ELEMENTS=(dir)\n\
                     POWERLEVEL9K_RIGHT_PROMPT_ELEMENTS=(status)\n\
                     source {P10K_THEME}\n\
                     {ZSH_READY}"
            ),
        )
        .unwrap();
        check("zsh", &home.0, ZSH_PROBE, "rc:yes:::0:end");
    }

    /// Started as on macOS, zsh and bash read the login files, then the usual
    /// interactive ones.
    #[test]
    fn login_files_when_started_as_on_macos() {
        const PROBE: &str =
            "echo p:${GRAPHENE_TEST_PROFILE}:${GRAPHENE_TEST_RC}:${GRAPHENE_BASH_LOGIN-}:end";
        for (shell, profile, rc, ready) in [
            ("zsh", ".zprofile", ".zshrc", ZSH_READY),
            ("bash", ".bash_profile", ".bashrc", BASH_READY),
        ] {
            if find(shell).is_none() {
                eprintln!("{shell} not installed, skipped");
                continue;
            }
            let home = TempDir::new(&format!("{shell}-login"));
            let source_rc = if shell == "bash" { ". ~/.bashrc\n" } else { "" };
            fs::write(
                home.0.join(profile),
                format!("export GRAPHENE_TEST_PROFILE=yes\n{source_rc}"),
            )
            .unwrap();
            fs::write(
                home.0.join(rc),
                format!("export GRAPHENE_TEST_RC=yes\nPS1='$ '\n{ready}"),
            )
            .unwrap();
            let mut session = Session::spawn_as(shell, &home.0, true);
            session.run(PROBE);
            let output = String::from_utf8_lossy(&session.output);
            assert!(output.contains("p:yes:yes::end"), "{shell}: {output:?}");
        }
    }

    #[test]
    fn a_session_ends_with_output_left_unread() {
        if find("bash").is_none() {
            eprintln!("bash not installed, skipped");
            return;
        }
        let home = TempDir::new("bash-unread");
        fs::write(home.0.join(".bashrc"), format!("PS1='$ '\n{BASH_READY}")).unwrap();
        let mut session = Session::spawn("bash", &home.0);
        session.write("yes\r");
        std::thread::sleep(Duration::from_millis(200));
        drop(session);
    }

    #[test]
    fn bash_signals_and_user_files() {
        if find("bash").is_none() {
            eprintln!("bash not installed, skipped");
            return;
        }
        let home = TempDir::new("bash");
        fs::write(
                home.0.join(".bashrc"),
                format!(
                    "export GRAPHENE_TEST_RC=yes\nPS1='$ '\nPROMPT_COMMAND='PS1=\"pc\\$ \"'\n{BASH_READY}"
                ),
            )
            .unwrap();
        // POSIX mode is off once the integration ran.
        check("bash", &home.0, BASH_PROBE, "rc:yes:::0:0:end");
    }

    /// A command line left out of the history (leading space with `ignorespace`,
    /// history off) starts with an empty command line, not an older entry.
    /// Started with `--posix`, bash would read and write `~/.sh_history`.
    #[test]
    fn bash_keeps_its_history_file() {
        if find("bash").is_none() {
            eprintln!("bash not installed, skipped");
            return;
        }
        let home = TempDir::new("bash-history");
        fs::write(home.0.join(".bashrc"), BASH_READY).unwrap();
        fs::write(home.0.join(".bash_history"), "echo from-the-history\n").unwrap();
        let mut session = Session::spawn("bash", &home.0);
        session.run("history; echo \"file:${HISTFILE##*/}\"");
        let output = String::from_utf8_lossy(&session.output);
        assert!(output.contains("echo from-the-history\r\n"), "{output:?}");
        assert!(output.contains("file:.bash_history"), "{output:?}");
    }

    #[test]
    fn bash_command_line_outside_the_history() {
        if find("bash").is_none() {
            eprintln!("bash not installed, skipped");
            return;
        }
        if !bash_rich_input_available() {
            eprintln!("Bash PS0 is required to test the ignored-history command text, skipped");
            return;
        }
        let home = TempDir::new("bash-history");
        fs::write(
            home.0.join(".bashrc"),
            format!("HISTCONTROL=ignorespace\nPS1='$ '\n{BASH_READY}"),
        )
        .unwrap();
        let mut session = Session::spawn("bash", &home.0);
        session.run("true");
        session.run(" false");
        session.run("set +o history");
        session.run("true");
        assert_eq!(
            session.signals,
            [
                start("true"),
                end(0),
                start(""),
                end(1),
                start("set +o history"),
                end(0),
                start(""),
                end(0),
            ]
        );
    }

    #[test]
    fn bash_duration_with_a_comma_decimal_separator() {
        if find("bash").is_none() || !times_commands("bash") {
            eprintln!("Bash 5 with PS0 not available, skipped");
            return;
        }
        let locales = Command::new("locale").arg("-a").output();
        let Some(locale) = locales.ok().and_then(|output| {
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .find(|line| line.starts_with("fr_FR.") || line.starts_with("de_DE."))
                .map(str::to_owned)
        }) else {
            eprintln!("no locale with a decimal comma, skipped");
            return;
        };
        let home = TempDir::new("bash-comma");
        fs::write(
            home.0.join(".bashrc"),
            format!("export LC_ALL={locale}\nPS1='$ '\n{BASH_READY}"),
        )
        .unwrap();
        let mut session = Session::spawn("bash", &home.0);
        session.run("echo \"at:${EPOCHREALTIME//[0-9]/}:end\"");
        assert!(String::from_utf8_lossy(&session.output).contains("at:,:end"));
        check_durations(&mut session, "bash");
    }

    #[test]
    fn fish_signals_and_user_files() {
        if find("fish").is_none() {
            eprintln!("fish not installed, skipped");
            return;
        }
        let home = TempDir::new("fish");
        let dir = home.0.join(".config").join("fish");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
                dir.join("config.fish"),
                format!(
                    "set -gx GRAPHENE_TEST_RC yes\nfunction fish_prompt; echo -n '> '; end\n{FISH_READY}"
                ),
            )
            .unwrap();
        check("fish", &home.0, FISH_PROBE, "rc:yes:0::0:end");
    }

    /// One editor input: typed text or a private sequence.
    enum Input {
        Text(&'static str),
        Seq(Sequence),
        Repeat(Sequence, usize),
        /// In a shell with autosuggestions, waits until the suggestion ("zz") shows:
        /// fish computes it in the background.
        Suggestion,
    }

    use crate::input::input_editor::{ENTER_DIRECTORY, RESTORE_LINE, STASH_LINE, Sequence};
    use Input::{Repeat, Seq, Suggestion, Text};
    use Sequence::*;

    const PRINT: &str = "printf '<%s>\\n' ";

    /// Command lines run first: the history entries the autosuggestions offer for
    /// the editor cases.
    const HISTORY: [&str; 1] = ["printf '<%s>\\n' abcdzz"];

    /// Editor cases: the inputs of one command line and what it prints. Each one
    /// only prints `expected` when every move landed where it should.
    fn editor_cases() -> Vec<(Vec<Input>, &'static str)> {
        vec![
            // Char moves clamped at both ends. At the end of the buffer the
            // autosuggestion ("zz") shows: no forward move accepts it.
            (
                vec![
                    Text(PRINT),
                    Text("ac"),
                    Seq(CharLeft),
                    Text("b"),
                    Repeat(CharRight, 3),
                    Text("d"),
                    Suggestion,
                    Seq(CharRight),
                    Seq(WordRight),
                    Seq(DeleteWordRight),
                    Seq(LineEnd),
                    Seq(BufferEnd),
                    Repeat(CharLeft, 40),
                    Text("true;"),
                ],
                "<abcd>",
            ),
            // Word moves and deletions, buffer start, line end on a single line.
            (
                vec![
                    Text(PRINT),
                    Text("one two"),
                    Seq(WordLeft),
                    Text("X"),
                    Seq(DeleteWordRight),
                    Seq(DeleteWordLeft),
                    Text("Y"),
                    Seq(BufferStart),
                    Text("true;"),
                    Seq(LineEnd),
                    Text("Q"),
                ],
                "<one>\r\n<YQ>",
            ),
            // Word right: the start of the next word, the buffer end after the
            // last one.
            (
                vec![
                    Text(PRINT),
                    Text("ab cd"),
                    Repeat(WordLeft, 2),
                    Seq(WordRight),
                    Text("X"),
                    Seq(WordRight),
                    Text("Y"),
                ],
                "<ab>\r\n<XcdY>",
            ),
            // Word end: inside a word it stops at its end, between words at the
            // end of the next one.
            (
                vec![
                    Text(PRINT),
                    Text("ab cd"),
                    Repeat(WordLeft, 2),
                    Seq(WordEnd),
                    Text("X"),
                    Seq(WordEnd),
                    Text("Y"),
                ],
                "<abX>\r\n<cdY>",
            ),
            // Newline, vertical moves (clamped column, nothing past the first and
            // last lines, no history), line start, buffer end.
            (
                vec![
                    Text(PRINT),
                    Text("'abcde'"),
                    Repeat(CharLeft, 3),
                    Seq(InsertNewline),
                    Repeat(LineUp, 2),
                    Text("true;"),
                    Seq(LineDown),
                    Text("X"),
                    Seq(LineDown),
                    Seq(LineStart),
                    Text("Y"),
                    Seq(BufferEnd),
                    Text("Z"),
                ],
                "<abc\r\nYdeXZ>",
            ),
        ]
    }

    /// Runs the history entries then every editor case in `shell`, with the
    /// configuration already written in `home`. `suggests`: the shell shows
    /// autosuggestions.
    fn check_editor(shell: &str, home: &Path, suggests: bool) {
        check_editor_in(Session::spawn(shell, home), shell, suggests);
    }

    /// Runs the [`editor_cases`] in `session`.
    fn check_editor_in(mut session: Session, shell: &str, suggests: bool) {
        for command in HISTORY {
            session.run(command);
        }
        for (inputs, expected) in editor_cases() {
            let from = session.output.len();
            let mut line = String::new();
            for input in &inputs {
                match input {
                    Text(text) => line.push_str(text),
                    Seq(sequence) => line.push_str(std::str::from_utf8(sequence.bytes()).unwrap()),
                    Repeat(sequence, n) => {
                        for _ in 0..*n {
                            line.push_str(std::str::from_utf8(sequence.bytes()).unwrap());
                        }
                    }
                    Suggestion if suggests => {
                        let mark = session.output.len();
                        session.write(&std::mem::take(&mut line));
                        session.read_until("the autosuggestion", |s| {
                            count(&s.output[mark..], b"zz") > 0
                        });
                    }
                    Suggestion => {}
                }
            }
            session.run(&line);
            let output = String::from_utf8_lossy(&session.output[from..]);
            assert!(
                output.contains(expected),
                "{shell}: expected {expected:?} in {output:?}"
            );
        }
    }

    const ZSH_AUTOSUGGESTIONS: &str =
        "/usr/share/zsh/plugins/zsh-autosuggestions/zsh-autosuggestions.zsh";

    #[test]
    fn zsh_editor_sequences() {
        if find("zsh").is_none() {
            eprintln!("zsh not installed, skipped");
            return;
        }
        for (name, keymap) in [("emacs", "bindkey -e"), ("vi", "bindkey -v")] {
            let home = TempDir::new(&format!("zsh-editor-{name}"));
            fs::write(
                home.0.join(".zshrc"),
                format!("{keymap}\nPS1='%# '\n{ZSH_READY}"),
            )
            .unwrap();
            check_editor("zsh", &home.0, false);
        }
    }

    /// zsh-autosuggestions wraps the widgets: the moves at the end of the buffer
    /// still do not accept its suggestion.
    #[test]
    fn zsh_editor_sequences_with_autosuggestions() {
        if find("zsh").is_none() || !Path::new(ZSH_AUTOSUGGESTIONS).is_file() {
            eprintln!("zsh or zsh-autosuggestions not installed, skipped");
            return;
        }
        let home = TempDir::new("zsh-editor-autosuggestions");
        fs::write(
            home.0.join(".zshrc"),
            format!("PS1='%# '\nsource {ZSH_AUTOSUGGESTIONS}\n{ZSH_READY}"),
        )
        .unwrap();
        check_editor("zsh", &home.0, true);
    }

    #[test]
    fn bash_editor_sequences() {
        if !bash_rich_input_available() {
            eprintln!("Bash PS0 is required for Readline editor callbacks, skipped");
            return;
        }
        for (name, mode) in [("emacs", "set -o emacs"), ("vi", "set -o vi")] {
            let home = TempDir::new(&format!("bash-editor-{name}"));
            fs::write(
                home.0.join(".bashrc"),
                format!("{mode}\nPS1='$ '\n{BASH_READY}"),
            )
            .unwrap();
            check_editor("bash", &home.0, false);
        }
    }

    /// fish shows its own autosuggestions; `fish_vi_key_bindings` erases the
    /// bindings, which come back before the prompt.
    #[test]
    fn fish_editor_sequences() {
        if find("fish").is_none() {
            eprintln!("fish not installed, skipped");
            return;
        }
        for (name, bindings) in [("emacs", ""), ("vi", "fish_vi_key_bindings\n")] {
            let home = TempDir::new(&format!("fish-editor-{name}"));
            let dir = home.0.join(".config").join("fish");
            fs::create_dir_all(&dir).unwrap();
            fs::write(
                dir.join("config.fish"),
                format!("{bindings}function fish_prompt; echo -n '> '; end\n{FISH_READY}"),
            )
            .unwrap();
            check_editor("fish", &home.0, true);
        }
    }

    /// fish 4 turns the kitty keyboard protocol on at its prompt when the terminal
    /// answers `CSI ? u`, and decodes its input in that mode: the raw bindings of
    /// the private sequences must still match.
    #[test]
    fn fish_editor_sequences_with_kitty_keyboard() {
        if find("fish").is_none() {
            eprintln!("fish not installed, skipped");
            return;
        }
        for (name, bindings) in [("emacs", ""), ("vi", "fish_vi_key_bindings\n")] {
            let home = TempDir::new(&format!("fish-editor-kitty-{name}"));
            let dir = home.0.join(".config").join("fish");
            fs::create_dir_all(&dir).unwrap();
            fs::write(
                dir.join("config.fish"),
                format!("{bindings}function fish_prompt; echo -n '> '; end\n{FISH_READY}"),
            )
            .unwrap();
            let mut session = Session::spawn_kitty("fish", &home.0);
            session.read_until("the kitty keyboard flags", |s| {
                s.term.as_ref().is_some_and(|term| {
                    term.term
                        .mode()
                        .intersects(TermMode::KITTY_KEYBOARD_PROTOCOL)
                })
            });
            check_editor_in(session, "fish", true);
        }
    }

    /// Waits for the line editor of the last prompt to read.
    fn wait_editor(session: &mut Session) {
        const BRACKETED_PASTE_ON: &[u8] = b"\x1b[?2004h";
        session.read_until("the line editor", |s| {
            let last = s
                .output
                .windows(READY.len())
                .rposition(|w| w == READY)
                .map_or(0, |at| at + READY.len());
            count(&s.output[last..], BRACKETED_PASTE_ON) > 0
        });
    }

    fn stashed(session: &Session) -> usize {
        session
            .signals
            .iter()
            .filter(|signal| **signal == Signal::Stashed)
            .count()
    }

    /// Runs `command` as the **Execute** button does: the line put aside first, the
    /// command once the shell says so, then the line asked back if the shell wants.
    fn execute(session: &mut Session, command: &str) {
        let before = stashed(session);
        session.write(std::str::from_utf8(STASH_LINE).unwrap());
        session.read_until("the line put aside", |s| stashed(s) > before);
        let (ends, prompts) = (session.ends(), session.prompts());
        session.write(&format!("\x1b[200~{command}\x1b[201~\r"));
        session.read_until(command, |s| s.ends() > ends && s.prompts() > prompts);
        wait_editor(session);
        if session.restore {
            session.write(std::str::from_utf8(RESTORE_LINE).unwrap());
        }
    }

    /// Types `text` once the line editor reads.
    fn type_text(session: &mut Session, text: &str) {
        wait_editor(session);
        session.write(text);
    }

    fn started(session: &Session) -> Vec<&str> {
        session
            .signals
            .iter()
            .filter_map(|signal| match signal {
                Signal::Start { command } => Some(command.as_str()),
                _ => None,
            })
            .collect()
    }

    /// The command of the button runs alone, then what was typed comes back with its
    /// cursor: on an empty line, a line with the cursor inside, several lines, and in
    /// vi command mode.
    fn check_execute(mut session: Session, shell: &str, vi: bool) {
        let left = std::str::from_utf8(CharLeft.bytes()).unwrap();
        let newline = std::str::from_utf8(InsertNewline.bytes()).unwrap();
        // What is typed, the output of the line once `Z` is typed at its cursor.
        let cases = [
            ("", None),
            ("printf '<%s>\\n' abcd", Some((2, "<abZcd>"))),
            (
                &format!("printf '<%s>\\n' 'one{newline}two'"),
                Some((5, "<oneZ\r\ntwo>")),
            ),
        ];
        let answer = if shell == "fish" {
            "echo ran-(math 40+2)"
        } else {
            "echo ran-$((40+2))"
        };
        for command_mode in [false, true] {
            if command_mode && !vi {
                continue;
            }
            for (typed, after) in &cases {
                let from = session.output.len();
                type_text(&mut session, typed);
                if let Some((back, _)) = after {
                    session.write(&left.repeat(*back));
                }
                if command_mode {
                    std::thread::sleep(Duration::from_millis(100));
                    session.write("\x1b");
                    // Well past the escape delay the configuration sets.
                    std::thread::sleep(Duration::from_millis(200));
                }
                let commands = started(&session).len();
                execute(&mut session, answer);
                assert_eq!(started(&session)[commands..], [answer], "{shell} {typed:?}");
                let output = String::from_utf8_lossy(&session.output[from..]).into_owned();
                assert!(output.contains("ran-42"), "{shell}: {output:?}");
                if let Some((_, expected)) = after {
                    // The cursor of vi command mode stands on a character.
                    if command_mode {
                        std::thread::sleep(Duration::from_millis(200));
                    }
                    let from = session.output.len();
                    let commands = started(&session).len();
                    session.run("Z");
                    let output = String::from_utf8_lossy(&session.output[from..]).into_owned();
                    if command_mode {
                        assert!(
                            started(&session)[commands].contains('Z'),
                            "{shell} {typed:?}: {output:?}"
                        );
                    } else {
                        assert!(
                            output.contains(expected),
                            "{shell} {typed:?}: expected {expected:?} in {output:?}"
                        );
                    }
                }
            }
        }
        // A command of several lines runs whole.
        let from = session.output.len();
        type_text(&mut session, "");
        execute(&mut session, "echo first\necho second");
        let output = String::from_utf8_lossy(&session.output[from..]).into_owned();
        assert!(output.contains("first\r\n"), "{shell}: {output:?}");
        assert!(output.contains("second\r\n"), "{shell}: {output:?}");
    }

    /// A continuation line cannot be emptied: the shell does not answer.
    fn check_execute_refused(mut session: Session, shell: &str) {
        type_text(&mut session, "echo \"open\r");
        std::thread::sleep(Duration::from_millis(200));
        let from = session.output.len();
        session.write(std::str::from_utf8(STASH_LINE).unwrap());
        // Not the `BEL` ending an OSC: the one the shell rings.
        session.read_until("the bell", |s| count(&s.output[from..], b"\x07") > 0);
        assert_eq!(stashed(&session), 0, "{shell}");
        let prompts = session.prompts();
        session.write("\x03");
        session.read_until("the prompt after Ctrl+C", |s| s.prompts() > prompts);
        type_text(&mut session, "");
        execute(&mut session, "echo after");
        assert_eq!(started(&session), ["echo after"], "{shell}");
    }

    #[test]
    fn zsh_runs_a_command_and_keeps_the_typed_line() {
        if find("zsh").is_none() {
            eprintln!("zsh not installed, skipped");
            return;
        }
        for (name, keymap, vi) in [("emacs", "bindkey -e", false), ("vi", "bindkey -v", true)] {
            let home = TempDir::new(&format!("zsh-execute-{name}"));
            fs::write(
                home.0.join(".zshrc"),
                // A short escape delay: a lone Escape is read at once.
                format!("{keymap}\nKEYTIMEOUT=2\nPS1='%# '\n{ZSH_READY}"),
            )
            .unwrap();
            check_execute(Session::spawn("zsh", &home.0), "zsh", vi);
            check_execute_refused(Session::spawn("zsh", &home.0), "zsh");
        }
    }

    #[test]
    fn bash_runs_a_command_and_keeps_the_typed_line() {
        if !bash_rich_input_available() {
            eprintln!("Bash PS0 is required for Readline editor callbacks, skipped");
            return;
        }
        for (name, mode, vi) in [("emacs", "set -o emacs", false), ("vi", "set -o vi", true)] {
            let home = TempDir::new(&format!("bash-execute-{name}"));
            fs::write(
                home.0.join(".bashrc"),
                // A short escape delay: a lone Escape is read at once.
                format!(
                    "{mode}\nbind 'set enable-bracketed-paste on'\n\
                     bind 'set keyseq-timeout 20'\nPS1='$ '\n{BASH_READY}"
                ),
            )
            .unwrap();
            check_execute(Session::spawn("bash", &home.0), "bash", vi);
            check_execute_refused(Session::spawn("bash", &home.0), "bash");
        }
    }

    /// Without bracketed paste nothing would tell when readline reads again: the
    /// line cannot be put back, so bash does not offer to run a command.
    #[test]
    fn bash_without_bracketed_paste_does_not_offer_to_run() {
        if !bash_rich_input_available() {
            eprintln!("Bash PS0 is required for Readline editor callbacks, skipped");
            return;
        }
        for (setting, offered) in [("on", true), ("off", false)] {
            let home = TempDir::new(&format!("bash-execute-paste-{setting}"));
            fs::write(
                home.0.join(".bashrc"),
                format!("bind 'set enable-bracketed-paste {setting}'\nPS1='$ '\n{BASH_READY}"),
            )
            .unwrap();
            assert_eq!(Session::spawn("bash", &home.0).runs, offered, "{setting}");
        }
    }

    /// Pastes a text holding a `^C` between two lines, then abandons the line: had the
    /// control character reached the shell, the second line would have run.
    fn check_paste_runs_nothing(mut session: Session) {
        wait_editor(&mut session);
        let from = session.output.len();
        let paste = paste_bytes(
            "echo hi\x03\ntouch pasted-marker\n",
            TermMode::BRACKETED_PASTE,
        );
        session.write(std::str::from_utf8(&paste.bytes).unwrap());
        // Both lines wait at the prompt: nothing interrupted the first one.
        session.read_until("the pasted text", |s| {
            let echo = &s.output[from..];
            count(echo, b"echo hi") > 0 && count(echo, b"pasted-marker") > 0
        });
        let prompts = session.prompts();
        session.write("\x03");
        session.read_until("the prompt after Ctrl+C", |s| s.prompts() > prompts);
        session.run("true");
        assert_eq!(started(&session), ["true"]);
    }

    #[test]
    fn zsh_paste_with_control_characters_runs_nothing() {
        if find("zsh").is_none() {
            eprintln!("zsh not installed, skipped");
            return;
        }
        let home = TempDir::new("zsh-paste-controls");
        fs::write(home.0.join(".zshrc"), format!("PS1='%# '\n{ZSH_READY}")).unwrap();
        check_paste_runs_nothing(Session::spawn("zsh", &home.0));
    }

    #[test]
    fn bash_paste_with_control_characters_runs_nothing() {
        if !bash_rich_input_available() {
            eprintln!("Bash PS0 is required for Readline editor callbacks, skipped");
            return;
        }
        let home = TempDir::new("bash-paste-controls");
        fs::write(
            home.0.join(".bashrc"),
            format!("bind 'set enable-bracketed-paste on'\nPS1='$ '\n{BASH_READY}"),
        )
        .unwrap();
        check_paste_runs_nothing(Session::spawn("bash", &home.0));
    }

    #[test]
    fn fish_runs_a_command_and_keeps_the_typed_line() {
        if find("fish").is_none() {
            eprintln!("fish not installed, skipped");
            return;
        }
        for (name, bindings, vi) in [("emacs", "", false), ("vi", "fish_vi_key_bindings\n", true)] {
            let home = TempDir::new(&format!("fish-execute-{name}"));
            let dir = home.0.join(".config").join("fish");
            fs::create_dir_all(&dir).unwrap();
            fs::write(
                dir.join("config.fish"),
                // A short escape delay: a lone Escape is read at once.
                format!(
                    "{bindings}set -g fish_escape_delay_ms 20\n\
                     function fish_prompt; echo -n '> '; end\n{FISH_READY}"
                ),
            )
            .unwrap();
            check_execute(Session::spawn("fish", &home.0), "fish", vi);
        }
    }

    /// A directory name a shell would mangle if it read it as code.
    const ORIGINAL: &str = "orig dir 'q' $HOME;é";

    fn entered(session: &Session) -> Vec<bool> {
        session
            .signals
            .iter()
            .filter_map(|signal| match signal {
                Signal::Entered { ok } => Some(*ok),
                _ => None,
            })
            .collect()
    }

    /// Asks the shell to go to `directory` as running a block there does: the line put
    /// aside, then the path and the request. Returns the answer.
    fn enter(session: &mut Session, directory: &str) -> bool {
        let before = stashed(session);
        session.write(std::str::from_utf8(STASH_LINE).unwrap());
        session.read_until("the line put aside", |s| stashed(s) > before);
        let answers = entered(session).len();
        session.write(&format!(
            "\x1b[200~{directory}\x1b[201~{}",
            std::str::from_utf8(ENTER_DIRECTORY).unwrap()
        ));
        session.read_until("the answer", |s| entered(s).len() > answers);
        entered(session)[answers]
    }

    /// Runs `command` once [`enter`] succeeded.
    fn run_entered(session: &mut Session, command: &str) {
        let (ends, prompts) = (session.ends(), session.prompts());
        session.write(&format!("\x1b[200~{command}\x1b[201~\r"));
        session.read_until(command, |s| s.ends() > ends && s.prompts() > prompts);
        wait_editor(session);
        if session.restore {
            session.write(std::str::from_utf8(RESTORE_LINE).unwrap());
        }
    }

    /// The output of `command`, typed at the prompt.
    fn output_of(session: &mut Session, command: &str) -> String {
        wait_editor(session);
        let from = session.output.len();
        session.run(command);
        String::from_utf8_lossy(&session.output[from..]).into_owned()
    }

    /// A command runs in another directory: nothing shows but the command, its status
    /// and what is typed are kept, and the shell comes back, `OLDPWD` included.
    fn check_directory(shell: &str, home: &Path) {
        // Shells report physical directories, and the temporary one of macOS is behind a
        // symbolic link.
        let home = &fs::canonicalize(home).unwrap();
        let original = home.join(ORIGINAL);
        let other = home.join("other");
        fs::create_dir_all(&original).unwrap();
        fs::create_dir_all(&other).unwrap();
        let original = original.to_str().unwrap();
        let other = other.to_str().unwrap();
        let fish = shell == "fish";
        let status = if fish { "$status" } else { "$?" };
        let old = if fish { "" } else { "$OLDPWD" };
        // `x` keeps the marker apart from the echo of the typed command.
        let state = format!("echo \"st=\"{status}\"|$PWD|{old}|\"end");

        let mut session = Session::spawn(shell, home);
        assert!(session.rundir, "{shell}");
        type_text(&mut session, "");
        session.run("cd other");
        let expected_old = if fish {
            String::new()
        } else {
            home.to_str().unwrap().to_owned()
        };

        // The block is the one of the original directory, the next prompt is not.
        type_text(&mut session, "");
        assert!(enter(&mut session, original), "{shell}");
        let cwds = session.cwds.len();
        run_entered(&mut session, "false");
        assert_eq!(
            session.start_dirs.last().unwrap().as_deref(),
            Some(original),
            "{shell}"
        );
        assert_eq!(session.cwds[cwds..].last().unwrap(), other, "{shell}");
        assert!(
            session.signals.contains(&Signal::End { status: Some(1) }),
            "{shell}"
        );
        let output = output_of(&mut session, &state);
        let expected = format!("st=1|{other}|{expected_old}|end");
        assert!(output.contains(&expected), "{shell}: {output:?}");

        // What is typed comes back; a `cd` of the command does not stick.
        type_text(&mut session, "echo kept-");
        assert!(enter(&mut session, original), "{shell}");
        run_entered(&mut session, "cd /");
        let output = output_of(&mut session, "line");
        assert!(output.contains("kept-line\r\n"), "{shell}: {output:?}");
        let output = output_of(&mut session, &state);
        let expected = format!("|{other}|{expected_old}|end");
        assert!(output.contains(&expected), "{shell}: {output:?}");

        // A missing directory: nothing runs, the line comes back when asked.
        let started_before = started(&session).len();
        type_text(&mut session, "echo again-");
        let missing = home.join("missing");
        assert!(!enter(&mut session, missing.to_str().unwrap()), "{shell}");
        session.write(std::str::from_utf8(RESTORE_LINE).unwrap());
        assert_eq!(started(&session).len(), started_before, "{shell}");
        let output = output_of(&mut session, "line");
        assert!(output.contains("again-line\r\n"), "{shell}: {output:?}");
        let output = output_of(&mut session, &state);
        assert!(output.contains(&expected), "{shell}: {output:?}");

        // No command after all: the next prompt is back where it was.
        type_text(&mut session, "");
        assert!(enter(&mut session, original), "{shell}");
        wait_editor(&mut session);
        session.empty_line();
        let output = output_of(&mut session, &state);
        assert!(output.contains(&expected), "{shell}: {output:?}");

        // No `cd` in the history.
        let history = match shell {
            "zsh" => "fc -l 1",
            "bash" => "history",
            _ => "history | command cat",
        };
        let output = output_of(&mut session, history);
        assert!(output.contains("cd other"), "{shell}: {output:?}");
        assert!(!output.contains("orig dir"), "{shell}: {output:?}");
        assert!(!output.contains("missing"), "{shell}: {output:?}");
    }

    #[test]
    fn zsh_runs_a_command_in_another_directory() {
        if find("zsh").is_none() {
            eprintln!("zsh not installed, skipped");
            return;
        }
        for (name, keymap) in [("emacs", "bindkey -e"), ("vi", "bindkey -v")] {
            let home = TempDir::new(&format!("zsh-directory-{name}"));
            fs::write(
                home.0.join(".zshrc"),
                format!(
                    "{keymap}\nsetopt auto_pushd\nHISTFILE=$HOME/.history\nHISTSIZE=100\n\
                     chpwd() {{ print -r -- hook:${{PWD:t}} }}\nPS1='%~ %# '\n{ZSH_READY}"
                ),
            )
            .unwrap();
            check_directory("zsh", &home.0);
        }
    }

    /// `cd -q`: the directory hooks of the user do not run.
    #[test]
    fn zsh_redraws_its_prompt_in_the_other_directory_without_hooks() {
        if find("zsh").is_none() {
            eprintln!("zsh not installed, skipped");
            return;
        }
        let home = TempDir::new("zsh-directory-prompt");
        fs::create_dir_all(home.0.join("block-dir")).unwrap();
        fs::write(
            home.0.join(".zshrc"),
            format!("chpwd() {{ print -r -- chpwd-ran }}\nPS1='[%~] '\n{ZSH_READY}"),
        )
        .unwrap();
        let mut session = Session::spawn("zsh", &home.0);
        wait_editor(&mut session);
        let from = session.output.len();
        assert!(enter(
            &mut session,
            home.0.join("block-dir").to_str().unwrap()
        ));
        session.read_until("the redrawn prompt", |s| {
            count(&s.output[from..], b"[~/block-dir]") > 0
        });
        run_entered(&mut session, "true");
        let output = String::from_utf8_lossy(&session.output[from..]).into_owned();
        assert!(!output.contains("chpwd-ran"), "{output:?}");
    }

    #[test]
    fn bash_runs_a_command_in_another_directory() {
        if !bash_rich_input_available() {
            eprintln!("Bash PS0 is required for Readline editor callbacks, skipped");
            return;
        }
        for (name, mode) in [("emacs", "set -o emacs"), ("vi", "set -o vi")] {
            let home = TempDir::new(&format!("bash-directory-{name}"));
            fs::write(
                home.0.join(".bashrc"),
                format!(
                    "{mode}\nshopt -s cdspell\nbind 'set enable-bracketed-paste on'\n\
                     HISTFILE=$HOME/.history\nPS1='\\w$ '\n{BASH_READY}"
                ),
            )
            .unwrap();
            check_directory("bash", &home.0);
        }
    }

    /// Readline does not expand the prompt again after a `bind -x`: until the command
    /// line is entered, bash shows the directory left, as the documentation says.
    #[test]
    fn bash_keeps_its_prompt_in_the_other_directory() {
        if !bash_rich_input_available() {
            eprintln!("Bash PS0 is required for Readline editor callbacks, skipped");
            return;
        }
        let home = TempDir::new("bash-directory-prompt");
        fs::create_dir_all(home.0.join("block-dir")).unwrap();
        fs::write(
            home.0.join(".bashrc"),
            format!("bind 'set enable-bracketed-paste on'\nPS1='[\\w] '\n{BASH_READY}"),
        )
        .unwrap();
        let mut session = Session::spawn("bash", &home.0);
        wait_editor(&mut session);
        let from = session.output.len();
        assert!(enter(
            &mut session,
            home.0.join("block-dir").to_str().unwrap()
        ));
        run_entered(&mut session, "true");
        let output = String::from_utf8_lossy(&session.output[from..]).into_owned();
        let shown = output.split("]6973;").next().unwrap_or_default();
        println!("bash prompt after the directory change: {output:?}");
        assert!(!shown.contains("[~/block-dir]"), "{output:?}");
    }

    #[test]
    fn fish_runs_a_command_in_another_directory() {
        if find("fish").is_none() {
            eprintln!("fish not installed, skipped");
            return;
        }
        for (name, bindings) in [("emacs", ""), ("vi", "fish_vi_key_bindings\n")] {
            let home = TempDir::new(&format!("fish-directory-{name}"));
            let dir = home.0.join(".config").join("fish");
            fs::create_dir_all(&dir).unwrap();
            fs::write(
                dir.join("config.fish"),
                format!(
                    "{bindings}function fish_prompt; echo -n (prompt_pwd)'> '; end\n{FISH_READY}"
                ),
            )
            .unwrap();
            check_directory("fish", &home.0);
        }
    }
}
