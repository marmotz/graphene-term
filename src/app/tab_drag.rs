//! The end of a tab dragged out of its window on X11: the window manager drags its window,
//! and released on the tab bar of another window, the tab joins that one.

use std::time::{Duration, Instant};

use winit::event_loop::ActiveEventLoop;

use crate::mux::protocol::WindowId as ServerWindowId;
use crate::platform::x11_window::{
    Area, DropWatch, PublishedBar, Target, cursor_position, publish_tab_bar, window_id,
};

use super::Session;

/// Time between two looks at the pointer while a window is dragged.
const POLL: Duration = Duration::from_millis(30);

/// The tab bar last told to the other windows.
pub(super) type PublishedTabBar = (ServerWindowId, PublishedBar);

/// Thickness of the mark showing where a dropped tab goes, in physical pixels.
const MARK: i32 = 4;

/// The mark of where a tab dropped on `target` goes, on the screen: across its bar,
/// between the two tabs.
fn mark_area(
    Target {
        origin,
        bar,
        cursor,
        ..
    }: &Target,
) -> Area {
    let [x, y, width, height] = bar.area;
    let along = if bar.vertical { cursor.1 } else { cursor.0 };
    let along = along as f32;
    let gap = bar
        .gaps
        .iter()
        .copied()
        .min_by(|a, b| (a - along).abs().total_cmp(&(b - along).abs()))
        .unwrap_or_default();
    let at = gap.round() as i32 - MARK / 2;
    if bar.vertical {
        [origin.0 + x, origin.1 + at, width, MARK]
    } else {
        [origin.0 + at, origin.1 + y, MARK, height]
    }
}

/// What tells one multiplexing server from another: its folder.
fn server_name() -> Option<String> {
    crate::config::runtime_dir()
        .map(|dir| dir.to_string_lossy().into_owned())
        .inspect_err(|error| log::debug!("no runtime folder to drop tabs with: {error}"))
        .ok()
}

impl Session {
    /// The rank in the tab bar under the cursor, where a tab dropped on it goes. `None`
    /// when the cursor is elsewhere, as for a tab moved from a menu, or outside X11.
    pub(super) fn tab_slot_under_cursor(&self) -> Option<usize> {
        if !matches!(window_id(&self.window), Ok(Some(_))) {
            return None;
        }
        let (x, y) = cursor_position()
            .inspect_err(|error| log::debug!("cannot tell where the tab was dropped: {error:#}"))
            .ok()?;
        let origin = self.window.inner_position().ok()?;
        let (x, y) = ((x - origin.x) as f32, (y - origin.y) as f32);
        let bar = self.tab_bar();
        bar.rect
            .contains(x, y)
            .then(|| bar.insertion_index(bar.along(x, y)))
    }

    /// Tells the other windows where this one takes tabs, when that changed.
    pub(super) fn publish_tab_bar(&mut self) {
        if self.quick {
            return;
        }
        let Some(id) = self.host.connection().and_then(|c| c.window()) else {
            return;
        };
        let layout = self.tab_bar();
        let rect = layout.rect;
        let gaps = layout.gaps().into_iter().map(|(at, _)| at).collect();
        let bar = (
            id,
            PublishedBar {
                area: [rect.x, rect.y, rect.width, rect.height].map(|side| side.round() as i32),
                gaps,
                vertical: self.tab_position.is_vertical(),
            },
        );
        if self.published_tab_bar.as_ref() == Some(&bar) {
            return;
        }
        self.published_tab_bar = Some(bar.clone());
        if let Some(server) = server_name()
            && let Err(error) = publish_tab_bar(&self.window, &server, id.0, &bar.1)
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
        let accent = self.palette.ui.palette_match;
        let color = u32::from_be_bytes([0, accent.r, accent.g, accent.b]);
        let watch = self.window_drag.as_mut()?;
        let (held, target) = watch.poll().unwrap_or_else(|error| {
            log::debug!("cannot follow the dragged window: {error:#}");
            (false, None)
        });
        if let Err(error) = watch.set_faded(held && target.is_some()) {
            log::debug!("cannot fade the dragged window: {error:#}");
        }
        if let Err(error) = watch.mark(target.as_ref().filter(|_| held).map(mark_area), color) {
            log::debug!("cannot mark where the tab goes: {error:#}");
        }
        if held {
            return Some(now + POLL);
        }
        self.window_drag = None;
        if let Some(target) = target {
            let index = self.workspace.active_index();
            self.move_tab_away(index, Some(ServerWindowId(target.id)), None, event_loop);
        }
        None
    }
}

#[cfg(test)]
mod tests;
