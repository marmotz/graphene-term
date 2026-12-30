//! The connection of `graphene ctl` to the multiplexing server: one request, one
//! answer, and the window it opens in between when the server asks for one; or the events
//! that follow the answer ([`watch`]).

use std::ffi::OsString;
use std::fmt;
use std::io::{self, Read};
use std::net::Shutdown;
use std::os::fd::{AsRawFd, BorrowedFd};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use super::events::{Event, EventKind};
use super::{
    Action, ControlError, ControlLaunch, Kind, Reply, Request, Target, WindowStart, named,
};
use crate::config;
use crate::mux::client::{ConnectError, Launcher, open_running, receive, send, unexpected};
use crate::mux::protocol::{CONTROL_HANDOFF_FORMAT, ClientMessage, ServerMessage};
use crate::quick_terminal::control as quick_terminal;

/// How long the answer may take: longer than the server waits for the windows to describe
/// themselves, for a detached pane to be replayed, then for the window that took it back
/// meanwhile to do the action.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(18);
/// How long a new window may take: longer than the server waits for it.
const OPEN_TIMEOUT: Duration = Duration::from_secs(12);
/// How long the server has to tell what became of a window whose process ended: it may
/// still read its last messages.
const EXIT_GRACE: Duration = if cfg!(test) {
    Duration::from_millis(100)
} else {
    Duration::from_secs(1)
};

/// Why `graphene ctl` failed.
#[derive(Debug)]
pub enum Failure {
    /// No server runs, or none can be reached.
    NoServer(String),
    /// The server does not know the remote control, and cannot be updated in place.
    TooOld(String),
    /// The server is newer than this command, or did not answer as expected.
    Server(ConnectError),
    /// The server refused the action.
    Refused(ControlError),
    /// The new window cannot be started, or ended before it opened.
    Window(String),
    /// The text to send cannot be read from the standard input.
    Input(String),
    /// The server stopped, or handed over to another binary, while its events were
    /// watched.
    Ended,
    /// The events cannot be printed.
    Output(io::Error),
}

impl Failure {
    /// The exit code of the command, documented in its help.
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::NoServer(_) | Self::Ended => 3,
            Self::Refused(ControlError::Disabled) => 4,
            Self::TooOld(_)
            | Self::Server(_)
            | Self::Refused(_)
            | Self::Window(_)
            | Self::Input(_)
            | Self::Output(_) => 1,
        }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoServer(reason) | Self::Window(reason) | Self::Input(reason) => {
                f.write_str(reason)
            }
            Self::TooOld(version) => write!(
                f,
                "the running server ({version}) is too old for remote control; \
                 run 'graphene --restart' to update it"
            ),
            Self::Server(error) => write!(f, "{error}"),
            Self::Refused(error) => write!(f, "{error}"),
            Self::Ended => {
                f.write_str("Graphene stopped or was updated: its events are no longer watched")
            }
            Self::Output(error) => write!(f, "cannot print the events: {error}"),
        }
    }
}

/// The longest text read from the standard input, in bytes.
const MAX_INPUT: u64 = 1024 * 1024;

/// The text `input` holds, for [`Action::SendText`].
pub fn read_text(input: impl Read) -> Result<String, Failure> {
    let mut text = String::new();
    input
        .take(MAX_INPUT + 1)
        .read_to_string(&mut text)
        .map_err(|error| Failure::Input(format!("cannot read the standard input: {error}")))?;
    if text.len() as u64 > MAX_INPUT {
        return Err(Failure::Input("the text to send exceeds 1 MiB".into()));
    }
    Ok(text)
}

/// Asks the server of the runtime folder `dir` for `action` on `target`. A server of an
/// older version is first handed over to the binary of `launcher`. None is started,
/// except for an action that opens a window, or the quick terminal, when there is none.
pub fn request(
    dir: &Path,
    launcher: impl Fn() -> io::Result<Launcher>,
    action: Action,
    target: Target,
) -> Result<Reply, Failure> {
    let start = match action {
        Action::NewWindow { .. } => true,
        Action::NewTab { .. } | Action::OpenLayout { .. } => !target.is_explicit(),
        Action::Show => target.is_quick_terminal(),
        _ => false,
    };
    let mut stream = connect(dir, &launcher, start)?;
    ask(&mut stream, action.clone(), target)?;
    match answer(&mut stream)? {
        Reply::Open { token } => {
            let start =
                window_start(action, config::config_dir().as_deref()).map_err(Failure::Refused)?;
            open_window(stream, launcher, &ControlLaunch { token, start }.args())
        }
        Reply::Attach { window, kind } => open_window(stream, launcher, &attach_args(window, kind)),
        // Not through the server: a quick terminal that is starting, or that runs its
        // programs itself, is only known by its lock and its socket.
        Reply::StartQuick => quick_terminal::show(dir)
            .map(|()| Reply::Done)
            .map_err(|error| Failure::Window(error.to_string())),
        reply => Ok(reply),
    }
}

/// What the window opened for `action` starts with, refused when its folder, its profile
/// or its layout, read from `config_dir`, is missing: the window would open without it.
fn window_start(action: Action, config_dir: Option<&Path>) -> Result<WindowStart, ControlError> {
    let start = match action {
        Action::NewWindow {
            title,
            layout,
            launch,
        } => WindowStart {
            title,
            layout,
            launch,
        },
        Action::NewTab { title, launch } => WindowStart {
            title,
            layout: None,
            launch,
        },
        Action::OpenLayout { name } => WindowStart {
            layout: Some(name),
            ..WindowStart::default()
        },
        _ => return Err(ControlError::Unsupported),
    };
    if let Some(path) = &start.launch.cwd
        && !Path::new(path).is_dir()
    {
        return Err(ControlError::NoDirectory { path: path.clone() });
    }
    let home = std::env::var_os("HOME").map(PathBuf::from);
    named::check_profile(config_dir, start.launch.profile.as_deref(), home.as_deref())?;
    if let Some(layout) = &start.layout {
        named::load_layout(config_dir, layout, home.as_deref())?;
    }
    Ok(start)
}

/// Connects to the server of the runtime folder `dir`, started when none runs and `start`
/// says so.
fn connect(
    dir: &Path,
    launcher: impl Fn() -> io::Result<Launcher>,
    start: bool,
) -> Result<UnixStream, Failure> {
    let opened = open_running(dir, &launcher, start).map_err(|error| match error {
        ConnectError::Unreachable(_) | ConnectError::NoRuntimeDir(_) => {
            Failure::NoServer(error.to_string())
        }
        error => Failure::Server(error),
    })?;
    let Some((stream, hello)) = opened else {
        return Err(Failure::NoServer("no Graphene server is running".into()));
    };
    if hello.handoff_format < CONTROL_HANDOFF_FORMAT {
        return Err(Failure::TooOld(hello.version));
    }
    Ok(stream)
}

/// Sends the request of the command, whose answer is then awaited for [`ANSWER_TIMEOUT`].
fn ask(stream: &mut UnixStream, action: Action, target: Target) -> Result<(), Failure> {
    stream
        .set_read_timeout(Some(ANSWER_TIMEOUT))
        .map_err(|error| Failure::Server(ConnectError::Unreachable(error)))?;
    let request = Request {
        request: 1,
        action,
        target,
    };
    send(stream, &ClientMessage::Control(request)).map_err(Failure::Server)
}

/// Reads one answer of the server.
fn answer(stream: &mut UnixStream) -> Result<Reply, Failure> {
    match receive(stream).map_err(Failure::Server)? {
        ServerMessage::ControlReply { result, .. } => result.map_err(Failure::Refused),
        other => Err(Failure::Server(unexpected(&other))),
    }
}

/// Asks the server of `dir` for its events of these `kinds`, all of them when empty, and
/// has `print` show each one as it comes, until it says that nobody reads them any more
/// or the reader of `output`, where they go, is gone.
pub fn watch(
    dir: &Path,
    launcher: impl Fn() -> io::Result<Launcher>,
    kinds: Vec<EventKind>,
    output: BorrowedFd<'_>,
    mut print: impl FnMut(&Event) -> io::Result<bool>,
) -> Result<(), Failure> {
    let mut stream = connect(dir, launcher, false)?;
    ask(
        &mut stream,
        Action::Watch { events: kinds },
        Target::default(),
    )?;
    answer(&mut stream)?;
    let broken = |error| Failure::Server(ConnectError::Unreachable(error));
    // The next event may be hours away.
    stream.set_read_timeout(None).map_err(broken)?;
    while wait_event(&stream, output).map_err(broken)? {
        let event = match receive(&mut stream) {
            Ok(ServerMessage::ControlEvent(event)) => event,
            Ok(ServerMessage::ControlReply {
                result: Err(error), ..
            }) => return Err(Failure::Refused(error)),
            Ok(other) => return Err(Failure::Server(unexpected(&other))),
            Err(ConnectError::Unreachable(error)) => {
                log::debug!("the server is gone: {error}");
                return Err(Failure::Ended);
            }
            Err(error) => return Err(Failure::Server(error)),
        };
        if !print(&event).map_err(Failure::Output)? {
            break;
        }
    }
    Ok(())
}

/// Waits for something to read on `stream`. `false` when the reader of `output` is gone
/// first (`| head`): without this, the command would only see it at the next event.
fn wait_event(stream: &UnixStream, output: BorrowedFd<'_>) -> io::Result<bool> {
    let entry = |fd, events| libc::pollfd {
        fd,
        events,
        revents: 0,
    };
    // `output` only reports its end. Linux does so whatever is asked, but macOS watches
    // nothing without an event.
    let mut fds = [
        entry(stream.as_raw_fd(), libc::POLLIN),
        entry(output.as_raw_fd(), libc::POLLHUP),
    ];
    loop {
        // SAFETY: `fds` is a valid array of `fds.len()` entries.
        if unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, -1) } < 0 {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(error);
        }
        if fds[1].revents & (libc::POLLERR | libc::POLLHUP) != 0 {
            return Ok(false);
        }
        if fds[0].revents != 0 {
            return Ok(true);
        }
        // A file that cannot be polled (`POLLNVAL`) is left out.
        fds[1].fd = -1;
    }
}

/// The arguments of the window that takes back the detached `window`.
fn attach_args(window: u64, kind: Kind) -> Vec<OsString> {
    let quick: &[&str] = match kind {
        Kind::Normal => &[],
        Kind::Quick => &["--quick", quick_terminal::SHOW_OPTION],
    };
    quick
        .iter()
        .map(OsString::from)
        .chain(["--attach".into(), window.to_string().into()])
        .collect()
}

/// Starts a window with `args`, then waits for the server to tell on `stream` that it
/// opened. A window whose process ends is not waited for any longer.
fn open_window(
    mut stream: UnixStream,
    launcher: impl Fn() -> io::Result<Launcher>,
    args: &[OsString],
) -> Result<Reply, Failure> {
    let broken = |error| Failure::Server(ConnectError::Unreachable(error));
    stream
        .set_read_timeout(Some(OPEN_TIMEOUT))
        .map_err(broken)?;
    let watched = stream.try_clone().map_err(broken)?;
    let mut window = launcher()
        .and_then(|launcher| launcher.open_window(args))
        .map_err(|error| Failure::Window(format!("cannot start the new window: {error}")))?;
    let quick = args.first().is_some_and(|arg| arg == "--quick");
    let ended = Arc::new(OnceLock::new());
    let tell = ended.clone();
    std::thread::spawn(move || {
        let status = match window.wait() {
            Ok(status) => status,
            Err(error) => {
                log::debug!("cannot wait for the new window: {error}");
                return;
            }
        };
        std::thread::sleep(EXIT_GRACE);
        let refusal = status
            .code()
            .filter(|_| quick)
            .and_then(quick_terminal::refusal);
        let reason = refusal.map_or_else(
            || "the new window ended before it opened".to_owned(),
            |refusal| refusal.to_string(),
        );
        tell.get_or_init(|| reason);
        if let Err(error) = watched.shutdown(Shutdown::Both) {
            log::debug!("the server closed the connection first: {error}");
        }
    });
    answer(&mut stream).map_err(|failure| match failure {
        Failure::Server(error) => match ended.get() {
            Some(reason) => Failure::Window(reason.clone()),
            None => Failure::Server(error),
        },
        failure => failure,
    })
}

#[cfg(test)]
mod tests;
