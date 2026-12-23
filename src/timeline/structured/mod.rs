//! Structured data found in the output of a command: recognizes JSON, JSON Lines, YAML,
//! TOML, CSV / TSV and column aligned tables. Pure: no window, thread or file access.

mod aligned;
pub mod detect;
pub mod export;
pub mod table;
pub mod tree;

use crate::timeline::structured::table::Table;
use crate::timeline::structured::tree::Node;

#[expect(dead_code, reason = "warning of the structured view toggle")]
/// Size of an output, in bytes, above which showing it structured may be slow.
pub const WARN_SIZE: usize = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Json,
    JsonLines,
    Yaml,
    Toml,
    Csv,
    Tsv,
    Aligned,
}

/// Parsed content of an output.
#[derive(Debug, PartialEq)]
pub enum Data {
    Tree(Node),
    Table(Table),
}
