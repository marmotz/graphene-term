//! Restarting Graphene on the version installed while it runs: the process ends, then
//! starts the one that reopens its window, with its programs when they run on the
//! multiplexing server.

use std::ffi::OsString;
use std::io;
use std::path::PathBuf;

use winit::event_loop::ActiveEventLoop;

use crate::mux::protocol::WindowId as ServerWindowId;
use crate::renderer::chrome::dialog::Target;
use crate::state::session;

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
