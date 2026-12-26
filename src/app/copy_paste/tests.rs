use alacritty_terminal::term::TermMode;

use super::*;
use crate::input;

const TARGETS: [PaneId; 2] = [PaneId(1), PaneId(2)];

#[test]
fn a_text_holding_hidden_characters_reaches_no_pane() {
    let mut sent = Vec::new();
    let refused = send_untyped("echo \u{202E}hi", &TARGETS, |id| {
        sent.push(id);
        false
    });
    assert_eq!(refused, Err("echo <U+202E>hi".to_owned()));
    assert!(sent.is_empty());
}

#[test]
fn any_other_text_reaches_every_target() {
    let mut sent = Vec::new();
    let removed = send_untyped("echo ❤\u{FE0F}\ndf", &TARGETS, |id| {
        sent.push(id);
        id == PaneId(1)
    });
    assert_eq!(removed, Ok(true));
    assert_eq!(sent, TARGETS);
}

#[test]
fn a_clipboard_paste_keeps_hidden_characters() {
    let paste = input::paste_bytes("echo \u{202E}hi", TermMode::empty());
    assert_eq!(paste.bytes, "echo \u{202E}hi".as_bytes());
    assert!(!paste.removed);
}
