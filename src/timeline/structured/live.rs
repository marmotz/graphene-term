//! Pace of the analysis of a running command: its output is sent to the `structured`
//! thread again as it grows, at most every [`INTERVAL`] and one request at a time.

use std::time::{Duration, Instant};

/// Least time between two analyses of a running command.
pub const INTERVAL: Duration = Duration::from_millis(250);

#[derive(Debug, Default)]
pub struct LiveScan {
    /// Bytes arrived since the last text was taken.
    changed: bool,
    /// The last text sent.
    sent: String,
    sent_at: Option<Instant>,
    in_flight: bool,
    /// The text the current data was read from.
    analyzed: String,
    /// When to look again, for bytes that arrived too soon after the last analysis.
    due: Option<Instant>,
}

impl LiveScan {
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

    /// Takes the text of the output, read after [`Self::ready`]; returns it when it is
    /// to be analyzed, that is when it changed.
    pub fn send(&mut self, text: String, now: Instant) -> Option<String> {
        self.changed = false;
        if text.is_empty() || text == self.sent {
            return None;
        }
        self.sent.clone_from(&text);
        self.sent_at = Some(now);
        self.in_flight = true;
        Some(text)
    }

    /// The analysis of the last text came back.
    pub fn answered(&mut self) {
        self.in_flight = false;
    }

    /// The data read from the last text is now the block's.
    pub fn keep(&mut self) {
        self.analyzed.clone_from(&self.sent);
    }

    pub fn analyzed(&self) -> &str {
        &self.analyzed
    }

    pub fn due(&self) -> Option<Instant> {
        self.due
    }
}

#[cfg(test)]
mod tests;
