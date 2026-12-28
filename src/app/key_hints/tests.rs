use std::collections::BTreeMap;
use std::time::Instant;

use winit::keyboard::{Key, KeyCode, ModifiersState, PhysicalKey, SmolStr};

use super::*;
use crate::input::keybindings::ModeTables;
use crate::input::platform::Platform;

fn table() -> Keybindings {
    let shortcuts: BTreeMap<String, String> = [
        ("Ctrl+A V", "split_right"),
        ("Ctrl+A G C", "new_tab"),
        ("Ctrl+A R", "switch_mode:resize"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect();
    let mut modes = ModeTables::new();
    modes
        .entry("git".to_owned())
        .or_default()
        .insert("S".to_owned(), "new_tab, exit".to_owned());
    // Pinned so the labels hold on macOS too.
    Keybindings::for_platform(Platform::Linux, &shortcuts, &modes)
}

fn pairs(lines: &[(String, String)]) -> Vec<(&str, &str)> {
    lines
        .iter()
        .map(|(key, label)| (key.as_str(), label.as_str()))
        .collect()
}

#[test]
fn a_sequence_shows_the_typed_keys_then_what_may_follow() {
    let table = table();
    let now = Instant::now();
    let mut keys = KeyState::default();
    assert_eq!(content(&keys, &table, Lang::EnUs), None);
    let a = Key::Character(SmolStr::new("a"));
    let code = PhysicalKey::Code(KeyCode::KeyA);
    keys.route(&table, &a, code, ModifiersState::CONTROL, false, now);
    let (badge, lines) = content(&keys, &table, Lang::EnUs).expect("pending");
    assert_eq!((badge.as_str(), lines.len()), ("Ctrl+A …", 0));
    keys.show_hints(now, 0);
    let (_, lines) = content(&keys, &table, Lang::EnUs).expect("pending");
    let mut lines = pairs(&lines);
    lines.sort_unstable();
    assert_eq!(
        lines,
        [
            ("G C", "New tab"),
            ("R", "Mode: Resize"),
            ("V", "Split right"),
        ]
    );
}

#[test]
fn a_mode_shows_its_name_then_its_keys() {
    let table = table();
    let now = Instant::now();
    let mut keys = KeyState::default();
    keys.enter(table.mode_id("git").expect("mode"), now);
    keys.show_hints(now, 0);
    let (badge, lines) = content(&keys, &table, Lang::EnUs).expect("mode");
    assert_eq!(badge, "git");
    assert_eq!(pairs(&lines), [("S", "New tab")]);
    keys.enter(table.mode_id("resize").expect("mode"), now);
    keys.show_hints(now, 0);
    let (badge, lines) = content(&keys, &table, Lang::Fr).expect("mode");
    assert_eq!(badge, "Redimensionner");
    assert_eq!(lines.last().map(|l| l.1.as_str()), Some("Quitter le mode"));
}

#[test]
fn a_mac_table_shows_symbols_in_the_hints() {
    let shortcuts: BTreeMap<String, String> = [
        ("Cmd+K Shift+Left", "split_right"),
        ("Cmd+K Cmd+V", "new_tab"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect();
    let table = Keybindings::for_platform(Platform::Mac, &shortcuts, &ModeTables::new());
    let now = Instant::now();
    let mut keys = KeyState::default();
    let k = Key::Character(SmolStr::new("k"));
    let code = PhysicalKey::Code(KeyCode::KeyK);
    keys.route(&table, &k, code, ModifiersState::SUPER, false, now);
    keys.show_hints(now, 0);
    let (badge, lines) = content(&keys, &table, Lang::EnUs).expect("pending");
    assert_eq!(badge, "⌘K …");
    let mut lines = pairs(&lines);
    lines.sort_unstable();
    assert_eq!(lines, [("⇧←", "Split right"), ("⌘V", "New tab")]);
}
