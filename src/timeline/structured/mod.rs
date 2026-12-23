//! Structured data found in the output of a command: recognizes JSON, JSON Lines, YAML,
//! TOML, CSV / TSV and column aligned tables. Pure, no window or file access, apart from
//! the detection thread ([`worker`]).

mod aligned;
pub mod detect;
pub mod export;
pub mod render;
pub mod state;
pub mod table;
pub mod tree;
pub mod worker;

use std::sync::Arc;

use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::Term;

use crate::timeline::structured::render::{Drawing, RowZones};
use crate::timeline::structured::state::ViewState;
use crate::timeline::structured::table::Table;
use crate::timeline::structured::tree::Node;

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
#[derive(Default)]
pub struct Structured {
    pub detection: Detection,
    /// The view shown in place of the output, when open.
    pub view: Option<StructuredView>,
}

/// An open structured view.
pub struct StructuredView {
    pub state: ViewState,
    /// The drawn view.
    pub grid: Term<VoidListener>,
    /// The meaning of each line of `grid`.
    pub rows: Vec<RowZones>,
    /// What `grid` was drawn from.
    data: Arc<Data>,
    filter_label: String,
}

impl StructuredView {
    pub fn open(data: Arc<Data>, columns: usize, filter_label: &str) -> Self {
        let state = ViewState::new(&data);
        let Drawing { grid, rows } = render::draw(&data, &state, columns, filter_label);
        Self {
            state,
            grid,
            rows,
            data,
            filter_label: filter_label.to_owned(),
        }
    }

    /// Draws the view again when `data`, the width or the label changed. Returns whether
    /// it did.
    pub fn redraw(&mut self, data: &Arc<Data>, columns: usize, filter_label: &str) -> bool {
        if Arc::ptr_eq(data, &self.data)
            && self.grid.columns() == columns.max(2)
            && self.filter_label == filter_label
        {
            return false;
        }
        let Drawing { grid, rows } = render::draw(data, &self.state, columns, filter_label);
        self.grid = grid;
        self.rows = rows;
        self.data = Arc::clone(data);
        self.filter_label.clear();
        self.filter_label.push_str(filter_label);
        true
    }
}
