//! What the user did to a structured view: unfolded nodes, sort and filter.

use std::collections::HashSet;

use crate::timeline::structured::Data;
use crate::timeline::structured::tree::Node;

/// One step from the root of a tree to a node.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum PathStep {
    Key(String),
    Index(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Ascending,
    Descending,
}

/// State of a view; it is lost when the view closes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewState {
    /// Paths of the unfolded nodes of a tree; the root has the empty path.
    pub expanded: HashSet<Vec<PathStep>>,
    /// Sorted column of a table.
    pub sort: Option<(usize, Order)>,
    /// Text the shown rows or nodes must contain.
    pub filter: String,
}

impl ViewState {
    /// The state of a view being opened: the root and the first level unfolded.
    pub fn new(data: &Data) -> Self {
        let mut state = Self::default();
        if let Data::Tree(root) = data {
            state.expanded.insert(Vec::new());
            let children: Vec<PathStep> = match root {
                Node::Array(items) => (0..items.len()).map(PathStep::Index).collect(),
                Node::Object(entries) => entries
                    .iter()
                    .map(|(key, _)| PathStep::Key(key.clone()))
                    .collect(),
                _ => Vec::new(),
            };
            state
                .expanded
                .extend(children.into_iter().map(|step| vec![step]));
        }
        state
    }
}
