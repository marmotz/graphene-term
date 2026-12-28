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
