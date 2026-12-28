use super::*;

fn ch(s: &str) -> Key {
    Key::Character(s.into())
}

fn named(k: NamedKey) -> Key {
    Key::Named(k)
}

const NONE: ModifiersState = ModifiersState::empty();
const SHIFT: ModifiersState = ModifiersState::SHIFT;
const CTRL: ModifiersState = ModifiersState::CONTROL;
const ALT: ModifiersState = ModifiersState::ALT;
const SUPER: ModifiersState = ModifiersState::SUPER;

const D: TermMode = TermMode::DISAMBIGUATE_ESC_CODES;
const E: TermMode = TermMode::REPORT_EVENT_TYPES;
const A: TermMode = TermMode::REPORT_ALTERNATE_KEYS;
const K: TermMode = TermMode::REPORT_ALL_KEYS_AS_ESC;
const T: TermMode = TermMode::REPORT_ASSOCIATED_TEXT;

/// A press of a character key typing `text`.
fn text_key(key: &str, text: &str, mods: ModifiersState) -> KeyInput {
    let mut input = KeyInput::new(ch(key), Some(text), mods);
    input.unmodified = ch(&key.to_lowercase());
    input
}

/// A press of a character key typing no text (Ctrl held).
fn ctrl_key(key: &str, mods: ModifiersState) -> KeyInput {
    KeyInput::new(ch(key), None, mods)
}

fn named_input(k: NamedKey, mods: ModifiersState) -> KeyInput {
    KeyInput::new(named(k), None, mods)
}

fn kind(mut input: KeyInput, kind: KeyEventKind) -> KeyInput {
    input.kind = kind;
    input
}

fn at(mut input: KeyInput, location: KeyLocation) -> KeyInput {
    input.location = location;
    input
}

fn physical(mut input: KeyInput, code: KeyCode) -> KeyInput {
    input.physical = PhysicalKey::Code(code);
    input
}

/// Checks each `(input, expected bytes)` row in `mode`.
fn check(mode: TermMode, modify_other_keys: u8, rows: &[(KeyInput, Option<&str>)]) {
    for (input, expected) in rows {
        let got = encode(input, mode, modify_other_keys);
        assert_eq!(
            got.as_deref().map(String::from_utf8_lossy),
            expected.map(Into::into),
            "{input:?} in {mode:?}, modifyOtherKeys {modify_other_keys}"
        );
    }
}

#[test]
fn event_kinds_follow_the_winit_state() {
    assert_eq!(
        KeyEventKind::of(ElementState::Pressed, false),
        KeyEventKind::Press
    );
    assert_eq!(
        KeyEventKind::of(ElementState::Pressed, true),
        KeyEventKind::Repeat
    );
    assert_eq!(
        KeyEventKind::of(ElementState::Released, false),
        KeyEventKind::Release
    );
}

#[test]
fn disambiguate_escape_codes() {
    let caps = |mut input: KeyInput| {
        input.caps_lock = true;
        input
    };
    check(
        D,
        0,
        &[
            (text_key("a", "a", NONE), Some("a")),
            (text_key("A", "A", SHIFT), Some("A")),
            (ctrl_key("a", CTRL), Some("\x1b[97;5u")),
            (text_key("a", "a", ALT), Some("\x1b[97;3u")),
            (ctrl_key("a", CTRL | ALT), Some("\x1b[97;7u")),
            (text_key("A", "A", SHIFT | ALT), Some("\x1b[97;4u")),
            (ctrl_key("A", CTRL | SHIFT), Some("\x1b[97;6u")),
            (text_key("a", "a", SUPER), Some("\x1b[97;9u")),
            (named_input(NamedKey::Escape, NONE), Some("\x1b[27u")),
            (named_input(NamedKey::Escape, SHIFT), Some("\x1b[27;2u")),
            (named_input(NamedKey::Enter, NONE), Some("\r")),
            (named_input(NamedKey::Tab, NONE), Some("\t")),
            (named_input(NamedKey::Backspace, NONE), Some("\x7f")),
            (named_input(NamedKey::Enter, SHIFT), Some("\x1b[13;2u")),
            (named_input(NamedKey::Tab, SHIFT), Some("\x1b[9;2u")),
            (named_input(NamedKey::Backspace, CTRL), Some("\x1b[127;5u")),
            (named_input(NamedKey::Space, CTRL), Some("\x1b[32;5u")),
            (named_input(NamedKey::ArrowUp, NONE), Some("\x1b[A")),
            (named_input(NamedKey::ArrowUp, CTRL), Some("\x1b[1;5A")),
            (named_input(NamedKey::Home, NONE), Some("\x1b[H")),
            (named_input(NamedKey::End, SHIFT), Some("\x1b[1;2F")),
            (named_input(NamedKey::F1, NONE), Some("\x1b[P")),
            (named_input(NamedKey::F3, NONE), Some("\x1b[13~")),
            (named_input(NamedKey::F3, SHIFT), Some("\x1b[13;2~")),
            (named_input(NamedKey::F5, NONE), Some("\x1b[15~")),
            (named_input(NamedKey::Delete, NONE), Some("\x1b[3~")),
            (named_input(NamedKey::F13, NONE), Some("\x1b[57376u")),
            (named_input(NamedKey::F35, NONE), Some("\x1b[57398u")),
            (
                named_input(NamedKey::ContextMenu, NONE),
                Some("\x1b[57363u"),
            ),
            (named_input(NamedKey::MediaPlay, NONE), Some("\x1b[57428u")),
            (
                named_input(NamedKey::AudioVolumeUp, NONE),
                Some("\x1b[57439u"),
            ),
            // Modifier keys alone are only reported with all keys.
            (named_input(NamedKey::Shift, SHIFT), None),
            (named_input(NamedKey::CapsLock, NONE), None),
            // No release without event types, a repeat is a press.
            (kind(text_key("a", "a", NONE), KeyEventKind::Release), None),
            (
                kind(text_key("a", "a", NONE), KeyEventKind::Repeat),
                Some("a"),
            ),
            (
                kind(named_input(NamedKey::Escape, NONE), KeyEventKind::Release),
                None,
            ),
            // The locks are reported for functional keys only.
            (caps(text_key("A", "A", NONE)), Some("A")),
            (caps(ctrl_key("a", CTRL)), Some("\x1b[97;5u")),
            (
                caps(named_input(NamedKey::ArrowUp, NONE)),
                Some("\x1b[1;65A"),
            ),
        ],
    );
}

#[test]
fn cursor_keys_ignore_the_application_mode() {
    check(
        D | TermMode::APP_CURSOR,
        0,
        &[
            (named_input(NamedKey::ArrowUp, NONE), Some("\x1b[A")),
            (named_input(NamedKey::F1, NONE), Some("\x1b[P")),
        ],
    );
}

#[test]
fn keypad_keys_have_their_own_numbers() {
    let kp = |input| at(input, KeyLocation::Numpad);
    check(
        D,
        0,
        &[
            (kp(text_key("1", "1", NONE)), Some("1")),
            (kp(ctrl_key("1", CTRL)), Some("\x1b[57400;5u")),
            (
                kp(physical(ctrl_key("0", CTRL), KeyCode::Numpad0)),
                Some("\x1b[57399;5u"),
            ),
            (
                kp(physical(text_key("+", "+", ALT), KeyCode::NumpadAdd)),
                Some("\x1b[57413;3u"),
            ),
            (kp(named_input(NamedKey::Enter, NONE)), Some("\x1b[57414u")),
            (
                kp(named_input(NamedKey::ArrowLeft, NONE)),
                Some("\x1b[57417u"),
            ),
            (kp(named_input(NamedKey::Delete, NONE)), Some("\x1b[57426u")),
            (kp(named_input(NamedKey::Clear, NONE)), Some("\x1b[57427u")),
        ],
    );
}

#[test]
fn report_event_types() {
    let release = KeyEventKind::Release;
    let repeat = KeyEventKind::Repeat;
    check(
        D | E,
        0,
        &[
            (named_input(NamedKey::Escape, NONE), Some("\x1b[27u")),
            (
                kind(named_input(NamedKey::Escape, NONE), repeat),
                Some("\x1b[27;1:2u"),
            ),
            (
                kind(named_input(NamedKey::Escape, NONE), release),
                Some("\x1b[27;1:3u"),
            ),
            (kind(ctrl_key("a", CTRL), release), Some("\x1b[97;5:3u")),
            (
                kind(named_input(NamedKey::ArrowUp, NONE), release),
                Some("\x1b[1;1:3A"),
            ),
            (
                kind(named_input(NamedKey::F5, SHIFT), repeat),
                Some("\x1b[15;2:2~"),
            ),
            // Text keys stay text; Enter, Tab and Backspace have no release.
            (kind(text_key("a", "a", NONE), release), None),
            (kind(text_key("a", "a", NONE), repeat), Some("a")),
            (kind(named_input(NamedKey::Enter, NONE), release), None),
            (kind(named_input(NamedKey::Enter, SHIFT), release), None),
            (kind(named_input(NamedKey::Shift, NONE), release), None),
        ],
    );
}

#[test]
fn report_alternate_keys() {
    let mut cyrillic = KeyInput::new(ch("с"), None, CTRL);
    cyrillic.physical = PhysicalKey::Code(KeyCode::KeyC);
    let mut ctrl_shift_a = ctrl_key("A", CTRL | SHIFT);
    ctrl_shift_a.physical = PhysicalKey::Code(KeyCode::KeyA);
    check(
        D | A,
        0,
        &[
            (ctrl_shift_a, Some("\x1b[97:65;6u")),
            (cyrillic, Some("\x1b[1089::99;5u")),
            (
                physical(ctrl_key("a", CTRL), KeyCode::KeyA),
                Some("\x1b[97;5u"),
            ),
            // The shifted key needs Shift; plain text stays text.
            (
                physical(ctrl_key("a", CTRL), KeyCode::KeyQ),
                Some("\x1b[97::113;5u"),
            ),
            (physical(text_key("a", "a", NONE), KeyCode::KeyQ), Some("a")),
            (named_input(NamedKey::ArrowUp, SHIFT), Some("\x1b[1;2A")),
        ],
    );
}

#[test]
fn report_all_keys_as_escape_codes() {
    let release = KeyEventKind::Release;
    let mut caps_a = text_key("A", "A", NONE);
    caps_a.caps_lock = true;
    check(
        K,
        0,
        &[
            (text_key("a", "a", NONE), Some("\x1b[97u")),
            (text_key("A", "A", SHIFT), Some("\x1b[97;2u")),
            (named_input(NamedKey::Enter, NONE), Some("\x1b[13u")),
            (named_input(NamedKey::Tab, NONE), Some("\x1b[9u")),
            (named_input(NamedKey::Backspace, NONE), Some("\x1b[127u")),
            (named_input(NamedKey::Space, NONE), Some("\x1b[32u")),
            (caps_a, Some("\x1b[97;65u")),
            (
                at(text_key("1", "1", NONE), KeyLocation::Numpad),
                Some("\x1b[57400u"),
            ),
            // The modifier's own bit follows the event, whatever winit reports.
            (
                at(named_input(NamedKey::Shift, NONE), KeyLocation::Left),
                Some("\x1b[57441;2u"),
            ),
            (
                at(named_input(NamedKey::Control, NONE), KeyLocation::Right),
                Some("\x1b[57448;5u"),
            ),
            (
                at(named_input(NamedKey::Alt, ALT), KeyLocation::Left),
                Some("\x1b[57443;3u"),
            ),
            (
                at(named_input(NamedKey::Super, NONE), KeyLocation::Right),
                Some("\x1b[57450;9u"),
            ),
            (named_input(NamedKey::CapsLock, NONE), Some("\x1b[57358u")),
            (named_input(NamedKey::AltGraph, NONE), Some("\x1b[57453u")),
            (kind(text_key("a", "a", NONE), release), None),
        ],
    );
    check(
        K | TermMode::APP_CURSOR,
        0,
        &[(named_input(NamedKey::ArrowUp, NONE), Some("\x1b[A"))],
    );
    check(
        K | E,
        0,
        &[
            (
                kind(text_key("a", "a", NONE), release),
                Some("\x1b[97;1:3u"),
            ),
            (
                kind(named_input(NamedKey::Enter, NONE), release),
                Some("\x1b[13;1:3u"),
            ),
            (
                kind(
                    at(named_input(NamedKey::Shift, SHIFT), KeyLocation::Left),
                    release,
                ),
                Some("\x1b[57441;1:3u"),
            ),
        ],
    );
}

#[test]
fn report_associated_text() {
    let release = KeyEventKind::Release;
    let mut no_key = KeyInput::new(
        Key::Unidentified(winit::keyboard::NativeKey::Unidentified),
        Some("å"),
        NONE,
    );
    no_key.unmodified = no_key.key.clone();
    check(
        K | T,
        0,
        &[
            (text_key("a", "a", NONE), Some("\x1b[97;;97u")),
            (text_key("A", "A", SHIFT), Some("\x1b[97;2;65u")),
            (KeyInput::new(ch("a"), Some("a"), CTRL), Some("\x1b[97;5u")),
            (named_input(NamedKey::Enter, NONE), Some("\x1b[13u")),
            (
                KeyInput::new(named(NamedKey::Enter), Some("\r"), NONE),
                Some("\x1b[13u"),
            ),
            (no_key, Some("\x1b[0;;229u")),
        ],
    );
    check(
        K | E | T,
        0,
        &[
            (
                kind(text_key("a", "a", NONE), release),
                Some("\x1b[97;1:3u"),
            ),
            (
                kind(text_key("a", "a", NONE), KeyEventKind::Repeat),
                Some("\x1b[97;1:2;97u"),
            ),
        ],
    );
}

#[test]
fn a_key_with_no_code_and_no_text_sends_nothing() {
    let input = KeyInput::new(
        Key::Unidentified(winit::keyboard::NativeKey::Unidentified),
        None,
        NONE,
    );
    check(K, 0, &[(input, None)]);
}

#[test]
fn modify_other_keys_level_1() {
    check(
        TermMode::empty(),
        1,
        &[
            (ctrl_key("a", CTRL), Some("\x01")),
            (ctrl_key("A", CTRL | SHIFT), Some("\x1b[27;6;65~")),
            (ctrl_key(";", CTRL), Some("\x1b[27;5;59~")),
            (ctrl_key("1", CTRL), Some("\x1b[27;5;49~")),
            (ctrl_key("[", CTRL), Some("\x1b")),
            (text_key("a", "a", ALT), Some("\x1ba")),
            (text_key("A", "A", SHIFT), Some("A")),
            (named_input(NamedKey::Enter, CTRL), Some("\r")),
            (named_input(NamedKey::ArrowUp, CTRL), Some("\x1b[1;5A")),
        ],
    );
}

#[test]
fn modify_other_keys_level_2() {
    check(
        TermMode::empty(),
        2,
        &[
            (ctrl_key("a", CTRL), Some("\x1b[27;5;97~")),
            (text_key("a", "a", ALT), Some("\x1b[27;3;97~")),
            (ctrl_key("A", CTRL | SHIFT), Some("\x1b[27;6;65~")),
            (text_key("A", "A", SHIFT), Some("A")),
            (text_key("a", "a", NONE), Some("a")),
            (named_input(NamedKey::Enter, CTRL), Some("\x1b[27;5;13~")),
            (named_input(NamedKey::Enter, SHIFT), Some("\x1b[27;2;13~")),
            (named_input(NamedKey::Tab, CTRL), Some("\x1b[27;5;9~")),
            (named_input(NamedKey::Tab, SHIFT), Some("\x1b[Z")),
            (named_input(NamedKey::Escape, ALT), Some("\x1b[27;3;27~")),
            (named_input(NamedKey::Enter, NONE), Some("\r")),
            (named_input(NamedKey::ArrowUp, CTRL), Some("\x1b[1;5A")),
            (named_input(NamedKey::F5, SHIFT), Some("\x1b[15;2~")),
            (kind(ctrl_key("a", CTRL), KeyEventKind::Release), None),
        ],
    );
}

#[test]
fn a_kitty_flag_wins_over_modify_other_keys() {
    check(D, 2, &[(ctrl_key("a", CTRL), Some("\x1b[97;5u"))]);
}

#[test]
fn legacy_ignores_releases_and_repeats_presses() {
    check(
        TermMode::empty(),
        0,
        &[
            (kind(text_key("a", "a", NONE), KeyEventKind::Release), None),
            (
                kind(named_input(NamedKey::ArrowUp, NONE), KeyEventKind::Repeat),
                Some("\x1b[A"),
            ),
            (ctrl_key("c", CTRL), Some("\x03")),
            (named_input(NamedKey::Escape, NONE), Some("\x1b")),
        ],
    );
}

// The legacy encoding, unchanged from `input::key_to_bytes`.

#[test]
fn plain_text_is_forwarded() {
    let b = key_to_bytes(&ch("é"), Some("é"), NONE, TermMode::empty());
    assert_eq!(b, Some("é".as_bytes().to_vec()));
}

#[test]
fn ctrl_letters_produce_control_codes() {
    let b = key_to_bytes(&ch("c"), None, ModifiersState::CONTROL, TermMode::empty());
    assert_eq!(b, Some(vec![0x03]));
    let b = key_to_bytes(&ch("["), None, ModifiersState::CONTROL, TermMode::empty());
    assert_eq!(b, Some(vec![0x1b]));
}

#[test]
fn alt_prefixes_escape() {
    let b = key_to_bytes(&ch("b"), Some("b"), ModifiersState::ALT, TermMode::empty());
    assert_eq!(b, Some(b"\x1bb".to_vec()));
}

#[test]
fn arrows_follow_cursor_mode() {
    let up = named(NamedKey::ArrowUp);
    assert_eq!(
        key_to_bytes(&up, None, NONE, TermMode::empty()),
        Some(b"\x1b[A".to_vec())
    );
    assert_eq!(
        key_to_bytes(&up, None, NONE, TermMode::APP_CURSOR),
        Some(b"\x1bOA".to_vec())
    );
    assert_eq!(
        key_to_bytes(&up, None, ModifiersState::CONTROL, TermMode::empty()),
        Some(b"\x1b[1;5A".to_vec())
    );
}

#[test]
fn special_keys() {
    let m = TermMode::empty();
    assert_eq!(
        key_to_bytes(&named(NamedKey::Enter), None, NONE, m),
        Some(b"\r".to_vec())
    );
    assert_eq!(
        key_to_bytes(&named(NamedKey::Backspace), None, NONE, m),
        Some(vec![0x7f])
    );
    assert_eq!(
        key_to_bytes(&named(NamedKey::Tab), None, NONE, m),
        Some(b"\t".to_vec())
    );
    assert_eq!(
        key_to_bytes(&named(NamedKey::Tab), None, ModifiersState::SHIFT, m),
        Some(b"\x1b[Z".to_vec())
    );
    assert_eq!(
        key_to_bytes(&named(NamedKey::Delete), None, NONE, m),
        Some(b"\x1b[3~".to_vec())
    );
    assert_eq!(
        key_to_bytes(&named(NamedKey::F1), None, NONE, m),
        Some(b"\x1bOP".to_vec())
    );
    assert_eq!(
        key_to_bytes(&named(NamedKey::F5), None, ModifiersState::SHIFT, m),
        Some(b"\x1b[15;2~".to_vec())
    );
}

#[test]
fn unknown_named_key_is_ignored() {
    let b = key_to_bytes(&named(NamedKey::Shift), None, NONE, TermMode::empty());
    assert_eq!(b, None);
}

#[test]
fn ctrl_shift_letters_produce_control_codes() {
    let cs = ModifiersState::CONTROL | ModifiersState::SHIFT;
    let b = key_to_bytes(&ch("X"), None, cs, TermMode::empty());
    assert_eq!(b, Some(vec![0x18]));
}

/// The input of the physical key `code`, as a release or a press.
fn on_key(code: KeyCode, kind_: KeyEventKind) -> KeyInput {
    let mut input = kind(named_input(NamedKey::Escape, NONE), kind_);
    input.physical = PhysicalKey::Code(code);
    input
}

#[test]
fn a_sent_press_owes_one_release() {
    let mut sent = SentKeys::default();
    sent.press(PhysicalKey::Code(KeyCode::Escape), D | E);
    assert!(sent.owes(PhysicalKey::Code(KeyCode::Escape)));
    let release = on_key(KeyCode::Escape, KeyEventKind::Release);
    assert_eq!(
        sent.release(&release, D | E, 0),
        Some(b"\x1b[27;1:3u".to_vec())
    );
    // Released once: a second release is not sent.
    assert_eq!(sent.release(&release, D | E, 0), None);
    assert!(sent.is_empty());
}

#[test]
fn a_key_never_sent_owes_no_release() {
    let mut sent = SentKeys::default();
    sent.press(PhysicalKey::Code(KeyCode::KeyA), D | E);
    let other = on_key(KeyCode::Escape, KeyEventKind::Release);
    assert_eq!(sent.release(&other, D | E, 0), None);
    assert!(sent.owes(PhysicalKey::Code(KeyCode::KeyA)));
}

#[test]
fn a_release_without_event_types_sends_nothing() {
    let release = on_key(KeyCode::Escape, KeyEventKind::Release);
    for mode in [TermMode::empty(), D, D | K] {
        let mut sent = SentKeys::default();
        sent.press(PhysicalKey::Code(KeyCode::Escape), mode);
        assert!(sent.is_empty(), "{mode:?}");
        assert_eq!(sent.release(&release, mode, 0), None, "{mode:?}");
        assert_eq!(sent.release(&release, mode, 2), None, "{mode:?}");
    }
}

#[test]
fn leaving_the_event_mode_forgets_the_sent_keys() {
    let escape = PhysicalKey::Code(KeyCode::Escape);
    let release = on_key(KeyCode::Escape, KeyEventKind::Release);
    // A release that comes once the program left the mode empties the set.
    let mut sent = SentKeys::default();
    sent.press(escape, D | E);
    assert_eq!(sent.release(&release, D, 0), None);
    assert!(sent.is_empty());
    // So does a press: the program back in the mode gets no stale release.
    let mut sent = SentKeys::default();
    sent.press(escape, D | E);
    sent.press(PhysicalKey::Code(KeyCode::KeyA), D);
    assert!(sent.is_empty());
    assert_eq!(sent.release(&release, D | E, 0), None);
}

#[test]
fn clearing_forgets_every_sent_key() {
    let mut sent = SentKeys::default();
    sent.press(PhysicalKey::Code(KeyCode::Escape), D | E);
    sent.press(PhysicalKey::Code(KeyCode::KeyA), D | E);
    sent.clear();
    assert!(sent.is_empty());
    let release = on_key(KeyCode::Escape, KeyEventKind::Release);
    assert_eq!(sent.release(&release, D | E, 0), None);
}

#[test]
fn an_unidentified_key_is_not_kept() {
    let mut sent = SentKeys::default();
    sent.press(
        PhysicalKey::Unidentified(NativeKeyCode::Unidentified),
        D | E,
    );
    assert!(sent.is_empty());
}
