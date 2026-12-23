//! Draws a structured view into a terminal grid, like the output it stands for, with the
//! map of its clickable zones.

use std::ops::Range;

use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::Term;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::{Color, NamedColor};
use unicode_width::UnicodeWidthChar;

use crate::input::line_edit::LineEdit;
use crate::timeline::structured::Data;
use crate::timeline::structured::state::{Order, PathStep, TreeFilter, ViewState};
use crate::timeline::structured::table::{ColumnKind, Table};
use crate::timeline::structured::tree::Node;

/// Spaces between two columns of a table.
const GUTTER: usize = 2;

/// What a row of the view shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowKind {
    /// The line of the filter.
    Filter,
    /// The header of a table.
    Header,
    /// The record of this index in [`Table::rows`].
    Row(usize),
    /// The node of this path.
    Node(Vec<PathStep>),
}

/// What a click on columns of a row does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Folds or unfolds the node of this path.
    Toggle(Vec<PathStep>),
    /// Sorts this column.
    Sort(usize),
    /// Types in the filter.
    Filter,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Zone {
    pub columns: Range<usize>,
    pub action: Action,
}

/// The meaning of one row of the grid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowZones {
    pub kind: RowKind,
    pub zones: Vec<Zone>,
}

/// Text of one color in a row.
#[derive(Clone, Debug)]
struct Span {
    text: String,
    color: NamedColor,
    bold: bool,
    inverse: bool,
}

impl Span {
    fn new(text: impl Into<String>, color: NamedColor) -> Self {
        Self {
            text: text.into(),
            color,
            bold: false,
            inverse: false,
        }
    }

    fn plain(text: impl Into<String>) -> Self {
        Self::new(text, NamedColor::Foreground)
    }

    fn width(&self) -> usize {
        text_width(&self.text)
    }
}

/// A row before it is written: a `wrap` row continues on the next grid lines, others are
/// cut at the pane width.
struct Row {
    spans: Vec<Span>,
    wrap: bool,
    meaning: RowZones,
}

/// The grid of a view and the meaning of its lines.
pub struct Drawing {
    pub grid: Term<VoidListener>,
    /// One per line of the grid.
    pub rows: Vec<RowZones>,
}

/// Draws `data` as `state` shows it, `columns` wide, its filter line starting with
/// `filter_label`, with its caret and selection when it is `focused`.
pub fn draw(
    data: &Data,
    state: &ViewState,
    columns: usize,
    filter_label: &str,
    focused: bool,
) -> Drawing {
    let columns = columns.max(2);
    let mut rows = vec![filter_row(&state.filter, columns, filter_label, focused)];
    match data {
        Data::Table(table) => table_rows(table, state, columns, &mut rows),
        Data::Tree(root) => tree_rows(root, state, &mut rows),
    }
    write(rows, columns)
}

/// The cell of the filter line, counted from the first, of the byte offset 0 of the
/// field.
pub fn filter_start(label: &str) -> usize {
    text_width(label) + 1
}

/// The byte offset in `text` of the cell `column` of the field.
pub fn filter_offset(text: &str, column: usize) -> usize {
    let mut used = 0;
    for (offset, c) in text.char_indices() {
        used += char_width(c);
        if used > column {
            return offset;
        }
    }
    text.len()
}

fn filter_row(field: &LineEdit, columns: usize, label: &str, focused: bool) -> Row {
    let text = field.text();
    let mut spans = vec![Span::new(format!("{label} "), NamedColor::BrightBlack)];
    let marked = if focused {
        // The selection, else the cell of the caret.
        let caret = field.caret();
        let next = text[caret..]
            .chars()
            .next()
            .map_or(caret, |c| caret + c.len_utf8());
        Some(field.selection().unwrap_or(caret..next))
    } else {
        None
    };
    match marked {
        Some(range) => {
            spans.push(Span::plain(&text[..range.start]));
            let mut inverse = Span::plain(match &text[range.clone()] {
                // The caret after the text.
                "" => " ",
                marked => marked,
            });
            inverse.inverse = true;
            spans.push(inverse);
            spans.push(Span::plain(&text[range.end..]));
        }
        None => spans.push(Span::plain(text)),
    }
    Row {
        spans,
        wrap: true,
        meaning: RowZones {
            kind: RowKind::Filter,
            zones: vec![Zone {
                columns: 0..columns,
                action: Action::Filter,
            }],
        },
    }
}

/// `text` on one line: control characters become spaces.
fn clean(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

fn char_width(c: char) -> usize {
    c.width().unwrap_or(0).min(2)
}

fn text_width(text: &str) -> usize {
    text.chars().map(char_width).sum()
}

/// `text` cut to `width` cells, ending with `…` when it was longer.
fn fit(text: &str, width: usize) -> String {
    if text_width(text) <= width {
        return text.to_owned();
    }
    let mut shown = String::new();
    let mut used = 1;
    for c in text.chars() {
        if used + char_width(c) > width {
            break;
        }
        used += char_width(c);
        shown.push(c);
    }
    shown.push('…');
    shown
}

/// Widths of the columns of `natural` widths in `columns` cells: cut proportionally when
/// their total does not fit, one cell at least each.
fn column_widths(natural: &[usize], columns: usize) -> Vec<usize> {
    let available = columns.saturating_sub(GUTTER * natural.len().saturating_sub(1));
    let total: usize = natural.iter().sum();
    if total <= available {
        return natural.to_vec();
    }
    let mut widths: Vec<usize> = natural
        .iter()
        .map(|width| (width * available / total).max(1))
        .collect();
    // The minimum of one cell can exceed the room: the widest columns give it back.
    while widths.iter().sum::<usize>() > available {
        let Some(widest) = widths.iter_mut().max_by_key(|width| **width) else {
            break;
        };
        if *widest <= 1 {
            break;
        }
        *widest -= 1;
    }
    widths
}

fn table_rows(table: &Table, state: &ViewState, columns: usize, rows: &mut Vec<Row>) {
    let headers: Vec<String> = table
        .columns
        .iter()
        .enumerate()
        .map(|(index, name)| match state.sort {
            Some((sorted, Order::Ascending)) if sorted == index => format!("{} ▲", clean(name)),
            Some((sorted, Order::Descending)) if sorted == index => format!("{} ▼", clean(name)),
            _ => clean(name),
        })
        .collect();
    let cells: Vec<Vec<String>> = table
        .rows
        .iter()
        .map(|row| row.cells.iter().map(|cell| clean(cell)).collect())
        .collect();
    let natural: Vec<usize> = (0..headers.len())
        .map(|column| {
            cells
                .iter()
                .filter_map(|row| row.get(column))
                .chain(headers.get(column))
                .map(|cell| text_width(cell))
                .max()
                .unwrap_or(0)
                .max(1)
        })
        .collect();
    let widths = column_widths(&natural, columns);
    let number = |column| table.kinds.get(column) == Some(&ColumnKind::Number);

    let line = |cells: &[String], header: bool| {
        let mut spans = Vec::new();
        let mut ranges = Vec::new();
        let mut at = 0;
        for (column, (cell, &width)) in cells.iter().zip(&widths).enumerate() {
            if column > 0 {
                spans.push(Span::plain(" ".repeat(GUTTER)));
                at += GUTTER;
            }
            let shown = fit(cell, width);
            let pad = " ".repeat(width.saturating_sub(text_width(&shown)));
            let text = if number(column) {
                format!("{pad}{shown}")
            } else {
                format!("{shown}{pad}")
            };
            let color = if number(column) && !header {
                NamedColor::Yellow
            } else {
                NamedColor::Foreground
            };
            spans.push(Span {
                text,
                color,
                bold: header,
                inverse: false,
            });
            ranges.push(at..at + width);
            at += width;
        }
        (spans, ranges)
    };

    let (spans, ranges) = line(&headers, true);
    rows.push(Row {
        spans,
        wrap: false,
        meaning: RowZones {
            kind: RowKind::Header,
            zones: ranges
                .into_iter()
                .enumerate()
                .map(|(column, columns)| Zone {
                    columns,
                    action: Action::Sort(column),
                })
                .collect(),
        },
    });
    rows.extend(state.table_rows(table).into_iter().map(|index| Row {
        spans: line(&cells[index], false).0,
        wrap: false,
        meaning: RowZones {
            kind: RowKind::Row(index),
            zones: Vec::new(),
        },
    }));
}

fn tree_rows(root: &Node, state: &ViewState, rows: &mut Vec<Row>) {
    let filter = state.tree_filter(root);
    let view = TreeView {
        state,
        filter: filter.as_ref(),
    };
    view.node(root, None, &mut Vec::new(), false, rows);
}

/// What the rows of a tree are drawn with.
struct TreeView<'a> {
    state: &'a ViewState,
    filter: Option<&'a TreeFilter>,
}

/// The text of a scalar and its color.
fn scalar(node: &Node) -> Span {
    match node {
        Node::Null => Span::new("null", NamedColor::Magenta),
        Node::Bool(value) => Span::new(value.to_string(), NamedColor::Magenta),
        Node::Number(text) => Span::new(clean(text), NamedColor::Yellow),
        // Writing a string as JSON cannot fail.
        Node::String(text) => Span::new(
            clean(&serde_json::to_string(text).unwrap_or_default()),
            NamedColor::Green,
        ),
        Node::Array(_) => Span::plain("[]"),
        Node::Object(_) => Span::plain("{}"),
    }
}

impl TreeView<'_> {
    /// The rows of `node`, named `key` in its parent, reached by `path`: its line, then those
    /// of its children when unfolded. Every level is indented by two columns. Under a filter,
    /// only the matches, their parents and what is `below` a match show.
    fn node(
        &self,
        node: &Node,
        key: Option<&str>,
        path: &mut Vec<PathStep>,
        below: bool,
        rows: &mut Vec<Row>,
    ) {
        let matched = self.filter.is_some_and(|f| f.matched.contains(path));
        let parent = self.filter.is_some_and(|f| f.parents.contains(path));
        if self.filter.is_some() && !(matched || parent || below) {
            return;
        }
        let below = below || matched;
        let count = match node {
            Node::Array(items) => items.len(),
            Node::Object(entries) => entries.len(),
            _ => 0,
        };
        let container = count > 0;
        let open = container && (parent || self.state.expanded.contains(path));
        let indent = 2 * path.len();
        let marker = match (container, open) {
            (true, true) => "▾ ",
            (true, false) => "▸ ",
            (false, _) => "  ",
        };
        let mut spans = vec![Span::plain(format!("{}{marker}", " ".repeat(indent)))];
        if let Some(key) = key {
            spans.push(Span::new(clean(key), NamedColor::Blue));
            spans.push(Span::plain(": "));
        }
        if !container {
            spans.push(scalar(node));
        } else if !open {
            spans.push(Span::new(
                match node {
                    Node::Array(_) => format!("[{count}]"),
                    _ => format!("{{{count}}}"),
                },
                NamedColor::BrightBlack,
            ));
        }
        let width: usize = spans.iter().map(Span::width).sum();
        // The parents of a match stay unfolded.
        let zones = if container && !parent {
            vec![Zone {
                columns: indent..width.max(indent + 1),
                action: Action::Toggle(path.clone()),
            }]
        } else {
            Vec::new()
        };
        rows.push(Row {
            spans,
            wrap: true,
            meaning: RowZones {
                kind: RowKind::Node(path.clone()),
                zones,
            },
        });
        if !open {
            return;
        }
        match node {
            Node::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    path.push(PathStep::Index(index));
                    self.node(item, Some(&index.to_string()), path, below, rows);
                    path.pop();
                }
            }
            Node::Object(entries) => {
                for (key, value) in entries {
                    path.push(PathStep::Key(key.clone()));
                    self.node(value, Some(key), path, below, rows);
                    path.pop();
                }
            }
            _ => {}
        }
    }
}

/// A character placed in the grid.
struct Glyph {
    c: char,
    column: usize,
    color: NamedColor,
    bold: bool,
    inverse: bool,
    wide: bool,
}

/// The characters of `row` over as many lines of `columns` cells as it takes.
fn lay_out(row: &Row, columns: usize) -> Vec<Vec<Glyph>> {
    let mut lines = vec![Vec::new()];
    let mut column = 0;
    for span in &row.spans {
        for c in span.text.chars() {
            let width = char_width(c);
            if width == 0 {
                continue;
            }
            if column + width > columns {
                if !row.wrap {
                    return lines;
                }
                lines.push(Vec::new());
                column = 0;
            }
            if let Some(line) = lines.last_mut() {
                line.push(Glyph {
                    c,
                    column,
                    color: span.color,
                    bold: span.bold,
                    inverse: span.inverse,
                    wide: width > 1,
                });
            }
            column += width;
        }
    }
    lines
}

/// Dimensions of the grid of a view.
struct Size {
    columns: usize,
    lines: usize,
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.lines
    }

    fn screen_lines(&self) -> usize {
        self.lines
    }

    fn columns(&self) -> usize {
        self.columns
    }
}

fn write(rows: Vec<Row>, columns: usize) -> Drawing {
    let laid: Vec<Vec<Vec<Glyph>>> = rows.iter().map(|row| lay_out(row, columns)).collect();
    let lines = laid.iter().map(Vec::len).sum();
    let config = alacritty_terminal::term::Config {
        scrolling_history: 0,
        ..Default::default()
    };
    let mut term = Term::new(config, &Size { columns, lines }, VoidListener);
    let mut meanings = Vec::with_capacity(lines);
    let mut line = 0;
    for (row, parts) in rows.into_iter().zip(laid) {
        let count = parts.len();
        for (part, glyphs) in parts.into_iter().enumerate() {
            let cells = &mut term.grid_mut()[Line(line)];
            for glyph in glyphs {
                let cell = &mut cells[Column(glyph.column)];
                cell.c = glyph.c;
                cell.fg = Color::Named(glyph.color);
                if glyph.bold {
                    cell.flags.insert(Flags::BOLD);
                }
                if glyph.inverse {
                    cell.flags.insert(Flags::INVERSE);
                }
                if glyph.wide {
                    cell.flags.insert(Flags::WIDE_CHAR);
                    let spacer = &mut cells[Column(glyph.column + 1)];
                    spacer.flags.insert(Flags::WIDE_CHAR_SPACER);
                }
            }
            if part + 1 < count {
                cells[Column(columns - 1)].flags.insert(Flags::WRAPLINE);
            }
            meanings.push(row.meaning.clone());
            line += 1;
        }
    }
    Drawing {
        grid: term,
        rows: meanings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::structured::detect::detect;

    fn data(text: &str) -> Data {
        detect(text).expect("structured").1
    }

    fn lines(drawing: &Drawing) -> Vec<String> {
        let grid = &drawing.grid;
        (0..grid.screen_lines())
            .map(|line| {
                (0..grid.columns())
                    .map(|column| &grid.grid()[Line(line as i32)][Column(column)])
                    .filter(|cell| !cell.flags.contains(Flags::WIDE_CHAR_SPACER))
                    .map(|cell| cell.c)
                    .collect::<String>()
                    .trim_end()
                    .to_owned()
            })
            .collect()
    }

    fn opened(data: &Data, columns: usize) -> Drawing {
        draw(data, &ViewState::new(data), columns, "Filter:", false)
    }

    fn color(drawing: &Drawing, line: i32, column: usize) -> Color {
        drawing.grid.grid()[Line(line)][Column(column)].fg
    }

    #[test]
    fn a_tree_opens_on_its_first_level() {
        let data = data(r#"{"a": "x\ny", "b": {"c": {"d": 1}}, "e": [true, null], "f": []}"#);
        let drawing = opened(&data, 30);
        assert_eq!(
            lines(&drawing),
            [
                "Filter:",
                "▾",
                "    a: \"x\\ny\"",
                "  ▾ b:",
                "    ▸ c: {1}",
                "  ▾ e:",
                "      0: true",
                "      1: null",
                "    f: []",
            ]
        );
    }

    #[test]
    fn a_tree_is_colored_and_has_toggle_zones() {
        let data = data(r#"{"n": 1, "s": "x", "b": false, "o": {"k": {"z": 1}}}"#);
        let drawing = opened(&data, 30);
        let named = Color::Named;
        assert_eq!(color(&drawing, 2, 4), named(NamedColor::Blue));
        assert_eq!(color(&drawing, 2, 7), named(NamedColor::Yellow));
        assert_eq!(color(&drawing, 3, 7), named(NamedColor::Green));
        assert_eq!(color(&drawing, 4, 7), named(NamedColor::Magenta));
        assert_eq!(drawing.rows.len(), drawing.grid.screen_lines());
        assert_eq!(drawing.rows[0].zones[0].action, Action::Filter);
        assert_eq!(drawing.rows[2].zones, []);
        let path = vec![PathStep::Key("o".to_owned()), PathStep::Key("k".to_owned())];
        assert_eq!(drawing.rows[6].kind, RowKind::Node(path.clone()));
        assert_eq!(drawing.rows[6].zones[0].action, Action::Toggle(path));
        assert_eq!(drawing.rows[6].zones[0].columns.start, 4);
    }

    #[test]
    fn a_long_tree_line_wraps_and_keeps_its_meaning() {
        let data = data(r#"{"k": "abcdefghij"}"#);
        let drawing = opened(&data, 10);
        let shown = lines(&drawing);
        assert_eq!(&shown[2..], ["    k: \"ab", "cdefghij\""]);
        assert_eq!(drawing.rows[2], drawing.rows[3]);
        assert!(
            drawing.grid.grid()[Line(2)][Column(9)]
                .flags
                .contains(Flags::WRAPLINE)
        );
    }

    #[test]
    fn a_table_aligns_numbers_and_cuts_wide_columns() {
        let data = data("name,size\nalpha,5\nbeta,1200\n");
        let drawing = opened(&data, 40);
        assert_eq!(
            lines(&drawing)[1..],
            ["name   size", "alpha     5", "beta   1200"]
        );
        let header = &drawing.grid.grid()[Line(1)][Column(0)];
        assert!(header.flags.contains(Flags::BOLD));
        assert_eq!(color(&drawing, 2, 10), Color::Named(NamedColor::Yellow));
        assert_eq!(drawing.rows[1].kind, RowKind::Header);
        assert_eq!(drawing.rows[1].zones[1].action, Action::Sort(1));
        assert_eq!(drawing.rows[1].zones[1].columns, 7..11);
        assert_eq!(drawing.rows[3].kind, RowKind::Row(1));

        let narrow = opened(&data, 8);
        assert_eq!(lines(&narrow)[1..], ["na…  s…", "al…   5", "be…  1…"]);
    }

    #[test]
    fn a_sorted_column_shows_its_order_and_wide_characters_keep_two_cells() {
        let data = data("name,size\n東京,5\n");
        let mut state = ViewState::new(&data);
        state.sort = Some((1, Order::Descending));
        state.filter = LineEdit::new("京");
        let drawing = draw(&data, &state, 40, "Filtre :", false);
        assert_eq!(
            lines(&drawing),
            ["Filtre : 京", "name  size ▼", "東京       5"]
        );
    }

    #[test]
    fn a_filtered_table_shows_the_matching_rows_in_order() {
        let data = data("name,size\nalpha,5\nbeta,1200\ngamma,7\n");
        let mut state = ViewState::new(&data);
        state.sort = Some((1, Order::Ascending));
        state.filter = LineEdit::new("MM");
        let drawing = draw(&data, &state, 40, "Filter:", false);
        assert_eq!(
            lines(&drawing),
            ["Filter: MM", "name   size ▲", "gamma       7"]
        );
        assert_eq!(drawing.rows[2].kind, RowKind::Row(2));
    }

    #[test]
    fn a_filtered_tree_shows_the_matches_under_their_parents() {
        let data = data(r#"{"a": {"b": {"c": "hit", "d": 1}}, "e": {"hit": {"f": 2}}, "g": 3}"#);
        let mut state = ViewState::new(&data);
        state.filter = LineEdit::new("hit");
        let drawing = draw(&data, &state, 40, "Filter:", false);
        assert_eq!(
            lines(&drawing)[1..],
            [
                "▾",
                "  ▾ a:",
                "    ▾ b:",
                "        c: \"hit\"",
                "  ▾ e:",
                "    ▸ hit: {1}",
            ]
        );
        // The parents of a match have no toggle, the match itself does.
        assert!(drawing.rows[3].zones.is_empty());
        assert_eq!(drawing.rows[6].zones.len(), 1);
        // Unfolding a match shows what it holds.
        state.toggle(&[
            PathStep::Key("e".to_owned()),
            PathStep::Key("hit".to_owned()),
        ]);
        let drawing = draw(&data, &state, 40, "Filter:", false);
        assert_eq!(
            lines(&drawing).last().map(String::as_str),
            Some("        f: 2")
        );

        state.filter = LineEdit::new("absent");
        let drawing = draw(&data, &state, 40, "Filter:", false);
        assert_eq!(lines(&drawing), ["Filter: absent"]);
    }

    #[test]
    fn a_focused_filter_shows_its_caret_and_selection() {
        let data = data("name,size\nalpha,5\n");
        let mut state = ViewState::new(&data);
        let inverse = |drawing: &Drawing| -> Vec<usize> {
            (0..drawing.grid.columns())
                .filter(|&column| {
                    drawing.grid.grid()[Line(0)][Column(column)]
                        .flags
                        .contains(Flags::INVERSE)
                })
                .collect()
        };
        let drawn = |state: &ViewState, focused| draw(&data, state, 20, "Filter:", focused);
        assert!(inverse(&drawn(&state, false)).is_empty());
        assert_eq!(inverse(&drawn(&state, true)), [8]);
        state.filter = LineEdit::new("ab");
        assert_eq!(inverse(&drawn(&state, true)), [10]);
        state.filter.click(0);
        assert_eq!(inverse(&drawn(&state, true)), [8]);
        state.filter.select_all();
        assert_eq!(inverse(&drawn(&state, true)), [8, 9]);
    }

    #[test]
    fn a_cell_of_the_field_gives_its_byte_offset() {
        assert_eq!(filter_start("Filter:"), 8);
        assert_eq!(filter_offset("a東b", 0), 0);
        assert_eq!(filter_offset("a東b", 2), 1);
        assert_eq!(filter_offset("a東b", 3), 4);
        assert_eq!(filter_offset("a東b", 9), 5);
    }

    #[test]
    fn column_widths_shrink_to_the_pane() {
        assert_eq!(column_widths(&[3, 4], 20), [3, 4]);
        assert_eq!(column_widths(&[10, 30], 22), [5, 15]);
        // Too many columns for the pane: one cell each.
        assert_eq!(column_widths(&[5, 5, 5], 4), [1, 1, 1]);
    }
}
