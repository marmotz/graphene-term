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
