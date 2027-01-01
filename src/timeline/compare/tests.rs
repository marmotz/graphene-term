use std::time::Instant;

use super::{Comparison, Row, compare, compare_until};

fn numbered(count: usize) -> Vec<String> {
    (0..count).map(|i| format!("line {i}")).collect()
}

fn equal(old: usize, new: usize) -> Row {
    Row::Equal { old, new }
}

/// The changed parts of the only modified row of two lines.
fn changed<'a>(old: &'a str, new: &'a str) -> (Vec<&'a str>, Vec<&'a str>) {
    match compare(&[old], &[new]).rows.as_slice() {
        [
            Row::Modified {
                old_changes,
                new_changes,
                ..
            },
        ] => (
            old_changes.iter().map(|r| &old[r.clone()]).collect(),
            new_changes.iter().map(|r| &new[r.clone()]).collect(),
        ),
        rows => panic!("not one modified row: {rows:?}"),
    }
}

#[test]
fn identical_outputs_have_no_difference_and_fold_entirely() {
    let lines = numbered(5);
    let comparison = compare(&lines, &lines);
    assert_eq!(
        comparison.rows,
        (0..5).map(|i| equal(i, i)).collect::<Vec<_>>()
    );
    assert!(comparison.differences.is_empty());
    assert_eq!(comparison.folds, vec![0..5]);
}

#[test]
fn empty_outputs_give_nothing() {
    assert_eq!(
        compare::<&str>(&[], &[]),
        Comparison {
            rows: Vec::new(),
            differences: Vec::new(),
            folds: Vec::new(),
        }
    );
}

#[test]
fn trailing_blanks_are_not_compared() {
    let comparison = compare(&["same  ", "also\t"], &["same", "also"]);
    assert!(comparison.differences.is_empty());
}

#[test]
fn added_and_removed_lines_keep_the_index_of_their_side() {
    let comparison = compare(&["a", "b", "c"], &["a", "c", "d"]);
    assert_eq!(
        comparison.rows,
        vec![
            equal(0, 0),
            Row::Removed { old: 1 },
            equal(2, 1),
            Row::Added { new: 2 },
        ]
    );
    assert_eq!(comparison.differences, vec![1..2, 3..4]);
}

#[test]
fn replaced_lines_are_paired_in_order() {
    let comparison = compare(
        &["test alpha ... ok", "test beta ... ok"],
        &["test alpha ... FAILED", "test beta ... FAILED", "extra"],
    );
    assert!(matches!(
        comparison.rows.as_slice(),
        [
            Row::Modified { old: 0, new: 0, .. },
            Row::Modified { old: 1, new: 1, .. },
            Row::Added { new: 2 },
        ]
    ));
    assert_eq!(comparison.differences, vec![0..3]);
}

#[test]
fn lines_too_different_are_removed_then_added_without_highlight() {
    let comparison = compare(&["aaaa", "bbbb"], &["cccc", "dddd"]);
    assert_eq!(
        comparison.rows,
        vec![
            Row::Removed { old: 0 },
            Row::Removed { old: 1 },
            Row::Added { new: 0 },
            Row::Added { new: 1 },
        ]
    );
}

#[test]
fn the_ratio_of_two_fifths_is_still_a_modification() {
    assert!(matches!(
        compare(&["abxxx"], &["abyyy"]).rows.as_slice(),
        [Row::Modified { .. }]
    ));
    assert_eq!(compare(&["axxxx"], &["ayyyy"]).rows.len(), 2);
}

#[test]
fn a_modified_line_between_unrelated_ones_keeps_the_order() {
    let comparison = compare(
        &["aaaa", "count: 12", "bbbb"],
        &["cccc", "count: 13", "dddd"],
    );
    assert!(matches!(
        comparison.rows.as_slice(),
        [
            Row::Removed { old: 0 },
            Row::Added { new: 0 },
            Row::Modified { old: 1, new: 1, .. },
            Row::Removed { old: 2 },
            Row::Added { new: 2 },
        ]
    ));
}

#[test]
fn changed_characters_are_byte_ranges_of_each_line() {
    assert_eq!(changed("total 12", "total 15"), (vec!["2"], vec!["5"]));
    assert_eq!(
        changed("état: prêt à été", "état: prêt à hiver"),
        (vec!["été"], vec!["hiver"])
    );
    assert_eq!(changed("version 1", "version 10"), (vec![], vec!["0"]));
}

#[test]
fn identical_stretches_are_folded_but_three_context_lines() {
    let old = numbered(30);
    let mut new = old.clone();
    new[10] = "other 10".into();
    new[20] = "other 20".into();
    let comparison = compare(&old, &new);
    assert_eq!(comparison.differences, vec![10..11, 20..21]);
    assert_eq!(comparison.folds, vec![0..7, 14..17, 24..30]);
}

#[test]
fn a_single_identical_line_or_less_is_not_folded() {
    let old = numbered(16);
    let mut new = old.clone();
    // 4 lines before, 7 between the two differences, 3 after.
    new[4] = "other 4".into();
    new[12] = "other 12".into();
    assert!(compare(&old, &new).folds.is_empty());
}

#[test]
fn past_the_deadline_every_line_is_still_reported() {
    let old = numbered(200);
    let new: Vec<String> = old.iter().rev().cloned().collect();
    let comparison = compare_until(&old, &new, Instant::now());
    let (mut seen_old, mut seen_new) = (Vec::new(), Vec::new());
    for row in &comparison.rows {
        match *row {
            Row::Equal { old, new } | Row::Modified { old, new, .. } => {
                seen_old.push(old);
                seen_new.push(new);
            }
            Row::Removed { old } => seen_old.push(old),
            Row::Added { new } => seen_new.push(new),
        }
    }
    assert_eq!(seen_old, (0..200).collect::<Vec<_>>());
    assert_eq!(seen_new, (0..200).collect::<Vec<_>>());
}
