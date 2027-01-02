//! Rate limit of what reaches the desktop: a burst, then a steady rate. Pure, the time is
//! passed in.

use std::time::{Duration, Instant};

use crate::config::RateLimit;

/// Rounding allowed when counting the sends, so that one tried exactly at
/// [`Bucket::ready_at`] is not refused.
const TOLERANCE: f64 = 1e-6;

/// Sends already counted against a rate limit, forgotten at `per_second`.
///
/// Counting the sends made, not the ones left, lets a new bucket and a changed limit work
/// without any conversion.
#[derive(Debug, Default)]
pub struct Bucket {
    used: f64,
    updated: Option<Instant>,
}

impl Bucket {
    /// Counts one send at `now` if `limit` allows it.
    pub fn take(&mut self, limit: RateLimit, now: Instant) -> bool {
        if limit.per_second == 0.0 {
            return true;
        }
        let used = self.used_at(limit, now);
        if excess(used, limit) > 0.0 {
            return false;
        }
        self.used = used + 1.0;
        self.updated = Some(now);
        true
    }

    /// When the next send is allowed: `now` if it already is, `None` if too far to be
    /// represented.
    pub fn ready_at(&self, limit: RateLimit, now: Instant) -> Option<Instant> {
        let excess = excess(self.used_at(limit, now), limit);
        if limit.per_second == 0.0 || excess == 0.0 {
            return Some(now);
        }
        let wait = Duration::try_from_secs_f64(excess / f64::from(limit.per_second)).ok()?;
        // A wait rounded to zero would look like a send already allowed.
        now.checked_add(wait.max(Duration::from_nanos(1)))
    }

    /// The sends still counted at `now`.
    fn used_at(&self, limit: RateLimit, now: Instant) -> f64 {
        let elapsed = self
            .updated
            .map_or(Duration::ZERO, |updated| now.duration_since(updated));
        (self.used - elapsed.as_secs_f64() * f64::from(limit.per_second)).max(0.0)
    }
}

/// The sends to forget before one more fits in the burst of `limit`, 0 when it fits.
fn excess(used: f64, limit: RateLimit) -> f64 {
    let excess = used + 1.0 - f64::from(limit.burst_count);
    if excess <= TOLERANCE { 0.0 } else { excess }
}

/// The notifications of a pane: the latest one waits when the limit is reached.
#[derive(Debug, Default)]
pub struct Outbox {
    bucket: Bucket,
    /// Title and body of the waiting notification.
    pending: Option<(String, String)>,
}

impl Outbox {
    /// Puts a notification in the outbox, in place of the one still waiting.
    pub fn push(&mut self, title: String, body: String) {
        self.pending = Some((title, body));
    }

    /// Takes the title and body of the waiting notification, once the limit allows it.
    pub fn poll(&mut self, limit: RateLimit, now: Instant) -> Option<(String, String)> {
        if self.pending.is_some() && self.bucket.take(limit, now) {
            self.pending.take()
        } else {
            None
        }
    }

    /// Whether a notification is waiting to be sent.
    pub fn is_waiting(&self) -> bool {
        self.pending.is_some()
    }

    /// When the waiting notification is due, `None` when nothing waits.
    pub fn deadline(&self, limit: RateLimit, now: Instant) -> Option<Instant> {
        self.pending.as_ref()?;
        self.bucket.ready_at(limit, now)
    }

    /// Drops the waiting notification. The sends already made still count: looking at the
    /// pane does not open a new burst.
    pub fn clear(&mut self) {
        self.pending = None;
    }
}

#[cfg(test)]
mod tests;
