//! What the user did to a structured view: unfolded nodes, sort and filter.

use std::cmp::Ordering;
use std::collections::HashSet;

use crate::input::line_edit::LineEdit;
use crate::timeline::structured::Data;
use crate::timeline::structured::table::{ColumnKind, Table, cell_number};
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
    /// Field of the text the shown rows or nodes must contain.
    pub filter: LineEdit,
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

    /// Unfolds the first level nodes `new` has beyond those of `old`; the others keep
    /// their fold.
    pub fn expand_new(&mut self, old: &Data, new: &Data) {
        if let (Data::Tree(Node::Array(old)), Data::Tree(Node::Array(new))) = (old, new) {
            let added = (old.len()..new.len()).map(|index| vec![PathStep::Index(index)]);
            self.expanded.extend(added);
        }
    }

    /// Folds the node of `path` when unfolded, else unfolds it.
    pub fn toggle(&mut self, path: &[PathStep]) {
        if !self.expanded.remove(path) {
            self.expanded.insert(path.to_vec());
        }
    }

    /// A click on the header of `column`: ascending, then descending, then none.
    pub fn cycle_sort(&mut self, column: usize) {
        self.sort = match self.sort {
            Some((sorted, Order::Ascending)) if sorted == column => {
                Some((column, Order::Descending))
            }
            Some((sorted, Order::Descending)) if sorted == column => None,
            _ => Some((column, Order::Ascending)),
        };
    }

    /// The indices of the rows of `table` shown: those with a cell containing the
    /// filter, whatever the case, in the order of the sort.
    pub fn table_rows(&self, table: &Table) -> Vec<usize> {
        let needle = self.filter.text().to_lowercase();
        let mut shown: Vec<usize> = (0..table.rows.len())
            .filter(|&index| {
                needle.is_empty()
                    || table.rows[index]
                        .cells
                        .iter()
                        .any(|cell| cell.to_lowercase().contains(&needle))
            })
            .collect();
        let Some((column, order)) = self.sort else {
            return shown;
        };
        let number = table.kinds.get(column) == Some(&ColumnKind::Number);
        let cell = |index: usize| {
            table.rows[index]
                .cells
                .get(column)
                .map_or("", String::as_str)
        };
        // Stable: equal cells keep the order of the output.
        shown.sort_by(|&a, &b| {
            let (a, b) = (cell(a), cell(b));
            // Empty cells stay last in both orders.
            match (a.trim().is_empty(), b.trim().is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => {
                    let ascending = if number {
                        cell_number(a)
                            .unwrap_or_default()
                            .total_cmp(&cell_number(b).unwrap_or_default())
                    } else {
                        a.to_lowercase().cmp(&b.to_lowercase())
                    };
                    match order {
                        Order::Ascending => ascending,
                        Order::Descending => ascending.reverse(),
                    }
                }
            }
        });
        shown
    }

    /// What the filter keeps of the tree `root`; `None` without a filter.
    pub fn tree_filter(&self, root: &Node) -> Option<TreeFilter> {
        let needle = self.filter.text().to_lowercase();
        if needle.is_empty() {
            return None;
        }
        let mut filter = TreeFilter::default();
        filter.visit(root, None, &mut Vec::new(), &needle);
        Some(filter)
    }
}

/// The nodes of a filtered tree.
#[derive(Debug, Default, PartialEq)]
pub struct TreeFilter {
    /// The nodes whose key or value contains the filter.
    pub matched: HashSet<Vec<PathStep>>,
    /// Their ancestors, shown unfolded.
    pub parents: HashSet<Vec<PathStep>>,
}

impl TreeFilter {
    /// Visits `node`; returns whether it or one of its descendants matches.
    fn visit(
        &mut self,
        node: &Node,
        key: Option<&str>,
        path: &mut Vec<PathStep>,
        needle: &str,
    ) -> bool {
        let contains = |text: &str| text.to_lowercase().contains(needle);
        let matched = key.is_some_and(contains)
            || match node {
                Node::Null => contains("null"),
                Node::Bool(value) => contains(&value.to_string()),
                Node::Number(text) | Node::String(text) => contains(text),
                Node::Array(_) | Node::Object(_) => false,
            };
        let mut below = false;
        match node {
            Node::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    path.push(PathStep::Index(index));
                    below |= self.visit(item, None, path, needle);
                    path.pop();
                }
            }
            Node::Object(entries) => {
                for (key, value) in entries {
                    path.push(PathStep::Key(key.clone()));
                    below |= self.visit(value, Some(key), path, needle);
                    path.pop();
                }
            }
            _ => {}
        }
        if matched {
            self.matched.insert(path.clone());
        }
        if below {
            self.parents.insert(path.clone());
        }
        matched || below
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::structured::detect::detect;

    fn data(text: &str) -> Data {
        detect(text).expect("structured").1
    }

    fn table(text: &str) -> Table {
        match data(text) {
            Data::Table(table) => table,
            Data::Tree(_) => panic!("a table"),
        }
    }

    #[test]
    fn a_header_click_cycles_the_sort() {
        let mut state = ViewState::default();
        state.cycle_sort(1);
        assert_eq!(state.sort, Some((1, Order::Ascending)));
        state.cycle_sort(1);
        assert_eq!(state.sort, Some((1, Order::Descending)));
        state.cycle_sort(1);
        assert_eq!(state.sort, None);
        state.cycle_sort(1);
        state.cycle_sort(0);
        assert_eq!(state.sort, Some((0, Order::Ascending)));
    }

    #[test]
    fn numbers_and_texts_sort_with_empty_cells_last() {
        let table = table("name,size\nbeta,10\nAlpha,\ngamma,9\n,100\n");
        let mut state = ViewState::default();
        assert_eq!(state.table_rows(&table), [0, 1, 2, 3]);
        state.sort = Some((1, Order::Ascending));
        assert_eq!(state.table_rows(&table), [2, 0, 3, 1]);
        state.sort = Some((1, Order::Descending));
        assert_eq!(state.table_rows(&table), [3, 0, 2, 1]);
        state.sort = Some((0, Order::Ascending));
        assert_eq!(state.table_rows(&table), [1, 0, 2, 3]);
        state.sort = Some((0, Order::Descending));
        assert_eq!(state.table_rows(&table), [2, 0, 1, 3]);
    }

    #[test]
    fn a_table_filter_ignores_case_and_keeps_the_sort() {
        let table = table("name,size\nbeta,10\nAlpha,3\nalphabet,1\n");
        let mut state = ViewState {
            filter: LineEdit::new("ALPHA"),
            ..ViewState::default()
        };
        assert_eq!(state.table_rows(&table), [1, 2]);
        state.sort = Some((1, Order::Ascending));
        assert_eq!(state.table_rows(&table), [2, 1]);
        state.filter = LineEdit::new("nothing");
        assert!(state.table_rows(&table).is_empty());
    }

    #[test]
    fn a_tree_filter_finds_keys_and_values_with_their_parents() {
        let data = data(r#"{"a": {"b": [1, "Needle"]}, "needle": {"c": 1}, "d": 2}"#);
        let Data::Tree(root) = &data else {
            panic!("a tree");
        };
        let mut state = ViewState::new(&data);
        assert_eq!(state.tree_filter(root), None);
        state.filter = LineEdit::new("needle");
        let filter = state.tree_filter(root).expect("filter");
        let key = |key: &str| PathStep::Key(key.to_owned());
        assert_eq!(
            filter.matched,
            HashSet::from([
                vec![key("a"), key("b"), PathStep::Index(1)],
                vec![key("needle")],
            ])
        );
        assert_eq!(
            filter.parents,
            HashSet::from([vec![], vec![key("a")], vec![key("a"), key("b")]])
        );
    }

    #[test]
    fn toggling_folds_and_unfolds() {
        let mut state = ViewState::default();
        state.toggle(&[PathStep::Index(0)]);
        assert!(state.expanded.contains(&vec![PathStep::Index(0)]));
        state.toggle(&[PathStep::Index(0)]);
        assert!(state.expanded.is_empty());
    }

    #[test]
    fn new_first_level_nodes_open_and_the_others_keep_their_fold() {
        let data = |len: usize| Data::Tree(Node::Array(vec![Node::Array(vec![Node::Null]); len]));
        let mut state = ViewState::new(&data(2));
        state.toggle(&[PathStep::Index(0)]);
        state.expand_new(&data(2), &data(3));
        assert!(!state.expanded.contains(&vec![PathStep::Index(0)]));
        assert!(state.expanded.contains(&vec![PathStep::Index(2)]));
    }
}
