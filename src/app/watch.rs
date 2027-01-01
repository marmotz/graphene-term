//! Running a block on each file change, on the window side: the box asking what to
//! watch, what the watching threads tell and the runs of the panes.

use std::path::Path;

use crate::renderer::chrome::watch_box::{WatchBox, WatchOutcome};
use crate::terminal::pane::WatchStopped;
use crate::terminal::watch::End;
use crate::terminal::watch::files::Signal;
use crate::terminal::{PaneId, UserEvent};
use crate::timeline::BlockId;
use crate::timeline::rerun::Unavailable;

use super::toast::ToastNotice;
use super::{Overlay, Session};

impl Session {
    /// Asks what to watch to run block `block` of `target` again, of its last target
    /// block without one; a toast tells why it cannot be.
    pub(super) fn open_watch_box(&mut self, target: PaneId, block: Option<BlockId>) {
        let Some(pane) = self.workspace.pane(target) else {
            return;
        };
        let Some(block) = block.or_else(|| pane.rerun_target()) else {
            self.watch_refused(Unavailable::NoCommand);
            return;
        };
        if let Some(unavailable) = pane.watch_unavailable(block) {
            self.watch_refused(unavailable);
            return;
        }
        let directory = pane.watch_directory(block);
        let home = std::env::var_os("HOME").map(Into::into);
        let watch = WatchBox::new(target, block, directory, home);
        self.open_text_box(Overlay::Watch(Box::new(watch)));
    }

    /// Closes the box, then starts the watch asked for, if any.
    pub(super) fn watch_box_outcome(&mut self, outcome: WatchOutcome) {
        if !matches!(self.overlay, Some(Overlay::Watch(_))) {
            return;
        }
        self.overlay = None;
        self.text_box_closed();
        let WatchOutcome::Start {
            pane: id,
            block,
            root,
            patterns,
        } = outcome
        else {
            return;
        };
        let proxy = self.proxy.clone();
        let Some(pane) = self.workspace.pane_mut(id) else {
            return;
        };
        let started = pane.start_watch(block, root, patterns, move |watch, signal| {
            #[expect(
                clippy::let_underscore_must_use,
                reason = "the event loop may already be closed during shutdown"
            )]
            let _ = proxy.send_event(UserEvent::Watch(id, watch, signal));
        });
        match started {
            Ok(()) => {
                self.reset_blink();
                self.drive_watch(id);
            }
            Err(unavailable) => self.watch_refused(unavailable),
        }
    }

    /// Stops the watch of the pane `id`.
    pub(super) fn stop_watch(&mut self, id: PaneId) {
        if let Some(pane) = self.workspace.pane_mut(id) {
            pane.stop_watch();
            self.window.request_redraw();
            self.update_hover(false);
        }
    }

    /// What the thread of the watch `watch` of the pane `id` tells.
    pub(super) fn watch_signal(&mut self, id: PaneId, watch: u64, signal: Signal) {
        let Some(pane) = self.workspace.pane_mut(id) else {
            return;
        };
        // From a watch stopped since.
        if !pane.is_watch(watch) {
            return;
        }
        match signal {
            Signal::Ready => {}
            Signal::Changed => {
                pane.files_changed(watch);
                self.drive_watch(id);
            }
            Signal::Failed(end) => {
                pane.stop_watch();
                self.watch_ended(end);
            }
        }
    }

    /// Runs the watched command of the pane `id` when it is due, and tells why its watch
    /// ended.
    pub(super) fn drive_watch(&mut self, id: PaneId) {
        let Some(pane) = self.workspace.pane_mut(id) else {
            return;
        };
        match pane.drive_watch() {
            Ok(()) => {}
            Err(WatchStopped::Ended(end)) => self.watch_ended(end),
            Err(WatchStopped::Refused(unavailable)) => self.watch_refused(unavailable),
        }
    }

    fn watch_ended(&mut self, end: End) {
        log::warn!("the watch stopped: {end:?}");
        self.show_toast(ToastNotice::WatchEnded(end));
        self.window.request_redraw();
    }

    fn watch_refused(&mut self, unavailable: Unavailable) {
        log::warn!("the block is not watched: {unavailable:?}");
        self.show_toast(ToastNotice::BlockNotRerun(unavailable));
        self.window.request_redraw();
    }
}

/// Whether `path` is a directory, for [`WatchBox::key`].
pub(super) fn is_directory(path: &Path) -> bool {
    path.is_dir()
}
