//! A comparison written as a unified diff, with the lines as they ran rather than the keys
//! compared. With noise ignored it holds the differences shown only, so `patch` may not
//! apply it.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::ops::Range;

use super::{CONTEXT, Comparison, Line, extend};

/// The sides of a diff.
pub struct Texts<'a> {
    /// What the `---` and `+++` lines say of each side.
    pub labels: [&'a str; 2],
    pub old: &'a [String],
    pub new: &'a [String],
    /// Takes the identical lines from the old side rather than the new one.
    pub context_of_old: bool,
}

/// The unified diff of `comparison`, made from `texts`: its hunks with their context,
/// whatever is folded on screen. `None` when there is no difference.
pub fn unified_diff(comparison: &Comparison, texts: &Texts) -> Option<String> {
    let unfolded: BTreeSet<usize> = (0..comparison.folds.len()).collect();
    let lines = comparison.unified(&unfolded);
    let hunks = hunks(&lines);
    if hunks.is_empty() {
        return None;
    }
    let [old_label, new_label] = texts.labels;
    let mut diff = format!("--- {old_label}\n+++ {new_label}\n");
    // Lines of each side before `at`.
    let (mut old, mut new, mut at) = (0, 0, 0);
    for hunk in hunks {
        let (skipped_old, skipped_new) = sizes(&lines[at..hunk.start]);
        old += skipped_old;
        new += skipped_new;
        let (old_count, new_count) = sizes(&lines[hunk.clone()]);
        #[expect(
            clippy::let_underscore_must_use,
            reason = "writing to a String cannot fail"
        )]
        let _ = writeln!(
            diff,
            "@@ -{} +{} @@",
            span(old, old_count),
            span(new, new_count)
        );
        for &line in &lines[hunk.clone()] {
            let (sign, text) = match line {
                Line::Equal { old, new } => {
                    let text = if texts.context_of_old {
                        texts.old.get(old)
                    } else {
                        texts.new.get(new)
                    };
                    (' ', text)
                }
                Line::Removed { old, .. } => ('-', texts.old.get(old)),
                Line::Added { new, .. } => ('+', texts.new.get(new)),
                Line::Fold(_) => continue,
            };
            diff.push(sign);
            diff.push_str(text.map_or("", String::as_str));
            diff.push('\n');
        }
        old += old_count;
        new += new_count;
        at = hunk.end;
    }
    Some(diff)
}

/// The stretches of `lines` holding the differences and their context, those which touch
/// joined.
fn hunks(lines: &[Line]) -> Vec<Range<usize>> {
    let mut hunks: Vec<Range<usize>> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if line.row().is_none() {
            continue;
        }
        let start = index.saturating_sub(CONTEXT);
        let end = (index + CONTEXT + 1).min(lines.len());
        match hunks.last_mut() {
            Some(last) if last.end >= start => last.end = end,
            _ => extend(&mut hunks, start..end),
        }
    }
    hunks
}

/// The lines of the old and of the new side among `lines`.
fn sizes(lines: &[Line]) -> (usize, usize) {
    lines.iter().fold((0, 0), |(old, new), line| match line {
        Line::Equal { .. } => (old + 1, new + 1),
        Line::Removed { .. } => (old + 1, new),
        Line::Added { .. } => (old, new + 1),
        Line::Fold(_) => (old, new),
    })
}

/// The range of one side in a hunk header, as `diff -u` writes it: its first line and its
/// length, left out when it is one; the line before it when it is empty.
fn span(before: usize, count: usize) -> String {
    match count {
        0 => format!("{before},0"),
        1 => format!("{}", before + 1),
        _ => format!("{},{count}", before + 1),
    }
}

#[cfg(test)]
mod tests;
