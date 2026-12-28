use alacritty_terminal::term::TermMode;

use super::*;
use crate::input;

const TARGETS: [PaneId; 2] = [PaneId(1), PaneId(2)];

#[test]
fn a_text_holding_hidden_characters_is_refused() {
    assert_eq!(
        check_untyped("echo \u{202E}hi"),
        Err("echo <U+202E>hi".to_owned())
    );
    assert_eq!(check_untyped("echo ❤\u{FE0F}\ndf"), Ok(()));
}

#[test]
fn a_paste_reaches_every_target() {
    let mut sent = Vec::new();
    let removed = send_each(&TARGETS, |id| {
        sent.push(id);
        id == PaneId(1)
    });
    assert!(removed);
    assert_eq!(sent, TARGETS);
}

#[test]
fn a_line_break_asks_when_a_target_does_not_protect_pastes() {
    for text in ["ls\n", "ls\r", "cd /\nls", "a\r\nb"] {
        assert!(
            needs_confirmation(true, text, [false].into_iter()),
            "{text:?}"
        );
    }
}

#[test]
fn a_paste_goes_at_once_without_the_three_conditions() {
    let unprotected = || [false].into_iter();
    assert!(!needs_confirmation(false, "ls\n", unprotected()));
    assert!(!needs_confirmation(true, "ls -la", unprotected()));
    assert!(!needs_confirmation(true, "ls\n", [true, true].into_iter()));
    assert!(!needs_confirmation(true, "ls\n", std::iter::empty()));
}

#[test]
fn one_unprotected_target_of_a_broadcast_asks() {
    assert!(needs_confirmation(true, "ls\n", [true, false].into_iter()));
}

#[test]
fn a_clipboard_paste_keeps_hidden_characters() {
    let paste = input::paste_bytes("echo \u{202E}hi", TermMode::empty());
    assert_eq!(paste.bytes, "echo \u{202E}hi".as_bytes());
    assert!(!paste.removed);
}
