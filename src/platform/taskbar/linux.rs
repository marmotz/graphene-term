//! Linux taskbar backend, through two channels, each ignored without error by the
//! desktops that do not read it:
//!
//! - the `progress` of the `com.canonical.Unity.LauncherEntry` API, understood by KDE
//!   Plasma, Ubuntu Dock / Dash to Dock and Plank;
//! - on X11, the XApp progress hints of the window ([`super::xapp`]), read by Cinnamon.
//!
//! A thread named `taskbar` reads the progress the UI thread hands over and sends it
//! through each channel available. Without session bus nor X11 display, it stops and
//! the taskbar is inert. The Unity API has no states: an error or a pause shows its
//! value, an indeterminate progress hides the bar.

use std::collections::HashMap;
use std::sync::mpsc::Receiver;
use std::thread;

use zbus::Variant;

use super::xapp::XAppHints;
use super::{Shown, Taskbar};
use crate::terminal::progress::ProgressState;

/// Interface of the launcher entry signals.
pub(crate) const LAUNCHER_ENTRY: &str = "com.canonical.Unity.LauncherEntry";
/// Object the launcher entry signals are sent from; any path works.
pub(crate) const LAUNCHER_PATH: &str = "/dev/marmotz/graphene/LauncherEntry";
/// The application whose icon is updated, as installed by `packaging/graphene.desktop`.
pub(crate) const LAUNCHER_APP: &str = "application://graphene.desktop";

/// Arguments of the `com.canonical.Unity.LauncherEntry.Update` signal: application and
/// properties.
type UpdateArgs = (&'static str, HashMap<&'static str, Variant<'static>>);

/// The `progress` (0.0 to 1.0) and `progress-visible` launcher properties of `shown`.
fn progress_properties(shown: Option<Shown>) -> (f64, bool) {
    match shown {
        None
        | Some(Shown {
            state: ProgressState::Indeterminate,
            ..
        }) => (0.0, false),
        Some(Shown { value, .. }) => (f64::from(value) / 100.0, true),
    }
}

/// The `Update` arguments showing `shown`.
fn update_args(shown: Option<Shown>) -> UpdateArgs {
    let (progress, visible) = progress_properties(shown);
    let properties = HashMap::from([
        ("progress", Variant::from(progress)),
        ("progress-visible", Variant::from(visible)),
    ]);
    (LAUNCHER_APP, properties)
}

/// Starts the backend thread, writing the XApp hints of `x11_window` when the window is
/// an X11 one. Without session bus nor X11 display, every progress is dropped.
pub fn spawn(x11_window: Option<u32>) -> Taskbar {
    let (taskbar, progress) = Taskbar::channel();
    let spawned = thread::Builder::new()
        .name("taskbar".into())
        .spawn(move || run(&progress, x11_window));
    match spawned {
        Ok(_) => taskbar,
        Err(error) => {
            log::warn!("cannot start the taskbar backend: {error}");
            Taskbar::null()
        }
    }
}

fn run(progress: &Receiver<Option<Shown>>, x11_window: Option<u32>) {
    let bus = zbus::block_on(zbus::Connection::session())
        .map_err(|error| log::debug!("taskbar launcher entry unavailable ({error})"))
        .ok();
    let hints = x11_window.and_then(|window| {
        XAppHints::connect(window)
            .map_err(|error| log::debug!("taskbar XApp hints unavailable ({error:#})"))
            .ok()
    });
    if bus.is_none() && hints.is_none() {
        // Dropping the receiver makes `Taskbar::set_progress` a no-op.
        return;
    }
    // Waits for each value outside `block_on`, so the connection keeps running.
    for shown in progress {
        if let Some(bus) = &bus {
            let sent = zbus::block_on(bus.emit_signal(
                None::<&str>,
                LAUNCHER_PATH,
                LAUNCHER_ENTRY,
                "Update",
                &update_args(shown),
            ));
            if let Err(error) = sent {
                log::debug!("cannot update the taskbar progress: {error}");
            }
        }
        if let Some(hints) = &hints
            && let Err(error) = hints.show(shown)
        {
            log::debug!("cannot update the XApp progress hints: {error:#}");
        }
    }
}

#[cfg(test)]
mod tests;
