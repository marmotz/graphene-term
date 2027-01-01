//! Comparison of the outputs of two blocks: the rows of their line diff, the differences
//! to move between and the identical stretches to fold. Pure: the lines are plain text.

use std::collections::BTreeSet;
use std::ops::Range;
use std::time::{Duration, Instant};

use similar::{DiffOp, TextDiff, TextDiffConfig};

use crate::timeline::{BlockId, Timeline, export};

/// Identical lines kept around a difference.
const CONTEXT: usize = 3;
/// Fewer identical lines than this are not worth the row saying they are folded.
const MIN_FOLD: usize = 2;
/// Time given to a whole comparison; past it the result is approximate.
const TIMEOUT: Duration = Duration::from_secs(2);
/// Below this similarity, two lines are a removal and an addition, not a modification.
const MIN_RATIO: f32 = 0.4;

/// Whether the blocks `ids` can be compared: two finished commands.
pub fn comparable(timeline: &Timeline, ids: &[BlockId]) -> bool {
    ids.len() == 2 && export::exportable_count(timeline, ids) == 2
}

/// One row of a comparison. `old` and `new` index the lines of each side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    Equal {
        old: usize,
        new: usize,
    },
    Removed {
        old: usize,
    },
    Added {
        new: usize,
    },
    /// A line changed into a close one, with the byte ranges of the changed characters.
    Modified {
        old: usize,
        new: usize,
        old_changes: Vec<Range<usize>>,
        new_changes: Vec<Range<usize>>,
    },
}

/// Result of [`compare`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comparison {
    pub rows: Vec<Row>,
    /// Stretches of consecutive rows which are not [`Row::Equal`], in order.
    pub differences: Vec<Range<usize>>,
    /// Stretches of identical rows hidden until unfolded, in order.
    pub folds: Vec<Range<usize>>,
}

/// One line of the unified view of a comparison. `row` indexes [`Comparison::rows`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    Equal {
        old: usize,
        new: usize,
    },
    Removed {
        old: usize,
        row: usize,
    },
    Added {
        new: usize,
        row: usize,
    },
    /// The folded stretch of this index in [`Comparison::folds`].
    Fold(usize),
}

impl Comparison {
    /// The numbers of lines added and removed, a modified line being one of each.
    pub fn counts(&self) -> (usize, usize) {
        self.rows
            .iter()
            .fold((0, 0), |(added, removed), row| match row {
                Row::Equal { .. } => (added, removed),
                Row::Removed { .. } => (added, removed + 1),
                Row::Added { .. } => (added + 1, removed),
                Row::Modified { .. } => (added + 1, removed + 1),
            })
    }

    /// The lines in unified order, as `diff -u` writes them: every removed line of a
    /// difference, then its added ones. The folds not in `unfolded` take one line.
    pub fn unified(&self, unfolded: &BTreeSet<usize>) -> Vec<Line> {
        let mut lines = Vec::new();
        let mut added = Vec::new();
        let mut folds = self.folds.iter().enumerate().peekable();
        let mut index = 0;
        while let Some(row) = self.rows.get(index) {
            if !matches!(row, Row::Equal { .. }) {
                match *row {
                    Row::Removed { old } => lines.push(Line::Removed { old, row: index }),
                    Row::Added { new } => added.push(Line::Added { new, row: index }),
                    Row::Modified { old, new, .. } => {
                        lines.push(Line::Removed { old, row: index });
                        added.push(Line::Added { new, row: index });
                    }
                    Row::Equal { .. } => {}
                }
                index += 1;
                continue;
            }
            lines.append(&mut added);
            while folds.next_if(|(_, fold)| fold.end <= index).is_some() {}
            if let Some(&(fold, range)) = folds.peek()
                && range.start == index
                && !unfolded.contains(&fold)
            {
                lines.push(Line::Fold(fold));
                index = range.end;
                continue;
            }
            if let Row::Equal { old, new } = *row {
                lines.push(Line::Equal { old, new });
            }
            index += 1;
        }
        lines.append(&mut added);
        lines
    }
}

/// Compares the lines of two outputs, their trailing blanks left out.
pub fn compare<S: AsRef<str>>(old: &[S], new: &[S]) -> Comparison {
    compare_until(old, new, Instant::now() + TIMEOUT)
}

fn compare_until<S: AsRef<str>>(old: &[S], new: &[S], deadline: Instant) -> Comparison {
    let old: Vec<&str> = old.iter().map(|line| line.as_ref().trim_end()).collect();
    let new: Vec<&str> = new.iter().map(|line| line.as_ref().trim_end()).collect();
    let mut config = TextDiff::configure();
    config.deadline(deadline);
    let rows = rows(&config, &old, &new);
    let differences = differences(&rows);
    let folds = folds(rows.len(), &differences);
    Comparison {
        rows,
        differences,
        folds,
    }
}

fn rows(config: &TextDiffConfig, old: &[&str], new: &[&str]) -> Vec<Row> {
    let mut rows = Vec::new();
    // The lines between two identical stretches, whatever operations describe them.
    let (mut removed, mut added) = (0..0, 0..0);
    for op in config.diff_slices(old, new).ops() {
        if let DiffOp::Equal {
            old_index,
            new_index,
            len,
        } = *op
        {
            replaced(config, old, new, removed, added, &mut rows);
            rows.extend((0..len).map(|i| Row::Equal {
                old: old_index + i,
                new: new_index + i,
            }));
            removed = old_index + len..old_index + len;
            added = new_index + len..new_index + len;
        } else {
            removed.end = op.old_range().end;
            added.end = op.new_range().end;
        }
    }
    replaced(config, old, new, removed, added, &mut rows);
    rows
}

/// Pairs the replaced lines in order. The removals and additions of consecutive pairs
/// which are too different are grouped, removals first.
fn replaced(
    config: &TextDiffConfig,
    old: &[&str],
    new: &[&str],
    removed: Range<usize>,
    added: Range<usize>,
    rows: &mut Vec<Row>,
) {
    let (mut old_alone, mut new_alone) = (Vec::new(), Vec::new());
    for i in 0..removed.len().max(added.len()) {
        let a = Some(removed.start + i).filter(|a| removed.contains(a));
        let b = Some(added.start + i).filter(|b| added.contains(b));
        if let (Some(a), Some(b)) = (a, b)
            && let Some((old_changes, new_changes)) = changed_chars(config, old[a], new[b])
        {
            flush(&mut old_alone, &mut new_alone, rows);
            rows.push(Row::Modified {
                old: a,
                new: b,
                old_changes,
                new_changes,
            });
        } else {
            old_alone.extend(a.map(|old| Row::Removed { old }));
            new_alone.extend(b.map(|new| Row::Added { new }));
        }
    }
    flush(&mut old_alone, &mut new_alone, rows);
}

fn flush(removed: &mut Vec<Row>, added: &mut Vec<Row>, rows: &mut Vec<Row>) {
    rows.append(removed);
    rows.append(added);
}

type Changes = (Vec<Range<usize>>, Vec<Range<usize>>);

/// The byte ranges changed in each line, `None` when the lines are too different.
fn changed_chars(config: &TextDiffConfig, old: &str, new: &str) -> Option<Changes> {
    let diff = config.diff_chars(old, new);
    if diff.ratio() < MIN_RATIO {
        return None;
    }
    // The operations count characters.
    let offsets = |line: &str| -> Vec<usize> {
        line.char_indices()
            .map(|(offset, _)| offset)
            .chain([line.len()])
            .collect()
    };
    let (old_offsets, new_offsets) = (offsets(old), offsets(new));
    let (mut old_changes, mut new_changes) = (Vec::new(), Vec::new());
    for op in diff.ops() {
        if matches!(op, DiffOp::Equal { .. }) {
            continue;
        }
        let (a, b) = (op.old_range(), op.new_range());
        extend(&mut old_changes, old_offsets[a.start]..old_offsets[a.end]);
        extend(&mut new_changes, new_offsets[b.start]..new_offsets[b.end]);
    }
    Some((old_changes, new_changes))
}

/// Adds `range`, joined to the last one when they touch. An empty one is left out.
fn extend(ranges: &mut Vec<Range<usize>>, range: Range<usize>) {
    if range.is_empty() {
        return;
    }
    match ranges.last_mut() {
        Some(last) if last.end == range.start => last.end = range.end,
        _ => ranges.push(range),
    }
}

fn differences(rows: &[Row]) -> Vec<Range<usize>> {
    let mut differences = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        if !matches!(row, Row::Equal { .. }) {
            extend(&mut differences, index..index + 1);
        }
    }
    differences
}

/// What lies between the differences, but their context.
fn folds(rows: usize, differences: &[Range<usize>]) -> Vec<Range<usize>> {
    let starts = std::iter::once(0).chain(differences.iter().map(|d| d.end + CONTEXT));
    let ends = differences
        .iter()
        .map(|d| d.start.saturating_sub(CONTEXT))
        .chain([rows]);
    starts
        .zip(ends)
        .filter(|(start, end)| end.saturating_sub(*start) >= MIN_FOLD)
        .map(|(start, end)| start..end)
        .collect()
}

#[cfg(test)]
mod tests;
