use super::*;

fn hotkey() -> Hotkey {
    Hotkey::new(Arc::new(|| {}), Arc::new(|_, _| {}), "Toggle".into())
}

fn trigger(text: &str) -> Option<String> {
    portal_trigger(Shortcut::parse(text).unwrap())
}

fn key(text: &str) -> KeyId {
    Shortcut::parse(text).unwrap().key()
}

fn mods(text: &str) -> ModifiersState {
    Shortcut::parse(text).unwrap().mods()
}

#[test]
fn characters_are_their_own_latin1_keysym() {
    assert_eq!(x11_key(key("Ctrl+`")), Some(X11Key::Keysym(0x60)));
    // Letters are lowercased by the parser: the keysym of the unshifted key.
    assert_eq!(x11_key(key("Ctrl+Shift+T")), Some(X11Key::Keysym(0x74)));
    assert_eq!(x11_key(key("Super+é")), Some(X11Key::Keysym(0xe9)));
    assert_eq!(x11_key(key("Space")), Some(X11Key::Keysym(0x20)));
}

#[test]
fn named_keys_have_their_keysym() {
    assert_eq!(x11_key(key("F1")), Some(X11Key::Keysym(0xffbe)));
    assert_eq!(x11_key(key("F12")), Some(X11Key::Keysym(0xffc9)));
    assert_eq!(x11_key(key("F24")), Some(X11Key::Keysym(0xffd5)));
    assert_eq!(x11_key(key("PageDown")), Some(X11Key::Keysym(0xff56)));
    assert_eq!(x11_key(key("Delete")), Some(X11Key::Keysym(0xffff)));
    assert_eq!(x11_key(key("Paste")), Some(X11Key::Keysym(0x1008_ff6d)));
}

#[test]
fn every_named_key_of_a_shortcut_has_a_keysym() {
    for name in [
        "Left",
        "Right",
        "Up",
        "Down",
        "PageUp",
        "PageDown",
        "Home",
        "End",
        "Insert",
        "Delete",
        "Backspace",
        "Tab",
        "Enter",
        "Escape",
        "Copy",
        "Paste",
        "Cut",
        "ContextMenu",
        "PrintScreen",
        "Pause",
        "ScrollLock",
    ] {
        assert!(x11_key(key(name)).is_some(), "{name}");
    }
}

#[test]
fn alt_digits_are_matched_on_the_digit_row() {
    assert_eq!(x11_key(key("Alt+1")), Some(X11Key::Keycode(10)));
    assert_eq!(x11_key(key("Alt+9")), Some(X11Key::Keycode(18)));
    assert_eq!(x11_key(key("Alt+0")), Some(X11Key::Keycode(19)));
}

#[test]
fn characters_beyond_latin1_have_no_x11_key() {
    assert_eq!(x11_key(key("Ctrl+€")), None);
    assert_eq!(x11_key(key("Ctrl+ж")), None);
}

#[test]
fn x11_modifiers_follow_the_core_masks() {
    assert_eq!(x11_modifiers(mods("Ctrl+F12")), 1 << 2);
    assert_eq!(
        x11_modifiers(mods("Ctrl+Shift+Alt+Super+T")),
        (1 << 0) | (1 << 2) | (1 << 3) | (1 << 6)
    );
    assert_eq!(x11_modifiers(mods("F12")), 0);
}

#[test]
fn keycode_lookup_prefers_the_unshifted_key() {
    // Keycodes 10 to 12, two keysyms each: `1 !`, `2 @`, `a A`.
    let mapping = [0x31, 0x21, 0x32, 0x40, 0x61, 0x41];
    assert_eq!(
        find_keycodes(10, 2, &mapping, 0x61),
        Some((vec![12], false))
    );
    assert_eq!(find_keycodes(10, 2, &mapping, 0x21), Some((vec![10], true)));
    assert_eq!(find_keycodes(10, 2, &mapping, 0x7e), None);
    // A keysym found unshifted on a later key wins over a shifted earlier one.
    let mapping = [0x31, 0x2b, 0x2b, 0x00];
    assert_eq!(
        find_keycodes(10, 2, &mapping, 0x2b),
        Some((vec![11], false))
    );
}

#[test]
fn keycode_lookup_returns_every_key_of_the_keysym() {
    // `F24` on keycodes 93 and 95.
    let mapping = [0xffd5, 0, 0xffc9, 0, 0xffd5, 0];
    assert_eq!(
        find_keycodes(93, 2, &mapping, 0xffd5),
        Some((vec![93, 95], false))
    );
}

#[test]
fn keycode_lookup_ignores_the_other_layout_groups() {
    // One keycode, four keysyms: group 2 types `ф`.
    let mapping = [0x61, 0x41, 0x6c6, 0x6e6];
    assert_eq!(find_keycodes(8, 4, &mapping, 0x6c6), None);
}

#[test]
fn a_release_and_a_press_of_the_same_time_are_a_repeat() {
    assert!(!is_repeat(None, 100));
    assert!(is_repeat(Some(100), 100));
    assert!(!is_repeat(Some(90), 100));
}

#[test]
fn macos_keys_have_their_virtual_code() {
    assert_eq!(macos_key_code(key("Ctrl+`")), Some(0x32));
    assert_eq!(macos_key_code(key("Super+T")), Some(0x11));
    assert_eq!(macos_key_code(key("F1")), Some(0x7a));
    assert_eq!(macos_key_code(key("F12")), Some(0x6f));
    assert_eq!(macos_key_code(key("F20")), Some(0x5a));
    assert_eq!(macos_key_code(key("Space")), Some(0x31));
    assert_eq!(macos_key_code(key("Alt+1")), Some(0x12));
    assert_eq!(macos_key_code(key("Alt+0")), Some(0x1d));
}

#[test]
fn keys_mac_keyboards_lack_have_no_virtual_code() {
    for name in [
        "F21",
        "F24",
        "PrintScreen",
        "Pause",
        "Copy",
        "Ctrl+é",
        "Ctrl+€",
    ] {
        assert_eq!(macos_key_code(key(name)), None, "{name}");
    }
}

#[test]
fn carbon_modifiers_map_super_to_command() {
    assert_eq!(carbon_modifiers(mods("Super+T")), 1 << 8);
    assert_eq!(
        carbon_modifiers(mods("Ctrl+Shift+Alt+T")),
        (1 << 12) | (1 << 9) | (1 << 11)
    );
}

#[test]
fn an_empty_hotkey_registers_nothing() {
    let mut hotkey = hotkey();
    assert_eq!(hotkey.set(""), Ok(()));
    assert_eq!(hotkey.current, "");
}

#[test]
fn errors_name_the_hotkey() {
    assert_eq!(
        HotkeyError::Taken("Ctrl+`".into()).to_string(),
        "the global hotkey \"Ctrl+`\" is already used by another application"
    );
    assert_eq!(
        HotkeyError::NoEquivalent("Ctrl+€".into()).to_string(),
        "the global hotkey \"Ctrl+€\" has no key on this system"
    );
}

#[test]
fn portal_triggers_follow_the_shortcuts_specification() {
    for (shortcut, expected) in [
        ("Ctrl+Alt+Enter", "CTRL+ALT+Return"),
        ("Super+Shift+Alt+Ctrl+T", "CTRL+ALT+SHIFT+LOGO+t"),
        ("F12", "F12"),
        ("Ctrl+F24", "CTRL+F24"),
        ("Ctrl+`", "CTRL+grave"),
        ("Super+Space", "LOGO+space"),
        ("Alt+1", "ALT+1"),
        ("Ctrl+-", "CTRL+minus"),
        ("Ctrl+;", "CTRL+semicolon"),
        ("Ctrl+[", "CTRL+bracketleft"),
        ("Super+é", "LOGO+eacute"),
        ("PageDown", "Page_Down"),
        ("Ctrl+Backspace", "CTRL+BackSpace"),
    ] {
        assert_eq!(trigger(shortcut).as_deref(), Some(expected), "{shortcut}");
    }
    assert_eq!(trigger("Ctrl+€"), None);
}

#[test]
fn every_key_x11_names_has_a_portal_trigger() {
    for &(named, _) in X11_NAMED {
        assert!(
            named == NamedKey::Space || NAMED_KEYSYM_NAMES.iter().any(|&(known, _)| known == named),
            "{named:?}"
        );
    }
    for code in (0x21..=0x7e).chain(0xa0..=0xff) {
        let c = char::from_u32(code).unwrap();
        assert!(character_name(c).is_some(), "{c:?}");
    }
}

#[test]
fn the_portal_is_used_only_under_wayland() {
    assert!(uses_portal(Some(OsStr::new("wayland-0"))));
    assert!(!uses_portal(Some(OsStr::new(""))));
    assert!(!uses_portal(None));
}

#[test]
fn a_failure_of_the_current_session_stays_until_the_hotkey_changes() {
    let mut hotkey = hotkey();
    hotkey.current = "Ctrl+`".into();
    hotkey.generation = 2;
    let refused = HotkeyError::Refused("Ctrl+`".into());
    assert!(!hotkey.failed(1, refused.clone()));
    assert_eq!(hotkey.set("Ctrl+`"), Ok(()));
    assert!(hotkey.failed(2, refused.clone()));
    assert_eq!(hotkey.set("Ctrl+`"), Err(refused));
    assert_eq!(hotkey.set(""), Ok(()));
    assert_eq!(hotkey.set(""), Ok(()));
}

/// Only the portal builds them, but they are reported on every platform.
#[test]
fn the_portal_errors_name_the_shortcut() {
    assert_eq!(
        HotkeyError::NoPortal("Ctrl+`".into()).detail(),
        ConfigMsg::HotkeyNoPortal("Ctrl+`".into())
    );
    assert_eq!(
        HotkeyError::Refused("Ctrl+`".into()).detail(),
        ConfigMsg::HotkeyRefused("Ctrl+`".into())
    );
}
