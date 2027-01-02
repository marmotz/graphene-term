//! Graphene Term: the application, built as a library so the benchmarks can reach its
//! internals. The `graphene` binary only calls [`run`].
// Clippy has no option to exempt the tests from this lint.
#![cfg_attr(test, allow(clippy::let_underscore_must_use))]

mod app;
mod assistant;
#[cfg(test)]
mod build_version;
mod config;
mod easter_eggs;
mod help;
mod i18n;
mod input;
mod mux;
mod perf;
mod platform;
mod quick_terminal;
mod renderer;
mod search;
mod settings;
mod snippets;
mod state;
mod terminal;
mod theme;
mod timeline;
mod update;
mod workspace;

pub use app::{GridSize, LaunchOptions, NewWindow, Program};
pub use mux::client::RestartOutcome;
pub use mux::control::ControlLaunch;
pub use mux::control::cli::Invocation as CtlInvocation;
pub use mux::control::client::Failure as CtlFailure;

/// Version of this build, computed by `build.rs`.
pub const VERSION: &str = env!("GRAPHENE_VERSION");

/// Opens the window and runs the event loop until its last pane exits.
///
/// The first pane runs `program` instead of the shell when given, and stays open once it
/// ends when `program.hold` (`-E`); the window is sized to show `grid` when it sets a
/// dimension. `no_restore` keeps the window out of the saved session (`--no-restore`).
/// `restore_session` is a saved window handed over by the launch that restored the
/// session (`--restore-session`). `attach` is a detached window of the multiplexing
/// server handed over by the launch that took back the most recent one (`--attach`):
/// nothing opens when it is gone or already taken back. `layout` (`--layout`) is the
/// layout the window opens, instead of what `window.startup` says. `control` is what the
/// `graphene ctl` that started this window asked (`--control-token`): a new window,
/// outside the saved session. `new_window` (`--new-window`) is a window asked from
/// another one: it takes back and reopens nothing, but is saved.
pub fn run(options: LaunchOptions) -> anyhow::Result<()> {
    app::run(options)
}

/// Runs the resident quick terminal process (`graphene --quick`), hidden at startup
/// when `hidden`, and returns its exit code: `4` when the quick terminal is disabled,
/// `3` under Wayland, where it cannot run.
/// Exits at once, with `0`, when another quick terminal process runs, after asking it
/// to toggle its window, or to show it with `show`, unless `hidden`.
///
/// `restore_session` and `attach` are the window it reopens, as for [`run`].
pub fn run_quick(
    hidden: bool,
    show: bool,
    restore_session: Option<std::path::PathBuf>,
    attach: Option<u64>,
) -> anyhow::Result<i32> {
    app::run_quick(hidden, show, restore_session, attach)
}

/// The message to print for the exit code `code` of [`run_quick`], if any.
pub fn quick_exit_message(code: i32) -> Option<String> {
    (code == quick_terminal::control::DISABLED_EXIT_CODE)
        .then(|| quick_terminal::control::ToggleError::Disabled.to_string())
}

/// Runs the settings process (`graphene --settings`, internal): the settings in a window
/// of their own, showing what `request`, a line of JSON, asks. When one runs already,
/// hands it the request and returns at once.
pub fn run_settings(request: Option<&str>) -> anyhow::Result<()> {
    let request = match request {
        Some(line) => settings::OpenRequest::parse(line)
            .ok_or_else(|| anyhow::anyhow!("unreadable settings request"))?,
        None => settings::OpenRequest::default(),
    };
    settings::run_window(request)
}

/// `graphene --quick-toggle`: shows or hides the quick terminal, starting it when it
/// does not run. The error is the message to print. A disabled quick terminal fails
/// before the socket is touched or a process started.
pub fn quick_toggle() -> Result<(), String> {
    let (config, _) = config::load();
    toggle_gate(&config.quick_terminal)?;
    let dir = config::runtime_dir().map_err(|error| format!("no runtime folder: {error}"))?;
    quick_terminal::control::toggle(&dir).map_err(|error| error.to_string())
}

/// `graphene --quick-quit`: asks the running quick terminal to quit, even when it is
/// disabled in the configuration; succeeds when there is none. The error is the message
/// to print.
pub fn quick_quit() -> Result<(), String> {
    let dir = config::runtime_dir().map_err(|error| format!("no runtime folder: {error}"))?;
    quick_terminal::control::quit(&dir)
        .map_err(|error| format!("cannot quit the quick terminal: {error}"))
}

/// `graphene --restart`: asks the multiplexing server to hand over to the installed
/// binary, every window following it. It starts nothing: [`RestartOutcome::NoServer`]
/// tells the caller that none runs, so that it launches Graphene as usual. The error is
/// the message to print.
pub fn restart() -> Result<RestartOutcome, String> {
    let dir = config::runtime_dir().map_err(|error| format!("no runtime folder: {error}"))?;
    let launcher = mux::client::Launcher::current()
        .map_err(|error| format!("cannot find the installed binary: {error}"))?;
    mux::client::restart_server(&dir, &launcher)
}

/// Reads the arguments that follow `graphene ctl`. The error is the message to print.
pub fn parse_ctl(args: &[String]) -> Result<CtlInvocation, String> {
    mux::control::cli::parse(args, &mux::control::cli::Env::current())
}

/// `graphene ctl`: has the multiplexing server do what `invocation` says, and returns
/// the text to print. Starts the server and a window only for an action that opens one.
/// The events of `watch` are printed as they come instead.
pub fn ctl(invocation: CtlInvocation) -> Result<String, CtlFailure> {
    let (mut action, target, json, stdin) = match invocation {
        CtlInvocation::Help(text) => return Ok(text),
        CtlInvocation::Run {
            action,
            target,
            json,
            stdin,
        } => (action, target, json, stdin),
    };
    if stdin && let mux::control::Action::SendText { text } = &mut action {
        *text = mux::control::client::read_text(std::io::stdin().lock())?;
    }
    let dir = config::runtime_dir()
        .map_err(|error| CtlFailure::NoServer(format!("no runtime folder: {error}")))?;
    if let mux::control::Action::Watch { events } = action {
        use std::os::fd::AsFd;
        mux::control::client::watch(
            &dir,
            mux::client::Launcher::current,
            events,
            std::io::stdout().as_fd(),
            |event| platform::cli_output::write_more(&mux::control::cli::event_line(event, json)),
        )?;
        return Ok(String::new());
    }
    let reply =
        mux::control::client::request(&dir, mux::client::Launcher::current, action, target)?;
    Ok(mux::control::cli::output(reply, json))
}

/// Whether `--quick-toggle` may go on for `quick`: the error message when the quick
/// terminal is disabled.
fn toggle_gate(quick: &config::QuickTerminalConfig) -> Result<(), String> {
    if quick.enabled {
        Ok(())
    } else {
        Err(quick_terminal::control::ToggleError::Disabled.to_string())
    }
}

/// Runs the multiplexing server (`graphene --mux`, internal): no GPU and no window, only
/// the PTYs of the panes, served on the socket of the runtime folder. Returns when it
/// has nothing left to keep, or at once when another server runs. With `resume`
/// (`--resume <fd>`), it takes over the state a server of an older version handed over
/// in the same process before running this binary.
pub fn run_mux(resume: Option<i32>) -> anyhow::Result<()> {
    let dir = config::runtime_dir()?;
    match resume {
        Some(fd) => mux::server::resume(&dir, fd)?,
        None => mux::server::run(&dir)?,
    }
    Ok(())
}

/// The multiplexing protocol, for the integration tests of the server. Not a stable API.
#[doc(hidden)]
pub mod mux_protocol {
    pub use crate::mux::control::events::{Change, Event, EventKind};
    pub use crate::mux::control::{
        Action, BlockStatus, BlockText, ControlError, Created, CreatedTab, Filter, Focused, Kind,
        PaneInfo, PaneLaunch, Reply, Request, Share, SplitSide, TabInfo, Target, TextRange,
        WindowInfo,
    };
    pub use crate::mux::protocol::{
        AttachedPane, AttachedWindow, CONTROL_HANDOFF_FORMAT, ClientMessage, Hello,
        KEEP_HANDOFF_FORMAT, PtySize, ServerMessage, ServerPaneId, Spawn, SpawnedPane, WindowId,
        read_frame, write_frame,
    };
    pub use crate::mux::server::HANDOFF_FORMAT;
}

/// The window side of the multiplexing, for its integration tests. Not a stable API.
#[doc(hidden)]
pub mod mux_client {
    pub use crate::mux::client::testing::{RemoteShell, SIZE};
    pub use crate::mux::client::{Launcher, RestartOutcome};
}

/// The command-line output, for the binary. Not a stable API.
#[doc(hidden)]
pub mod cli_output {
    pub use crate::platform::cli_output::{eprintln, print, println, write};
}

/// Lists and optionally removes unknown entries from the user's configuration file.
pub fn prune_config(yes: bool) -> anyhow::Result<()> {
    config::edit::prune_config(yes)
}

/// A theme written by [`import_theme`].
pub struct ImportedTheme {
    pub name: String,
    pub file: std::path::PathBuf,
    /// What the source file holds that was left out.
    pub warnings: Vec<String>,
}

/// `graphene --import-theme`: saves the colors of the theme file `source` of another
/// terminal as a user theme, named `name` or after the file, without activating it. A
/// user theme of this name is only overwritten with `replace`. The error is the message
/// to print.
pub fn import_theme(
    source: &std::path::Path,
    name: Option<&str>,
    replace: bool,
) -> Result<ImportedTheme, String> {
    let dir = config::config_dir().ok_or_else(|| {
        "no configuration folder: neither XDG_CONFIG_HOME nor HOME is set".to_owned()
    })?;
    let theme = theme::import::install(&dir, source, name, replace)?;
    Ok(ImportedTheme {
        name: theme.name,
        file: theme.file,
        warnings: theme.warnings.iter().map(ToString::to_string).collect(),
    })
}

/// Starts the startup clock used by the `graphene::perf` logs. Call it first in `main`.
pub fn start_perf_clock() {
    perf::start();
}

/// Internals exercised by `benches/render.rs`. Not a stable API.
#[doc(hidden)]
pub mod bench {
    pub use crate::renderer::frame::Frame;
    pub use crate::renderer::frame::redact::{FrameText, Redactor};
    pub use crate::renderer::frame_cache::FrameCache;
    pub use crate::renderer::graphics::ImageStore;
    pub use crate::renderer::scene;
    pub use crate::renderer::{
        FontOptions, GlyphKey, Glyphs, GridFont, GridSize, Headless, pack_argb32,
    };
    pub use crate::search::{Query, Searcher};
    pub use crate::terminal::layout::{CellSize, GridLayout, Rect};
    pub use crate::terminal::pty::{Keyboard, OutputReader, process};
    pub use crate::theme::palette::Palette;
    pub use crate::timeline::Timeline;
    pub use crate::timeline::block_selection::BlockSelection;
    pub use crate::timeline::signals::Scanner;
    pub use crate::timeline::triggers::all_presets;
    pub use crate::timeline::view::{rows as view_rows, scroll_block};
}

/// Entry points of the fuzz targets of `fuzz/`. Not a stable API.
#[cfg(any(fuzzing, test))]
#[doc(hidden)]
pub mod fuzzing;

#[cfg(test)]
mod tests;
