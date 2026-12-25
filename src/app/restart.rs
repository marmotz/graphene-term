//! Restarting Graphene on the version installed while it runs: the process ends, then
//! starts the one that reopens its window, with its programs when they run on the
//! multiplexing server.

use std::ffi::OsString;
use std::io;
use std::path::PathBuf;

use winit::event_loop::ActiveEventLoop;

use crate::config;
use crate::mux::client;
use crate::mux::protocol::WindowId as ServerWindowId;
use crate::renderer::chrome::dialog::Target;
use crate::state::session;
use crate::terminal::PaneId;

use super::Session;
use super::application::spawn_window;
use super::quick::WindowMode;

/// What the next process reopens the window from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Reopen {
    /// The window left to the multiplexing server, its programs running.
    Attach(ServerWindowId),
    /// The tabs saved in this file, their programs stopped.
    Restore(PathBuf),
}

/// The process that takes the place of this one, started once it is done: the window
/// closed and, for the quick terminal, its lock released.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Plan {
    quick: bool,
    /// The quick terminal starts hidden, as it was.
    hidden: bool,
    reopen: Reopen,
}

impl Plan {
    pub(super) fn new(mode: &WindowMode, reopen: Reopen) -> Self {
        let (quick, hidden) = match mode {
            WindowMode::Normal => (false, false),
            WindowMode::Quick(state) => (true, !state.shown),
        };
        Self {
            quick,
            hidden,
            reopen,
        }
    }

    /// The arguments of the new process.
    fn args(&self) -> Vec<OsString> {
        let mut args: Vec<OsString> = Vec::new();
        if self.quick {
            args.push("--quick".into());
        }
        if self.hidden {
            args.push("--hidden".into());
        }
        match &self.reopen {
            Reopen::Attach(window) => {
                args.extend(["--attach".into(), window.0.to_string().into()]);
            }
            Reopen::Restore(file) => args.extend(["--restore-session".into(), file.into()]),
        }
        args
    }

    /// Starts the new process. When it cannot start, the window is kept for a later
    /// launch.
    pub(super) fn launch(self) {
        self.launch_with(spawn_window);
    }

    fn launch_with(self, spawn: impl FnOnce(&[OsString]) -> io::Result<()>) {
        let Err(error) = spawn(&self.args()) else {
            return;
        };
        log::warn!("cannot restart Graphene: {error}");
        match &self.reopen {
            Reopen::Attach(_) => {
                log::warn!("the programs of the window go on: the next launch takes them back");
            }
            Reopen::Restore(file) => match session::give_back(file) {
                Ok(kept) => log::warn!("the tabs of the window are kept in {}", kept.display()),
                Err(error) => log::warn!("cannot keep {}: {error}", file.display()),
            },
        }
    }
}

impl Session {
    /// Ends the process for a new one to reopen the window. The programs go on when they
    /// run on the multiplexing server; else they stop, once the user confirms when one
    /// runs, and the tabs are reopened in their directories.
    pub(super) fn restart(&mut self, event_loop: &ActiveEventLoop) {
        let Some(connection) = self.host.connection() else {
            return self.request_close(Target::Restart, event_loop);
        };
        match connection.window() {
            Some(window) => {
                self.restart = Some(Reopen::Attach(window));
                event_loop.exit();
            }
            None => log::warn!("cannot restart: no window on the multiplexing server"),
        }
    }

    /// Restarts Graphene from the palette. A window on the multiplexing server asks the
    /// server to hand over to this binary on its own connection, and plans nothing: the
    /// server closes the connection whether it hands over or not, and the window then
    /// follows the server like every other one ([`Session::follow_server`]). When the
    /// server refuses, only this window starts again, on the server that goes on. A
    /// window that runs its programs itself restarts as from its banner.
    pub(super) fn restart_from_action(&mut self, event_loop: &ActiveEventLoop) {
        let Some(connection) = self.host.connection() else {
            return self.restart(event_loop);
        };
        match client::Launcher::current() {
            Ok(launcher) => {
                if !connection.upgrade(&launcher.program) {
                    log::warn!("cannot restart: the multiplexing server is gone");
                }
            }
            Err(error) => log::warn!("cannot restart: the binary of Graphene is unknown: {error}"),
        }
    }

    /// The end of the pane `id` was reported. When it only ended because the server
    /// handed over to another binary, a newer version that `newer` says is installed or
    /// the same one (same socket file as when the window connected), the window restarts
    /// on it with its panes, whose programs go on. Returns whether the end is to be ignored:
    /// the window restarts, and takes its panes as they are.
    pub(super) fn follow_server(
        &mut self,
        id: PaneId,
        event_loop: &ActiveEventLoop,
        newer: impl FnOnce() -> bool,
    ) -> bool {
        if self.restart.is_some() {
            return true;
        }
        let interrupted = self
            .host
            .connection()
            .is_some_and(|connection| connection.interrupted());
        if !interrupted
            || self.server_lost
            || event_loop.exiting()
            || self.workspace.pane(id).is_none()
        {
            return false;
        }
        if moved(
            || config::runtime_dir().is_ok_and(|dir| client::listens(&dir)),
            newer,
            || config::runtime_dir().is_ok_and(|dir| self.host.same_server(&dir)),
        ) {
            log::info!("the multiplexing server handed over: the window follows");
            self.restart(event_loop);
        }
        // Every pane reports its end: the answer holds for all of them.
        self.server_lost = self.restart.is_none();
        !self.server_lost
    }

    /// Restarts a window whose programs run in this process, without asking. The window
    /// stays open when its tabs cannot be saved for the new process.
    pub(super) fn restart_local(&mut self, event_loop: &ActiveEventLoop) {
        let Some(dir) = session::sessions_dir() else {
            log::warn!("cannot restart: neither XDG_STATE_HOME nor HOME is set");
            return;
        };
        let closed_at = session::unix_seconds(std::time::SystemTime::now());
        match session::hand_over(&dir, &self.window_snapshot(Some(closed_at))) {
            Ok(file) => {
                self.restart = Some(Reopen::Restore(file));
                event_loop.exit();
            }
            Err(error) => {
                log::warn!("cannot restart: {} is not written: {error}", dir.display());
            }
        }
    }

    /// As the process ends, leaves the window to the one that reopens it. Returns whether
    /// its saved session is useless from then on.
    pub(super) fn hand_window_over(&self, reopen: &Reopen) -> bool {
        match reopen {
            Reopen::Attach(_) => self.host.leave(self.layout_blob()),
            // Already written.
            Reopen::Restore(_) => true,
        }
    }
}

/// Whether the programs of a window stop with it: neither left to the process that reopens
/// it, as `restart` says, nor kept in the background, as `keep` does.
pub(super) fn stops_programs(restart: Option<&Reopen>, keep: bool) -> bool {
    match restart {
        Some(Reopen::Attach(_)) => false,
        Some(Reopen::Restore(_)) => true,
        None => !keep,
    }
}

/// Whether a server that closed the connection handed over to another binary: it still
/// `listens`, where one that crashed does not, and either a `newer` version is installed
/// or it is the `same_server` as at the opening of the connection (a handover asked for
/// at the same version, by `graphene --restart` or the palette). A server that crashed
/// and was started again listens too, but has another socket file.
fn moved(
    listens: impl FnOnce() -> bool,
    newer: impl FnOnce() -> bool,
    same_server: impl FnOnce() -> bool,
) -> bool {
    listens() && (newer() || same_server())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::quick::QuickState;

    fn quick(shown: bool) -> WindowMode {
        WindowMode::Quick(QuickState {
            shown,
            ..QuickState::new(true)
        })
    }

    fn args(mode: &WindowMode, reopen: Reopen) -> Vec<String> {
        Plan::new(mode, reopen)
            .args()
            .into_iter()
            .map(|arg| arg.into_string().unwrap())
            .collect()
    }

    #[test]
    fn only_a_window_whose_programs_stop_leaves_its_tmux_sessions() {
        let attach = Reopen::Attach(ServerWindowId(7));
        let restore = Reopen::Restore("/s.json".into());
        assert!(stops_programs(None, false));
        assert!(!stops_programs(None, true));
        assert!(!stops_programs(Some(&attach), false));
        assert!(stops_programs(Some(&restore), false));
    }

    #[test]
    fn a_window_of_the_server_is_attached_by_the_new_process() {
        let attach = || Reopen::Attach(ServerWindowId(7));
        assert_eq!(args(&WindowMode::Normal, attach()), ["--attach", "7"]);
        assert_eq!(args(&quick(true), attach()), ["--quick", "--attach", "7"]);
        assert_eq!(
            args(&quick(false), attach()),
            ["--quick", "--hidden", "--attach", "7"]
        );
    }

    #[test]
    fn a_window_with_local_programs_is_restored_by_the_new_process() {
        let file = "/state/sessions/pending-0.json";
        let restore = || Reopen::Restore(file.into());
        assert_eq!(
            args(&WindowMode::Normal, restore()),
            ["--restore-session", file]
        );
        assert_eq!(
            args(&quick(true), restore()),
            ["--quick", "--restore-session", file]
        );
        assert_eq!(
            args(&quick(false), restore()),
            ["--quick", "--hidden", "--restore-session", file]
        );
    }

    #[test]
    fn a_window_follows_a_server_that_goes_on_in_a_newer_version() {
        assert!(moved(|| true, || true, || unreachable!()));
        // Closed for another reason: no newer version is installed, another server.
        assert!(!moved(|| true, || false, || false));
        // Crashed: neither the installed version nor the socket is looked at.
        assert!(!moved(|| false, || unreachable!(), || unreachable!()));
    }

    #[test]
    fn a_window_follows_a_server_that_handed_over_at_the_same_version() {
        assert!(moved(|| true, || false, || true));
        // A server started again after a crash listens, but is not the same.
        assert!(!moved(|| true, || false, || false));
        assert!(!moved(|| false, || false, || unreachable!()));
    }

    #[test]
    fn the_saved_tabs_are_kept_when_the_new_process_cannot_start() {
        let dir = std::env::temp_dir().join(format!("graphene-restart-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("pending-0.json");
        std::fs::write(&file, "{}").unwrap();
        let plan = || Plan::new(&WindowMode::Normal, Reopen::Restore(file.clone()));
        plan().launch_with(|_| Ok(()));
        assert!(file.exists());
        plan().launch_with(|_| Err(io::ErrorKind::NotFound.into()));
        assert!(!file.exists());
        let kept = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|entry| entry.unwrap().path().extension().map(ToOwned::to_owned))
            .filter(|extension| extension == "json")
            .count();
        assert_eq!(kept, 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
