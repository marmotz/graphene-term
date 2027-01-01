//! The lines of a text rendering traced back to the document before masking: where the
//! marks of [`redact`](super::redact) are shown, and what a selection of the rendered
//! lines covers in the original. Pure. Columns count characters.

use std::ops::Range;

use crate::timeline::export::redact::{BlockMarks, Mark, joined, replaced};
use crate::timeline::export::{Document, ExportBlock};

/// What a rendered line shows of the document: a part of a logical line (a command line
/// or an output line), masked.
#[derive(Clone)]
pub struct Source {
    block: usize,
    /// Byte of the joined original text of the block where the logical line starts.
    start: usize,
    /// The logical line before masking.
    original: String,
    /// The marks of the logical line.
    marks: Vec<Mark>,
    /// Characters of the masked logical line the rendered line shows.
    shown: Range<usize>,
    /// Characters of the rendered line before them: the prompt.
    prefix: usize,
}

/// A mark where a rendered line shows it.
#[derive(Clone, PartialEq, Eq)]
pub struct Spot {
    pub columns: Range<usize>,
    /// The whole value before masking.
    pub value: String,
    pub restored: bool,
}

/// A position between two characters of the rendered lines.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

impl Source {
    /// The marks the rendered line shows.
    pub fn spots(&self) -> impl Iterator<Item = Spot> + '_ {
        self.marks.iter().filter_map(|mark| {
            let from = mark.shown.start.max(self.shown.start);
            let to = mark.shown.end.min(self.shown.end);
            (from < to).then(|| Spot {
                columns: self.prefix + from - self.shown.start..self.prefix + to - self.shown.start,
                value: mark.value.clone(),
                restored: mark.restored,
            })
        })
    }

    /// The character of the masked logical line at `column` of the rendered line.
    fn shown_at(&self, column: usize) -> usize {
        let column = column.saturating_sub(self.prefix);
        self.shown.start.saturating_add(column).min(self.shown.end)
    }

    /// The byte of the joined text at the character `at` of the logical line.
    fn byte(&self, at: usize) -> usize {
        let byte = self.original.char_indices().nth(at);
        self.start + byte.map_or(self.original.len(), |(byte, _)| byte)
    }

    /// The character of the original line at `at` of the masked one, outside any
    /// placeholder.
    fn original_at(&self, at: usize) -> usize {
        self.marks
            .iter()
            .rfind(|mark| mark.shown.end <= at)
            .map_or(at, |mark| mark.source.end + (at - mark.shown.end))
    }

    /// Where a selection from `column` starts in the joined text: a placeholder is taken
    /// whole.
    fn selection_start(&self, column: usize) -> usize {
        let at = self.shown_at(column);
        let placeholder = self
            .marks
            .iter()
            .find(|mark| !mark.restored && mark.shown.contains(&at));
        match placeholder {
            Some(mark) => self.byte(mark.source.start),
            None => self.byte(self.original_at(at)),
        }
    }

    /// Where a selection up to `column` ends in the joined text: a placeholder takes its
    /// whole value, the lines it hides included.
    fn selection_end(&self, column: usize) -> usize {
        let at = self.shown_at(column);
        let placeholder = self
            .marks
            .iter()
            .find(|mark| !mark.restored && mark.shown.start < at && at <= mark.shown.end);
        match placeholder {
            Some(mark) => self.byte(mark.source.start) + mark.value.len(),
            None => self.byte(self.original_at(at)),
        }
    }
}

/// The rendered lines of the block `index`: its command, after a `$ `, then its output,
/// each line cut by `length` characters of its masked text.
pub(crate) fn block_sources(
    index: usize,
    original: &ExportBlock,
    marks: &BlockMarks,
    length: impl Fn(&str) -> usize,
) -> Vec<Source> {
    let mut sources = Vec::new();
    let mut start = 0;
    if let Some(command) = &original.command {
        let masked = replaced(command, &marks.command);
        let mut from = 0;
        for (number, line) in masked.split('\n').enumerate() {
            let count = line.chars().count();
            sources.push(Source {
                block: index,
                start,
                original: command.clone(),
                marks: marks.command.clone(),
                shown: from..from + count,
                prefix: if number == 0 { 2 } else { 0 },
            });
            from += count + 1;
        }
        start += command.len() + 1;
    }
    for (spans, line_marks) in original.lines.iter().zip(&marks.lines) {
        let text: String = spans.iter().map(|span| span.text.as_str()).collect();
        let next = start + text.len() + 1;
        if let Some(line_marks) = line_marks {
            let masked = replaced(&text, line_marks);
            sources.push(Source {
                block: index,
                start,
                original: text,
                marks: line_marks.clone(),
                shown: 0..length(&masked),
                prefix: 0,
            });
        }
        start = next;
    }
    sources
}

/// The lines of the colored preview: those of each block, a blank one between two.
pub fn colored(document: &Document, marks: &[BlockMarks]) -> Vec<Option<Source>> {
    let mut lines = Vec::new();
    for (index, (block, marks)) in document.blocks.iter().zip(marks).enumerate() {
        if index > 0 {
            lines.push(None);
        }
        let sources = block_sources(index, block, marks, |line| line.chars().count());
        lines.extend(sources.into_iter().map(Some));
    }
    lines
}

/// The values of `document` between the positions `from` and `to` of the rendered lines
/// `sources`, one per block, without the blanks around them.
pub fn selected_values(
    document: &Document,
    sources: &[Option<Source>],
    from: Position,
    to: Position,
) -> Vec<String> {
    // The bytes of the joined text of each block, in order.
    let mut ranges: Vec<(usize, Range<usize>)> = Vec::new();
    for (number, source) in sources.iter().enumerate().take(to.line + 1).skip(from.line) {
        let Some(source) = source else {
            continue;
        };
        let first = if number == from.line { from.column } else { 0 };
        let last = if number == to.line {
            to.column
        } else {
            usize::MAX
        };
        let start = source.selection_start(first);
        let end = source.selection_end(last).max(start);
        match ranges.last_mut() {
            Some((block, range)) if *block == source.block => range.end = range.end.max(end),
            _ => ranges.push((source.block, start..end)),
        }
    }
    ranges
        .into_iter()
        .filter_map(|(block, range)| {
            let text = joined(document.blocks.get(block)?);
            let value = text.get(range)?.trim();
            (!value.is_empty()).then(|| value.to_owned())
        })
        .collect()
}

#[cfg(test)]
mod tests;
