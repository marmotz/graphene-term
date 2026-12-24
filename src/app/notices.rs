//! Desktop notifications of a session: the notices of the panes, their unseen counts
//! and the window's badge.

use std::time::Instant;

use crate::config::RateLimit;
use crate::platform::notifications::backend::{Command as NotificationCommand, Notifier};
use crate::platform::notifications::{self, Notice};
use crate::terminal::PaneId;
use crate::terminal::pane::Pane;

use super::Session;
use super::application::earliest;

impl Session {
    /// Raises `notice` from the pane `id` when the configuration wants it and the user
    /// is not looking at that pane: one more unseen notice for the pane, and its
    /// notification, at once or when the rate limit allows it (see
    /// [`Self::notices_tick`]).
    pub(super) fn notify(&mut self, id: PaneId, notice: Notice) {
        if !notifications::wanted(&notice, &self.notifications)
            || notifications::watched(self.focused, self.workspace.active_pane_id(), id)
        {
            return;
        }
        let title = self.workspace.pane_title(id);
        let Some(pane) = self.workspace.pane_mut(id) else {
            return;
        };
        if notifications::superseded(&notice, pane.unseen()) {
            return;
        }
        pane.add_unseen();
        let (title, body) = notifications::content(&notice, title.as_deref(), self.lang);
        pane.outbox.push(title.into(), body.into());
        let now = Instant::now();
        send_due(pane, &self.notifier, self.notifications.rate_limit, now);
        self.sync_badge(now);
        // The counts are drawn on the tab and pane bars.
        self.window.request_redraw();
    }

    /// Resets the unseen notices of the active pane when the window has the focus: the
    /// user is now looking at it.
    pub(super) fn clear_watched(&mut self) {
        if self.focused
            && let Some(id) = self.workspace.active_pane_id()
        {
            self.clear_unseen(id);
        }
    }

    /// Resets the unseen notices of the pane `id` and closes its notification.
    fn clear_unseen(&mut self, id: PaneId) {
        let Some(command) = self.workspace.pane_mut(id).and_then(Pane::clear_unseen) else {
            return;
        };
        self.notifier.send(command);
        self.sync_badge(Instant::now());
        self.window.request_redraw();
    }

    /// The unseen notices of every pane.
    fn total_unseen(&self) -> u32 {
        self.workspace
            .panes()
            .map(|(_, pane)| pane.unseen())
            .fold(0, u32::saturating_add)
    }

    /// Sends the unseen notices of every pane to the badge of the window's icon, when
    /// their total changed and the rate limit allows it.
    pub(super) fn sync_badge(&mut self, now: Instant) {
        let total = self.total_unseen();
        let limit = self.notifications.rate_limit;
        if let Some(command) = self.badge.sync(total, limit, now) {
            self.notifier.send(command);
        }
    }

    /// Sends the notifications and the badge held back by the rate limit that are now due.
    /// Returns when the next one is, `None` when nothing waits.
    pub(super) fn notices_tick(&mut self, now: Instant) -> Option<Instant> {
        let limit = self.notifications.rate_limit;
        // Only the due panes are borrowed mutably, which drops their cached frame.
        let mut deadline = None;
        let mut due = Vec::new();
        for (id, pane) in self.workspace.panes() {
            match pane.outbox.deadline(limit, now) {
                Some(at) if at <= now => due.push(id),
                at => deadline = earliest(deadline, at),
            }
        }
        for id in due {
            if let Some(pane) = self.workspace.pane_mut(id) {
                send_due(pane, &self.notifier, limit, now);
            }
        }
        self.sync_badge(now);
        earliest(
            deadline,
            self.badge.deadline(self.total_unseen(), limit, now),
        )
    }

    /// The user clicked the notification of the pane `id`: shows that pane, if still
    /// open, and brings the window forward.
    pub(super) fn notification_clicked(&mut self, id: PaneId) {
        if self.workspace.pane(id).is_some() {
            self.focus_pane(id);
            self.clear_unseen(id);
        }
        self.window.focus_window();
    }
}

/// Sends the notification waiting in `pane` to the desktop, once `limit` allows it.
fn send_due(pane: &mut Pane, notifier: &Notifier, limit: RateLimit, now: Instant) {
    if let Some((title, body)) = pane.outbox.poll(limit, now) {
        notifier.send(NotificationCommand::Show {
            pane: pane.id,
            title,
            body,
        });
    }
}
