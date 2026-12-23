//! Structured data found in the output of a command: recognizes JSON, JSON Lines, YAML,
//! TOML, CSV / TSV and column aligned tables. Pure, no window or file access, apart from
//! the detection thread ([`worker`]).

mod aligned;
pub mod detect;
pub mod export;
pub mod table;
pub mod tree;
pub mod worker;

use std::sync::Arc;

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

/// Progress of the format detection of a block output.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Detection {
    /// Not sent to the detection thread yet.
    #[default]
    Pending,
    /// Sent, the answer is awaited.
    Queued,
    /// The format, the parsed content and the size of the text in bytes.
    Found(Format, Arc<Data>, usize),
    /// No structured format.
    None,
}

/// Structured data state of a block.
#[derive(Debug, Default)]
pub struct Structured {
    pub detection: Detection,
}
