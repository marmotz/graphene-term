use toml::de::DeValue;

use super::parse_root;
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
