//! The icon of the windows kept in the background. The server is the only process left
//! once every window is closed, so it shows the icon itself, while at least one window
//! is detached. Its menu reopens Graphene, which takes every detached window back, or
//! stops the programs of the detached windows.
//!
//! The server loop tells the icon how many windows are detached ([`Tray::update`]); the
//! icon sends back what the user chose ([`Action`]) through a channel and wakes the loop
//! up ([`super::wake`]). Nothing here may stop the server: on Linux the icon runs in a
//! thread of its own under `catch_unwind`, and any error only leaves it hidden. On macOS
//! AppKit wants the main thread, so [`run_server`] moves the server loop to a thread of
//! its own and runs the icon on the main one.
//!
//! The menu ([`menu`]) and what changes on the desktop ([`Presenter`]) are the same on
//! every system and tested without a desktop.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use super::wake::Notifier;
use crate::i18n::{self, Lang, Msg};

/// What the user chose in the menu of the icon or on its notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Opens Graphene, which takes every detached window back.
    Reopen,
    /// Stops the programs of every detached window.
    StopAll,
}

/// Id of the "Reopen" entry of the menu.
pub const REOPEN_ID: i32 = 1;
/// Id of the "Stop all" entry of the menu.
pub const STOP_ALL_ID: i32 = 2;

/// An entry of the menu of the icon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuEntry {
    /// Its id, never 0, which stands for the menu itself.
    pub id: i32,
    pub action: Action,
    pub label: String,
}

/// The menu of the icon, in `lang`: "Reopen", then "Stop all".
pub fn menu(lang: Lang) -> Vec<MenuEntry> {
    let entry = |id, action, msg: Msg| MenuEntry {
        id,
        action,
        label: i18n::text(lang, &msg).into_string(),
    };
    vec![
        entry(REOPEN_ID, Action::Reopen, Msg::Reopen),
        entry(STOP_ALL_ID, Action::StopAll, Msg::StopAll),
    ]
}

/// The action of the entry `id` of the menu, for the menus that report ids (D-Bus).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn action_of(id: i32) -> Option<Action> {
    match id {
        REOPEN_ID => Some(Action::Reopen),
        STOP_ALL_ID => Some(Action::StopAll),
        _ => None,
    }
}

/// The tooltip of the icon and the body of its notification, for `detached` windows.
pub fn summary(lang: Lang, detached: usize) -> String {
    i18n::text(lang, &Msg::WindowsInBackground(detached)).into_string()
}

/// The language of the configuration, read again each time the icon shows: the server
/// has no window to tell it of a change.
pub fn lang() -> Lang {
    crate::config::load().0.language.resolve(Lang::detect)
}

/// The binary "Reopen" runs: the one of the server, unless it is gone (an update
/// replaced it), and then `graphene` from the `PATH`. Linux names the binary of a
/// running process that was replaced with a ` (deleted)` suffix, and the new binary
/// sits at the path without it.
pub fn reopen_program(current: Option<PathBuf>) -> PathBuf {
    current
        .map(
            |path| match path.to_str().and_then(|s| s.strip_suffix(" (deleted)")) {
                Some(stripped) => PathBuf::from(stripped),
                None => path,
            },
        )
        .filter(|path| path.exists())
        .unwrap_or_else(|| PathBuf::from("graphene"))
}

/// The folder "Reopen" runs Graphene in: the home folder, where a new shell starts,
/// rather than the one of the server.
pub fn reopen_dir(home: Option<&Path>) -> PathBuf {
    home.filter(|home| home.is_absolute())
        .map(Path::to_owned)
        .unwrap_or_else(|| PathBuf::from("/"))
}

/// Sends the actions of the icon to the server loop and wakes it up.
#[derive(Clone)]
pub struct ActionSender {
    sender: Sender<Action>,
    wake: Arc<Notifier>,
}

impl ActionSender {
    pub fn send(&self, action: Action) {
        // The loop only stops with the process: a failed send has no one to tell.
        if self.sender.send(action).is_ok() {
            self.wake.tray();
        }
    }
}

/// The icon, as seen from the server loop.
pub struct Tray {
    /// Where the counts of detached windows go; `None` without icon on this system.
    updates: Option<Sender<usize>>,
    actions: Receiver<Action>,
    /// The count last sent.
    sent: usize,
}

impl Tray {
    /// Starts the icon of the system, which wakes the loop up through `wake` when the
    /// user chooses an action.
    pub fn start(wake: Notifier) -> Self {
        let (tray, actions) = Self::channel(wake);
        #[cfg(target_os = "linux")]
        let tray = Self {
            updates: linux::spawn(actions),
            ..tray
        };
        #[cfg(target_os = "macos")]
        let tray = Self {
            updates: macos::spawn(actions),
            ..tray
        };
        tray
    }

    /// A tray whose actions come from the returned sender, without icon yet.
    fn channel(wake: Notifier) -> (Self, ActionSender) {
        let (sender, actions) = mpsc::channel();
        let tray = Self {
            updates: None,
            actions,
            sent: 0,
        };
        let sender = ActionSender {
            sender,
            wake: Arc::new(wake),
        };
        (tray, sender)
    }

    /// Tells the icon that `detached` windows are detached, when it changed.
    pub fn update(&mut self, detached: usize) {
        if detached == self.sent {
            return;
        }
        self.sent = detached;
        if let Some(updates) = &self.updates
            && updates.send(detached).is_err()
        {
            // The icon stopped (a D-Bus error, a panic): it stays hidden.
            self.updates = None;
        }
    }

    /// The actions the user chose since the last call.
    pub fn actions(&self) -> Vec<Action> {
        self.actions.try_iter().collect()
    }
}

/// Runs `serve`, the server loop, until it stops. On macOS, from the main thread, the
/// loop runs in a thread of its own, the process exits when it returns, and the main
/// thread runs the AppKit loop of the icon. Elsewhere, or without icon, it runs here.
pub fn run_server(serve: impl FnOnce() -> io::Result<()> + Send + 'static) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    if let Some(main_thread) = objc2::MainThreadMarker::new()
        && let Some(side) = macos::take()
    {
        std::thread::Builder::new()
            .name("mux-server".into())
            .spawn(move || {
                let code = match serve() {
                    Ok(()) => 0,
                    Err(error) => {
                        log::error!("multiplexing server: {error}");
                        1
                    }
                };
                std::process::exit(code);
            })?;
        macos::run(main_thread, side);
    }
    serve()
}

/// A change to make on the desktop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// Shows the icon, for this count of detached windows.
    ShowIcon(usize),
    /// Changes the tooltip of the icon shown.
    UpdateIcon(usize),
    HideIcon,
    /// Shows the notification of a window just detached, replacing the previous one.
    Notify(usize),
    /// Closes the notification still shown.
    CloseNotification,
}

/// What the desktop shows: the icon when a host can show it, else a notification each
/// time a window is detached (GNOME without extension).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Presenter {
    icon: bool,
    notification: bool,
    /// The count of detached windows last shown.
    detached: usize,
}

impl Presenter {
    /// Whether the icon is shown.
    pub fn icon_shown(&self) -> bool {
        self.icon
    }

    /// The changes to make now that `detached` windows are detached, `host` saying
    /// whether a host shows icons.
    pub fn update(&mut self, detached: usize, host: bool) -> Vec<Effect> {
        let before = std::mem::replace(&mut self.detached, detached);
        let mut effects = Vec::new();
        if detached == 0 {
            if std::mem::take(&mut self.icon) {
                effects.push(Effect::HideIcon);
            }
            if std::mem::take(&mut self.notification) {
                effects.push(Effect::CloseNotification);
            }
            return effects;
        }
        if self.icon {
            if detached != before {
                effects.push(Effect::UpdateIcon(detached));
            }
        } else if host {
            self.icon = true;
            effects.push(Effect::ShowIcon(detached));
            if std::mem::take(&mut self.notification) {
                effects.push(Effect::CloseNotification);
            }
        } else if detached > before {
            self.notification = true;
            effects.push(Effect::Notify(detached));
        }
        effects
    }

    /// The icon could not be shown: the window just detached gets the notification.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn icon_failed(&mut self) -> Vec<Effect> {
        self.icon = false;
        self.notification = true;
        vec![Effect::Notify(self.detached)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_reopens_then_stops_all() {
        let menu = menu(Lang::EnUs);
        assert_eq!(
            menu,
            vec![
                MenuEntry {
                    id: REOPEN_ID,
                    action: Action::Reopen,
                    label: "Reopen".into(),
                },
                MenuEntry {
                    id: STOP_ALL_ID,
                    action: Action::StopAll,
                    label: "Stop all".into(),
                },
            ]
        );
        assert!(menu.iter().all(|entry| entry.id != 0));
        for entry in &menu {
            assert_eq!(action_of(entry.id), Some(entry.action));
        }
        assert_eq!(action_of(0), None);
        assert_eq!(action_of(3), None);
    }

    #[test]
    fn the_menu_is_translated() {
        let labels: Vec<_> = menu(Lang::Fr).into_iter().map(|e| e.label).collect();
        assert_eq!(labels, ["Rouvrir", "Tout arrêter"]);
        assert_eq!(summary(Lang::EnUs, 1), "One window kept in the background");
        assert_eq!(summary(Lang::Fr, 2), "2 fenêtres gardées en arrière-plan");
    }

    #[test]
    fn with_a_host_the_icon_shows_while_a_window_is_detached() {
        let mut presenter = Presenter::default();
        assert_eq!(presenter.update(0, true), []);
        assert_eq!(presenter.update(1, true), [Effect::ShowIcon(1)]);
        assert!(presenter.icon_shown());
        assert_eq!(presenter.update(1, true), []);
        assert_eq!(presenter.update(2, true), [Effect::UpdateIcon(2)]);
        assert_eq!(presenter.update(1, true), [Effect::UpdateIcon(1)]);
        assert_eq!(presenter.update(0, true), [Effect::HideIcon]);
        assert!(!presenter.icon_shown());
        assert_eq!(presenter.update(0, true), []);
    }

    #[test]
    fn without_host_each_detached_window_is_notified() {
        let mut presenter = Presenter::default();
        assert_eq!(presenter.update(1, false), [Effect::Notify(1)]);
        assert!(!presenter.icon_shown());
        assert_eq!(presenter.update(2, false), [Effect::Notify(2)]);
        // A window taken back is no news.
        assert_eq!(presenter.update(1, false), []);
        assert_eq!(presenter.update(0, false), [Effect::CloseNotification]);
        assert_eq!(presenter.update(0, false), []);
    }

    #[test]
    fn a_host_that_appears_replaces_the_notification_by_the_icon() {
        let mut presenter = Presenter::default();
        assert_eq!(presenter.update(1, false), [Effect::Notify(1)]);
        assert_eq!(
            presenter.update(2, true),
            [Effect::ShowIcon(2), Effect::CloseNotification]
        );
        // Once shown, the icon stays until no window is detached.
        assert_eq!(presenter.update(3, false), [Effect::UpdateIcon(3)]);
        assert_eq!(presenter.update(0, false), [Effect::HideIcon]);
    }

    #[test]
    fn an_icon_that_fails_falls_back_to_the_notification() {
        let mut presenter = Presenter::default();
        assert_eq!(presenter.update(1, true), [Effect::ShowIcon(1)]);
        assert_eq!(presenter.icon_failed(), [Effect::Notify(1)]);
        assert!(!presenter.icon_shown());
        assert_eq!(presenter.update(0, true), [Effect::CloseNotification]);
    }

    #[test]
    fn the_tray_sends_the_count_only_when_it_changes() {
        let (wake, notifier) = test_notifier();
        let (mut tray, _sender) = Tray::channel(notifier);
        let (updates, counts) = mpsc::channel();
        tray.updates = Some(updates);
        tray.update(0);
        tray.update(1);
        tray.update(1);
        tray.update(2);
        tray.update(0);
        assert_eq!(counts.try_iter().collect::<Vec<_>>(), [1, 2, 0]);
        drop(counts);
        // A stopped icon is forgotten, without error.
        tray.update(3);
        assert!(tray.updates.is_none());
        drop(wake);
    }

    #[test]
    fn the_chosen_actions_wake_the_loop_up() {
        let (wake, notifier) = test_notifier();
        let (tray, sender) = Tray::channel(notifier);
        assert!(tray.actions().is_empty());
        sender.send(Action::StopAll);
        sender.clone().send(Action::Reopen);
        assert!(wake.drain().tray);
        assert_eq!(tray.actions(), [Action::StopAll, Action::Reopen]);
        assert!(tray.actions().is_empty());
    }

    #[test]
    fn reopen_runs_the_binary_of_the_server_or_the_one_of_the_path() {
        let exe = std::env::current_exe().unwrap();
        assert_eq!(reopen_program(Some(exe.clone())), exe);
        let mut deleted = exe.clone().into_os_string();
        deleted.push(" (deleted)");
        assert_eq!(reopen_program(Some(deleted.into())), exe);
        assert_eq!(
            reopen_program(Some("/nonexistent/graphene".into())),
            PathBuf::from("graphene")
        );
        assert_eq!(reopen_program(None), PathBuf::from("graphene"));
    }

    #[test]
    fn the_server_runs_in_place_without_icon_to_drive() {
        let thread = std::thread::current().id();
        let ran = run_server(move || {
            assert_eq!(std::thread::current().id(), thread);
            Err(io::Error::other("stopped"))
        });
        assert_eq!(ran.unwrap_err().to_string(), "stopped");
    }

    #[test]
    fn reopen_starts_in_the_home_folder() {
        assert_eq!(
            reopen_dir(Some(Path::new("/home/me"))),
            PathBuf::from("/home/me")
        );
        assert_eq!(reopen_dir(Some(Path::new("relative"))), PathBuf::from("/"));
        assert_eq!(reopen_dir(None), PathBuf::from("/"));
    }

    fn test_notifier() -> (super::super::wake::Wake, Notifier) {
        let wake = super::super::wake::Wake::new().unwrap();
        let notifier = wake.notifier().unwrap();
        (wake, notifier)
    }
}
