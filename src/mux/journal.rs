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
mod tests {
    use super::*;

    #[test]
    fn offsets_count_from_the_creation_of_the_pane() {
        let mut journal = Journal::new();
        assert_eq!((journal.start(), journal.end()), (0, 0));
        assert!(journal.is_empty());

        journal.append(b"hello ");
        journal.append(b"world");
        assert_eq!((journal.start(), journal.end()), (0, 11));
        assert_eq!(journal.len(), 11);
        assert!(!journal.is_truncated());
    }

    #[test]
    fn read_from_an_offset_returns_the_rest() {
        let mut journal = Journal::new();
        journal.append(b"hello world");

        let slice = journal.read_from(6);
        assert_eq!(slice.from_offset, 6);
        assert_eq!(slice.bytes, b"world");
        assert!(!slice.truncated);

        assert_eq!(journal.read_from(11).bytes, b"");
        let past_end = journal.read_from(50);
        assert_eq!((past_end.from_offset, past_end.bytes.len()), (11, 0));
        assert_eq!(journal.replay().bytes, b"hello world");
    }

    #[test]
    fn trim_forgets_before_the_offset_and_keeps_absolute_offsets() {
        let mut journal = Journal::new();
        journal.append(b"block one\nblock two\n");
        journal.trim(10);
        assert_eq!((journal.start(), journal.end()), (10, 20));
        assert_eq!(journal.replay().bytes, b"block two\n");
        assert_eq!(journal.replay().from_offset, 10);

        // An offset already forgotten reads from the start.
        assert_eq!(journal.read_from(3).from_offset, 10);

        // New output keeps counting from the absolute end.
        journal.append(b"three");
        assert_eq!(journal.end(), 25);
        assert_eq!(journal.read_from(20).bytes, b"three");
    }

    #[test]
    fn stale_and_excessive_trims() {
        let mut journal = Journal::new();
        journal.append(b"0123456789");
        journal.trim(4);
        journal.trim(2);
        assert_eq!(journal.start(), 4);

        journal.trim(100);
        assert_eq!((journal.start(), journal.end()), (10, 10));
        assert!(journal.is_empty());
        journal.append(b"ab");
        assert_eq!((journal.start(), journal.end()), (10, 12));
    }

    #[test]
    fn cap_cuts_at_the_first_newline_after_the_excess() {
        let mut journal = Journal::with_cap(10);
        journal.append(b"abc\ndef\ngh");
        assert!(!journal.is_truncated());

        // 13 bytes: excess of 3 ("abc"), first `\n` after it is at index 3.
        journal.append(b"ijk");
        assert!(journal.is_truncated());
        assert_eq!(journal.start(), 4);
        assert_eq!(journal.replay().bytes, b"def\nghijk");
        assert!(journal.replay().truncated);
        assert_eq!(journal.end(), 13);
    }

    #[test]
    fn cap_skips_a_partial_line_up_to_the_next_newline() {
        let mut journal = Journal::with_cap(8);
        journal.append(b"line one\nline two\n");
        // Excess of 10 ("line one\nl"), next `\n` ends "ine two".
        assert_eq!(journal.start(), 18);
        assert!(journal.is_empty());
        assert!(journal.is_truncated());

        journal.append(b"next");
        assert_eq!(journal.replay().bytes, b"next");
    }

    #[test]
    fn cap_without_newline_forgets_the_excess_only() {
        let mut journal = Journal::with_cap(4);
        journal.append(b"abcdefgh");
        assert_eq!(journal.start(), 4);
        assert_eq!(journal.replay().bytes, b"efgh");
        assert_eq!(journal.len(), 4);
        assert!(journal.is_truncated());
    }

    #[test]
    fn default_cap_is_64_mib() {
        assert_eq!(JOURNAL_CAP, 64 << 20);
        let mut journal = Journal::new();
        journal.append(&vec![b'x'; JOURNAL_CAP]);
        assert!(!journal.is_truncated());
        journal.append(b"\nmore");
        assert!(journal.is_truncated());
        assert_eq!(journal.replay().bytes, b"more");
    }

    #[test]
    fn a_trim_after_a_cut_clears_truncated() {
        let mut journal = Journal::with_cap(4);
        journal.append(b"ab\ncdef");
        assert!(journal.is_truncated());
        let start = journal.start();

        journal.trim(start - 1);
        assert!(journal.is_truncated(), "a stale trim keeps the mark");

        journal.trim(start + 1);
        assert!(!journal.is_truncated());
        assert_eq!(journal.replay().bytes, b"def");
    }

    #[test]
    fn patch_replaces_a_range_and_shifts_what_follows() {
        let mut journal = Journal::new();
        journal.append(b"before\x1b_Gt=t;path\x1b\\after");
        let (start, end) = (6, 6 + 13);
        assert_eq!(
            &journal.read_from(start).bytes[..13],
            b"\x1b_Gt=t;path\x1b\\"
        );

        journal
            .patch(start, end, b"\x1b_Gt=d;aW1hZ2UgZGF0YQ==\x1b\\")
            .unwrap();
        assert_eq!(
            journal.replay().bytes,
            b"before\x1b_Gt=d;aW1hZ2UgZGF0YQ==\x1b\\after"
        );
        // The patch is 12 bytes longer: "after" moved by 12.
        assert_eq!(journal.end(), 24 + 12);
        assert_eq!(journal.read_from(end + 12).bytes, b"after");

        journal.append(b"!");
        assert_eq!(journal.read_from(journal.end() - 1).bytes, b"!");
    }

    #[test]
    fn patch_can_shrink_insert_or_remove() {
        let mut journal = Journal::new();
        journal.append(b"0123456789");

        journal.patch(2, 6, b"x").unwrap();
        assert_eq!(journal.replay().bytes, b"01x6789");

        journal.patch(1, 1, b"++").unwrap();
        assert_eq!(journal.replay().bytes, b"0++1x6789");

        journal.patch(0, 3, b"").unwrap();
        assert_eq!(journal.replay().bytes, b"1x6789");
        assert_eq!(journal.end(), 6);

        journal.patch(6, 6, b"end").unwrap();
        assert_eq!(journal.replay().bytes, b"1x6789end");
    }

    #[test]
    fn patch_after_a_trim_uses_absolute_offsets() {
        let mut journal = Journal::new();
        journal.append(b"0123456789");
        journal.trim(5);
        journal.patch(7, 9, b"ab").unwrap();
        assert_eq!(journal.replay().bytes, b"56ab9");
        assert_eq!(journal.start(), 5);
    }

    #[test]
    fn patch_refuses_ranges_past_the_end_or_reversed() {
        let mut journal = Journal::new();
        journal.append(b"0123456789");
        journal.trim(4);

        assert_eq!(
            journal.patch(8, 12, b"x"),
            Err(PatchError::OutOfRange {
                start: 8,
                end: 12,
                journal_start: 4,
                journal_end: 10,
            })
        );
        assert_eq!(
            journal.patch(7, 5, b"x"),
            Err(PatchError::InvalidRange { start: 7, end: 5 })
        );
        assert_eq!(journal.replay().bytes, b"456789");
        assert_eq!(journal.start(), 4);
    }

    #[test]
    fn patch_of_a_range_partly_forgotten_drops_its_rest_and_shifts_what_follows() {
        let mut journal = Journal::new();
        journal.append(b"0123456789");
        journal.trim(4);
        // "6" was at offset 6; the patch grows 2..6 to 6 bytes: it moves to 8.
        journal.patch(2, 6, b"abcdef").unwrap();
        assert_eq!(journal.replay().bytes, b"6789");
        assert_eq!(journal.start(), 8);
        assert_eq!(journal.end(), 12);
        assert!(!journal.is_truncated());
    }

    #[test]
    fn patch_of_a_range_forgotten_shifts_what_follows() {
        let mut journal = Journal::new();
        journal.append(b"0123456789");
        journal.trim(6);
        // Shrinks 1..3 to 1 byte: everything kept moves back by 1.
        journal.patch(1, 3, b"x").unwrap();
        assert_eq!(journal.replay().bytes, b"6789");
        assert_eq!(journal.start(), 5);
        journal.append(b"A");
        assert_eq!(journal.read_from(9).bytes, b"A");
    }

    #[test]
    fn patch_growing_past_the_cap_cuts_the_front() {
        let mut journal = Journal::with_cap(10);
        journal.append(b"ab\ncdefgh");
        journal.patch(5, 7, b"XXXX").unwrap();
        // "ab\ncdXXXXgh" is 11 bytes: excess of 1, first `\n` after it ends "ab\n".
        assert!(journal.is_truncated());
        assert_eq!(journal.start(), 3);
        assert_eq!(journal.replay().bytes, b"cdXXXXgh");
    }

    /// A journal of the lines `one`, `two`, `three` and `four`, `two` being protected.
    fn with_a_protected_line(cap: usize) -> Journal {
        let mut journal = Journal::with_cap(cap);
        journal.append(b"one\ntwo\nthree\nfour\n");
        journal.keep(vec![(4, 8)]);
        journal
    }

    fn segments(journal: &Journal) -> Vec<(u64, &[u8])> {
        journal
            .kept()
            .map(|segment| (segment.start, segment.bytes.as_slice()))
            .collect()
    }

    #[test]
    fn trim_keeps_the_protected_ranges_apart() {
        let mut journal = with_a_protected_line(1024);
        assert!(segments(&journal).is_empty());
        journal.trim(14);
        assert_eq!(segments(&journal), [(4, b"two\n".as_slice())]);
        assert_eq!(journal.replay().from_offset, 14);
        assert_eq!(journal.replay().bytes, b"four\n");

        // A later trim leaves the segment alone.
        journal.trim(19);
        assert_eq!(segments(&journal), [(4, b"two\n".as_slice())]);
    }

    #[test]
    fn a_trim_in_the_middle_of_a_protected_range_cuts_at_its_end() {
        let mut journal = with_a_protected_line(1024);
        journal.trim(6);
        assert_eq!(journal.start(), 8);
        assert_eq!(segments(&journal), [(4, b"two\n".as_slice())]);
        assert_eq!(journal.replay().bytes, b"three\nfour\n");
    }

    #[test]
    fn the_cap_keeps_the_protected_ranges_and_counts_them() {
        let mut journal = with_a_protected_line(20);
        journal.append(b"five\n");
        assert!(journal.is_truncated());
        assert_eq!(segments(&journal), [(4, b"two\n".as_slice())]);
        assert_eq!(journal.replay().bytes, b"three\nfour\nfive\n");

        journal.append(b"six\n");
        assert_eq!(journal.replay().bytes, b"four\nfive\nsix\n");
        assert!(journal.len() + 4 <= 20);
    }

    #[test]
    fn segments_hold_half_the_cap_and_the_oldest_goes_first() {
        let mut journal = Journal::with_cap(16);
        journal.append(b"aaa\nbbb\nccc\n");
        journal.keep(vec![(8, 12), (0, 4), (4, 8)]);
        journal.trim(12);
        assert_eq!(
            segments(&journal),
            [(4, b"bbb\n".as_slice()), (8, b"ccc\n".as_slice())]
        );
    }

    #[test]
    fn a_range_that_cannot_be_held_is_forgotten_like_the_rest() {
        let mut journal = Journal::with_cap(10);
        journal.append(b"abcdefgh\n");
        // Larger than half the cap.
        journal.keep(vec![(0, 8)]);
        journal.trim(2);
        assert_eq!(journal.start(), 2);
        // Already cut.
        journal.keep(vec![(0, 4)]);
        journal.trim(6);
        assert_eq!(journal.start(), 6);
        assert!(segments(&journal).is_empty());
    }

    #[test]
    fn keep_drops_the_segments_no_longer_asked_for() {
        let mut journal = with_a_protected_line(1024);
        journal.keep(vec![(4, 8), (8, 14)]);
        journal.trim(19);
        journal.keep(vec![(8, 14)]);
        assert_eq!(segments(&journal), [(8, b"three\n".as_slice())]);
        journal.keep(Vec::new());
        assert!(segments(&journal).is_empty());
    }

    #[test]
    fn patch_after_a_segment_leaves_it_alone() {
        let mut journal = with_a_protected_line(1024);
        journal.trim(8);
        journal.patch(14, 18, b"FOUR!!").unwrap();
        assert_eq!(segments(&journal), [(4, b"two\n".as_slice())]);
        assert_eq!(journal.replay().bytes, b"three\nFOUR!!\n");
    }
}
