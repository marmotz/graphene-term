use super::*;

fn number(text: &str) -> Node {
    Node::Number(text.to_owned())
}

fn string(text: &str) -> Node {
    Node::String(text.to_owned())
}

fn object(entries: &[(&str, Node)]) -> Node {
    Node::Object(
        entries
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()))
            .collect(),
    )
}

fn keys(node: &Node) -> Vec<&str> {
    match node {
        Node::Object(entries) => entries.iter().map(|(key, _)| key.as_str()).collect(),
        _ => Vec::new(),
    }
}

#[test]
fn json_keeps_the_key_order_and_the_values() {
    let node = parse_json(r#"{"z": 1, "a": [true, null, 1.5, "x"], "m": {}}"#);
    let expected = object(&[
        ("z", number("1")),
        (
            "a",
            Node::Array(vec![
                Node::Bool(true),
                Node::Null,
                number("1.5"),
                string("x"),
            ]),
        ),
        ("m", object(&[])),
    ]);
    assert_eq!(node, Some(expected));
}

#[test]
fn a_repeated_key_keeps_its_place_and_its_last_value() {
    let node = parse_json(r#"{"a": 1, "b": 2, "a": 3}"#);
    let expected = object(&[("a", number("3")), ("b", number("2"))]);
    assert_eq!(node, Some(expected));
}

#[test]
fn numbers_keep_their_text() {
    let node = parse_json("[18446744073709551615, -9223372036854775808, 2.0]");
    let expected = Node::Array(vec![
        number("18446744073709551615"),
        number("-9223372036854775808"),
        number("2.0"),
    ]);
    assert_eq!(node, Some(expected));
}

#[test]
fn serialization_keeps_the_order_and_the_types() {
    let text = r#"{"z":1,"a":[true,null,2.0,18446744073709551615,"1"]}"#;
    let written = parse_json(text).and_then(|node| serde_json::to_string(&node).ok());
    assert_eq!(written.as_deref(), Some(text));
}

#[test]
fn json_refuses_trailing_text_and_deep_documents() {
    assert_eq!(parse_json("{} and more"), None);
    let deep = "[".repeat(10_000) + &"]".repeat(10_000);
    assert_eq!(parse_json(&deep), None);
}

#[test]
fn json_lines_give_an_array() {
    let node = parse_json_lines("{\"a\": 1}\n\n[2]\n");
    let expected = Node::Array(vec![
        object(&[("a", number("1"))]),
        Node::Array(vec![number("2")]),
    ]);
    assert_eq!(node, Some(expected));
    assert_eq!(parse_json_lines("{\"a\": 1}\n2\n"), None);
    assert_eq!(parse_json_lines("{\"a\": 1}\nnot json\n"), None);
}

#[test]
fn yaml_keeps_the_key_order() {
    let node = parse_yaml("zeta: 1\nalpha:\n  - yes we can\n  - null\n3: true\n");
    let expected = object(&[
        ("zeta", number("1")),
        ("alpha", Node::Array(vec![string("yes we can"), Node::Null])),
        ("3", Node::Bool(true)),
    ]);
    assert_eq!(node, Some(expected));
}

#[test]
fn a_yaml_stream_is_an_array_of_documents() {
    let node = parse_yaml("a: 1\n---\nb: 2\n");
    let expected = Node::Array(vec![
        object(&[("a", number("1"))]),
        object(&[("b", number("2"))]),
    ]);
    assert_eq!(node, Some(expected));
    assert_eq!(parse_yaml("a: [\n"), None);
}

#[test]
fn toml_keeps_the_key_order() {
    let text = "zeta = 1.0\nalpha = 1979-05-27\n\n[table]\nb = { y = 1, x = false }\n\
                    \n[[rows]]\nn = \"one\"\n[[rows]]\nn = \"two\"\n";
    let node = parse_toml(text);
    assert_eq!(
        node.as_ref().map(keys),
        Some(vec!["zeta", "alpha", "table", "rows"])
    );
    let inline = object(&[("y", number("1")), ("x", Node::Bool(false))]);
    let expected = object(&[
        ("zeta", number("1.0")),
        ("alpha", string("1979-05-27")),
        ("table", object(&[("b", inline)])),
        (
            "rows",
            Node::Array(vec![
                object(&[("n", string("one"))]),
                object(&[("n", string("two"))]),
            ]),
        ),
    ]);
    assert_eq!(node, Some(expected));
    assert_eq!(parse_toml("a = \n"), None);
}
