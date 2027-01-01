//! The private mode of a pane: the commands run while it was on are kept out of the block
//! history. It is remembered as stretches of the pane's output, so that a later window
//! replaying the journal still knows which commands were private.

use serde::{Deserialize, Serialize};

/// A stretch of the pane's output, in absolute offsets, during which the pane was private.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrivateSpan {
    pub from: u64,
    /// `None` while the mode is still on.
    pub to: Option<u64>,
}

/// Whether the mode is on at the end of `spans`.
pub fn is_on(spans: &[PrivateSpan]) -> bool {
    spans.last().is_some_and(|span| span.to.is_none())
}

/// The private stretches of one pane.
#[derive(Debug, Default)]
pub struct Privacy {
    spans: Vec<PrivateSpan>,
    /// Spans were given back and the output they refer to is not replayed yet: the
    /// offset the timeline is at is not the present one.
    awaiting_replay: bool,
    /// The mode asked for meanwhile, applied once the replay ends.
    pending: Option<bool>,
}

impl Privacy {
    /// Turns the mode `on` or off at `offset`, the end of the output applied so far.
    /// While `replaying` past output, it waits for the replay to end.
    pub fn set(&mut self, on: bool, offset: u64, replaying: bool) {
        if replaying || self.awaiting_replay {
            self.pending = Some(on);
        } else if on != is_on(&self.spans) {
            if on {
                self.spans.push(PrivateSpan {
                    from: offset,
                    to: None,
                });
            } else if let Some(last) = self.spans.last_mut() {
                last.to = Some(offset);
            }
        }
    }

    /// Gives back the spans saved by an earlier window, before it replays the output.
    pub fn restore(&mut self, spans: Vec<PrivateSpan>) {
        self.awaiting_replay = !spans.is_empty();
        self.spans = spans;
    }

    /// The replay ended at `offset`, the present.
    pub fn replay_ended(&mut self, offset: u64) {
        self.awaiting_replay = false;
        if let Some(on) = self.pending.take() {
            self.set(on, offset, false);
        }
    }

    /// The spans to keep for a later window. A mode turned on which still waits for the
    /// end of a replay is kept from `offset`.
    pub fn saved(&self, offset: u64) -> Vec<PrivateSpan> {
        let mut spans = self.spans.clone();
        if self.pending == Some(true) && !is_on(&spans) {
            spans.push(PrivateSpan {
                from: offset,
                to: None,
            });
        }
        spans
    }

    /// Moves the spans with the output they refer to: `moved` gives the offset a byte
    /// has now, once some of the output was removed.
    pub fn shift(&mut self, moved: impl Fn(u64) -> u64) {
        for span in &mut self.spans {
            span.from = moved(span.from);
            span.to = span.to.map(&moved);
        }
    }

    /// Whether the mode was on at any time while a command ran, from the offset `start`
    /// of its start to the offset `end` of its end.
    pub fn covers(&self, start: u64, end: u64) -> bool {
        self.spans
            .iter()
            .any(|span| span.from < end && span.to.is_none_or(|to| to >= start))
    }
}

#[cfg(test)]
mod tests;
