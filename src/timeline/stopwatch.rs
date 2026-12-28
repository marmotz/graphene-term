//! The live duration of the running command: read at each capture of its pane, it tells
//! when the next second calls for a redraw.

use std::time::{Duration, Instant};

/// How long the command of a visible header bar had been running at `read_at`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stopwatch {
    elapsed: Duration,
    read_at: Instant,
}

impl Stopwatch {
    pub fn new(elapsed: Duration, read_at: Instant) -> Self {
        Self { elapsed, read_at }
    }

    /// The time read, in whole seconds: what the header bar shows.
    pub fn reading(self) -> Duration {
        Duration::from_secs(self.elapsed.as_secs())
    }

    fn elapsed_at(self, now: Instant) -> Duration {
        self.elapsed + now.saturating_duration_since(self.read_at)
    }

    /// Whether the second shown at `now` is no longer the one read.
    pub fn is_due(self, now: Instant) -> bool {
        self.elapsed_at(now).as_secs() != self.elapsed.as_secs()
    }

    /// When the second shown at `now` ends.
    pub fn next_second(self, now: Instant) -> Instant {
        let into = Duration::from_nanos(self.elapsed_at(now).subsec_nanos().into());
        now + (Duration::from_secs(1) - into)
    }
}

#[cfg(test)]
mod tests;
