//! Recognizes the format of an output. The first rule that succeeds wins.

use crate::timeline::structured::aligned;
use crate::timeline::structured::table;
use crate::timeline::structured::tree::{self, Node};
use crate::timeline::structured::{Data, Format};

/// Format and parsed content of `text`, the cleaned output of a command.
pub fn detect(text: &str) -> Option<(Format, Data)> {
    if text.trim_start().starts_with(['{', '['])
        && let Some(node) = tree::parse_json(text)
    {
        return Some((Format::Json, Data::Tree(node)));
    }
    // Every other format needs two lines.
    text.lines().filter(|line| !line.trim().is_empty()).nth(1)?;
    if let Some(node) = tree::parse_json_lines(text) {
        return Some((Format::JsonLines, Data::Tree(node)));
    }
    // Tab first: the cells of a TSV may hold commas.
    for (format, delimiter) in [(Format::Tsv, b'\t'), (Format::Csv, b',')] {
        if let Some(table) = table::parse_delimited(text, delimiter) {
            return Some((format, Data::Table(table)));
        }
    }
    // TOML before YAML: `key = value` lines are not structured YAML.
    if let Some(node) = tree::parse_toml(text)
        && matches!(&node, Node::Object(entries) if !entries.is_empty())
    {
        return Some((Format::Toml, Data::Tree(node)));
    }
    // A scalar root is refused: almost any text is a YAML scalar.
    if let Some(node @ (Node::Array(_) | Node::Object(_))) = tree::parse_yaml(text) {
        return Some((Format::Yaml, Data::Tree(node)));
    }
    aligned::parse(text).map(|table| (Format::Aligned, Data::Table(table)))
}

/// Format and parsed content of the output of a running command: only the formats read
/// line by line, a partial document cannot be parsed. With `known`, the format already
/// found, no other one is looked for.
pub fn detect_live(text: &str, known: Option<Format>) -> Option<(Format, Data)> {
    text.lines().filter(|line| !line.trim().is_empty()).nth(1)?;
    [Format::JsonLines, Format::Tsv, Format::Csv, Format::Aligned]
        .into_iter()
        .filter(|format| known.is_none_or(|known| known == *format))
        .find_map(|format| {
            let data = match format {
                Format::JsonLines => Data::Tree(tree::parse_json_lines(text)?),
                Format::Tsv => Data::Table(table::parse_delimited(text, b'\t')?),
                Format::Csv => Data::Table(table::parse_delimited(text, b',')?),
                Format::Aligned => Data::Table(aligned::parse(text)?),
                Format::Json | Format::Yaml | Format::Toml => return None,
            };
            Some((format, data))
        })
}

#[cfg(test)]
mod tests;
