//! What the right-click menu of a structured view copies: the clicked value, row, node or
//! path, the whole output, or a conversion of it, in full or as the view shows it.

use std::sync::Arc;

use crate::timeline::structured::export::{self, Target};
use crate::timeline::structured::render::{Action, RowKind, RowZones};
use crate::timeline::structured::state::{PathStep, TreeFilter, ViewState};
use crate::timeline::structured::table::Table;
use crate::timeline::structured::tree::Node;
use crate::timeline::structured::{Data, Format, WARN_SIZE};

/// What the pointer is on in a view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Spot {
    /// A node of a tree; a `container` is an array or an object.
    Node {
        path: Vec<PathStep>,
        container: bool,
    },
    /// A record of a table, by its index in [`Table::rows`]; no column in a gutter.
    Cell { row: usize, column: Option<usize> },
    /// The filter line, a header or blank space.
    Other,
}

/// How much of the output is taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// Everything, in the order of the output.
    All,
    /// The filtered rows or nodes, in the order of the sort.
    Shown,
}

/// The text asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Extract {
    /// The value of a node, an array or an object as compact JSON.
    Value(Vec<PathStep>),
    Cell {
        row: usize,
        column: usize,
    },
    /// The text of a record in the output.
    Line(usize),
    /// A node as indented JSON.
    Subtree(Vec<PathStep>),
    /// The `jq` path of a node.
    Path(Vec<PathStep>),
    /// The output in its own format.
    Whole(Scope),
    Export(Target, Scope),
}

/// The entries the menu of a view offers where it was opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewMenu {
    pub spot: Spot,
    /// Conversions of the whole output.
    pub targets: Vec<Target>,
    /// With a sort or a filter, the conversions of what shows, else `None`. Empty when
    /// the filter keeps nothing.
    pub shown: Option<Vec<Target>>,
}

/// What is under the cell `column` of the line `line` of a view drawn as `rows`.
pub fn spot(data: &Data, rows: &[RowZones], line: usize, column: usize) -> Spot {
    match rows.get(line).map(|row| &row.kind) {
        Some(RowKind::Node(path)) => match data {
            Data::Tree(root) => Spot::Node {
                container: matches!(node_at(root, path), Some(Node::Array(_) | Node::Object(_))),
                path: path.clone(),
            },
            Data::Table(_) => Spot::Other,
        },
        Some(&RowKind::Row(row)) => Spot::Cell {
            row,
            // The columns of a table are where its header can be sorted.
            column: rows
                .iter()
                .find(|row| row.kind == RowKind::Header)
                .and_then(|header| {
                    header.zones.iter().find_map(|zone| match zone.action {
                        Action::Sort(sorted) if zone.columns.contains(&column) => Some(sorted),
                        _ => None,
                    })
                }),
        },
        Some(RowKind::Filter | RowKind::Header) | None => Spot::Other,
    }
}

/// The entries of the menu of a view of `data` in `state`, opened on `spot`.
pub fn menu(data: &Data, state: &ViewState, spot: Spot) -> ViewMenu {
    let narrowed =
        !state.filter.text().is_empty() || (state.sort.is_some() && matches!(data, Data::Table(_)));
    ViewMenu {
        spot,
        targets: export::targets(data),
        shown: narrowed
            .then(|| shown(data, state).map_or_else(Vec::new, |data| export::targets(&data))),
    }
}

/// What the view shows of `data`, whatever is folded: `None` when the filter keeps
/// nothing of a tree.
fn shown(data: &Data, state: &ViewState) -> Option<Data> {
    match data {
        Data::Table(table) => Some(Data::Table(Table {
            columns: table.columns.clone(),
            rows: state
                .table_rows(table)
                .into_iter()
                .map(|index| table.rows[index].clone())
                .collect(),
            kinds: table.kinds.clone(),
        })),
        Data::Tree(root) => match state.tree_filter(root) {
            Some(filter) => prune(root, &filter, &mut Vec::new(), false).map(Data::Tree),
            None => Some(Data::Tree(root.clone())),
        },
    }
}

/// `node` with only what the filter shows: the matches, their parents and what is
/// `below` a match.
fn prune(node: &Node, filter: &TreeFilter, path: &mut Vec<PathStep>, below: bool) -> Option<Node> {
    let matched = filter.matched.contains(path);
    if !(matched || below || filter.parents.contains(path)) {
        return None;
    }
    let below = below || matched;
    let mut child = |step: PathStep, value: &Node| {
        path.push(step);
        let kept = prune(value, filter, path, below);
        path.pop();
        kept
    };
    Some(match node {
        Node::Array(items) => Node::Array(
            items
                .iter()
                .enumerate()
                .filter_map(|(index, item)| child(PathStep::Index(index), item))
                .collect(),
        ),
        Node::Object(entries) => Node::Object(
            entries
                .iter()
                .filter_map(|(key, value)| {
                    child(PathStep::Key(key.clone()), value).map(|value| (key.clone(), value))
                })
                .collect(),
        ),
        scalar => scalar.clone(),
    })
}

fn node_at<'a>(root: &'a Node, path: &[PathStep]) -> Option<&'a Node> {
    path.iter().try_fold(root, |node, step| match (node, step) {
        (Node::Array(items), PathStep::Index(index)) => items.get(*index),
        (Node::Object(entries), PathStep::Key(key)) => entries
            .iter()
            .find_map(|(name, value)| (name == key).then_some(value)),
        _ => None,
    })
}

/// `path` as `jq` reads it: `.items[0].name`, a key that is not an identifier quoted.
pub fn jq_path(path: &[PathStep]) -> String {
    let mut text = String::new();
    for step in path {
        match step {
            PathStep::Key(key) if is_identifier(key) => {
                text.push('.');
                text.push_str(key);
                continue;
            }
            PathStep::Key(_) | PathStep::Index(_) if text.is_empty() => text.push('.'),
            PathStep::Key(_) | PathStep::Index(_) => {}
        }
        text.push('[');
        match step {
            // Writing a string as JSON cannot fail.
            PathStep::Key(key) => text.push_str(&serde_json::to_string(key).unwrap_or_default()),
            PathStep::Index(index) => text.push_str(&index.to_string()),
        }
        text.push(']');
    }
    if text.is_empty() {
        text.push('.');
    }
    text
}

fn is_identifier(key: &str) -> bool {
    key.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// A copy to make, self contained: a large one is made by the `structured` thread.
#[derive(Debug)]
pub struct Job {
    pub data: Arc<Data>,
    pub state: ViewState,
    pub format: Format,
    /// The output the data was read from.
    pub text: String,
    pub what: Extract,
}

impl Job {
    /// Whether making it would stall the interface.
    pub fn large(&self) -> bool {
        self.text.len() > WARN_SIZE
    }

    /// The text to copy; `None` when what was asked for is not there.
    pub fn run(&self) -> Option<String> {
        match &self.what {
            Extract::Value(path) => match self.node(path)? {
                Node::Null => Some("null".to_owned()),
                Node::Bool(value) => Some(value.to_string()),
                Node::Number(text) | Node::String(text) => Some(text.clone()),
                // Writing a tree as JSON cannot fail.
                node @ (Node::Array(_) | Node::Object(_)) => serde_json::to_string(node).ok(),
            },
            &Extract::Cell { row, column } => {
                self.table()?.rows.get(row)?.cells.get(column).cloned()
            }
            &Extract::Line(row) => {
                let source = self.table()?.rows.get(row)?.source.clone();
                self.text.get(source).map(str::to_owned)
            }
            Extract::Subtree(path) => {
                export::export(&Data::Tree(self.node(path)?.clone()), Target::Json)
            }
            Extract::Path(path) => Some(jq_path(path)),
            Extract::Whole(Scope::All) => Some(self.text.clone()),
            Extract::Whole(Scope::Shown) => self.shown_text(),
            &Extract::Export(target, Scope::All) => export::export(&self.data, target),
            &Extract::Export(target, Scope::Shown) => {
                export::export(&shown(&self.data, &self.state)?, target)
            }
        }
    }

    fn node(&self, path: &[PathStep]) -> Option<&Node> {
        match self.data.as_ref() {
            Data::Tree(root) => node_at(root, path),
            Data::Table(_) => None,
        }
    }

    fn table(&self) -> Option<&Table> {
        match self.data.as_ref() {
            Data::Table(table) => Some(table),
            Data::Tree(_) => None,
        }
    }

    /// What shows, in the format of the output: the records of a table as written, the
    /// kept nodes of a tree written again.
    fn shown_text(&self) -> Option<String> {
        match shown(&self.data, &self.state)? {
            Data::Table(table) => {
                let first = self
                    .table()?
                    .rows
                    .iter()
                    .map(|row| row.source.start)
                    .min()?;
                let header = self.text.get(..first)?.trim_end_matches(['\r', '\n']);
                let mut lines = vec![header];
                for row in &table.rows {
                    lines.push(self.text.get(row.source.clone())?);
                }
                Some(lines.join("\n"))
            }
            Data::Tree(root) => match self.format {
                // One value per line, as it was read.
                Format::JsonLines => {
                    let Node::Array(items) = root else {
                        return serde_json::to_string(&root).ok();
                    };
                    items
                        .iter()
                        .map(serde_json::to_string)
                        .collect::<Result<Vec<_>, _>>()
                        .ok()
                        .map(|lines| lines.join("\n"))
                }
                Format::Yaml => export::export(&Data::Tree(root), Target::Yaml),
                Format::Toml => export::export(&Data::Tree(root), Target::Toml),
                Format::Json | Format::Csv | Format::Tsv | Format::Aligned => {
                    export::export(&Data::Tree(root), Target::Json)
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::line_edit::LineEdit;
    use crate::timeline::structured::detect::detect;
    use crate::timeline::structured::render::draw;
    use crate::timeline::structured::state::Order;

    fn job(text: &str, what: Extract) -> Job {
        let (format, data) = detect(text).expect("structured");
        Job {
            state: ViewState::new(&data),
            data: Arc::new(data),
            format,
            text: text.to_owned(),
            what,
        }
    }

    fn key(key: &str) -> PathStep {
        PathStep::Key(key.to_owned())
    }

    fn run(mut job: Job, what: Extract) -> Option<String> {
        job.what = what;
        job.run()
    }

    #[test]
    fn paths_follow_the_jq_syntax() {
        for (path, expected) in [
            (vec![], "."),
            (
                vec![key("items"), PathStep::Index(0), key("name")],
                ".items[0].name",
            ),
            (vec![PathStep::Index(2)], ".[2]"),
            (vec![key("a b")], ".[\"a b\"]"),
            (
                vec![key("a"), key("1x"), key("say \"hi\"")],
                ".a[\"1x\"][\"say \\\"hi\\\"\"]",
            ),
            (vec![key(""), key("_ok2")], ".[\"\"]._ok2"),
        ] {
            assert_eq!(jq_path(&path), expected);
        }
    }

    #[test]
    fn a_node_gives_its_value_subtree_and_path() {
        let source = r#"{"a": {"s": "x y", "n": null, "l": [1, true]}}"#;
        let value = |name: &str| job(source, Extract::Value(vec![key("a"), key(name)])).run();
        assert_eq!(value("s"), Some("x y".to_owned()));
        assert_eq!(value("n"), Some("null".to_owned()));
        assert_eq!(value("l"), Some("[1,true]".to_owned()));
        assert_eq!(value("missing"), None);
        let path = vec![key("a"), key("l")];
        assert_eq!(
            job(source, Extract::Subtree(path.clone())).run(),
            Some("[\n  1,\n  true\n]".to_owned())
        );
        assert_eq!(
            job(source, Extract::Path(path)).run(),
            Some(".a.l".to_owned())
        );
        assert_eq!(
            job(source, Extract::Whole(Scope::All)).run(),
            Some(source.to_owned())
        );
    }

    #[test]
    fn a_table_gives_cells_and_lines_as_written() {
        let source = "name,note\nbeta,\"a, b\"\nalpha,c";
        assert_eq!(
            job(source, Extract::Cell { row: 0, column: 1 }).run(),
            Some("a, b".to_owned())
        );
        assert_eq!(
            job(source, Extract::Line(0)).run(),
            Some("beta,\"a, b\"".to_owned())
        );
        assert_eq!(job(source, Extract::Line(9)).run(), None);
    }

    #[test]
    fn a_sorted_and_filtered_table_gives_what_shows_or_everything() {
        let source = "name,size\nbeta,10\ngamma,1\nalpha,3";
        let mut narrowed = job(source, Extract::Whole(Scope::Shown));
        narrowed.state.sort = Some((1, Order::Ascending));
        narrowed.state.filter = LineEdit::new("a");
        assert_eq!(
            narrowed.run(),
            Some("name,size\ngamma,1\nalpha,3\nbeta,10".to_owned())
        );
        narrowed.state.filter = LineEdit::new("al");
        assert_eq!(narrowed.run(), Some("name,size\nalpha,3".to_owned()));
        narrowed.what = Extract::Export(Target::Markdown, Scope::Shown);
        assert_eq!(
            narrowed.run(),
            Some("| name | size |\n| --- | --- |\n| alpha | 3 |\n".to_owned())
        );
        assert_eq!(
            run(narrowed, Extract::Export(Target::Csv, Scope::All)),
            Some("name,size\nbeta,10\ngamma,1\nalpha,3\n".to_owned())
        );
    }

    #[test]
    fn a_filtered_tree_keeps_matches_their_parents_and_what_is_below() {
        let source = r#"{"keep": {"x": 1}, "list": [{"id": "needle"}, {"id": "other"}], "no": 2}"#;
        let mut narrowed = job(source, Extract::Export(Target::Json, Scope::Shown));
        narrowed.state.filter = LineEdit::new("e");
        narrowed.state.filter = LineEdit::new("needle");
        assert_eq!(
            narrowed
                .run()
                .map(|json| detect(&json).map(|(_, data)| data)),
            Some(detect(r#"{"list": [{"id": "needle"}]}"#).map(|(_, data)| data))
        );
        narrowed.state.filter = LineEdit::new("keep");
        assert_eq!(
            run(narrowed, Extract::Whole(Scope::Shown)),
            Some("{\n  \"keep\": {\n    \"x\": 1\n  }\n}".to_owned())
        );
    }

    #[test]
    fn what_shows_of_a_tree_keeps_its_format() {
        for (source, expected) in [
            ("{\"a\": 1}\n{\"a\": 22}\n", "{\"a\":22}"),
            ("name: ada\nage: 22\n", "age: 22\n"),
            ("name = \"ada\"\nage = 22\n", "age = 22\n"),
        ] {
            let mut narrowed = job(source, Extract::Whole(Scope::Shown));
            narrowed.state.filter = LineEdit::new("22");
            assert_eq!(narrowed.run().as_deref(), Some(expected), "{source:?}");
        }
    }

    #[test]
    fn the_menu_doubles_its_entries_under_a_sort_or_a_filter() {
        let (_, data) = detect("a,b\n1,2").expect("table");
        let mut state = ViewState::new(&data);
        let plain = menu(&data, &state, Spot::Other);
        assert_eq!(plain.targets, export::targets(&data));
        assert_eq!(plain.shown, None);
        state.sort = Some((0, Order::Ascending));
        assert_eq!(
            menu(&data, &state, Spot::Other).shown,
            Some(export::targets(&data))
        );
        let (_, tree) = detect("[1, 2]").expect("tree");
        let mut state = ViewState::new(&tree);
        state.filter = LineEdit::new("nothing");
        assert_eq!(menu(&tree, &state, Spot::Other).shown, Some(Vec::new()));
    }

    #[test]
    fn the_spot_is_read_from_the_drawn_view() {
        let (_, data) = detect("name,size\nbeta,10").expect("table");
        let rows = draw(&data, &ViewState::new(&data), 40, "Filter:", false).rows;
        // `name  size`: the second column starts at cell 6.
        assert_eq!(
            spot(&data, &rows, 2, 7),
            Spot::Cell {
                row: 0,
                column: Some(1)
            }
        );
        assert_eq!(
            spot(&data, &rows, 2, 4),
            Spot::Cell {
                row: 0,
                column: None
            }
        );
        assert_eq!(spot(&data, &rows, 1, 0), Spot::Other);
        assert_eq!(spot(&data, &rows, 9, 0), Spot::Other);

        let (_, data) = detect(r#"{"a": [1], "b": 2}"#).expect("tree");
        let rows = draw(&data, &ViewState::new(&data), 40, "Filter:", false).rows;
        assert_eq!(
            spot(&data, &rows, 2, 0),
            Spot::Node {
                path: vec![key("a")],
                container: true
            }
        );
        assert_eq!(
            spot(&data, &rows, 4, 0),
            Spot::Node {
                path: vec![key("b")],
                container: false
            }
        );
    }
}
