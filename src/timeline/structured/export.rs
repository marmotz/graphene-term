//! Conversions of parsed data to JSON, YAML, TOML, CSV and Markdown.
//!
//! The cells of a table stay text: nothing is typed on the way out.

use std::collections::{HashMap, HashSet};

use csv::WriterBuilder;

use crate::timeline::structured::Data;
use crate::timeline::structured::table::Table;
use crate::timeline::structured::tree::Node;

/// Format an output can be converted to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Json,
    Yaml,
    Toml,
    Csv,
    Markdown,
}

impl Target {
    /// Name of the format, the same in every language.
    pub fn name(self) -> &'static str {
        match self {
            Target::Json => "JSON",
            Target::Yaml => "YAML",
            Target::Toml => "TOML",
            Target::Csv => "CSV",
            Target::Markdown => "Markdown",
        }
    }
}

const TARGETS: [Target; 5] = [
    Target::Json,
    Target::Yaml,
    Target::Toml,
    Target::Csv,
    Target::Markdown,
];

/// Name of the array of tables holding the rows of a table written as TOML.
const TOML_ROWS: &str = "rows";

/// A tree read as rows of scalars. An array of arrays has no header.
struct Tabular {
    header: Option<Vec<String>>,
    rows: Vec<Vec<String>>,
}

/// Conversions that succeed for `data`, in menu order.
pub fn targets(data: &Data) -> Vec<Target> {
    TARGETS
        .into_iter()
        .filter(|&target| match target {
            Target::Json | Target::Yaml | Target::Markdown => true,
            Target::Toml => match data {
                Data::Tree(node @ Node::Object(_)) => fits_toml(node),
                Data::Tree(_) => false,
                Data::Table(_) => true,
            },
            Target::Csv => match data {
                Data::Tree(node) => tabular(node).is_some(),
                Data::Table(_) => true,
            },
        })
        .collect()
}

/// `data` written as `target`, `None` when that conversion is not possible.
pub fn export(data: &Data, target: Target) -> Option<String> {
    match data {
        Data::Tree(node) => export_tree(node, target),
        Data::Table(table) => export_table(table, target),
    }
}

fn export_tree(node: &Node, target: Target) -> Option<String> {
    match target {
        Target::Json => json(node),
        Target::Yaml => yaml(node),
        Target::Toml => matches!(node, Node::Object(_))
            .then(|| toml_text(node))
            .flatten(),
        Target::Csv => tabular(node).and_then(|rows| csv_text(rows.header.as_deref(), &rows.rows)),
        Target::Markdown => match tabular(node) {
            Some(rows) => Some(markdown_table(rows.header.as_deref(), &rows.rows)),
            None => json(node).map(|json| format!("```json\n{json}\n```\n")),
        },
    }
}

fn export_table(table: &Table, target: Target) -> Option<String> {
    let cells = || -> Vec<Vec<String>> { table.rows.iter().map(|row| row.cells.clone()).collect() };
    match target {
        Target::Json => json(&records(table)),
        Target::Yaml => yaml(&records(table)),
        Target::Toml => toml_text(&Node::Object(vec![(TOML_ROWS.to_owned(), records(table))])),
        Target::Csv => csv_text(Some(&table.columns), &cells()),
        Target::Markdown => Some(markdown_table(Some(&table.columns), &cells())),
    }
}

/// The rows of a table as objects keyed by the headers.
fn records(table: &Table) -> Node {
    let keys = unique_names(&table.columns);
    Node::Array(
        table
            .rows
            .iter()
            .map(|row| {
                Node::Object(
                    keys.iter()
                        .cloned()
                        .zip(row.cells.iter().map(|cell| Node::String(cell.clone())))
                        .collect(),
                )
            })
            .collect(),
    )
}

/// The headers with a suffix on the repeated ones (`name_2`): keys must be unique.
fn unique_names(columns: &[String]) -> Vec<String> {
    let mut used = HashSet::new();
    columns
        .iter()
        .map(|column| {
            let mut name = column.clone();
            let mut index = 1;
            while !used.insert(name.clone()) {
                index += 1;
                name = format!("{column}_{index}");
            }
            name
        })
        .collect()
}

// In the three writers below, a failure means the format cannot hold the value, which
// `None` tells: the conversion is not offered.

fn json(node: &Node) -> Option<String> {
    serde_json::to_string_pretty(node).ok()
}

fn yaml(node: &Node) -> Option<String> {
    serde_saphyr::to_string(node).ok()
}

fn toml_text(node: &Node) -> Option<String> {
    fits_toml(node)
        .then(|| toml::to_string_pretty(node).ok())
        .flatten()
}

/// TOML has no null and its integers stop at 64 signed bits.
fn fits_toml(node: &Node) -> bool {
    match node {
        Node::Null => false,
        Node::Bool(_) | Node::String(_) => true,
        Node::Number(text) => !is_integer(text) || text.parse::<i64>().is_ok(),
        Node::Array(items) => items.iter().all(fits_toml),
        Node::Object(entries) => entries.iter().all(|(_, value)| fits_toml(value)),
    }
}

fn is_integer(text: &str) -> bool {
    let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
    !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
}

/// The text of a scalar in a cell, `None` for an array or an object.
fn scalar(node: &Node) -> Option<String> {
    match node {
        Node::Null => Some(String::new()),
        Node::Bool(value) => Some(value.to_string()),
        Node::Number(text) | Node::String(text) => Some(text.clone()),
        Node::Array(_) | Node::Object(_) => None,
    }
}

/// An array of objects with scalar values, columns in order of first appearance, or an
/// array of arrays of scalars, short rows padded with empty cells.
fn tabular(node: &Node) -> Option<Tabular> {
    let Node::Array(items) = node else {
        return None;
    };
    match items.first()? {
        Node::Object(_) => tabular_objects(items),
        Node::Array(_) => tabular_arrays(items),
        Node::Null | Node::Bool(_) | Node::Number(_) | Node::String(_) => None,
    }
}

fn tabular_objects(items: &[Node]) -> Option<Tabular> {
    let mut columns: Vec<String> = Vec::new();
    let mut positions: HashMap<&str, usize> = HashMap::new();
    let mut sparse: Vec<Vec<(usize, String)>> = Vec::new();
    for item in items {
        let Node::Object(entries) = item else {
            return None;
        };
        let mut cells = Vec::with_capacity(entries.len());
        for (key, value) in entries {
            let position = *positions.entry(key).or_insert_with(|| {
                columns.push(key.clone());
                columns.len() - 1
            });
            cells.push((position, scalar(value)?));
        }
        sparse.push(cells);
    }
    if columns.is_empty() {
        return None;
    }
    let rows = sparse
        .into_iter()
        .map(|cells| {
            let mut row = vec![String::new(); columns.len()];
            for (position, cell) in cells {
                row[position] = cell;
            }
            row
        })
        .collect();
    Some(Tabular {
        header: Some(columns),
        rows,
    })
}

fn tabular_arrays(items: &[Node]) -> Option<Tabular> {
    let mut rows = items
        .iter()
        .map(|item| match item {
            Node::Array(cells) => cells.iter().map(scalar).collect::<Option<Vec<_>>>(),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    let width = rows.iter().map(Vec::len).max()?;
    if width == 0 {
        return None;
    }
    for row in &mut rows {
        row.resize(width, String::new());
    }
    Some(Tabular { header: None, rows })
}

fn csv_text(header: Option<&[String]>, rows: &[Vec<String>]) -> Option<String> {
    let mut writer = WriterBuilder::new().from_writer(Vec::new());
    for record in header.into_iter().chain(rows.iter().map(Vec::as_slice)) {
        // A failure (rows of unequal length) makes the conversion impossible.
        writer.write_record(record).ok()?;
    }
    String::from_utf8(writer.into_inner().ok()?).ok()
}

/// A Markdown table. Without a header the columns are numbered: Markdown requires one.
fn markdown_table(header: Option<&[String]>, rows: &[Vec<String>]) -> String {
    let width = header.map_or_else(|| rows.first().map_or(0, Vec::len), <[String]>::len);
    let numbers: Vec<String>;
    let header = match header {
        Some(header) => header,
        None => {
            numbers = (1..=width).map(|column| column.to_string()).collect();
            &numbers
        }
    };
    let mut text = markdown_row(header);
    text.push('|');
    text.push_str(&" --- |".repeat(width));
    text.push('\n');
    for row in rows {
        text.push_str(&markdown_row(row));
    }
    text
}

fn markdown_row(cells: &[String]) -> String {
    let mut line = String::from("|");
    for cell in cells {
        line.push(' ');
        line.push_str(
            &cell
                .replace('|', "\\|")
                .replace("\r\n", "<br>")
                .replace(['\r', '\n'], "<br>"),
        );
        line.push_str(" |");
    }
    line.push('\n');
    line
}

#[cfg(test)]
mod tests;
