//! Structured data found in the output of a command: recognizes JSON, JSON Lines, YAML,
//! TOML, CSV / TSV and column aligned tables. Pure, no window or file access, apart from
//! the detection thread ([`worker`]).

mod aligned;
pub mod copy;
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

use crate::timeline::structured::render::{Action, Drawing, RowZones};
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
    /// The format of the data, kept while the frozen output is analyzed anew.
    pub format: Format,
    pub state: ViewState,
    /// The drawn view.
    pub grid: Term<VoidListener>,
    /// The meaning of each line of `grid`.
    pub rows: Vec<RowZones>,
    /// What `grid` was drawn from.
    data: Arc<Data>,
    filter_label: String,
    /// Whether the filter has the keyboard: its caret shows.
    focused: bool,
    /// The text of the filtered result shown, when the view is not that of the output:
    /// closing it goes back to the filter.
    result_text: Option<String>,
}

impl StructuredView {
    pub fn open(format: Format, data: Arc<Data>, columns: usize, filter_label: &str) -> Self {
        let state = ViewState::new(&data);
        let Drawing { grid, rows } = render::draw(&data, &state, columns, filter_label, false);
        Self {
            format,
            state,
            grid,
            rows,
            data,
            filter_label: filter_label.to_owned(),
            focused: false,
            result_text: None,
        }
    }

    /// The view of the JSON result of an output filter, whose text is `text`.
    pub fn of_result(mut self, text: String) -> Self {
        self.result_text = Some(text);
        self
    }

    /// The text of the filtered result shown, `None` for the view of an output.
    pub fn result_text(&self) -> Option<&str> {
        self.result_text.as_deref()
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
        // Nodes that appeared in a running command open like the first ones.
        self.state.expand_new(&self.data, data);
        self.data = Arc::clone(data);
        self.filter_label.clear();
        self.filter_label.push_str(filter_label);
        self.refresh(columns);
        true
    }

    /// Draws the view again, `columns` wide, after its state changed.
    pub fn refresh(&mut self, columns: usize) {
        let Drawing { grid, rows } = render::draw(
            &self.data,
            &self.state,
            columns,
            &self.filter_label,
            self.focused,
        );
        self.grid = grid;
        self.rows = rows;
    }

    /// The data the view shows.
    pub fn data(&self) -> &Arc<Data> {
        &self.data
    }

    pub fn focused(&self) -> bool {
        self.focused
    }

    /// Gives the filter the keyboard or takes it back; [`Self::refresh`] shows it.
    pub fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }

    /// The action of the cell `column` of the line `line` of the grid.
    pub fn action_at(&self, line: usize, column: usize) -> Option<&Action> {
        self.rows
            .get(line)?
            .zones
            .iter()
            .find(|zone| zone.columns.contains(&column))
            .map(|zone| &zone.action)
    }

    /// Applies a click on the cell `column` of the line `line`: folds, sorts, or places
    /// the caret of the filter. Returns the action of the cell, if it has one.
    pub fn click(&mut self, line: usize, column: usize) -> Option<Action> {
        let action = self.action_at(line, column)?.clone();
        match &action {
            Action::Toggle(path) => self.state.toggle(path),
            Action::Sort(sorted) => self.state.cycle_sort(*sorted),
            Action::Filter => {
                let cell = (line * self.grid.columns() + column)
                    .saturating_sub(render::filter_start(&self.filter_label));
                let at = render::filter_offset(self.state.filter.text(), cell);
                self.state.filter.click(at);
            }
        }
        Some(action)
    }
}
