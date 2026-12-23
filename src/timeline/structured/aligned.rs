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
mod tests {
    use super::*;

    fn read(text: &str) -> Option<(Vec<String>, Vec<Vec<String>>)> {
        parse(text).map(|table| {
            let rows = table.rows.into_iter().map(|row| row.cells).collect();
            (table.columns, rows)
        })
    }

    fn strings(cells: &[&str]) -> Vec<String> {
        cells.iter().map(|&cell| cell.to_owned()).collect()
    }

    #[test]
    fn ps_aux() {
        let text = "\
USER         PID %CPU %MEM    VSZ   RSS TTY      STAT START   TIME COMMAND
root           1  0.0  0.0 168140 11892 ?        Ss   Dec01   0:05 /sbin/init splash
marmotz    41235 12.5  1.3  22980  6020 pts/0    R+   10:12   0:00 ps aux
";
        let (columns, rows) = read(text).unwrap_or_default();
        assert_eq!(
            columns,
            strings(&[
                "USER", "PID", "%CPU", "%MEM", "VSZ", "RSS", "TTY", "STAT", "START", "TIME",
                "COMMAND"
            ])
        );
        assert_eq!(
            rows.first(),
            Some(&strings(&[
                "root",
                "1",
                "0.0",
                "0.0",
                "168140",
                "11892",
                "?",
                "Ss",
                "Dec01",
                "0:05",
                "/sbin/init splash"
            ]))
        );
        assert_eq!(rows.len(), 2);
    }

    #[test]
    fn docker_ps() {
        let text = "\
CONTAINER ID   IMAGE          COMMAND                  CREATED       STATUS       PORTS                  NAMES
4c01db0b339c   nginx:latest   \"/docker-entrypoint.…\"   2 hours ago   Up 2 hours   0.0.0.0:8080->80/tcp   web
d7886598dbe2   redis:7        \"docker-entrypoint.s…\"   5 hours ago   Up 5 hours                          cache
";
        let (columns, rows) = read(text).unwrap_or_default();
        assert_eq!(
            columns,
            strings(&[
                "CONTAINER ID",
                "IMAGE",
                "COMMAND",
                "CREATED",
                "STATUS",
                "PORTS",
                "NAMES"
            ])
        );
        assert_eq!(
            rows.get(1),
            Some(&strings(&[
                "d7886598dbe2",
                "redis:7",
                "\"docker-entrypoint.s…\"",
                "5 hours ago",
                "Up 5 hours",
                "",
                "cache"
            ]))
        );
    }

    #[test]
    fn kubectl_get_pods() {
        let text = "\
NAME                     READY   STATUS             RESTARTS      AGE
nginx-7c5ddbdf54-abcde   1/1     Running            1 (2d ago)    3d
api-6d4b75cb6d-xyz12     0/1     CrashLoopBackOff   42 (5m ago)   12h
";
        let (columns, rows) = read(text).unwrap_or_default();
        assert_eq!(
            columns,
            strings(&["NAME", "READY", "STATUS", "RESTARTS", "AGE"])
        );
        assert_eq!(
            rows.get(1),
            Some(&strings(&[
                "api-6d4b75cb6d-xyz12",
                "0/1",
                "CrashLoopBackOff",
                "42 (5m ago)",
                "12h"
            ]))
        );
    }

    #[test]
    fn the_last_column_keeps_its_spaces_and_rows_keep_their_text() {
        let text = "ID  TITLE\n1   a b  c\n2   d e  f   \n3\n";
        let table = parse(text);
        let rows = table.map(|table| {
            table
                .rows
                .iter()
                .map(|row| (row.cells.join("|"), text[row.source.clone()].to_owned()))
                .collect::<Vec<_>>()
        });
        assert_eq!(
            rows,
            Some(vec![
                ("1|a b  c".to_owned(), "1   a b  c".to_owned()),
                ("2|d e  f".to_owned(), "2   d e  f   ".to_owned()),
                ("3|".to_owned(), "3".to_owned()),
            ])
        );
    }

    #[test]
    fn wide_characters_count_for_two_columns() {
        let (columns, rows) = read("NAME  SIZE\n日本  12\nab    3\n").unwrap_or_default();
        assert_eq!(columns, strings(&["NAME", "SIZE"]));
        assert_eq!(rows.first(), Some(&strings(&["日本", "12"])));
    }

    #[test]
    fn other_texts_are_refused() {
        let ls = "\
total 48
drwxr-xr-x  2 user user  4096 Dec  1 10:00 src
-rw-r--r--  1 user user 11892 Dec  1 10:00 Cargo.toml
";
        assert_eq!(read(ls), None);
        let prose = "The build finished without errors.\nRun the tests before you push.\n";
        assert_eq!(read(prose), None);
        // A numeric header, a lone header, a blank line between two blocks.
        assert_eq!(read("NAME  42\na     1\n"), None);
        assert_eq!(read("NAME  SIZE\n"), None);
        assert_eq!(read("NAME  SIZE\n\na     1\n"), None);
        assert_eq!(read(""), None);
    }
}
