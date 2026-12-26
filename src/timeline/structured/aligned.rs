//! Cuts a column aligned table (`ps`, `docker ps`, `kubectl get`) into cells.
//!
//! A gutter is a screen column blank on every line. Columns are the spans between gutters
//! that hold a header; a span without header belongs to the column on its left, so that the
//! spaces of the values do not cut them. The last column takes the rest of the line.

use std::ops::Range;

use unicode_width::UnicodeWidthChar;

use crate::timeline::structured::table::{Row, Table, cell_number};

/// Fills the second screen column of a wide character.
const CONTINUATION: char = '\0';

struct Line {
    /// One entry per screen column.
    screen: Vec<char>,
    source: Range<usize>,
}

pub fn parse(text: &str) -> Option<Table> {
    let lines = lines(text)?;
    let (header, rows) = lines.split_first()?;
    if rows.is_empty() || !has_wide_gap(&header.screen) {
        return None;
    }
    let starts = column_starts(&lines);
    if starts.len() < 2 {
        return None;
    }
    let columns = cells(&header.screen, &starts);
    if columns.iter().any(|name| cell_number(name).is_some()) {
        return None;
    }
    let rows = rows
        .iter()
        .map(|line| Row {
            cells: cells(&line.screen, &starts),
            source: line.source.clone(),
        })
        .collect();
    Some(Table::new(columns, rows))
}

/// The lines of the table. `None` when a line in the middle is blank or holds a tab: that
/// is not one aligned table.
fn lines(text: &str) -> Option<Vec<Line>> {
    let mut lines = Vec::new();
    let mut offset = 0;
    let mut blank = false;
    for raw in text.split_inclusive('\n') {
        let line = raw.trim_end_matches(['\r', '\n']);
        let source = offset..offset + line.len();
        offset += raw.len();
        if line.trim().is_empty() {
            blank = true;
            continue;
        }
        if line.contains('\t') || (blank && !lines.is_empty()) {
            return None;
        }
        lines.push(Line {
            screen: screen(line),
            source,
        });
    }
    Some(lines)
}

fn screen(line: &str) -> Vec<char> {
    let mut screen = Vec::with_capacity(line.len());
    for character in line.chars() {
        match character.width() {
            Some(0) | None => {}
            Some(width) => {
                screen.push(character);
                screen.extend(std::iter::repeat_n(CONTINUATION, width - 1));
            }
        }
    }
    screen
}

/// Whether two words of the header are at least two spaces apart.
fn has_wide_gap(header: &[char]) -> bool {
    let first = header.iter().position(|&c| c != ' ').unwrap_or(0);
    let last = header.iter().rposition(|&c| c != ' ').unwrap_or(0);
    header[first..=last.max(first).min(header.len().saturating_sub(1))]
        .windows(2)
        .any(|pair| pair == [' ', ' '])
}

/// Screen column where each column of the table starts, the first one at 0.
fn column_starts(lines: &[Line]) -> Vec<usize> {
    let width = lines
        .iter()
        .map(|line| line.screen.len())
        .max()
        .unwrap_or(0);
    let mut used = vec![false; width];
    for line in lines {
        for (column, &character) in line.screen.iter().enumerate() {
            used[column] |= character != ' ';
        }
    }
    let header = lines.first().map_or(&[][..], |line| &line.screen);
    let named = |span: Range<usize>| {
        header
            .get(span.start.min(header.len())..span.end.min(header.len()))
            .is_some_and(|names| names.iter().any(|&c| c != ' '))
    };
    let mut starts = Vec::new();
    let mut column = 0;
    while column < width {
        if !used[column] {
            column += 1;
            continue;
        }
        let end = used[column..]
            .iter()
            .position(|used| !used)
            .map_or(width, |length| column + length);
        if named(column..end) {
            // The first column also takes what is left of its header.
            starts.push(if starts.is_empty() { 0 } else { column });
        }
        column = end;
    }
    starts
}

fn cells(line: &[char], starts: &[usize]) -> Vec<String> {
    let ends = starts.iter().skip(1).copied().chain([usize::MAX]);
    starts
        .iter()
        .zip(ends)
        .map(|(&start, end)| {
            let cell: String = line[start.min(line.len())..end.min(line.len())]
                .iter()
                .filter(|&&c| c != CONTINUATION)
                .collect();
            cell.trim().to_owned()
        })
        .collect()
}

#[cfg(test)]
mod tests;
