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
