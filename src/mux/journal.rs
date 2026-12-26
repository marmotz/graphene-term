//! Per-pane journal of the `graphene --mux` server: the raw output of a pane, kept so a
//! window that attaches later can replay it.
//!
//! The journal is a ring of raw bytes counted in **absolute offsets** since the
//! creation of the pane: the first byte the pane ever wrote is at offset 0, and an
//! offset keeps naming the same byte however much is forgotten before it.
//!
//! - [`Journal::trim`] forgets what lies before an offset. The window sends it when its
//!   timeline evicts a block, with the offset of the signal that opened the oldest block
//!   left, so replaying from there gives back exactly the blocks it kept.
//! - A hard cap (64 MiB by default) bounds the journal of panes that never trim: panes
//!   without shell integration and detached windows. Past it, the journal cuts at the
//!   first `\n` after the excess and is marked [truncated](Journal::is_truncated).
//! - [`Journal::patch`] replaces a range of bytes, so the window can rewrite a kitty image
//!   sent by file or shared memory (`t=t`, `t=s`) into its inline form (`t=d`) before
//!   the source disappears. The bytes after the range move by the change in length, and
//!   the window shifts its own byte count by the same amount, so both sides keep naming
//!   the same bytes.
//! - [`Journal::keep`] names the ranges to hold on to (the bookmarked blocks). When a
//!   trim or the cap forgets one, it moves to a kept [`Segment`] instead, so the journal
//!   is its segments, with holes between them, then the continuous range. Segments hold
//!   at most half the cap and count in it.

use std::collections::VecDeque;
use std::fmt;

/// Hard cap of a pane journal, attached or not.
pub const JOURNAL_CAP: usize = 64 * 1024 * 1024;

/// The raw output of one pane, from offset [`start`](Self::start) to
/// [`end`](Self::end).
#[derive(Debug, Clone)]
pub struct Journal {
    bytes: VecDeque<u8>,
    /// Absolute offset of `bytes[0]`.
    start: u64,
    cap: usize,
    truncated: bool,
    /// The ranges asked for by [`Journal::keep`], by start offset.
    protected: Vec<(u64, u64)>,
    /// The protected ranges already forgotten from `bytes`, oldest first.
    kept: VecDeque<Segment>,
}

/// A protected range kept apart from the continuous journal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    /// Absolute offset of `bytes[0]`.
    pub start: u64,
    pub bytes: Vec<u8>,
}

impl Segment {
    fn range(&self) -> (u64, u64) {
        (self.start, self.start + self.bytes.len() as u64)
    }
}

/// What a window replays to rebuild a pane: the journal from `from_offset` on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalSlice {
    pub from_offset: u64,
    /// The beginning of the stream was cut by the cap: the replay starts in the middle
    /// of the output and should reset the terminal first.
    pub truncated: bool,
    pub bytes: Vec<u8>,
}

/// Why a [`Journal::patch`] was refused. The journal is left untouched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatchError {
    /// `start` is after `end`.
    InvalidRange { start: u64, end: u64 },
    /// The range goes past the last byte received.
    OutOfRange {
        start: u64,
        end: u64,
        journal_start: u64,
        journal_end: u64,
    },
}

impl fmt::Display for PatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRange { start, end } => {
                write!(f, "patch range {start}..{end} is reversed")
            }
            Self::OutOfRange {
                start,
                end,
                journal_start,
                journal_end,
            } => write!(
                f,
                "patch range {start}..{end} is outside the journal {journal_start}..{journal_end}"
            ),
        }
    }
}

impl std::error::Error for PatchError {}

impl Default for Journal {
    fn default() -> Self {
        Self::new()
    }
}

impl Journal {
    /// An empty journal with the [`JOURNAL_CAP`] cap.
    pub fn new() -> Self {
        Self::with_cap(JOURNAL_CAP)
    }

    /// An empty journal holding at most `cap` bytes.
    pub fn with_cap(cap: usize) -> Self {
        Self {
            bytes: VecDeque::new(),
            start: 0,
            cap,
            truncated: false,
            protected: Vec::new(),
            kept: VecDeque::new(),
        }
    }

    /// Absolute offset of the oldest byte kept.
    pub fn start(&self) -> u64 {
        self.start
    }

    /// Absolute offset just after the last byte received: the offset the next byte of
    /// the pane will have.
    pub fn end(&self) -> u64 {
        self.start + self.bytes.len() as u64
    }

    /// Number of bytes kept.
    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    // Read by the tests; the server only replays and appends.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// The cap cut the beginning of what is kept: the journal no longer starts at the
    /// beginning of the pane or at a block the window kept.
    pub fn is_truncated(&self) -> bool {
        self.truncated
    }

    /// A journal of the [`JOURNAL_CAP`] cap holding `bytes` from the absolute offset
    /// `start`, as a server handed it over to the binary that replaces it.
    pub fn restore(start: u64, truncated: bool, bytes: Vec<u8>) -> Self {
        let mut journal = Self {
            bytes: bytes.into(),
            start,
            cap: JOURNAL_CAP,
            truncated,
            protected: Vec::new(),
            kept: VecDeque::new(),
        };
        journal.enforce_cap();
        journal
    }

    /// Gives a restored journal the protected ranges and segments of the one handed over.
    pub fn restore_kept(&mut self, protected: Vec<(u64, u64)>, kept: Vec<Segment>) {
        self.protected = protected;
        self.kept = kept.into();
        self.cap_kept();
        self.enforce_cap();
    }

    /// The ranges asked for by [`keep`](Self::keep).
    pub fn protected(&self) -> &[(u64, u64)] {
        &self.protected
    }

    /// The protected ranges forgotten from the continuous journal, oldest first.
    pub fn kept(&self) -> impl Iterator<Item = &Segment> {
        self.kept.iter()
    }

    /// Replaces the ranges to hold on to (absolute offsets, end excluded), and forgets
    /// the segments that are no longer among them. A range already forgotten does not
    /// come back.
    pub fn keep(&mut self, mut ranges: Vec<(u64, u64)>) {
        ranges.retain(|&(start, end)| start < end);
        ranges.sort_unstable();
        self.kept
            .retain(|segment| ranges.binary_search(&segment.range()).is_ok());
        self.protected = ranges;
    }

    /// The bytes kept, oldest first, in the two parts of the ring that holds them.
    pub fn as_slices(&self) -> (&[u8], &[u8]) {
        self.bytes.as_slices()
    }

    /// Records output of the pane, then applies the cap.
    pub fn append(&mut self, bytes: &[u8]) {
        self.bytes.extend(bytes);
        self.enforce_cap();
    }

    /// Forgets every byte before `offset`. An offset already forgotten does nothing; an
    /// offset past the end forgets everything up to the end.
    ///
    /// The window trims at the start of the oldest block it keeps, a clean point to
    /// replay from, so a trim that is not stale clears the [truncated](Self::is_truncated)
    /// mark.
    pub fn trim(&mut self, offset: u64) {
        if offset < self.start {
            return;
        }
        let count = (offset - self.start).min(self.bytes.len() as u64) as usize;
        self.forget(count);
        self.truncated = false;
    }

    /// Replaces the bytes of `start..end` (absolute offsets) with `bytes`. The bytes
    /// after the range move by `bytes.len() - (end - start)`, and so does
    /// [`end`](Self::end). The cap applies afterwards.
    ///
    /// A range already forgotten, in whole or in part, still moves the bytes after it:
    /// the window shifted its own count when it sent the patch, so both sides keep
    /// naming the same bytes. What is left of the range is forgotten too.
    pub fn patch(&mut self, start: u64, end: u64, bytes: &[u8]) -> Result<(), PatchError> {
        if start > end {
            return Err(PatchError::InvalidRange { start, end });
        }
        if end > self.end() {
            return Err(PatchError::OutOfRange {
                start,
                end,
                journal_start: self.start,
                journal_end: self.end(),
            });
        }
        let new_len = bytes.len() as u64;
        if start < self.start {
            // The byte at `end` moves to `start + new_len`.
            let left = end.saturating_sub(self.start) as usize;
            self.bytes.drain(..left);
            self.start = self.start.max(end) - end + start + new_len;
            return Ok(());
        }
        let from = (start - self.start) as usize;
        let to = (end - self.start) as usize;
        let tail = self.bytes.split_off(to);
        self.bytes.truncate(from);
        self.bytes.extend(bytes);
        self.bytes.extend(tail);
        self.enforce_cap();
        Ok(())
    }

    /// The bytes from `offset` to the end. An offset already forgotten reads from
    /// [`start`](Self::start), an offset past the end reads nothing.
    pub fn read_from(&self, offset: u64) -> JournalSlice {
        let from_offset = offset.clamp(self.start, self.end());
        let skip = (from_offset - self.start) as usize;
        JournalSlice {
            from_offset,
            truncated: self.truncated,
            bytes: self.bytes.range(skip..).copied().collect(),
        }
    }

    /// The whole journal, what a window replays when it attaches.
    pub fn replay(&self) -> JournalSlice {
        self.read_from(self.start)
    }

    /// Past the cap, segments included, forgets the excess and up to the first `\n` after it, so the replay
    /// starts on a new line. Without a `\n` after the excess, forgets the excess alone so
    /// the cap stays hard.
    fn enforce_cap(&mut self) {
        // Forgetting may move protected bytes to the segments, which leaves less room.
        loop {
            let room = self.cap - self.kept_len();
            let Some(excess) = self.bytes.len().checked_sub(room).filter(|&n| n > 0) else {
                return;
            };
            let count = self
                .bytes
                .range(excess..)
                .position(|&b| b == b'\n')
                .map_or(excess, |newline| excess + newline + 1);
            self.forget(count);
            self.truncated = true;
        }
    }

    /// Forgets the first `count` bytes of the continuous journal. The protected ranges
    /// among them are copied to the segments; a cut in the middle of one is pushed back
    /// to its end. A range that no segment can hold, being already cut or larger than
    /// their share of the cap, is forgotten like the rest.
    fn forget(&mut self, count: usize) {
        let mut cut = self.start + count as u64;
        for &(start, end) in &self.protected {
            if start >= cut {
                break;
            }
            if start < self.start || end > self.end() || end - start > self.kept_cap() as u64 {
                continue;
            }
            let from = (start - self.start) as usize;
            let to = (end - self.start) as usize;
            self.kept.push_back(Segment {
                start,
                bytes: self.bytes.range(from..to).copied().collect(),
            });
            cut = cut.max(end);
        }
        self.bytes.drain(..(cut - self.start) as usize);
        self.start = cut;
        self.cap_kept();
    }

    /// The share of the cap the segments can take.
    fn kept_cap(&self) -> usize {
        self.cap / 2
    }

    fn kept_len(&self) -> usize {
        self.kept.iter().map(|segment| segment.bytes.len()).sum()
    }

    /// Forgets the oldest segments past their share of the cap.
    fn cap_kept(&mut self) {
        while self.kept_len() > self.kept_cap() {
            self.kept.pop_front();
        }
    }
}

#[cfg(test)]
mod tests;
