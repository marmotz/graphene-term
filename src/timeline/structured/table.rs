//! Table of a CSV, TSV or column aligned output.

use std::ops::Range;

use csv::{ReaderBuilder, StringRecord};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColumnKind {
    /// Every non empty cell reads as a number.
    Number,
    Text,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub columns: Vec<String>,
    pub rows: Vec<Row>,
    /// One per column.
    pub kinds: Vec<ColumnKind>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub cells: Vec<String>,
    /// Bytes of the record in the parsed text, its line break excluded.
    pub source: Range<usize>,
}

impl Table {
    /// A table of rows that have one cell per column.
    pub fn new(columns: Vec<String>, rows: Vec<Row>) -> Self {
        let kinds = (0..columns.len())
            .map(|column| column_kind(rows.iter().filter_map(|row| row.cells.get(column))))
            .collect();
        Self {
            columns,
            rows,
            kinds,
        }
    }
}

/// A number as written in a cell: `inf` and `nan` are words, not numbers.
pub fn cell_number(cell: &str) -> Option<f64> {
    // A failure only means "not a number".
    cell.trim()
        .parse::<f64>()
        .ok()
        .filter(|number| number.is_finite())
}

fn column_kind<'a>(cells: impl Iterator<Item = &'a String>) -> ColumnKind {
    let mut filled = cells.filter(|cell| !cell.trim().is_empty()).peekable();
    if filled.peek().is_some() && filled.all(|cell| cell_number(cell).is_some()) {
        ColumnKind::Number
    } else {
        ColumnKind::Text
    }
}

/// Reads `text` as records separated by `delimiter`, the first one being the header.
/// `None` unless there are at least two records, all with the same two fields or more.
pub fn parse_delimited(text: &str, delimiter: u8) -> Option<Table> {
    let mut reader = ReaderBuilder::new()
        .delimiter(delimiter)
        .has_headers(false)
        .from_reader(text.as_bytes());
    let mut record = StringRecord::new();
    let mut columns: Option<Vec<String>> = None;
    let mut rows = Vec::new();
    loop {
        let start = usize::try_from(reader.position().byte()).ok()?;
        // A failure (fields of unequal count) only means "not this format".
        if !reader.read_record(&mut record).ok()? {
            break;
        }
        let end = usize::try_from(reader.position().byte()).ok()?;
        let cells: Vec<String> = record.iter().map(str::to_owned).collect();
        match columns {
            None if cells.len() < 2 => return None,
            None => columns = Some(cells),
            Some(_) => rows.push(Row {
                cells,
                source: trim_line_breaks(text, start..end),
            }),
        }
    }
    if rows.is_empty() {
        return None;
    }
    Some(Table::new(columns?, rows))
}

/// `range` without the line breaks at its ends, blank lines skipped by the reader included.
fn trim_line_breaks(text: &str, range: Range<usize>) -> Range<usize> {
    let slice = &text[range.clone()];
    let start = range.start + slice.len() - slice.trim_start_matches(['\r', '\n']).len();
    let end = start + text[start..range.end].trim_end_matches(['\r', '\n']).len();
    start..end
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sources<'a>(table: &Table, text: &'a str) -> Vec<&'a str> {
        table
            .rows
            .iter()
            .map(|row| &text[row.source.clone()])
            .collect()
    }

    #[test]
    fn quotes_and_line_breaks_stay_in_their_record() {
        let text = "name,note\r\n\"Doe, J\",\"two\nlines\"\r\n\nx,\"say \"\"hi\"\"\"\n";
        let table = parse_delimited(text, b',');
        let rows = table.as_ref().map(|table| {
            table
                .rows
                .iter()
                .map(|row| row.cells.clone())
                .collect::<Vec<_>>()
        });
        assert_eq!(
            rows,
            Some(vec![
                vec!["Doe, J".to_owned(), "two\nlines".to_owned()],
                vec!["x".to_owned(), "say \"hi\"".to_owned()],
            ])
        );
        assert_eq!(
            table.map(|table| sources(&table, text)),
            Some(vec!["\"Doe, J\",\"two\nlines\"", "x,\"say \"\"hi\"\"\""])
        );
    }

    #[test]
    fn columns_are_typed() {
        let text = "id,size,word,empty\n1,2.5,inf,\n2,,3,\n";
        let kinds = parse_delimited(text, b',').map(|table| table.kinds);
        assert_eq!(
            kinds,
            Some(vec![
                ColumnKind::Number,
                ColumnKind::Number,
                ColumnKind::Text,
                ColumnKind::Text,
            ])
        );
    }

    #[test]
    fn unequal_or_single_fields_are_refused() {
        assert_eq!(parse_delimited("a,b\n1,2,3\n", b','), None);
        assert_eq!(parse_delimited("a,b\n1\n", b','), None);
        assert_eq!(parse_delimited("a\nb\n", b','), None);
        assert_eq!(parse_delimited("a,b\n", b','), None);
        assert_eq!(parse_delimited("", b','), None);
    }
}
