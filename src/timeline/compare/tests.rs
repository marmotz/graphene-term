use std::collections::BTreeSet;
use std::time::Instant;

use super::{Comparison, Half, Line, Pair, Row, compare, compare_until, markable, previous_run};
use crate::timeline::BlockId;
use crate::timeline::testing::{Session, base64, cancel, end, enter, leave, prompt, signal, start};

fn numbered(count: usize) -> Vec<String> {
    (0..count).map(|i| format!("line {i}")).collect()
}

fn equal(old: usize, new: usize) -> Row {
    Row::Equal { old, new }
}

/// The changed parts of the only modified row of two lines.
fn changed<'a>(old: &'a str, new: &'a str) -> (Vec<&'a str>, Vec<&'a str>) {
    match compare(&[old], &[new], false).rows.as_slice() {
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
    let comparison = compare(&lines, &lines, false);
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
        compare::<&str>(&[], &[], false),
        Comparison {
            rows: Vec::new(),
            differences: Vec::new(),
            folds: Vec::new(),
        }
    );
}

#[test]
fn trailing_blanks_are_not_compared() {
    let comparison = compare(&["same  ", "also\t"], &["same", "also"], false);
    assert!(comparison.differences.is_empty());
}

#[test]
fn added_and_removed_lines_keep_the_index_of_their_side() {
    let comparison = compare(&["a", "b", "c"], &["a", "c", "d"], false);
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
        false,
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
    let comparison = compare(&["aaaa", "bbbb"], &["cccc", "dddd"], false);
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
        compare(&["abxxx"], &["abyyy"], false).rows.as_slice(),
        [Row::Modified { .. }]
    ));
    assert_eq!(compare(&["axxxx"], &["ayyyy"], false).rows.len(), 2);
}

#[test]
fn a_modified_line_between_unrelated_ones_keeps_the_order() {
    let comparison = compare(
        &["aaaa", "count: 12", "bbbb"],
        &["cccc", "count: 13", "dddd"],
        false,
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
    let comparison = compare(&old, &new, false);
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
    assert!(compare(&old, &new, false).folds.is_empty());
}

#[test]
fn past_the_deadline_every_line_is_still_reported() {
    let old = numbered(200);
    let new: Vec<String> = old.iter().rev().cloned().collect();
    let comparison = compare_until(&old, &new, false, Instant::now());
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

#[test]
fn a_modified_line_counts_as_one_addition_and_one_removal() {
    let comparison = compare(
        &["kept", "value 1", "gone for good"],
        &["kept", "value 2", "zzz", "yyy"],
        false,
    );

    assert_eq!(comparison.counts(), (3, 2));
    assert_eq!(compare(&["a"], &["a"], false).counts(), (0, 0));
}

#[test]
fn the_unified_view_lists_the_removals_of_a_difference_before_its_additions() {
    let comparison = compare(
        &["value 1", "value 2", "kept"],
        &["value 3", "value 4", "kept"],
        false,
    );

    assert_eq!(
        comparison.unified(&BTreeSet::new()),
        [
            Line::Removed { old: 0, row: 0 },
            Line::Removed { old: 1, row: 1 },
            Line::Added { new: 0, row: 0 },
            Line::Added { new: 1, row: 1 },
            Line::Equal { old: 2, new: 2 },
        ]
    );
}

#[test]
fn a_folded_stretch_is_one_line_until_it_is_unfolded() {
    let mut old: Vec<String> = (0..10).map(|i| format!("line {i}")).collect();
    let new = old.clone();
    old.push("only before".to_owned());
    let comparison = compare(&old, &new, false);

    let folded = comparison.unified(&BTreeSet::new());
    let unfolded = comparison.unified(&BTreeSet::from([0]));

    assert_eq!(folded[0], Line::Fold(0));
    assert_eq!(folded.len(), 1 + 3 + 1);
    assert_eq!(unfolded.len(), 11);
    assert_eq!(unfolded[0], Line::Equal { old: 0, new: 0 });
}

#[test]
fn side_by_side_faces_the_removed_and_added_lines_of_a_difference() {
    let old = ["same", "gone one", "gone two", "end"];
    let new = ["same", "###", "end"];
    let comparison = compare(&old, &new, false);
    let half = |line, row| Some(Half { line, row });

    assert_eq!(
        comparison.side_by_side(&BTreeSet::new()),
        [
            Pair::Equal { old: 0, new: 0 },
            Pair::Changed {
                old: half(1, 1),
                new: half(1, 3),
            },
            Pair::Changed {
                old: half(2, 2),
                new: None,
            },
            Pair::Equal { old: 3, new: 2 },
        ]
    );
}

#[test]
fn side_by_side_puts_a_modified_line_face_to_its_new_text_and_folds() {
    let mut old: Vec<String> = (0..10).map(|i| format!("line {i}")).collect();
    old.push("value = 1".to_owned());
    let mut new = old.clone();
    new[10] = "value = 2".to_owned();
    let comparison = compare(&old, &new, false);

    let pairs = comparison.side_by_side(&BTreeSet::new());

    assert_eq!(pairs[0], Pair::Fold(0));
    assert_eq!(
        pairs.last(),
        Some(&Pair::Changed {
            old: Some(Half { line: 10, row: 10 }),
            new: Some(Half { line: 10, row: 10 }),
        })
    );
    assert_eq!(pairs.len(), 5);
    assert_eq!(
        comparison.side_by_side(&BTreeSet::from([0])).len(),
        comparison.rows.len()
    );
}

#[test]
fn lines_differing_only_by_noise_are_identical_when_it_is_ignored() {
    let old = [
        "2027-01-01T10:00:00Z start pid=123",
        "built 9fceb02d5a in 1.2s",
    ];
    let new = [
        "2027-01-02T11:30:00Z start pid=4567",
        "built 4b825dc642 in 2m 3s",
    ];

    let ignored = compare(&old, &new, true);

    assert_eq!(ignored.rows, [equal(0, 0), equal(1, 1)]);
    assert!(ignored.differences.is_empty());
    assert_eq!(compare(&old, &new, false).differences.len(), 1);
}

#[test]
fn the_noise_of_a_modified_line_is_not_highlighted() {
    let old = ["12:00:01 test alpha ok in 10ms"];
    let new = ["12:05:09 test alpha KO in 25ms"];

    let comparison = compare(&old, &new, true);

    let [
        Row::Modified {
            old_changes,
            new_changes,
            ..
        },
    ] = comparison.rows.as_slice()
    else {
        panic!("not one modified row: {:?}", comparison.rows);
    };
    let parts = |line: &str, changes: &[std::ops::Range<usize>]| -> String {
        changes.iter().map(|range| &line[range.clone()]).collect()
    };
    assert_eq!(parts(old[0], old_changes), "ok");
    assert_eq!(parts(new[0], new_changes), "KO");
}

#[test]
fn a_duration_added_to_a_line_is_not_highlighted() {
    let comparison = compare(&["é done"], &["é done 3s"], true);

    let [Row::Modified { new_changes, .. }] = comparison.rows.as_slice() else {
        panic!("not one modified row: {:?}", comparison.rows);
    };
    assert_eq!(new_changes.len(), 1);
    assert_eq!(&"é done 3s"[new_changes[0].clone()], " ");
}

fn cwd(path: &str) -> String {
    signal(&format!("cwd;{}", base64(path.as_bytes())))
}

fn last(session: &Session) -> BlockId {
    session.timeline.blocks().back().expect("a block").id
}

/// Runs `command` in the directory `path`.
fn run_in(session: &mut Session, path: &str, command: &str) -> BlockId {
    session.feed(&cwd(path));
    session.command(command, &["out"], 0);
    last(session)
}

#[test]
fn the_previous_run_is_the_latest_earlier_one_of_the_same_command_and_directory() {
    let mut session = Session::new(100);
    run_in(&mut session, "/a", "make");
    let latest = run_in(&mut session, "/a", "make");
    run_in(&mut session, "/b", "make");
    run_in(&mut session, "/a", "make test");
    let target = run_in(&mut session, "/a", "make");
    run_in(&mut session, "/a", "make");

    assert_eq!(previous_run(&session.timeline, target), Some(latest));
}

#[test]
fn a_run_on_another_host_is_not_the_previous_one() {
    let mut session = Session::new(100);
    let local = run_in(&mut session, "/home/me", "make");
    session.feed(&format!("$ ssh me@there\r\n{}", start("ssh me@there")));
    session.feed(&enter(1, "me@there"));
    let remote = run_in(&mut session, "/home/me", "make");
    session.feed(&format!("{}{}", leave(1, 0), end(0)));
    let back = run_in(&mut session, "/home/me", "make");

    assert_eq!(previous_run(&session.timeline, remote), None);
    assert_eq!(previous_run(&session.timeline, back), Some(local));
}

#[test]
fn a_block_without_command_or_still_running_has_no_previous_run() {
    let mut session = Session::new(100);
    session.command("", &["one"], 0);
    session.command("", &["two"], 0);
    let unnamed = last(&session);
    session.feed(&format!("{}$ typed\r\n", prompt()));
    session.feed(&format!("{}{}$ ", cancel(), prompt()));
    let abandoned = last(&session);
    let running = session.timeline.current().id;

    assert_eq!(previous_run(&session.timeline, unnamed), None);
    assert_eq!(previous_run(&session.timeline, abandoned), None);
    assert_eq!(previous_run(&session.timeline, running), None);
    assert!(markable(&session.timeline, unnamed));
    assert!(!markable(&session.timeline, abandoned));
    assert!(!markable(&session.timeline, running));
}
