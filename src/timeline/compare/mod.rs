//! Comparison of the outputs of two blocks: the rows of their line diff, the differences
//! to move between and the identical stretches to fold. Pure: the lines are plain text.

mod noise;
mod unified;

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::ops::Range;
use std::time::{Duration, Instant};

use similar::{DiffOp, TextDiff, TextDiffConfig};

use crate::timeline::{BlockId, Timeline, export};

pub use unified::{Texts, unified_diff};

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

/// Whether the block `id` can be marked to be compared later: a finished command.
pub fn markable(timeline: &Timeline, id: BlockId) -> bool {
    export::exportable(timeline, &[id])
}

/// The previous run of the finished command `id`: the latest finished block before it
/// with the same command, directory and host. `None` without one, or when the block has
/// no command.
pub fn previous_run(timeline: &Timeline, id: BlockId) -> Option<BlockId> {
    let target = timeline
        .block(id)
        .filter(|block| !block.command.is_empty() && markable(timeline, id))?;
    timeline
        .blocks()
        .iter()
        .rev()
        .skip_while(|block| block.id >= id)
        .find(|block| {
            block.command == target.command
                && block.directory == target.directory
                && block.host == target.host
                && markable(timeline, block.id)
        })
        .map(|block| block.id)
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

/// A line of one side of a difference. `row` indexes [`Comparison::rows`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Half {
    pub line: usize,
    pub row: usize,
}

/// One line of the side by side view of a comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pair {
    Equal {
        old: usize,
        new: usize,
    },
    /// A line of a difference: a side without text there is `None`.
    Changed {
        old: Option<Half>,
        new: Option<Half>,
    },
    /// The folded stretch of this index in [`Comparison::folds`].
    Fold(usize),
}

impl Pair {
    /// The row of a difference it shows.
    pub fn row(self) -> Option<usize> {
        match self {
            Pair::Changed { old, new } => old.or(new).map(|half| half.row),
            Pair::Equal { .. } | Pair::Fold(_) => None,
        }
    }
}

impl Line {
    /// The row of a difference it shows.
    pub fn row(self) -> Option<usize> {
        match self {
            Line::Removed { row, .. } | Line::Added { row, .. } => Some(row),
            Line::Equal { .. } | Line::Fold(_) => None,
        }
    }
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
        self.lines(
            unfolded,
            |old, new| Line::Equal { old, new },
            Line::Fold,
            |rows, lines| {
                let mut added = Vec::new();
                for index in rows {
                    match self.rows[index] {
                        Row::Removed { old } => lines.push(Line::Removed { old, row: index }),
                        Row::Added { new } => added.push(Line::Added { new, row: index }),
                        Row::Modified { old, new, .. } => {
                            lines.push(Line::Removed { old, row: index });
                            added.push(Line::Added { new, row: index });
                        }
                        Row::Equal { .. } => {}
                    }
                }
                lines.append(&mut added);
            },
        )
    }

    /// The lines of the side by side view: the older side on the left, the newer one on
    /// the right. A modified line faces its new text; the removed and added lines
    /// between two of those face each other in order.
    pub fn side_by_side(&self, unfolded: &BTreeSet<usize>) -> Vec<Pair> {
        self.lines(
            unfolded,
            |old, new| Pair::Equal { old, new },
            Pair::Fold,
            |rows, pairs| {
                let (mut removed, mut added) = (Vec::new(), Vec::new());
                for index in rows {
                    match self.rows[index] {
                        Row::Removed { old } => removed.push(Half {
                            line: old,
                            row: index,
                        }),
                        Row::Added { new } => added.push(Half {
                            line: new,
                            row: index,
                        }),
                        Row::Modified { old, new, .. } => {
                            face(&mut removed, &mut added, pairs);
                            pairs.push(Pair::Changed {
                                old: Some(Half {
                                    line: old,
                                    row: index,
                                }),
                                new: Some(Half {
                                    line: new,
                                    row: index,
                                }),
                            });
                        }
                        Row::Equal { .. } => {}
                    }
                }
                face(&mut removed, &mut added, pairs);
            },
        )
    }

    /// The lines of a view: `equal` makes those of the identical rows, `fold` those of
    /// the folds not in `unfolded`, and `difference` adds those of one difference.
    fn lines<L>(
        &self,
        unfolded: &BTreeSet<usize>,
        equal: impl Fn(usize, usize) -> L,
        fold: impl Fn(usize) -> L,
        difference: impl Fn(Range<usize>, &mut Vec<L>),
    ) -> Vec<L> {
        let mut lines = Vec::new();
        let mut folds = self.folds.iter().enumerate().peekable();
        let mut differences = self.differences.iter().peekable();
        let mut index = 0;
        while let Some(row) = self.rows.get(index) {
            if let Some(range) = differences.next_if(|range| range.start == index) {
                difference(range.clone(), &mut lines);
                index = range.end;
                continue;
            }
            while folds.next_if(|(_, range)| range.end <= index).is_some() {}
            if let Some(&(number, range)) = folds.peek()
                && range.start == index
                && !unfolded.contains(&number)
            {
                lines.push(fold(number));
                index = range.end;
                continue;
            }
            if let Row::Equal { old, new } = *row {
                lines.push(equal(old, new));
            }
            index += 1;
        }
        lines
    }
}

/// Adds the removed and added lines waiting, side by side.
fn face(removed: &mut Vec<Half>, added: &mut Vec<Half>, pairs: &mut Vec<Pair>) {
    for index in 0..removed.len().max(added.len()) {
        pairs.push(Pair::Changed {
            old: removed.get(index).copied(),
            new: added.get(index).copied(),
        });
    }
    removed.clear();
    added.clear();
}

/// A line to compare.
struct Source<'a> {
    text: &'a str,
    /// Its byte ranges left out of the comparison, none when noise is not ignored.
    noise: Vec<Range<usize>>,
}

impl<'a> Source<'a> {
    fn new(line: &'a str, ignore_noise: bool) -> Self {
        let text = line.trim_end();
        let noise = if ignore_noise {
            noise::ranges(text)
        } else {
            Vec::new()
        };
        Self { text, noise }
    }

    /// What is compared.
    fn key(&self) -> Cow<'a, str> {
        noise::key(self.text, &self.noise)
    }
}

fn sources<S: AsRef<str>>(lines: &[S], ignore_noise: bool) -> Vec<Source<'_>> {
    lines
        .iter()
        .map(|line| Source::new(line.as_ref(), ignore_noise))
        .collect()
}

/// Compares the lines of two outputs, their trailing blanks left out, and their dates,
/// durations and identifiers too with `ignore_noise`. Lines then equal are
/// [`Row::Equal`], whatever their text.
pub fn compare<S: AsRef<str>>(old: &[S], new: &[S], ignore_noise: bool) -> Comparison {
    compare_until(old, new, ignore_noise, Instant::now() + TIMEOUT)
}

fn compare_until<S: AsRef<str>>(
    old: &[S],
    new: &[S],
    ignore_noise: bool,
    deadline: Instant,
) -> Comparison {
    let mut config = TextDiff::configure();
    config.deadline(deadline);
    let old = sources(old, ignore_noise);
    let new = sources(new, ignore_noise);
    let rows = rows(&config, &old, &new);
    let differences = differences(&rows);
    let folds = folds(rows.len(), &differences);
    Comparison {
        rows,
        differences,
        folds,
    }
}

fn rows(config: &TextDiffConfig, old: &[Source], new: &[Source]) -> Vec<Row> {
    let mut rows = Vec::new();
    // The lines between two identical stretches, whatever operations describe them.
    let (mut removed, mut added) = (0..0, 0..0);
    let old_keys: Vec<Cow<str>> = old.iter().map(Source::key).collect();
    let new_keys: Vec<Cow<str>> = new.iter().map(Source::key).collect();
    let old_keys: Vec<&str> = old_keys.iter().map(AsRef::as_ref).collect();
    let new_keys: Vec<&str> = new_keys.iter().map(AsRef::as_ref).collect();
    for op in config.diff_slices(&old_keys, &new_keys).ops() {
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
    old: &[Source],
    new: &[Source],
    removed: Range<usize>,
    added: Range<usize>,
    rows: &mut Vec<Row>,
) {
    let (mut old_alone, mut new_alone) = (Vec::new(), Vec::new());
    for i in 0..removed.len().max(added.len()) {
        let a = Some(removed.start + i).filter(|a| removed.contains(a));
        let b = Some(added.start + i).filter(|b| added.contains(b));
        if let (Some(a), Some(b)) = (a, b)
            && let Some((old_changes, new_changes)) = changed_chars(config, &old[a], &new[b])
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
fn changed_chars(config: &TextDiffConfig, old: &Source, new: &Source) -> Option<Changes> {
    let (old_key, new_key) = (old.key(), new.key());
    let diff = config.diff_chars(old_key.as_ref(), new_key.as_ref());
    if diff.ratio() < MIN_RATIO {
        return None;
    }
    // The operations count characters of the keys.
    let old_offsets = noise::offsets(old.text, &old.noise);
    let new_offsets = noise::offsets(new.text, &new.noise);
    let (mut old_changes, mut new_changes) = (Vec::new(), Vec::new());
    for op in diff.ops() {
        if matches!(op, DiffOp::Equal { .. }) {
            continue;
        }
        let (a, b) = (op.old_range(), op.new_range());
        extend(&mut old_changes, old_offsets[a.start]..old_offsets[a.end]);
        extend(&mut new_changes, new_offsets[b.start]..new_offsets[b.end]);
    }
    Some((
        noise::outside(&old_changes, &old.noise),
        noise::outside(&new_changes, &new.noise),
    ))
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
