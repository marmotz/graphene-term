//! A shell running in a PTY, with its terminal state.

use std::borrow::Cow;
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::term::{Config, Term};
use alacritty_terminal::tty;
use winit::event_loop::EventLoopProxy;

use crate::graphics::ImageStore;
use crate::keyboard_protocol::ModifyOtherKeys;
use crate::process;
use crate::pty::{self, Msg, PtyLoop};
use crate::shell_integration;
use crate::timeline::Timeline;

/// Identifies a pane, and so the terminal running in it, for the whole session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PaneId(pub u64);

/// Events sent from the PTY, update check and configuration watcher threads to the UI
/// thread.
#[derive(Debug)]
pub enum UserEvent {
    /// An event from the terminal of a pane.
    Terminal(PaneId, Event),
    /// Release to show in the update banner, `None` to hide it.
    Update(Option<crate::update::Release>),
    /// `config.toml` or a theme file changed on disk.
    ConfigChanged,
    /// The system light/dark appearance, at startup and on each change.
    Appearance(crate::appearance::Appearance),
    /// The user clicked the desktop notification of a pane.
    #[cfg_attr(
        not(any(target_os = "linux", target_os = "macos")),
        allow(dead_code, reason = "sent by the OS notification backends")
    )]
    NotificationClicked(PaneId),
    /// A command of the quick terminal socket.
    Quick(crate::quick_terminal::QuickCommand),
}

/// Lets at most one `Wakeup` of a pane wait in the event loop: the PTY thread sends one
/// per read, and a program writing without pause (`yes`, a full-screen animation) would
/// otherwise fill the queue faster than the UI thread empties it, so redraws never run.
#[derive(Clone, Default)]
struct WakeupGate {
    pending: Arc<AtomicBool>,
}

impl WakeupGate {
    /// Whether a `Wakeup` must be sent: `false` while one sent earlier is not handled.
    fn open(&self) -> bool {
        !self.pending.swap(true, Ordering::AcqRel)
    }

    /// Called by the UI thread when it handles a `Wakeup`, before it reads the terminal:
    /// output parsed from now on sends a new one.
    fn handled(&self) {
        self.pending.store(false, Ordering::Release);
    }
}

/// Forwards the terminal events of one pane to the winit event loop.
#[derive(Clone)]
pub struct EventProxy {
    proxy: EventLoopProxy<UserEvent>,
    pane: PaneId,
    wakeup: WakeupGate,
}

impl EventProxy {
    pub fn new(proxy: EventLoopProxy<UserEvent>, pane: PaneId) -> Self {
        Self {
            proxy,
            pane,
            wakeup: WakeupGate::default(),
        }
    }
}

impl EventListener for EventProxy {
    fn send_event(&self, event: Event) {
        if matches!(event, Event::Wakeup) && !self.wakeup.open() {
            return;
        }
        // The event loop may already be closed during shutdown.
        let _ = self.proxy.send_event(UserEvent::Terminal(self.pane, event));
    }
}

/// What a new PTY starts instead of the default shell.
#[derive(Debug, PartialEq, Eq)]
struct Launch {
    program: String,
    args: Vec<String>,
    /// Variables added to the environment.
    env: Vec<(String, String)>,
}

/// Chooses what a new PTY starts: `program` when given, as is (a command is not a
/// shell: no hooks, no blocks); else the shell with its integration from `integration`
/// for zsh, bash and fish; `None` to start the user's shell as usual.
fn launch(
    program: Option<Vec<String>>,
    integration: impl FnOnce() -> Option<shell_integration::Injection>,
) -> Option<Launch> {
    match program {
        Some(mut program) if !program.is_empty() => {
            let args = program.split_off(1);
            Some(Launch {
                program: program.remove(0),
                args,
                env: Vec::new(),
            })
        }
        _ => integration().map(|injection| Launch {
            program: injection.program,
            args: injection.args,
            env: injection.env,
        }),
    }
}

pub struct Terminal {
    /// The live terminal: its grid holds the current block.
    pub term: Arc<FairMutex<Term<EventProxy>>>,
    /// The command blocks. Lock order: `term` first, then `timeline`.
    pub timeline: Arc<Mutex<Timeline>>,
    /// The images shown by the grids. Lock order: `term`, `timeline`, then `images`.
    pub images: Arc<Mutex<ImageStore>>,
    /// The modifyOtherKeys level set by the program, kept up to date by the PTY thread.
    modify_other_keys: ModifyOtherKeys,
    sender: pty::Sender,
    /// Process id of the shell.
    shell_pid: u32,
    wakeup: WakeupGate,
}

impl Terminal {
    /// Spawns the user's shell in a new PTY, in `cwd` when given (else the current
    /// directory of this process). `program` (the program then its arguments) runs
    /// instead of the shell when given.
    pub fn spawn(
        proxy: EventProxy,
        size: WindowSize,
        config: Config,
        cwd: Option<PathBuf>,
        program: Option<Vec<String>>,
    ) -> anyhow::Result<Self> {
        let mut env = HashMap::from([
            ("TERM".to_owned(), "xterm-256color".to_owned()),
            ("COLORTERM".to_owned(), "truecolor".to_owned()),
            ("TERM_PROGRAM".to_owned(), "graphene".to_owned()),
        ]);
        // The hooks put this token in their block signals: a signal printed by a program
        // carries another one.
        let token = session_token();
        let shell = launch(program, || shell_integration::prepare(&token)).map(|launch| {
            env.extend(launch.env);
            tty::Shell::new(launch.program, launch.args)
        });
        let options = tty::Options {
            shell,
            env,
            working_directory: cwd,
            ..Default::default()
        };
        let pty = tty::new(&options, size, 0)?;
        let shell_pid = pty.child().id();

        let dims = TermSize::new(size.num_cols as usize, size.num_lines as usize);
        let timeline = Arc::new(Mutex::new(Timeline::new(config.scrolling_history)));
        let wakeup = proxy.wakeup.clone();
        let term = Arc::new(FairMutex::new(Term::new(config, &dims, proxy.clone())));

        let images = Arc::new(Mutex::new(ImageStore::new()));
        let pty_loop = PtyLoop::new(
            term.clone(),
            timeline.clone(),
            token,
            images.clone(),
            size,
            proxy,
            pty,
        )?;
        let sender = pty_loop.sender();
        let modify_other_keys = pty_loop.modify_other_keys();
        pty_loop.spawn();

        Ok(Self {
            term,
            timeline,
            images,
            modify_other_keys,
            sender,
            shell_pid,
            wakeup,
        })
    }

    /// To call when the UI thread handles a `Wakeup` of this terminal, before reading it.
    pub fn wakeup_handled(&self) {
        self.wakeup.handled();
    }

    /// The shell's current directory, `None` when it cannot be read.
    pub fn current_dir(&self) -> Option<PathBuf> {
        process::current_dir(self.shell_pid)
    }

    /// Name of the shell program, `None` when it cannot be read.
    pub fn shell_name(&self) -> Option<String> {
        process::program_name(self.shell_pid)
    }

    /// The program running in the foreground of this terminal, `None` when it is the
    /// shell itself or it cannot be read.
    pub fn foreground_program(&self) -> Option<String> {
        process::foreground_program(self.shell_pid)
    }

    /// The modifyOtherKeys level (0, 1 or 2) set by the program, read without locking
    /// the terminal.
    #[allow(dead_code, reason = "read by the key encoder, wired by issue #194")]
    pub fn modify_other_keys(&self) -> u8 {
        self.modify_other_keys.level()
    }

    /// Sends bytes to the shell.
    pub fn write(&self, bytes: impl Into<Cow<'static, [u8]>>) {
        let bytes = bytes.into();
        if !bytes.is_empty() {
            self.sender.send(Msg::Input(bytes));
        }
    }

    /// Resizes both the terminal grid and the PTY.
    pub fn resize(&self, size: WindowSize) {
        let dims = TermSize::new(size.num_cols as usize, size.num_lines as usize);
        self.term.lock().resize(dims);
        self.sender.send(Msg::Resize(size));
    }
}

/// A new session token: 32 random hex characters, so a signal printed by a program (a
/// file shown by `cat`, a remote shell) is not taken for one of this session's hooks.
fn session_token() -> String {
    let mut bytes = [0u8; 16];
    if let Err(error) = File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut bytes)) {
        // Unlikely on Linux; the clock and the process id still make it unguessable
        // enough for its purpose, which is avoiding accidental matches.
        log::warn!("no random source for the block token: {error}");
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let seed = nanos ^ (u128::from(std::process::id()) << 64);
        bytes = seed.to_le_bytes();
    }
    hex(&bytes)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

impl Drop for Terminal {
    fn drop(&mut self) {
        self.sender.send(Msg::Shutdown);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_tokens_are_32_hex_characters_and_differ() {
        let (a, b) = (session_token(), session_token());
        for token in [&a, &b] {
            assert_eq!(token.len(), 32);
            assert!(token.bytes().all(|c| c.is_ascii_hexdigit()));
        }
        assert_ne!(a, b);
    }

    #[test]
    fn hex_is_lowercase_and_padded() {
        assert_eq!(hex(&[0x00, 0x0f, 0xab]), "000fab");
    }

    fn injection() -> Option<shell_integration::Injection> {
        Some(shell_integration::Injection {
            program: "/bin/zsh".to_owned(),
            args: vec!["-l".to_owned()],
            env: vec![("ZDOTDIR".to_owned(), "/tmp/hooks".to_owned())],
        })
    }

    #[test]
    fn a_program_runs_as_is_without_the_shell_integration() {
        let program = Some(vec!["cat".to_owned(), "file.txt".to_owned()]);
        let launch = launch(program, || panic!("the integration must not be prepared"));
        assert_eq!(
            launch,
            Some(Launch {
                program: "cat".to_owned(),
                args: vec!["file.txt".to_owned()],
                env: Vec::new(),
            })
        );
    }

    #[test]
    fn without_a_program_the_shell_starts_with_its_integration() {
        assert_eq!(
            launch(None, injection),
            Some(Launch {
                program: "/bin/zsh".to_owned(),
                args: vec!["-l".to_owned()],
                env: vec![("ZDOTDIR".to_owned(), "/tmp/hooks".to_owned())],
            })
        );
    }

    #[test]
    fn without_a_program_nor_integration_the_default_shell_starts() {
        assert_eq!(launch(None, || None), None);
    }

    #[test]
    fn a_pending_wakeup_holds_back_the_next_ones_until_handled() {
        let gate = WakeupGate::default();
        let sender = gate.clone();
        assert!(sender.open());
        assert!(!sender.open());
        assert!(!sender.open());
        gate.handled();
        assert!(sender.open());
        assert!(!sender.open());
    }
}
