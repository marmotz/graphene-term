//! Pace of the analysis of a running command: its output is sent to a worker thread
//! again as it grows, at most every [`INTERVAL`] and one request at a time.

use std::time::{Duration, Instant};

/// Least time between two analyses of a running command.
pub const INTERVAL: Duration = Duration::from_millis(250);

/// `T` is what is analyzed: a text, or the lines of the output.
#[derive(Debug)]
pub struct LiveScan<T = String> {
    /// Bytes arrived since the last text was taken.
    changed: bool,
    /// The last data sent, `None` when it is to be sent again whatever it holds.
    sent: Option<T>,
    sent_at: Option<Instant>,
    in_flight: bool,
    /// The data the current result was read from.
    analyzed: T,
    /// When to look again, for bytes that arrived too soon after the last analysis.
    due: Option<Instant>,
}

impl<T: Default> Default for LiveScan<T> {
    fn default() -> Self {
        Self {
            changed: false,
            sent: Some(T::default()),
            sent_at: None,
            in_flight: false,
            analyzed: T::default(),
            due: None,
        }
    }
}

impl<T: Clone + PartialEq> LiveScan<T> {
    pub fn bytes_arrived(&mut self) {
        self.changed = true;
    }

    /// Whether the output is to be read now; otherwise [`Self::due`] tells when.
    pub fn ready(&mut self, now: Instant) -> bool {
        self.due = None;
        if !self.changed || self.in_flight {
            return false;
        }
        if let Some(next) = self.sent_at.map(|at| at + INTERVAL)
            && now < next
        {
            self.due = Some(next);
            return false;
        }
        true
    }

    /// Has the data sent again as soon as no analysis is in flight, even unchanged:
    /// what is done with it changed.
    pub fn invalidate(&mut self) {
        self.changed = true;
        self.sent = None;
        self.sent_at = None;
    }

    /// Takes the data of the output, read after [`Self::ready`]; returns it when it is
    /// to be analyzed, that is when it changed.
    pub fn send(&mut self, data: T, now: Instant) -> Option<T> {
        self.changed = false;
        if self.sent.as_ref() == Some(&data) {
            return None;
        }
        self.sent = Some(data.clone());
        self.sent_at = Some(now);
        self.in_flight = true;
        Some(data)
    }

    /// The analysis of the last text came back.
    pub fn answered(&mut self) {
        self.in_flight = false;
    }

    /// The result read from the last data is now the block's.
    pub fn keep(&mut self) {
        if let Some(sent) = &self.sent {
            self.analyzed.clone_from(sent);
        }
    }

    pub fn analyzed(&self) -> &T {
        &self.analyzed
    }

    pub fn due(&self) -> Option<Instant> {
        self.due
    }
}

#[cfg(test)]
mod tests;
