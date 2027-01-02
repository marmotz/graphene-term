use super::*;
use crate::timeline::compare::compare;

fn lines(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|&text| text.to_owned()).collect()
}

fn diff_of(old: &[&str], new: &[&str], ignore_noise: bool, context_of_old: bool) -> Option<String> {
    let (old, new) = (lines(old), lines(new));
    let comparison = compare(&old, &new, ignore_noise);
    unified_diff(
        &comparison,
        &Texts {
            labels: ["before", "after"],
            old: &old,
            new: &new,
            context_of_old,
        },
    )
}

fn diff(old: &[&str], new: &[&str]) -> Option<String> {
    diff_of(old, new, false, false)
}

fn numbered(count: usize) -> Vec<String> {
    (1..=count).map(|i| format!("line {i}")).collect()
}

#[test]
fn a_changed_line_is_removed_then_added_between_its_context() {
    let text = diff(&["a", "old", "c"], &["a", "new", "c"]);

    assert_eq!(
        text.as_deref(),
        Some("--- before\n+++ after\n@@ -1,3 +1,3 @@\n a\n-old\n+new\n c\n")
    );
}

#[test]
fn identical_outputs_have_no_diff() {
    assert_eq!(diff(&["a"], &["a"]), None);
    assert_eq!(diff(&[], &[]), None);
}

#[test]
fn an_empty_side_starts_before_its_first_line() {
    assert_eq!(
        diff(&[], &["a", "b"]).as_deref(),
        Some("--- before\n+++ after\n@@ -0,0 +1,2 @@\n+a\n+b\n")
    );
    assert_eq!(
        diff(&["a"], &[]).as_deref(),
        Some("--- before\n+++ after\n@@ -1 +0,0 @@\n-a\n")
    );
}

#[test]
fn far_differences_have_their_own_hunks_and_close_ones_share_one() {
    let old = numbered(30);
    let old: Vec<&str> = old.iter().map(String::as_str).collect();
    let mut new = old.clone();
    new[4] = "first";
    // Six identical lines after it: the two contexts touch.
    new[11] = "second";
    new.insert(22, "third");

    let text = diff(&old, &new).expect("differences");

    let headers: Vec<&str> = text.lines().filter(|line| line.starts_with("@@")).collect();
    assert_eq!(headers, ["@@ -2,14 +2,14 @@", "@@ -20,6 +20,7 @@"]);
    assert!(!text.contains(" line 1\n"), "{text}");
}

#[test]
fn every_removal_of_a_difference_comes_before_its_additions() {
    let text = diff(&["one 1", "two 2"], &["one 10", "two 20"]).expect("differences");

    assert!(
        text.ends_with("-one 1\n-two 2\n+one 10\n+two 20\n"),
        "{text}"
    );
}

#[test]
fn ignored_noise_writes_the_original_lines_and_context_of_the_side_asked() {
    let old = ["done in 1s", "alpha"];
    let new = ["done in 2s", "beta"];

    let newer_right = diff_of(&old, &new, true, false).expect("a difference");
    let newer_left = diff_of(&old, &new, true, true).expect("a difference");

    assert!(
        newer_right.contains("\n done in 2s\n-alpha\n+beta\n"),
        "{newer_right}"
    );
    assert!(
        newer_left.contains("\n done in 1s\n-alpha\n+beta\n"),
        "{newer_left}"
    );
}
