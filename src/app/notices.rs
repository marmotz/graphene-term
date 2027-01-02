//! Desktop notifications of a session: the notices of the panes, their unseen counts
//! and the window's badge.

use std::time::Instant;

use crate::config::RateLimit;
use crate::platform::notifications::backend::{Command as NotificationCommand, Notifier};
use crate::platform::notifications::limit::Outbox;
use crate::platform::notifications::{self, Notice};
use crate::terminal::PaneId;
use crate::terminal::pane::Pane;

use super::application::earliest;
use super::{Session, presentation};

impl Session {
    /// Raises `notice` from the pane `id` when the configuration wants it and the user
    /// is not looking at that pane: one more unseen notice for the pane, and its
    /// notification, at once or when the rate limit allows it (see
    /// [`Self::notices_tick`]). While notifications are muted (see
    /// [`Self::notifications_muted`]), the notice is only counted.
    pub(super) fn notify(&mut self, id: PaneId, notice: Notice) {
        if !notifications::wanted(&notice, &self.notifications)
            || notifications::watched(self.focused, self.workspace.active_pane_id(), id)
        {
            return;
        }
        let muted = self.notifications_muted();
        let title = self.workspace.pane_title(id);
        let Some(pane) = self.workspace.pane_mut(id) else {
            return;
        };
        if notifications::superseded(&notice, pane.unseen()) {
            return;
        }
        pane.add_unseen();
        let (title, body) = notifications::content(&notice, title.as_deref(), self.lang);
        let now = Instant::now();
        if !muted {
            // A desktop notification shows on the screen too.
            let mask = presentation::screen_mask(self.presentation.as_ref());
            let (title, body): (String, String) = (title.into(), body.into());
            pane.outbox.push(
                mask.text(&title).into_owned(),
                mask.text(&body).into_owned(),
            );
            let limit = self.notifications.rate_limit;
            send_due(&mut pane.outbox, id, &self.notifier, limit, now);
        }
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

    /// The count the badge should show: the unseen notices of every pane, held down to
    /// the count shown while notifications are muted.
    fn badge_total(&self) -> u32 {
        let total = self.total_unseen();
        if self.notifications_muted() {
            self.badge.capped(total)
        } else {
            total
        }
    }

    /// Sends the unseen notices of every pane to the badge of the window's icon, when
    /// their total changed and the rate limit allows it.
    pub(super) fn sync_badge(&mut self, now: Instant) {
        let total = self.badge_total();
        let limit = self.notifications.rate_limit;
        if let Some(command) = self.badge.sync(total, limit, now) {
            self.notifier.send(command);
        }
    }

    /// Starts or stops muting, after the presentation mode or its configuration changed:
    /// the waiting notifications are dropped, also when secrets start to be masked as
    /// they were written in clear, and the badge catches up with the counts
    /// once notifications are no longer muted.
    pub(super) fn apply_notification_mute(&mut self) {
        if self.notifications_muted() || self.screen_mask().known().is_some() {
            self.drop_waiting_notifications();
        }
        self.sync_badge(Instant::now());
    }

    /// Drops the notifications held back by the rate limit: nothing is sent later.
    fn drop_waiting_notifications(&mut self) {
        // Only the waiting panes are borrowed mutably, which drops their cached frame.
        let waiting: Vec<PaneId> = self
            .workspace
            .panes()
            .filter(|(_, pane)| pane.outbox.is_waiting())
            .map(|(id, _)| id)
            .collect();
        for id in waiting {
            if let Some(pane) = self.workspace.pane_mut(id) {
                pane.outbox.clear();
            }
        }
    }

    /// Sends the notifications and the badge held back by the rate limit that are now due.
    /// Returns when the next one is, `None` when nothing waits.
    pub(super) fn notices_tick(&mut self, now: Instant) -> Option<Instant> {
        // A tab moved here from another window may bring one.
        if self.notifications_muted() {
            self.drop_waiting_notifications();
        }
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
                send_due(&mut pane.outbox, id, &self.notifier, limit, now);
            }
        }
        self.sync_badge(now);
        earliest(
            deadline,
            self.badge.deadline(self.badge_total(), limit, now),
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

/// Sends the notification waiting in the `outbox` of `pane` to the desktop, once `limit`
/// allows it.
fn send_due(
    outbox: &mut Outbox,
    pane: PaneId,
    notifier: &Notifier,
    limit: RateLimit,
    now: Instant,
) {
    if let Some((title, body)) = outbox.poll(limit, now) {
        notifier.send(NotificationCommand::Show { pane, title, body });
    }
}
