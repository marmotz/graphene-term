use std::time::{Duration, Instant};

use winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey};

use super::{KeyStroke, Legend, ShownKeys, Symbol, legends};
use crate::input::platform::Platform;

const NONE: ModifiersState = ModifiersState::empty();
const CTRL: ModifiersState = ModifiersState::CONTROL;
const ALT: ModifiersState = ModifiersState::ALT;
const SHIFT: ModifiersState = ModifiersState::SHIFT;
const SUPER: ModifiersState = ModifiersState::SUPER;

/// The caps as one line, a symbol by its name.
fn joined(caps: Vec<Legend>) -> String {
    let names: Vec<String> = caps
        .into_iter()
        .map(|cap| match cap {
            Legend::Text(text) => text,
            Legend::Symbol(symbol) => format!("<{symbol:?}>"),
        })
        .collect();
    names.join(" ")
}

fn caps(label: &str) -> Vec<Legend> {
    vec![Legend::Text(label.to_owned())]
}

fn label(stroke: KeyStroke<'_>, platform: Platform) -> Option<String> {
    legends(stroke, platform).map(joined)
}

fn names(keys: &ShownKeys) -> Vec<String> {
    keys.groups()
        .into_iter()
        .map(|group| match group.count {
            1 => joined(group.legends),
            count => format!("{} x{count}", joined(group.legends)),
        })
        .collect()
}

fn character(c: &str) -> Key {
    Key::Character(c.into())
}

fn shown(key: &Key, typed: &Key, mods: ModifiersState, platform: Platform) -> Option<String> {
    label(
        KeyStroke {
            key,
            typed,
            physical: PhysicalKey::Code(KeyCode::KeyA),
            mods,
            consumed: false,
        },
        platform,
    )
}

fn press(key: Key, mods: ModifiersState) -> Option<String> {
    shown(&key, &key, mods, Platform::Linux)
}

#[test]
fn typed_text_is_never_shown() {
    for (key, mods) in [
        (character("a"), NONE),
        (character("A"), SHIFT),
        (character("é"), NONE),
        (character("7"), NONE),
        (character("$"), SHIFT),
        (Key::Named(NamedKey::Space), NONE),
        (Key::Named(NamedKey::Space), SHIFT),
    ] {
        for platform in [Platform::Linux, Platform::Mac] {
            assert_eq!(shown(&key, &key, mods, platform), None, "{key:?} {mods:?}");
        }
    }
}

#[test]
fn dead_keys_and_modifiers_alone_are_never_shown() {
    assert_eq!(press(Key::Dead(Some('^')), NONE), None);
    assert_eq!(press(Key::Dead(Some('^')), CTRL), None);
    assert_eq!(press(Key::Named(NamedKey::Control), CTRL), None);
    assert_eq!(press(Key::Named(NamedKey::Shift), SHIFT), None);
    assert_eq!(press(Key::Named(NamedKey::AltGraph), NONE), None);
}

#[test]
fn special_keys_are_shown() {
    for (key, wanted) in [
        (NamedKey::Enter, "<Enter>"),
        (NamedKey::Escape, "<Escape>"),
        (NamedKey::Tab, "<Tab>"),
        (NamedKey::Backspace, "<Backspace>"),
        (NamedKey::ArrowUp, "<Up>"),
        (NamedKey::F1, "F1"),
    ] {
        assert_eq!(press(Key::Named(key), NONE).as_deref(), Some(wanted));
    }
    assert_eq!(
        press(Key::Named(NamedKey::Tab), SHIFT).as_deref(),
        Some("<Shift> <Tab>")
    );
}

#[test]
fn combinations_are_shown() {
    assert_eq!(press(character("c"), CTRL).as_deref(), Some("Ctrl C"));
    assert_eq!(
        press(character("T"), CTRL | SHIFT).as_deref(),
        Some("Ctrl <Shift> T")
    );
    assert_eq!(press(character("b"), ALT).as_deref(), Some("Alt B"));
    assert_eq!(press(character("l"), SUPER).as_deref(), Some("Super L"));
    assert_eq!(
        press(Key::Named(NamedKey::Space), CTRL).as_deref(),
        Some("Ctrl <Space>")
    );
    let c = character("c");
    assert_eq!(
        shown(&c, &c, SUPER, Platform::Mac).as_deref(),
        Some("<Command> C")
    );
}

#[test]
fn alt_gr_as_ctrl_alt_is_hidden_when_it_types_a_character() {
    assert_eq!(press(character("@"), CTRL | ALT), None);
    assert_eq!(press(character("€"), CTRL | ALT), None);
    assert!(press(Key::Named(NamedKey::ArrowLeft), CTRL | ALT).is_some());
}

#[test]
fn option_composing_a_character_is_hidden_on_macos() {
    // The shortcut is looked up with the unmodified key, the typed one is composed.
    assert_eq!(
        shown(&character("c"), &character("ç"), ALT, Platform::Mac),
        None
    );
    assert_eq!(
        shown(
            &Key::Named(NamedKey::Space),
            &character("\u{a0}"),
            ALT,
            Platform::Mac
        ),
        None
    );
    assert!(
        shown(
            &Key::Named(NamedKey::Backspace),
            &Key::Named(NamedKey::Backspace),
            ALT,
            Platform::Mac
        )
        .is_some()
    );
}

#[test]
fn a_key_taken_by_a_shortcut_or_a_mode_is_shown() {
    let key = character("j");
    let stroke = KeyStroke {
        key: &key,
        typed: &key,
        physical: PhysicalKey::Code(KeyCode::KeyJ),
        mods: NONE,
        consumed: true,
    };

    assert_eq!(label(stroke, Platform::Linux).as_deref(), Some("J"));
}

#[test]
fn a_repeated_key_is_counted() {
    let mut keys = ShownKeys::default();
    let now = Instant::now();
    for label in ["Tab", "Tab", "Tab", "Enter", "Tab"] {
        keys.press(caps(label), now);
    }

    assert_eq!(names(&keys), ["Tab x3", "Enter", "Tab"]);
}

#[test]
fn only_the_last_four_keys_are_kept() {
    let mut keys = ShownKeys::default();
    let now = Instant::now();
    for label in ["F1", "F2", "F3", "F4", "F5"] {
        keys.press(caps(label), now);
    }

    assert_eq!(names(&keys), ["F2", "F3", "F4", "F5"]);
}

#[test]
fn a_key_disappears_two_seconds_after_its_last_press() {
    let mut keys = ShownKeys::default();
    let start = Instant::now();
    let later = start + Duration::from_secs(1);
    keys.press(caps("Tab"), start);
    keys.press(caps("Enter"), later);
    assert_eq!(keys.deadline(), Some(start + Duration::from_secs(2)));

    assert!(!keys.expire(later));
    assert!(keys.expire(start + Duration::from_secs(2)));
    assert_eq!(names(&keys), ["Enter"]);
    assert!(keys.expire(later + Duration::from_secs(2)));
    assert_eq!(keys.deadline(), None);
}

#[test]
fn a_repeat_keeps_the_key_longer_and_an_expired_one_is_not_counted() {
    let mut keys = ShownKeys::default();
    let start = Instant::now();
    keys.press(caps("Tab"), start);
    keys.press(caps("Tab"), start + Duration::from_secs(1));
    assert_eq!(keys.deadline(), Some(start + Duration::from_secs(3)));

    keys.press(caps("Tab"), start + Duration::from_secs(5));

    assert_eq!(names(&keys), ["Tab"]);
}

#[test]
fn keys_with_a_printed_symbol_are_drawn_with_it() {
    for (key, symbol) in [
        (NamedKey::ArrowDown, Symbol::Down),
        (NamedKey::ArrowLeft, Symbol::Left),
        (NamedKey::ArrowRight, Symbol::Right),
        (NamedKey::Delete, Symbol::Delete),
        (NamedKey::PageUp, Symbol::PageUp),
        (NamedKey::PageDown, Symbol::PageDown),
        (NamedKey::Home, Symbol::Home),
        (NamedKey::End, Symbol::End),
    ] {
        let key = Key::Named(key);
        assert_eq!(
            press(key, NONE).as_deref(),
            Some(format!("<{symbol:?}>").as_str())
        );
    }
    assert_eq!(
        press(Key::Named(NamedKey::Insert), NONE).as_deref(),
        Some("Insert")
    );
}

#[test]
fn macos_modifiers_are_symbols_in_the_order_apple_writes_them() {
    let key = character("t");

    assert_eq!(
        shown(&key, &key, CTRL | SHIFT | SUPER, Platform::Mac).as_deref(),
        Some("<Control> <Shift> <Command> T")
    );
}
