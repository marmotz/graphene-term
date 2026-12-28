//! The end of a tab dragged out of its window on X11: the window manager drags its window,
//! and released on the tab bar of another window, the tab joins that one.

use std::time::{Duration, Instant};

use winit::event_loop::ActiveEventLoop;

use crate::mux::protocol::WindowId as ServerWindowId;
use crate::platform::x11_window::{Area, DropWatch, publish_tab_bar};

use super::Session;

/// Time between two looks at the pointer while a window is dragged.
const POLL: Duration = Duration::from_millis(30);

/// The tab bar last told to the other windows.
pub(super) type PublishedTabBar = (ServerWindowId, Area);

/// What tells one multiplexing server from another: its folder.
fn server_name() -> Option<String> {
    crate::config::runtime_dir()
        .map(|dir| dir.to_string_lossy().into_owned())
        .inspect_err(|error| log::debug!("no runtime folder to drop tabs with: {error}"))
        .ok()
}

impl Session {
    /// Tells the other windows where this one takes tabs, when that changed.
    pub(super) fn publish_tab_bar(&mut self) {
        if self.quick {
            return;
        }
        let Some(id) = self.host.connection().and_then(|c| c.window()) else {
            return;
        };
        let rect = self.tab_bar().rect;
        let bar = (
            id,
            [rect.x, rect.y, rect.width, rect.height].map(|side| side.round() as i32),
        );
        if self.published_tab_bar == Some(bar) {
            return;
        }
        self.published_tab_bar = Some(bar);
        if let Some(server) = server_name()
            && let Err(error) = publish_tab_bar(&self.window, &server, id.0, bar.1)
        {
            log::debug!("cannot tell where the tab bar is: {error:#}");
        }
    }

    /// Follows the drag of this window by the window manager, to drop its tab.
    pub(super) fn watch_window_drag(&mut self) {
        if self.quick {
            return;
        }
        let Some(server) = server_name() else {
            return;
        };
        match DropWatch::new(&self.window, server) {
            Ok(watch) => self.window_drag = watch,
            Err(error) => log::debug!("cannot follow the dragged window: {error:#}"),
        }
    }

    /// While this window is dragged, shows through it over a tab bar; once dropped on
    /// one, moves its tab there. Returns when to look again.
    pub(super) fn window_drag_tick(
        &mut self,
        now: Instant,
        event_loop: &ActiveEventLoop,
    ) -> Option<Instant> {
        let watch = self.window_drag.as_ref()?;
        let (held, target) = watch.poll().unwrap_or_else(|error| {
            log::debug!("cannot follow the dragged window: {error:#}");
            (false, None)
        });
        if let Err(error) = watch.set_faded(held && target.is_some()) {
            log::debug!("cannot fade the dragged window: {error:#}");
        }
        if held {
            return Some(now + POLL);
        }
        self.window_drag = None;
        if let Some(target) = target {
            let index = self.workspace.active_index();
            self.move_tab_away(index, Some(ServerWindowId(target)), None, event_loop);
        }
        None
    }
}
