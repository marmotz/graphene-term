//! Tree of a JSON, JSON Lines, YAML or TOML document, keys kept in document order.
//!
//! `parse_*` return `None` when the text is not a document of that format: the errors are
//! the normal answer of the detection, so they are not reported.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::fmt;

use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde::ser::{Serialize, SerializeMap, SerializeSeq, Serializer};
use toml_edit::{DocumentMut, Item, TableLike, Value};

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Null,
    Bool(bool),
    /// A number, as text.
    Number(String),
    String(String),
    Array(Vec<Node>),
    /// Entries in document order, keys unique.
    Object(Vec<(String, Node)>),
}

pub fn parse_json(text: &str) -> Option<Node> {
    // A failure only means "not JSON".
    serde_json::from_str(text).ok()
}

/// One object or array per non blank line, shown as an array.
pub fn parse_json_lines(text: &str) -> Option<Node> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            line.starts_with(['{', '['])
                .then(|| parse_json(line))
                .flatten()
        })
        .collect::<Option<Vec<_>>>()
        .map(Node::Array)
}

/// A stream of several documents is shown as an array of documents.
pub fn parse_yaml(text: &str) -> Option<Node> {
    // A failure only means "not YAML".
    let mut documents: Vec<Node> = serde_saphyr::from_str_multiple(text).ok()?;
    match documents.len() {
        0 => None,
        1 => documents.pop(),
        _ => Some(Node::Array(documents)),
    }
}

pub fn parse_toml(text: &str) -> Option<Node> {
    // `toml_edit` keeps the order of the document, `toml` sorts the keys.
    // A failure only means "not TOML".
    let document: DocumentMut = text.parse().ok()?;
    Some(toml_table(document.as_table()))
}

fn toml_table(table: &dyn TableLike) -> Node {
    Node::Object(
        table
            .iter()
            .filter(|(_, item)| !item.is_none())
            .map(|(key, item)| (key.to_owned(), toml_item(item)))
            .collect(),
    )
}

fn toml_item(item: &Item) -> Node {
    match item {
        Item::None => Node::Null,
        Item::Value(value) => toml_value(value),
        Item::Table(table) => toml_table(table),
        Item::ArrayOfTables(tables) => {
            Node::Array(tables.iter().map(|table| toml_table(table)).collect())
        }
    }
}

fn toml_value(value: &Value) -> Node {
    match value {
        Value::String(text) => Node::String(text.value().clone()),
        Value::Integer(number) => Node::Number(number.value().to_string()),
        Value::Float(number) => Node::Number(float_text(*number.value())),
        Value::Boolean(value) => Node::Bool(*value.value()),
        Value::Datetime(date) => Node::String(date.value().to_string()),
        Value::Array(array) => Node::Array(array.iter().map(toml_value).collect()),
        Value::InlineTable(table) => toml_table(table),
    }
}

/// Text of a float, which keeps its decimal point (`1.0`).
fn float_text(value: f64) -> String {
    format!("{value:?}")
}

impl<'de> Deserialize<'de> for Node {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(NodeVisitor)
    }
}

struct NodeVisitor;

impl<'de> Visitor<'de> for NodeVisitor {
    type Value = Node;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a document value")
    }

    fn visit_unit<E>(self) -> Result<Node, E> {
        Ok(Node::Null)
    }

    fn visit_none<E>(self) -> Result<Node, E> {
        Ok(Node::Null)
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Node, D::Error> {
        Node::deserialize(deserializer)
    }

    fn visit_bool<E>(self, value: bool) -> Result<Node, E> {
        Ok(Node::Bool(value))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Node, E> {
        Ok(Node::Number(value.to_string()))
    }

    fn visit_i128<E>(self, value: i128) -> Result<Node, E> {
        Ok(Node::Number(value.to_string()))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Node, E> {
        Ok(Node::Number(value.to_string()))
    }

    fn visit_u128<E>(self, value: u128) -> Result<Node, E> {
        Ok(Node::Number(value.to_string()))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Node, E> {
        Ok(Node::Number(float_text(value)))
    }

    fn visit_str<E>(self, value: &str) -> Result<Node, E> {
        Ok(Node::String(value.to_owned()))
    }

    fn visit_string<E>(self, value: String) -> Result<Node, E> {
        Ok(Node::String(value))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut access: A) -> Result<Node, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = access.next_element()? {
            items.push(item);
        }
        Ok(Node::Array(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Node, A::Error> {
        let mut entries: Vec<(String, Node)> = Vec::new();
        let mut positions: HashMap<String, usize> = HashMap::new();
        while let Some((key, value)) = access.next_entry::<Node, Node>()? {
            let key = key_text(key);
            // A repeated key keeps its first position and its last value, like `jq`.
            match positions.entry(key) {
                Entry::Occupied(position) => entries[*position.get()].1 = value,
                Entry::Vacant(position) => {
                    entries.push((position.key().clone(), value));
                    position.insert(entries.len() - 1);
                }
            }
        }
        Ok(Node::Object(entries))
    }
}

/// Text of a map key: YAML allows keys that are not strings.
fn key_text(key: Node) -> String {
    match key {
        Node::Null => "null".to_owned(),
        Node::Bool(value) => value.to_string(),
        Node::Number(text) | Node::String(text) => text,
        // Writing a node into a string cannot fail: its keys are strings.
        node @ (Node::Array(_) | Node::Object(_)) => {
            serde_json::to_string(&node).unwrap_or_default()
        }
    }
}

impl Serialize for Node {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Node::Null => serializer.serialize_unit(),
            Node::Bool(value) => serializer.serialize_bool(*value),
            Node::Number(text) => serialize_number(text, serializer),
            Node::String(text) => serializer.serialize_str(text),
            Node::Array(items) => {
                let mut sequence = serializer.serialize_seq(Some(items.len()))?;
                for item in items {
                    sequence.serialize_element(item)?;
                }
                sequence.end()
            }
            Node::Object(entries) => {
                let mut map = serializer.serialize_map(Some(entries.len()))?;
                for (key, value) in entries {
                    map.serialize_entry(key, value)?;
                }
                map.end()
            }
        }
    }
}

fn serialize_number<S: Serializer>(text: &str, serializer: S) -> Result<S::Ok, S::Error> {
    if let Ok(value) = text.parse::<i64>() {
        serializer.serialize_i64(value)
    } else if let Ok(value) = text.parse::<u64>() {
        serializer.serialize_u64(value)
    } else if let Ok(value) = text.parse::<f64>() {
        serializer.serialize_f64(value)
    } else {
        serializer.serialize_str(text)
    }
}

#[cfg(test)]
mod tests {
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
}
