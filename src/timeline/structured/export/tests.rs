use super::*;
use crate::timeline::structured::table::parse_delimited;
use crate::timeline::structured::tree::{parse_json, parse_toml, parse_yaml};

const ALL: [Target; 5] = TARGETS;

fn tree(json: &str) -> Data {
    Data::Tree(parse_json(json).unwrap_or(Node::Null))
}

fn table(csv: &str) -> Data {
    Data::Table(parse_delimited(csv, b',').unwrap_or_else(|| Table::new(Vec::new(), Vec::new())))
}

fn written(data: &Data, target: Target) -> String {
    export(data, target).unwrap_or_default()
}

#[test]
fn a_tree_becomes_json_yaml_and_toml_in_order() {
    let source = r#"{"zeta":1,"alpha":{"on":true,"list":["a",2.5]}}"#;
    let data = tree(source);
    let expected = parse_json(source);
    assert_eq!(parse_json(&written(&data, Target::Json)), expected);
    assert!(written(&data, Target::Json).contains("\n  \"zeta\": 1,"));
    assert_eq!(parse_yaml(&written(&data, Target::Yaml)), expected);
    assert_eq!(parse_toml(&written(&data, Target::Toml)), expected);
}

#[test]
fn toml_needs_an_object_without_null_nor_huge_integer() {
    for source in [
        "[1,2]",
        r#"{"a":null}"#,
        r#"{"a":[{"b":null}]}"#,
        r#"{"a":18446744073709551615}"#,
    ] {
        let data = tree(source);
        assert!(!targets(&data).contains(&Target::Toml), "{source}");
        assert_eq!(export(&data, Target::Toml), None, "{source}");
    }
    assert!(targets(&tree(r#"{"a":1.5e300}"#)).contains(&Target::Toml));
}

#[test]
fn an_array_of_objects_or_of_arrays_is_tabular() {
    for (source, csv, markdown) in [
        (
            r#"[{"b":1,"a":"x,y"},{"c":null,"b":false}]"#,
            "b,a,c\n1,\"x,y\",\nfalse,,\n",
            "| b | a | c |\n| --- | --- | --- |\n| 1 | x,y |  |\n| false |  |  |\n",
        ),
        (
            r#"[[1,"a"],[2]]"#,
            "1,a\n2,\n",
            "| 1 | 2 |\n| --- | --- |\n| 1 | a |\n| 2 |  |\n",
        ),
    ] {
        let data = tree(source);
        assert_eq!(written(&data, Target::Csv), csv, "{source}");
        assert_eq!(written(&data, Target::Markdown), markdown, "{source}");
    }
}

#[test]
fn other_trees_are_not_tabular() {
    for source in [
        r#"{"a":1}"#,
        "[]",
        "[1,2]",
        "[{}]",
        "[[]]",
        r#"[{"a":[1]}]"#,
        r#"[{"a":1},[1]]"#,
        "[[{}]]",
    ] {
        let data = tree(source);
        assert!(!targets(&data).contains(&Target::Csv), "{source}");
        assert_eq!(export(&data, Target::Csv), None, "{source}");
    }
    assert_eq!(
        written(&tree(r#"{"a":1}"#), Target::Markdown),
        "```json\n{\n  \"a\": 1\n}\n```\n"
    );
}

#[test]
fn a_table_keeps_its_cells_as_text() {
    let data = table("n,b,e\n007,true,\nnull,1.50,x\n");
    assert_eq!(targets(&data), ALL);
    let rows = parse_json(r#"[{"n":"007","b":"true","e":""},{"n":"null","b":"1.50","e":"x"}]"#);
    assert_eq!(parse_json(&written(&data, Target::Json)), rows);
    assert_eq!(parse_yaml(&written(&data, Target::Yaml)), rows);
    let toml = written(&data, Target::Toml);
    assert!(toml.starts_with("[[rows]]\n"), "{toml}");
    assert_eq!(
        parse_toml(&toml),
        rows.map(|rows| Node::Object(vec![(TOML_ROWS.to_owned(), rows)]))
    );
    assert_eq!(
        written(&data, Target::Csv),
        "n,b,e\n007,true,\nnull,1.50,x\n"
    );
}

#[test]
fn markdown_escapes_pipes_and_line_breaks() {
    let data = table("a|b,c\n\"x|y\",\"one\ntwo\"\n");
    assert_eq!(
        written(&data, Target::Markdown),
        "| a\\|b | c |\n| --- | --- |\n| x\\|y | one<br>two |\n"
    );
}

#[test]
fn repeated_headers_get_a_suffix() {
    let data = table("a,a,a_2\n1,2,3\n");
    assert_eq!(
        parse_json(&written(&data, Target::Json)),
        parse_json(r#"[{"a":"1","a_2":"2","a_2_2":"3"}]"#)
    );
    assert_eq!(written(&data, Target::Csv), "a,a,a_2\n1,2,3\n");
}
