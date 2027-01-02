//! A shell running in a PTY, with its terminal state. The PTY lives in the
//! multiplexing server ([`Host::Remote`]), so the programs outlive the window; or, when
//! the server cannot be reached, in this process ([`Host::Local`]).

pub mod appearance;
pub mod context;
pub mod copy_mode;
pub mod hints;
pub mod layout;
pub mod links;
pub mod pane;
pub mod path_lookup;
pub mod paths;
pub mod process;
pub mod progress;
pub mod pty;
pub mod tmux;
pub mod watch;

use std::borrow::Cow;
use std::collections::HashMap;
use std::ffi::CStr;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::term::{Config, Term};
use alacritty_terminal::tty;
use uuid::Uuid;
use winit::event_loop::EventLoopProxy;

use crate::config::profiles::Profile;
use crate::input::keyboard_protocol::ModifyOtherKeys;
use crate::mux::client::{self, Connection, DirCache, Launcher, PaneOutput, ReplayGate};
use crate::mux::control::PANE_ID_VAR;
use crate::mux::layout::{BookmarkLayout, Layout, PaneLayout};
use crate::mux::protocol::{DetachedWindow, ServerPaneId, WindowId};
use crate::renderer::graphics::ImageStore;
use crate::state::session::{WindowKind, nearest_existing_dir};
use crate::terminal::pty::{Msg, OutputReader, PtyLoop};
use crate::terminal::tmux::{Gateway, GatewayHandle, TmuxEvent};
use crate::timeline::Timeline;
use crate::timeline::marks::MarkedDir;
use crate::timeline::shell_integration;

/// Identifies a pane, and so the terminal running in it, for the whole session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PaneId(pub u64);

/// Events sent from the PTY, update check and configuration watcher threads to the UI
/// thread.
#[derive(Debug)]
pub enum UserEvent {
    /// The settings process sent something, or left.
    SettingsLink(crate::settings::LinkIncoming),
    /// An event from the terminal of a pane.
    Terminal(PaneId, Event),
    /// The tmux control mode of a pane, the one `tmux -CC` runs in.
    Tmux(PaneId, TmuxEvent),
    /// Release to show in the update banner, `None` to hide it.
    Update(Option<crate::update::Release>),
    /// The file of the executable was replaced: its version when it is newer than this
    /// process, else `None`.
    Installed(Option<semver::Version>),
    /// The file watch of a pane tells something, with the id of the watch.
    Watch(PaneId, u64, watch::files::Signal),
    /// `config.toml` or a theme file changed on disk.
    ConfigChanged,
    /// What the request of the assistant of a pane tells.
    Assistant(
        PaneId,
        crate::assistant::RequestId,
        crate::assistant::provider::Event,
    ),
    /// What the keychain or the test request of the assistant settings replies.
    AssistantSettings(crate::settings::Reply),
    /// Where the content of an assistant provider goes: its name and the generation of
    /// the configuration asked.
    AssistantLocality(
        crate::assistant::chat::Choice,
        u64,
        crate::assistant::provider::Locality,
    ),
    /// What the thread of the block history tells.
    History(crate::state::history::writer::Event),
    /// The global hotkey of the quick terminal failed after its registration, see
    /// [`crate::platform::hotkey::Hotkey::failed`].
    HotkeyFailed(u64, crate::platform::hotkey::HotkeyError),
    /// The shell of a new pane did not start, for this reason.
    ShellNotStarted(String),
    /// The system light/dark appearance, at startup and on each change.
    Appearance(crate::theme::appearance::Appearance),
    /// Files dropped on a Wayland surface, identified by its pointer.
    #[cfg_attr(
        not(target_os = "linux"),
        allow(dead_code, reason = "sent by the Wayland drag and drop thread")
    )]
    FilesDropped {
        surface: usize,
        paths: Vec<std::path::PathBuf>,
    },
    /// The comparison of the tab with this id is computed.
    Compared(u64, u64, crate::timeline::compare::Comparison),
    /// The user clicked the desktop notification of a pane.
    #[cfg_attr(
        not(any(target_os = "linux", target_os = "macos")),
        allow(dead_code, reason = "sent by the OS notification backends")
    )]
    NotificationClicked(PaneId),
    /// Another window offers the tab it moves to this one.
    Offered(crate::mux::protocol::DetachedWindow),
    /// The Quit entry of the application menu of macOS was chosen.
    #[cfg_attr(
        not(target_os = "macos"),
        allow(dead_code, reason = "sent by the application menu of macOS")
    )]
    QuitRequested,
    /// Whether `graphene ctl watch` wants the events of the window.
    Watching(crate::mux::client::Watching),
    /// The answer of the save dialog of an export window: `None` when dismissed.
    ExportPath {
        window: u64,
        path: Option<std::path::PathBuf>,
    },
    /// An action of the remote control, asked by the multiplexing server.
    Control(crate::mux::client::ControlCommand),
    /// A command of the quick terminal socket.
    Quick(crate::quick_terminal::QuickCommand),
    /// The answer of the `path-lookup` thread for the path under the pointer.
    PathFound {
        key: Box<path_lookup::PathKey>,
        found: Option<path_lookup::FoundPath>,
    },
    /// The files among the words the hint mode asked about.
    PathsFound {
        key: path_lookup::BatchKey,
        found: Vec<(crate::timeline::view::RowSource, path_lookup::FoundPath)>,
    },
    /// How to open the file clicked in a pane.
    OpenFile {
        pane: PaneId,
        plan: crate::platform::editor::Plan,
    },
    /// The format the `structured` thread found in the output of a block.
    Structured(
        PaneId,
        crate::timeline::BlockId,
        crate::timeline::structured::Detection,
    ),
    /// The same for the output of the running command.
    StructuredLive(
        PaneId,
        crate::timeline::BlockId,
        crate::timeline::structured::Detection,
    ),
    /// A large copy from a structured view, made by the `structured` thread.
    StructuredCopy(String),
    /// The output of a block filtered by the `filter` thread.
    Filtered(
        PaneId,
        crate::timeline::BlockId,
        crate::timeline::filter::worker::Answer,
    ),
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
    /// Holds the events back while the output of the pane is replayed.
    replay: ReplayGate,
    /// The pane is one of tmux, which answers the queries of its programs.
    of_tmux: bool,
}

impl EventProxy {
    pub fn new(proxy: EventLoopProxy<UserEvent>, pane: PaneId) -> Self {
        Self {
            proxy,
            pane,
            wakeup: WakeupGate::default(),
            replay: ReplayGate::default(),
            of_tmux: false,
        }
    }

    /// The proxy of a pane of tmux.
    pub fn of_tmux(proxy: EventLoopProxy<UserEvent>, pane: PaneId) -> Self {
        Self {
            of_tmux: true,
            ..Self::new(proxy, pane)
        }
    }

    /// The gateway of the pane, for its reader thread, sharing `handle` with the UI thread.
    fn gateway(&self, handle: &GatewayHandle) -> Gateway {
        let proxy = self.clone();
        Gateway::new(handle.clone(), move |event| proxy.send_tmux(event))
    }

    /// Tells the window that the shell of a new pane did not start.
    pub fn shell_not_started(&self, error: &anyhow::Error) {
        #[expect(
            clippy::let_underscore_must_use,
            reason = "the event loop may already be closed during shutdown"
        )]
        let _ = self
            .proxy
            .send_event(UserEvent::ShellNotStarted(format!("{error:#}")));
    }

    fn send_tmux(&self, event: TmuxEvent) {
        #[expect(
            clippy::let_underscore_must_use,
            reason = "the event loop may already be closed during shutdown"
        )]
        let _ = self.proxy.send_event(UserEvent::Tmux(self.pane, event));
    }
}

/// Whether `event` asks to write an answer to the program.
fn answers_the_program(event: &Event) -> bool {
    matches!(
        event,
        Event::PtyWrite(_)
            | Event::ColorRequest(..)
            | Event::TextAreaSizeRequest(_)
            | Event::ClipboardLoad(..)
    )
}

impl EventListener for EventProxy {
    fn send_event(&self, event: Event) {
        if self.of_tmux && answers_the_program(&event) {
            return;
        }
        let Some(event) = self.replay.filter(event) else {
            return;
        };
        if matches!(event, Event::Wakeup) && !self.wakeup.open() {
            return;
        }
        #[expect(
            clippy::let_underscore_must_use,
            reason = "the event loop may already be closed during shutdown"
        )]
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

/// What a pane counts as running: the `foreground` program, else the `editor` the pane
/// was started on, which is its own process and so is not seen as a foreground one.
fn running_program(foreground: Option<String>, editor: Option<&str>) -> Option<String> {
    foreground.or_else(|| editor.map(str::to_owned))
}

/// Where the panes of a window run their programs, chosen once when the window opens.
#[derive(Clone)]
pub enum Host {
    /// In this process: the programs stop with the window. The fallback when the
    /// multiplexing server cannot be reached.
    Local,
    /// In the multiplexing server, over this connection.
    Remote(Arc<Connection<EventProxy>>),
}

impl Host {
    /// Connects to the multiplexing server of this user, starting it when none runs;
    /// [`Host::Local`] when it cannot be reached within [`client::CONNECT_WAIT`] or is of
    /// a newer version. `token` is the one given by the `graphene ctl` that started this
    /// window.
    pub fn connect(token: Option<Uuid>) -> Self {
        let host = match crate::config::runtime_dir() {
            Ok(dir) => match Launcher::current() {
                Ok(launcher) => Self::connect_to(&dir, &launcher, token),
                Err(error) => {
                    log::warn!("programs run in the window: no path to this binary: {error}");
                    Self::Local
                }
            },
            Err(error) => {
                log::warn!(
                    "programs run in the window: {}",
                    client::ConnectError::NoRuntimeDir(error)
                );
                Self::Local
            }
        };
        crate::perf::mark("multiplexing server connected");
        host
    }

    /// Connects to the server of the runtime folder `dir`, started by `launcher`.
    pub fn connect_to(dir: &Path, launcher: &Launcher, token: Option<Uuid>) -> Self {
        match Connection::open_window(dir, launcher, token) {
            Ok(connection) => Self::Remote(Arc::new(connection)),
            Err(error) => {
                log::warn!("programs run in the window: {error}");
                Self::Local
            }
        }
    }

    /// Connects to the multiplexing server as [`Host::connect`] does, and picks the
    /// detached window this window takes back: `wanted` when given (`--attach`), else
    /// the most recently detached one, `reopen` being called with the id of each other
    /// one, so that it opens in a window of its own. Without detached window, the window
    /// of the connection is created at once. `None` when `wanted` is no longer detached
    /// (gone, or taken back by another window): there is nothing to open.
    pub fn connect_attaching(
        wanted: Option<WindowId>,
        reopen: impl FnMut(WindowId),
    ) -> Option<(Self, Option<DetachedWindow>)> {
        let connection = match crate::config::runtime_dir() {
            Ok(dir) => match Launcher::current() {
                Ok(launcher) => {
                    // Before the server hands over, which restarts the quick terminal of
                    // the previous version: it takes its window back.
                    let quick_runs = crate::quick_terminal::control::listens(&dir);
                    let connection = match wanted {
                        Some(_) => Connection::reopen(&dir, &launcher),
                        None => Connection::open(&dir, &launcher),
                    };
                    connection.map(|connection| (connection, quick_runs))
                }
                Err(error) => {
                    log::warn!("programs run in the window: no path to this binary: {error}");
                    crate::perf::mark("multiplexing server connected");
                    return Some((Self::Local, None));
                }
            },
            Err(error) => Err(client::ConnectError::NoRuntimeDir(error)),
        };
        let host = match connection {
            Ok((connection, quick_runs)) => Self::attaching(connection, wanted, quick_runs, reopen),
            Err(error) => {
                log::warn!("programs run in the window: {error}");
                Some((Self::Local, None))
            }
        };
        crate::perf::mark("multiplexing server connected");
        host
    }

    /// The host of `connection`, with the detached window it takes back (see
    /// [`Host::connect_attaching`]).
    fn attaching(
        connection: Connection<EventProxy>,
        wanted: Option<WindowId>,
        quick_runs: bool,
        mut reopen: impl FnMut(WindowId),
    ) -> Option<(Self, Option<DetachedWindow>)> {
        let listed = connection
            .list_detached()
            .inspect_err(|error| log::warn!("cannot list the detached windows: {error}"));
        // Without the list, `wanted` may still be there: a fresh window opens.
        let known = listed.is_ok();
        let (taken, others) = pick_detached(listed.unwrap_or_default(), wanted, quick_runs);
        if known && taken.is_none() && wanted.is_some() {
            return None;
        }
        for window in others {
            reopen(window.id);
        }
        if taken.is_none()
            && let Err(error) = connection.create_window(None)
        {
            log::warn!("programs run in the window: {error}");
            return Some((Self::Local, None));
        }
        Some((Self::Remote(Arc::new(connection)), taken))
    }

    /// The connection to the server, `None` for [`Host::Local`].
    pub fn connection(&self) -> Option<&Arc<Connection<EventProxy>>> {
        match self {
            Self::Local => None,
            Self::Remote(connection) => Some(connection),
        }
    }

    /// Whether the server of `dir` is the one this window is connected to (see
    /// [`Connection::same_server`]). `false` for [`Host::Local`].
    pub fn same_server(&self, dir: &Path) -> bool {
        self.connection()
            .is_some_and(|connection| connection.same_server(dir))
    }

    /// Whether the programs of the window stop when it closes, which the window says in
    /// a banner.
    pub fn is_local(&self) -> bool {
        matches!(self, Self::Local)
    }

    /// The window closes for good: the server stops all its programs. Nothing to do
    /// locally, where they stop with the process.
    pub fn close_window(&self) {
        if let Self::Remote(connection) = self {
            connection.close_window();
        }
    }

    /// The window closes with its programs left running: the server keeps them for a
    /// later window to take back. Locally they stop with the process.
    pub fn detach(&self) {
        if let Self::Remote(connection) = self {
            connection.detach();
        }
    }

    /// The window closes for another process to take its place, its programs left
    /// running with its last `layout`; `false` when the server cannot be told. Locally,
    /// nothing is left.
    pub fn leave(&self, layout: String) -> bool {
        self.connection()
            .is_some_and(|connection| connection.leave(layout))
    }
}

/// The detached window to take back out of `detached` (most recent first), and the
/// others, each to reopen in a window of its own: `wanted` when given, with no other
/// (`--attach`, the launch that started it reopens the others); else the most recent.
/// Without `wanted`, the windows of the quick terminal are left out while it runs
/// (`quick_runs`): it takes its own back.
pub fn pick_detached(
    mut detached: Vec<DetachedWindow>,
    wanted: Option<WindowId>,
    quick_runs: bool,
) -> (Option<DetachedWindow>, Vec<DetachedWindow>) {
    if wanted.is_none() && quick_runs {
        detached.retain(|window| {
            Layout::from_blob(&window.layout)
                .is_none_or(|layout| layout.window.kind != WindowKind::Quick)
        });
    }
    match wanted {
        Some(wanted) => {
            let taken = detached
                .iter()
                .position(|window| window.id == wanted)
                .map(|index| detached.swap_remove(index));
            (taken, Vec::new())
        }
        None if detached.is_empty() => (None, Vec::new()),
        None => {
            let taken = detached.remove(0);
            (Some(taken), detached)
        }
    }
}

/// What the process of a new pane is started with.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpawnSpec {
    /// Starting directory; `None` for the one of the process that starts it.
    pub cwd: Option<PathBuf>,
    /// The program then its arguments; `None` for the user's shell.
    pub program: Option<Vec<String>>,
    /// Variables added to the environment.
    pub env: Vec<(String, String)>,
}

impl SpawnSpec {
    /// A new pane with `profile`: its command and variables, in its directory (or its
    /// nearest parent still there) when it has one, else in `cwd`.
    pub fn new(profile: Option<&Profile>, cwd: Option<PathBuf>, home: Option<PathBuf>) -> Self {
        let Some(profile) = profile else {
            return Self {
                cwd,
                ..Self::default()
            };
        };
        Self {
            cwd: profile
                .cwd
                .as_deref()
                .and_then(|dir| nearest_existing_dir(dir, home))
                .or(cwd),
            program: profile.command.clone(),
            env: profile.env.clone(),
        }
    }

    /// A pane reopened with `profile` in the directory `saved` with it: the saved one
    /// wins over the profile's.
    pub fn reopened(
        profile: Option<&Profile>,
        saved: Option<PathBuf>,
        home: Option<PathBuf>,
    ) -> Self {
        let saved = saved.and_then(|cwd| nearest_existing_dir(&cwd, home.clone()));
        let mut spec = Self::new(profile, None, home);
        spec.cwd = saved.or(spec.cwd);
        spec
    }
}

/// Where the PTY of a terminal lives.
enum Backend {
    /// A PTY of this process, read by a [`PtyLoop`] thread.
    Local {
        sender: pty::Sender,
        /// Process id of the shell.
        shell_pid: u32,
    },
    /// A pane of the multiplexing server.
    Remote {
        connection: Arc<Connection<EventProxy>>,
        pane: ServerPaneId,
        /// Name of the program started, for the title.
        shell_name: Option<String>,
        /// Current directory last read for the title.
        dir: Arc<DirCache>,
        /// The foreground program last read for the rules.
        foreground: Arc<crate::mux::client::ForegroundCache>,
        /// Wakes the pane when the title directory changes.
        proxy: EventProxy,
        /// Session token of the block signals, kept with the window layout so that the
        /// blocks are found again when the pane is taken back.
        token: String,
        /// The pane moved to another window: dropping the terminal leaves it running.
        released: bool,
    },
    /// A pane of tmux, shown through the control mode of another pane.
    Tmux {
        gateway: GatewayHandle,
        /// Its identifier for tmux.
        pane: u32,
        output: Arc<Mutex<tmux::pane::PaneOutput<EventProxy>>>,
        /// Lines of history a capture asks for.
        history: usize,
        /// tmux runs on this machine: its directories are those of this machine.
        here: bool,
        /// The current command and directory, as tmux last told them.
        command: Option<String>,
        dir: Option<PathBuf>,
    },
}

pub struct Terminal {
    /// The live terminal: its grid holds the current block.
    pub term: Arc<FairMutex<Term<EventProxy>>>,
    /// The command blocks. Lock order: `term` first, then `timeline`.
    pub timeline: Arc<Mutex<Timeline>>,
    /// The images shown by the grids. Lock order: `term`, `timeline`, then `images`.
    pub images: Arc<Mutex<ImageStore>>,
    /// The modifyOtherKeys level set by the program, kept up to date by its reader.
    modify_other_keys: ModifyOtherKeys,
    /// The tmux control mode of the pane, while `tmux -CC` runs in it.
    pub tmux: GatewayHandle,
    /// The directory the shell told with OSC 7 (see [`crate::timeline::marks`]).
    marked_dir: MarkedDir,
    backend: Backend,
    wakeup: WakeupGate,
    /// Whether the shell integration runs in it, its prompts then being signaled.
    integrated: bool,
    /// Name of the editor this pane was started on instead of a shell.
    editor: Option<String>,
}

impl Terminal {
    /// Spawns the user's shell in a new PTY of `host`, in the directory of `spec` when
    /// given (else the current directory of the process that starts it). Its program
    /// runs instead of the shell when given, with its variables added.
    #[expect(
        clippy::too_many_lines,
        reason = "sequential setup of a terminal and its threads"
    )]
    pub fn spawn(
        host: &Host,
        proxy: EventProxy,
        size: WindowSize,
        config: Config,
        spec: SpawnSpec,
    ) -> anyhow::Result<Self> {
        let SpawnSpec {
            cwd,
            program,
            env: extra_env,
        } = spec;
        let mut env = terminal_env();
        env.extend(extra_env);
        // The hooks put this token in their block signals: a signal printed by a program
        // carries another one.
        let token = session_token();
        let shell = program.is_none();
        let launch = launch(program, || shell_integration::prepare(&token))
            .inspect(|launch| env.extend(launch.env.iter().cloned()));

        let integrated = shell && launch.is_some();

        let dims = TermSize::new(size.num_cols as usize, size.num_lines as usize);
        let timeline = session_timeline(config.scrolling_history, &token);
        let wakeup = proxy.wakeup.clone();
        let term = Arc::new(FairMutex::new(Term::new(config, &dims, proxy.clone())));
        let images = Arc::new(Mutex::new(ImageStore::new()));

        let modify_other_keys;
        let tmux = GatewayHandle::default();
        let backend = match host {
            Host::Local => {
                let options = tty::Options {
                    shell: launch.map(|launch| tty::Shell::new(launch.program, launch.args)),
                    env: local_env(env),
                    working_directory: cwd,
                    ..Default::default()
                };
                let pty = tty::new(&options, size, 0)?;
                let shell_pid = pty.child().id();
                let gateway = proxy.gateway(&tmux);
                let pty_loop = PtyLoop::new(
                    term.clone(),
                    timeline.clone(),
                    token,
                    images.clone(),
                    size,
                    proxy,
                    pty,
                )?
                .with_tmux(gateway);
                let sender = pty_loop.sender();
                let input = sender.clone();
                tmux.connect(move |bytes| input.send(Msg::Input(bytes.into())));
                modify_other_keys = pty_loop.modify_other_keys();
                pty_loop.spawn();
                Backend::Local { sender, shell_pid }
            }
            Host::Remote(connection) => {
                let user = ShellUser::current();
                let launch = launch.unwrap_or_else(|| user.login_shell());
                let shell_name = shell_name(&launch, &user);
                modify_other_keys = ModifyOtherKeys::default();
                let output = PaneOutput {
                    term: term.clone(),
                    timeline: timeline.clone(),
                    reader: remote_reader(&token, &images, size)
                        .with_modify_other_keys(modify_other_keys.clone())
                        .with_tmux(proxy.gateway(&tmux)),
                    listener: proxy.clone(),
                    gate: proxy.replay.clone(),
                    size,
                    recorded: None,
                    folds: Vec::new(),
                    bookmarks: Vec::new(),
                    tmux_control: false,
                    links: Vec::new(),
                };
                let current_dir = std::env::current_dir()
                    .inspect_err(|error| log::debug!("cannot read the current folder: {error}"))
                    .ok();
                let pane = connection
                    .spawn(
                        launch.program,
                        launch.args,
                        remote_env(std::env::vars_os(), env, &user),
                        remote_cwd(cwd, current_dir),
                        size,
                        output,
                    )
                    .map_err(anyhow::Error::msg)?;
                connect_tmux(&tmux, connection, pane);
                Backend::Remote {
                    connection: connection.clone(),
                    pane,
                    shell_name,
                    dir: Arc::default(),
                    foreground: Arc::default(),
                    proxy,
                    token,
                    released: false,
                }
            }
        };

        let marked_dir = pane::lock(&timeline).marked_dir();
        Ok(Self {
            marked_dir,
            term,
            timeline,
            images,
            modify_other_keys,
            tmux,
            backend,
            wakeup,
            integrated,
            editor: None,
        })
    }

    /// The terminal of `pane`, a pane of a detached window about to be attached on
    /// `connection`: fresh, its journal is replayed into it (see
    /// [`Connection::attach`]). `saved` is what the window layout kept of it.
    pub fn attach(
        connection: &Arc<Connection<EventProxy>>,
        proxy: EventProxy,
        size: WindowSize,
        config: Config,
        saved: &PaneLayout,
    ) -> Self {
        let dims = TermSize::new(size.num_cols as usize, size.num_lines as usize);
        let timeline = attached_timeline(config.scrolling_history, saved);
        let wakeup = proxy.wakeup.clone();
        let term = Arc::new(FairMutex::new(Term::new(config, &dims, proxy.clone())));
        let images = Arc::new(Mutex::new(ImageStore::new()));
        // Set again by the replay, as the program left it.
        let modify_other_keys = ModifyOtherKeys::default();
        let tmux = GatewayHandle::default();
        connect_tmux(&tmux, connection, saved.pane);
        connection.adopt(
            saved.pane,
            PaneOutput {
                term: term.clone(),
                timeline: timeline.clone(),
                reader: remote_reader(&saved.token, &images, size)
                    .with_modify_other_keys(modify_other_keys.clone())
                    .with_tmux(proxy.gateway(&tmux)),
                listener: proxy.clone(),
                gate: proxy.replay.clone(),
                size,
                recorded: None,
                folds: saved.folded.clone(),
                bookmarks: saved.bookmarks.clone(),
                tmux_control: saved.tmux_control,
                links: saved.links.clone(),
            },
        );
        let marked_dir = pane::lock(&timeline).marked_dir();
        Self {
            marked_dir,
            term,
            timeline,
            images,
            modify_other_keys,
            tmux,
            backend: Backend::Remote {
                connection: connection.clone(),
                pane: saved.pane,
                shell_name: saved.shell_name.clone(),
                dir: Arc::default(),
                foreground: Arc::default(),
                proxy,
                token: saved.token.clone(),
                released: false,
            },
            wakeup,
            integrated: false,
            editor: saved.editor.clone(),
        }
    }

    /// The terminal of the tmux pane `pane`, controlled through `gateway`: it asks tmux for
    /// what the pane shows. `here` when tmux runs on this machine.
    pub fn of_tmux(
        gateway: &GatewayHandle,
        pane: u32,
        here: bool,
        proxy: EventProxy,
        size: WindowSize,
        config: Config,
    ) -> Self {
        let history = config.scrolling_history;
        let dims = TermSize::new(size.num_cols as usize, size.num_lines as usize);
        let token = session_token();
        let timeline = session_timeline(history, &token);
        let wakeup = proxy.wakeup.clone();
        let term = Arc::new(FairMutex::new(Term::new(config, &dims, proxy.clone())));
        let images = Arc::new(Mutex::new(ImageStore::new()));
        let events = proxy.clone();
        let output = tmux::pane::PaneOutput::new(
            term.clone(),
            timeline.clone(),
            images.clone(),
            token,
            size,
            proxy,
            move || events.send_tmux(TmuxEvent::Nested),
        );
        let modify_other_keys = output.modify_other_keys();
        let output = Arc::new(Mutex::new(output));
        gateway.register(pane, output.clone());
        // A window that crashed may have left the pane paused.
        gateway.send_all(&tmux::command::resume_requests(pane, history));
        Self {
            term,
            timeline,
            images,
            modify_other_keys,
            tmux: GatewayHandle::default(),
            marked_dir: MarkedDir::default(),
            backend: Backend::Tmux {
                gateway: gateway.clone(),
                pane,
                output,
                history,
                here,
                command: None,
                dir: None,
            },
            wakeup,
            integrated: false,
            editor: None,
        }
    }

    /// Shows again the output of its tmux pane, which was paused. It goes on first, then the
    /// pane is captured: what came before the capture is in it, and dropped here; the other
    /// way round, what comes between the two commands would be lost.
    pub fn resume_tmux(&self) {
        if let Backend::Tmux {
            gateway,
            pane,
            history,
            ..
        } = &self.backend
        {
            gateway.send_all(&tmux::command::resume_requests(*pane, *history));
        }
    }

    /// The tmux pane this terminal shows, `None` for another terminal.
    pub fn tmux_pane(&self) -> Option<u32> {
        match &self.backend {
            Backend::Tmux { pane, .. } => Some(*pane),
            _ => None,
        }
    }

    /// Whether tmux told the current command of the pane it shows.
    pub fn tmux_command_known(&self) -> bool {
        matches!(
            &self.backend,
            Backend::Tmux {
                command: Some(_),
                ..
            }
        )
    }

    /// tmux tells the current command of its pane.
    pub fn set_tmux_command(&mut self, value: &str) {
        if let Backend::Tmux { command, .. } = &mut self.backend {
            *command = (!value.is_empty()).then(|| value.to_owned());
        }
    }

    /// tmux tells the current directory of its pane.
    pub fn set_tmux_dir(&mut self, value: &str) {
        if let Backend::Tmux { dir, .. } = &mut self.backend {
            *dir = (!value.is_empty()).then(|| value.into());
        }
    }

    /// The pane of the multiplexing server this terminal shows, `None` when it runs in
    /// this process.
    pub fn server_pane(&self) -> Option<ServerPaneId> {
        match &self.backend {
            Backend::Local { .. } | Backend::Tmux { .. } => None,
            Backend::Remote { pane, .. } => Some(*pane),
        }
    }

    /// Lets go of a terminal whose pane moved to another window of the server: its
    /// output is no longer read and dropping it leaves its program running. Nothing
    /// changes for a terminal that does not run on the server.
    pub fn release(&mut self) {
        if let Backend::Remote {
            connection,
            pane,
            released,
            ..
        } = &mut self.backend
        {
            connection.release(*pane);
            *released = true;
        }
    }

    /// Gives the server the size of a pane it just gave to this window: it ignored the
    /// sizes sent before. Nothing to do for a terminal that does not run on the server.
    pub fn resend_size(&self, size: WindowSize) {
        if let Backend::Remote {
            connection, pane, ..
        } = &self.backend
        {
            connection.resize(*pane, size);
        }
    }

    /// The id of this terminal shown to the user, `None` when it runs in this process.
    pub fn uuid(&self) -> Option<uuid::Uuid> {
        match &self.backend {
            Backend::Local { .. } | Backend::Tmux { .. } => None,
            Backend::Remote {
                connection, pane, ..
            } => connection.pane_uuid(*pane),
        }
    }

    /// What the window layout keeps of this terminal to take it back once detached:
    /// `None` when it runs in this process.
    pub fn layout(&self) -> Option<PaneLayout> {
        match &self.backend {
            Backend::Local { .. } | Backend::Tmux { .. } => None,
            Backend::Remote {
                pane,
                shell_name,
                token,
                ..
            } => {
                Some(PaneLayout {
                    pane: *pane,
                    token: token.clone(),
                    shell_name: shell_name.clone(),
                    editor: self.editor.clone(),
                    tmux_control: self.tmux.active(),
                    // Of the session of the pane, not of its terminal.
                    tmux_font_offset: 0.0,
                    ..saved_state(&self.timeline)
                })
            }
        }
    }

    /// Tells the multiplexing server the output to keep for the bookmarks, when the UI
    /// thread changed them.
    pub fn sync_keep(&self) {
        if let Backend::Remote {
            connection, pane, ..
        } = &self.backend
        {
            connection.sync_keep(*pane, &self.timeline);
        }
    }

    /// To call when the UI thread handles a `Wakeup` of this terminal, before reading it.
    pub fn wakeup_handled(&self) {
        self.wakeup.handled();
    }

    /// The shell's current directory, read now; `None` when it cannot be read. The one
    /// told with OSC 7 wins.
    pub fn current_dir(&self) -> Option<PathBuf> {
        match &self.backend {
            Backend::Local { shell_pid, .. } => {
                marked_or(&self.marked_dir, || process::current_dir(*shell_pid))
            }
            Backend::Remote {
                connection, pane, ..
            } => marked_or(&self.marked_dir, || connection.current_dir(*pane)),
            Backend::Tmux { .. } => self.local_dir(),
        }
    }

    /// [`Self::title_dir`] when it is a directory of this machine.
    pub fn local_dir(&self) -> Option<PathBuf> {
        match &self.backend {
            Backend::Tmux { here: false, .. } => None,
            _ => self.title_dir(),
        }
    }

    /// The shell's current directory for the title, read often: without waiting for
    /// the server, which answers in the background and wakes the pane up (see
    /// [`Connection::cached_dir`]).
    pub fn title_dir(&self) -> Option<PathBuf> {
        match &self.backend {
            Backend::Local { shell_pid, .. } => {
                marked_or(&self.marked_dir, || process::current_dir(*shell_pid))
            }
            Backend::Remote {
                connection,
                pane,
                dir,
                proxy,
                ..
            } => marked_or(&self.marked_dir, || {
                connection.cached_dir(*pane, dir, proxy)
            }),
            Backend::Tmux { dir, .. } => dir.clone(),
        }
    }

    /// Name of the shell program, `None` when it cannot be read.
    pub fn shell_name(&self) -> Option<String> {
        match &self.backend {
            Backend::Local { shell_pid, .. } => process::program_name(*shell_pid),
            Backend::Remote { shell_name, .. } => shell_name.clone(),
            Backend::Tmux { command, .. } => command.clone(),
        }
    }

    /// Records that the program of this pane is the editor `name`, not a shell.
    pub fn runs_editor(&mut self, name: String) {
        self.editor = Some(name);
    }

    /// The program running in the foreground of this terminal, `None` when it is the
    /// shell itself or it cannot be read. A pane started on an editor gives its name.
    pub fn foreground_program(&self) -> Option<String> {
        let foreground = match &self.backend {
            Backend::Local { shell_pid, .. } => process::foreground_program(*shell_pid),
            Backend::Remote {
                connection, pane, ..
            } => connection.foreground(*pane).map(|program| program.name),
            Backend::Tmux { command, .. } => command
                .clone()
                .filter(|command| !tmux::pane::is_shell(command)),
        };
        running_program(foreground, self.editor.as_deref())
    }

    /// The modifyOtherKeys level (0, 1 or 2) set by the program, read without locking
    /// the terminal.
    pub fn modify_other_keys(&self) -> u8 {
        self.modify_other_keys.level()
    }

    /// Whether the shell can read a command line: at a prompt it signaled, or at any
    /// time when nothing signals them.
    pub fn takes_a_line(&self) -> bool {
        !self.integrated || pane::lock(&self.timeline).current().editing
    }

    /// Sends bytes to the shell. Dropped while tmux controls the pane: it would run them as
    /// commands, and an empty line would detach the session.
    pub fn write(&self, bytes: impl Into<Cow<'static, [u8]>>) {
        let bytes = bytes.into();
        if bytes.is_empty() {
            return;
        }
        if self.tmux.active() {
            log::debug!("input dropped: tmux controls the pane");
            return;
        }
        match &self.backend {
            Backend::Local { sender, .. } => sender.send(Msg::Input(bytes)),
            Backend::Remote {
                connection, pane, ..
            } => connection.input(*pane, bytes.into_owned()),
            Backend::Tmux { gateway, pane, .. } => {
                let commands: Vec<_> = tmux::command::send_keys(*pane, &bytes)
                    .into_iter()
                    .map(|command| (command, tmux::Request::Done))
                    .collect();
                gateway.send_all(&commands);
            }
        }
    }

    /// Resizes both the terminal grid and the PTY. tmux already resized the one of its
    /// panes.
    pub fn resize(&self, size: WindowSize) {
        if let Backend::Tmux { output, .. } = &self.backend {
            tmux::lock(output).resize(size);
            return;
        }
        let dims = TermSize::new(size.num_cols as usize, size.num_lines as usize);
        self.term.lock().resize(dims);
        match &self.backend {
            Backend::Local { sender, .. } => sender.send(Msg::Resize(size)),
            Backend::Remote {
                connection, pane, ..
            } => connection.resize(*pane, size),
            Backend::Tmux { .. } => {}
        }
    }
}

/// The user's account, for the shell a remote pane starts: what alacritty reads for a
/// local PTY, from the environment first, then the password database.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ShellUser {
    user: Option<String>,
    home: Option<String>,
    shell: String,
}

impl ShellUser {
    fn current() -> Self {
        let entry = passwd_entry();
        let from_env = |name: &str| std::env::var(name).ok();
        Self {
            user: from_env("USER").or_else(|| entry.as_ref().map(|entry| entry.0.clone())),
            home: from_env("HOME").or_else(|| entry.as_ref().map(|entry| entry.1.clone())),
            shell: from_env("SHELL")
                .or_else(|| entry.map(|entry| entry.2))
                .unwrap_or_else(|| "/bin/sh".to_owned()),
        }
    }

    /// The user's shell as a login shell, as alacritty starts it: as is on Linux,
    /// through `login` on macOS so that it is a session of its own there.
    fn login_shell(&self) -> Launch {
        if cfg!(target_os = "macos") {
            let name = self.shell.rsplit('/').next().unwrap_or(&self.shell);
            let hushlogin = self
                .home
                .as_ref()
                .is_some_and(|home| Path::new(home).join(".hushlogin").exists());
            let flags = if hushlogin { "-qflp" } else { "-flp" };
            Launch {
                program: "/usr/bin/login".to_owned(),
                args: vec![
                    flags.to_owned(),
                    self.user.clone().unwrap_or_default(),
                    "/bin/zsh".to_owned(),
                    "-fc".to_owned(),
                    format!("exec -a -{name} {}", self.shell),
                ],
                env: Vec::new(),
            }
        } else {
            Launch {
                program: self.shell.clone(),
                args: Vec::new(),
                env: Vec::new(),
            }
        }
    }
}

/// Name, home and shell of this user in the password database.
fn passwd_entry() -> Option<(String, String, String)> {
    let mut buf = vec![0; 4096];
    // SAFETY: `passwd` is plain data, valid when zeroed.
    let mut entry: libc::passwd = unsafe { std::mem::zeroed() };
    let mut result = std::ptr::null_mut();
    // SAFETY: every pointer is valid for its size; `getuid` cannot fail.
    let status = unsafe {
        libc::getpwuid_r(
            libc::getuid(),
            &mut entry,
            buf.as_mut_ptr(),
            buf.len(),
            &mut result,
        )
    };
    if status != 0 || result.is_null() {
        return None;
    }
    let field = |ptr: *const libc::c_char| {
        // SAFETY: on success, the fields point to NUL-terminated strings in `buf`.
        unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned()
    };
    Some((
        field(entry.pw_name),
        field(entry.pw_dir),
        field(entry.pw_shell),
    ))
}

/// Name of the program `launch` starts for the title: the shell itself rather than
/// `login` on macOS.
fn shell_name(launch: &Launch, user: &ShellUser) -> Option<String> {
    let program = if launch.program == "/usr/bin/login" {
        &user.shell
    } else {
        &launch.program
    };
    program
        .rsplit('/')
        .next()
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
}

/// What the layout of a window keeps of the timeline of a pane, the rest left to its
/// default. The timeline is locked once.
fn saved_state(timeline: &Mutex<Timeline>) -> PaneLayout {
    let timeline = timeline
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let bookmarks = timeline
        .saved_bookmarks()
        .into_iter()
        .map(|(opened, name)| BookmarkLayout { opened, name })
        .collect();
    PaneLayout {
        folded: timeline.folded_offsets(),
        bookmarks,
        links: timeline.saved_links(),
        private: timeline.saved_private(),
        restored: timeline.saved_restored().to_vec(),
        ..PaneLayout::default()
    }
}

/// The timeline of a pane taken back, given what the layout `saved` of it, before its
/// output is replayed: the replay must not record the private commands, and the output
/// read back from the history goes above the replayed blocks.
fn attached_timeline(scrollback: usize, saved: &PaneLayout) -> Arc<Mutex<Timeline>> {
    let timeline = session_timeline(scrollback, &saved.token);
    {
        let mut timeline = timeline
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        timeline.restore_private(saved.private.clone());
        timeline.reopen(&saved.restored);
    }
    timeline
}

/// The environment of a remote pane: this window's (`vars`), as a local PTY inherits
/// it, without the variables of a desktop launch, with `USER` and `HOME` as alacritty
/// sets them, and `extra` last. The server applies it over its own. Variables that are
/// not UTF-8 are left out.
fn remote_env(
    vars: impl Iterator<Item = (std::ffi::OsString, std::ffi::OsString)>,
    extra: HashMap<String, String>,
    user: &ShellUser,
) -> Vec<(String, String)> {
    let mut env: Vec<(String, String)> = vars
        .filter_map(|(key, value)| Some((key.into_string().ok()?, value.into_string().ok()?)))
        .filter(|(key, _)| !client::STARTUP_VARIABLES.contains(&key.as_str()))
        .filter(|(key, _)| !extra.contains_key(key))
        .collect();
    for (key, value) in [("USER", &user.user), ("HOME", &user.home)] {
        if let Some(value) = value
            && !env.iter().any(|(name, _)| name == key)
        {
            env.push((key.to_owned(), value.clone()));
        }
    }
    let mut extra: Vec<_> = extra.into_iter().collect();
    extra.sort();
    env.extend(extra);
    env
}

/// The variables that tell the programs of a pane which terminal they run in.
fn terminal_env() -> HashMap<String, String> {
    HashMap::from([
        ("TERM".to_owned(), "xterm-256color".to_owned()),
        ("COLORTERM".to_owned(), "truecolor".to_owned()),
        ("TERM_PROGRAM".to_owned(), "graphene".to_owned()),
        ("TERM_PROGRAM_VERSION".to_owned(), crate::VERSION.to_owned()),
    ])
}

/// The variables `env` of a pane run by this process, which the server does not know: its
/// id is emptied, not to be taken for the pane the window was started from.
fn local_env(mut env: HashMap<String, String>) -> HashMap<String, String> {
    env.insert(PANE_ID_VAR.to_owned(), String::new());
    env
}

/// The directory a remote pane starts in: `cwd` when given, else `current`, the
/// directory of this window as a local PTY inherits it. The server's own directory is
/// `/`, never where Graphene was launched.
fn remote_cwd(cwd: Option<PathBuf>, current: Option<PathBuf>) -> Option<PathBuf> {
    cwd.or(current)
}

/// The output reader of a remote pane: it rewrites in line the kitty images sent by
/// temporary file or shared memory, for the journal of the server.
fn remote_reader(token: &str, images: &Arc<Mutex<ImageStore>>, size: WindowSize) -> OutputReader {
    let mut reader = OutputReader::new(token, images.clone(), size);
    reader.set_inline_images(true);
    reader
}

/// Lets `tmux` write to `pane`. The connection holds the reader of the pane, which holds
/// `tmux`: a strong reference would keep the connection open for ever.
fn connect_tmux(
    tmux: &GatewayHandle,
    connection: &Arc<Connection<EventProxy>>,
    pane: ServerPaneId,
) {
    let connection = Arc::downgrade(connection);
    tmux.connect(move |bytes| {
        if let Some(connection) = connection.upgrade() {
            connection.input(pane, bytes);
        }
    });
}

/// The timeline of the pane of session `token`.
fn session_timeline(scrollback: usize, token: &str) -> Arc<Mutex<Timeline>> {
    let mut timeline = Timeline::new(scrollback);
    timeline.set_token(token);
    Arc::new(Mutex::new(timeline))
}

/// The directory of `marked` when it can be entered (not `/root` after `sudo -i`), else
/// the one `read` from the process.
fn marked_or(marked: &MarkedDir, read: impl FnOnce() -> Option<PathBuf>) -> Option<PathBuf> {
    marked
        .get()
        .filter(|directory| process::can_enter(directory))
        .or_else(read)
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
        match &self.backend {
            Backend::Local { sender, .. } => sender.send(Msg::Shutdown),
            // A crash never stops the programs: the server detaches the window when its
            // socket closes.
            Backend::Remote { .. } if std::thread::panicking() => {}
            // Moved to another window, where its program goes on.
            Backend::Remote { released: true, .. } => {}
            Backend::Remote {
                connection, pane, ..
            } => connection.close_pane(*pane),
            // The pane goes on in tmux.
            Backend::Tmux {
                gateway,
                pane,
                output,
                ..
            } => {
                let output: tmux::Sink = output.clone();
                gateway.unregister(*pane, &output);
            }
        }
    }
}

#[cfg(test)]
mod tests;
