use winit::keyboard::{ModifiersState, NamedKey};

use super::*;

const NONE: ModifiersState = ModifiersState::empty();
const CTRL: ModifiersState = ModifiersState::CONTROL;
const SHIFT: ModifiersState = ModifiersState::SHIFT;
const ALT: ModifiersState = ModifiersState::ALT;
const SUPER: ModifiersState = ModifiersState::SUPER;

#[test]
fn typing_and_editing_keys_belong_to_a_text_field() {
    let named = KeyId::Named;
    for (key, mods) in [
        (KeyId::Char('1'), NONE),
        (KeyId::Char('t'), SHIFT),
        (named(NamedKey::Tab), NONE),
        (named(NamedKey::PageDown), SHIFT),
        (KeyId::Char('a'), CTRL),
        (KeyId::Char('c'), CTRL | SHIFT),
        (KeyId::Char('x'), CTRL),
        (KeyId::Char('v'), SUPER),
        (KeyId::Char('z'), CTRL | SHIFT),
        (KeyId::Char('y'), CTRL),
        (named(NamedKey::ArrowLeft), CTRL),
        (named(NamedKey::ArrowUp), ALT | SHIFT),
        (named(NamedKey::Home), SUPER),
        (named(NamedKey::End), CTRL),
        (named(NamedKey::Backspace), ALT),
        (named(NamedKey::Delete), CTRL),
    ] {
        assert!(edits_text(key, mods), "{key:?} {mods:?}");
    }
}

#[test]
fn other_combinations_are_shortcuts_even_in_a_text_field() {
    let named = KeyId::Named;
    for (key, mods) in [
        (KeyId::Digit(1), ALT),
        (KeyId::Char('t'), CTRL | SHIFT),
        (KeyId::Char('a'), ALT),
        (KeyId::Char('c'), CTRL | ALT),
        (named(NamedKey::PageDown), CTRL),
        (named(NamedKey::PageUp), ALT),
        (named(NamedKey::Tab), CTRL),
        (named(NamedKey::F2), NONE),
        (named(NamedKey::F12), SHIFT),
    ] {
        assert!(!edits_text(key, mods), "{key:?} {mods:?}");
    }
}

#[test]
fn the_close_tab_shortcut_closes_the_settings() {
    let shortcut = Shortcut::parse("Ctrl+Shift+W").ok();
    for focused in [false, true] {
        assert!(closes_settings(Some(Action::CloseTab), shortcut, focused));
    }
    for action in [None, Some(Action::NewTab), Some(Action::Quit)] {
        assert!(!closes_settings(action, shortcut, false), "{action:?}");
    }
}

#[test]
fn a_focused_field_keeps_a_close_shortcut_which_edits_its_text() {
    let shortcut = Shortcut::parse("Ctrl+X").ok();
    assert!(!closes_settings(Some(Action::CloseTab), shortcut, true));
    assert!(closes_settings(Some(Action::CloseTab), shortcut, false));
}
