use std::path::Path;

use toml::de::DeValue;

use super::{Reader, parse_root};
use crate::i18n::ConfigMsg;

#[test]
fn parse_root_returns_the_root_table() {
    let root = parse_root("[font]\nsize = 12\n").expect("valid TOML");
    let keys: Vec<&str> = root.keys().map(|key| key.get_ref().as_ref()).collect();
    assert_eq!(keys, ["font"]);
    let font = root.get("font").expect("font table");
    assert!(matches!(font.get_ref(), DeValue::Table(_)));
}

#[test]
fn parse_root_locates_a_syntax_error() {
    let text = "a = 1\nb = \n";
    let Err((span, detail)) = parse_root(text) else {
        panic!("the text must be rejected");
    };
    let span = span.expect("position of the error");
    assert_eq!(text[..span.start].matches('\n').count(), 1);
    let ConfigMsg::Syntax(message) = detail else {
        panic!("unexpected message: {detail:?}");
    };
    assert!(!message.is_empty());
    assert_eq!(message, message.trim_end());
}

/// The entries handed by `table_list` for the key `list` of `text`, what it returned and
/// the errors it reported.
type ReadList = (
    Vec<(usize, String, usize)>,
    bool,
    Vec<(Option<usize>, ConfigMsg)>,
);

fn read_list(text: &str) -> ReadList {
    let root = parse_root(text).expect("valid TOML");
    let mut reader = Reader {
        text,
        file: Path::new("config.toml"),
        errors: Vec::new(),
        unknown_keys: Vec::new(),
    };
    let mut entries = Vec::new();
    let list = root.get("list").expect("list key");
    let is_array = reader.table_list(list, "list", |_, entry| {
        entries.push((entry.index, entry.path.clone(), entry.table.len()));
    });
    let errors = reader
        .errors
        .into_iter()
        .map(|error| (error.line, *error.detail))
        .collect();
    (entries, is_array, errors)
}

#[test]
fn table_list_hands_each_table_and_reports_the_other_items() {
    let (entries, is_array, errors) = read_list("list = [\n{ a = 1 },\n2,\n{},\n]\n");
    assert!(is_array);
    assert_eq!(
        entries,
        [(0, "list[0]".to_owned(), 1), (2, "list[2]".to_owned(), 0)]
    );
    assert_eq!(
        errors,
        [(Some(3), ConfigMsg::MustBeTable("list[1]".to_owned()))]
    );
}

#[test]
fn table_list_refuses_anything_but_an_array() {
    let (entries, is_array, errors) = read_list("\nlist = 3\n");
    assert!(!is_array);
    assert!(entries.is_empty());
    assert_eq!(
        errors,
        [(Some(2), ConfigMsg::MustBeTableList("list".to_owned()))]
    );
}
