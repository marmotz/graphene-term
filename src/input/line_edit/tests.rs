use super::*;
use crate::input::platform::Platform;
use winit::keyboard::KeyCode;

const NONE: ModifiersState = ModifiersState::empty();
const CTRL: ModifiersState = ModifiersState::CONTROL;
const SHIFT: ModifiersState = ModifiersState::SHIFT;

fn typed(field: &mut LineEdit, text: &str) -> bool {
    field.key(
        &Key::Character(text.into()),
        Some(text),
        NONE,
        Platform::Linux,
    )
}

fn held(field: &mut LineEdit, key: NamedKey, mods: ModifiersState) -> bool {
    field.key(&Key::Named(key), None, mods, Platform::Linux)
}

fn named(field: &mut LineEdit, key: NamedKey) -> bool {
    held(field, key, NONE)
}

fn field(text: &str) -> LineEdit {
    let mut field = LineEdit::default();
    field.insert(text);
    field
}

#[test]
fn a_new_field_keeps_its_text_unselected_with_the_caret_after_it() {
    let field = LineEdit::new("ab");
    assert_eq!((field.text(), field.caret()), ("ab", 2));
    assert_eq!(field.selection(), None);
}

#[test]
fn typing_goes_in_at_the_caret() {
    let mut field = field("ac");
    assert_eq!(field.caret(), 2);
    assert!(!named(&mut field, NamedKey::ArrowLeft));
    assert!(typed(&mut field, "b"));
    assert_eq!((field.text(), field.caret()), ("abc", 2));
    named(&mut field, NamedKey::Home);
    assert!(typed(&mut field, "é"));
    assert_eq!(field.text(), "éabc");
    named(&mut field, NamedKey::End);
    assert!(typed(&mut field, "!"));
    assert_eq!(field.text(), "éabc!");
}

#[test]
fn arrows_move_by_one_character_and_stop_at_the_ends() {
    let mut field = field("éa");
    named(&mut field, NamedKey::ArrowLeft);
    assert_eq!(field.caret(), "é".len());
    named(&mut field, NamedKey::ArrowLeft);
    named(&mut field, NamedKey::ArrowLeft);
    assert_eq!(field.caret(), 0);
    named(&mut field, NamedKey::ArrowRight);
    assert_eq!(field.caret(), "é".len());
    named(&mut field, NamedKey::ArrowRight);
    named(&mut field, NamedKey::ArrowRight);
    assert_eq!(field.caret(), field.text().len());
}

#[test]
fn page_keys_go_to_both_ends_like_home_and_end() {
    let mut field = field("abc");
    named(&mut field, NamedKey::PageUp);
    assert_eq!(field.caret(), 0);
    named(&mut field, NamedKey::PageDown);
    assert_eq!(field.caret(), 3);
    held(&mut field, NamedKey::PageUp, SHIFT);
    assert_eq!(field.selected_text(), Some("abc"));
}

#[test]
fn shift_extends_the_selection_and_a_plain_arrow_collapses_it() {
    let mut field = field("hello");
    held(&mut field, NamedKey::ArrowLeft, SHIFT);
    held(&mut field, NamedKey::ArrowLeft, SHIFT);
    assert_eq!(field.selection(), Some(3..5));
    assert_eq!(field.selected_text(), Some("lo"));
    named(&mut field, NamedKey::ArrowLeft);
    assert_eq!((field.selection(), field.caret()), (None, 3));
    held(&mut field, NamedKey::Home, SHIFT);
    assert_eq!(field.selection(), Some(0..3));
    named(&mut field, NamedKey::ArrowRight);
    assert_eq!((field.selection(), field.caret()), (None, 3));
    held(&mut field, NamedKey::ArrowRight, SHIFT);
    held(&mut field, NamedKey::ArrowLeft, SHIFT);
    assert_eq!(field.selection(), None, "shrunk back to nothing");
    assert!(typed(&mut field, "-"));
    assert_eq!(field.text(), "hel-lo");
}

#[test]
fn ctrl_arrows_move_by_word_and_shift_selects_it() {
    let mut field = field("git log  --oneline");
    held(&mut field, NamedKey::ArrowLeft, CTRL);
    assert_eq!(field.caret(), 9);
    held(&mut field, NamedKey::ArrowLeft, CTRL);
    assert_eq!(field.caret(), 4);
    held(&mut field, NamedKey::ArrowRight, CTRL);
    assert_eq!(field.caret(), 7);
    held(&mut field, NamedKey::ArrowRight, CTRL | SHIFT);
    assert_eq!(field.selected_text(), Some("  --oneline"));
    held(&mut field, NamedKey::ArrowRight, CTRL);
    assert_eq!((field.selection(), field.caret()), (None, 18));
}

#[test]
fn backspace_and_delete_erase_around_the_caret() {
    let mut field = field("abé");
    assert!(named(&mut field, NamedKey::Backspace));
    assert_eq!(field.text(), "ab");
    named(&mut field, NamedKey::Home);
    assert!(!named(&mut field, NamedKey::Backspace), "nothing before");
    assert!(named(&mut field, NamedKey::Delete));
    assert_eq!(field.text(), "b");
    named(&mut field, NamedKey::End);
    assert!(!named(&mut field, NamedKey::Delete), "nothing after");
}

#[test]
fn ctrl_backspace_and_ctrl_delete_erase_words() {
    let mut field = field("git log  --oneline  ");
    assert!(held(&mut field, NamedKey::Backspace, CTRL));
    assert_eq!(field.text(), "git log  ");
    named(&mut field, NamedKey::Home);
    assert!(held(&mut field, NamedKey::Delete, CTRL));
    assert_eq!(field.text(), " log  ");
    assert!(held(&mut field, NamedKey::Delete, CTRL));
    assert_eq!(field.text(), "  ");
    assert!(held(&mut field, NamedKey::Delete, CTRL));
    assert!(!held(&mut field, NamedKey::Delete, CTRL));
}

#[test]
fn a_selection_is_replaced_by_the_next_edit() {
    let mut field = LineEdit::with_selected("~/dev");
    assert_eq!(field.selected_text(), Some("~/dev"));
    assert!(typed(&mut field, "x"));
    assert_eq!((field.text(), field.selection()), ("x", None));

    for key in [NamedKey::Backspace, NamedKey::Delete] {
        let mut field = LineEdit::with_selected("~/dev");
        assert!(held(&mut field, key, CTRL));
        assert_eq!(field.text(), "");
    }
    assert_eq!(LineEdit::with_selected("").selection(), None);
}

#[test]
fn ctrl_a_selects_all_and_other_ctrl_keys_type_nothing() {
    let mut field = field("ab");
    assert!(!field.key(
        &Key::Character("a".into()),
        Some("\x01"),
        CTRL,
        Platform::Linux
    ));
    assert_eq!(field.selected_text(), Some("ab"));
    assert!(!field.key(
        &Key::Character("p".into()),
        Some("p"),
        CTRL,
        Platform::Linux
    ));
    assert!(!field.key(
        &Key::Character("p".into()),
        Some("p"),
        ModifiersState::SUPER,
        Platform::Linux
    ));
    assert!(!field.key(
        &Key::Character("c".into()),
        Some("\x03"),
        NONE,
        Platform::Linux
    ));
    assert!(!held(&mut field, NamedKey::Shift, NONE));
    assert_eq!(field.text(), "ab");
    let altgr = CTRL | ModifiersState::ALT;
    assert!(field.key(
        &Key::Character("@".into()),
        Some("@"),
        altgr,
        Platform::Linux
    ));
    assert_eq!(field.text(), "@");
}

#[test]
fn inserted_text_stays_on_one_line() {
    let mut field = LineEdit::default();
    assert!(field.insert("cargo\ntest\r\n"));
    assert_eq!(field.text(), "cargo test");
    assert!(!field.insert("\n"));
    assert!(!field.insert(""));
    assert!(field.insert("\t日本"));
    assert_eq!(field.text(), "cargo test日本");

    let mut field = LineEdit::with_selected("keep");
    assert!(!field.insert("\n"), "nothing to insert keeps the selection");
    assert_eq!(field.selected_text(), Some("keep"));
}

#[test]
fn copy_cut_paste_and_select_all_are_applied() {
    let mut field = field("abcd");
    assert_eq!(field.apply(FieldKey::Copy, None), Applied::default());
    assert_eq!(field.apply(FieldKey::Cut, None), Applied::default());
    held(&mut field, NamedKey::ArrowLeft, SHIFT);
    let copied = field.apply(FieldKey::Copy, None);
    assert_eq!(copied.copied.as_deref(), Some("d"));
    assert!(!copied.changed);
    let cut = field.apply(FieldKey::Cut, None);
    assert_eq!((cut.copied.as_deref(), cut.changed), (Some("d"), true));
    assert_eq!(field.text(), "abc");
    assert!(field.apply(FieldKey::Paste, Some("x\ny")).changed);
    assert_eq!(field.text(), "abcx y");
    assert!(!field.apply(FieldKey::Paste, None).changed);
    field.apply(FieldKey::SelectAll, None);
    assert_eq!(field.selected_text(), Some("abcx y"));
    assert_eq!(field.apply(FieldKey::Edit, None), Applied::default());
}

#[test]
fn keys_are_classified_by_action_then_by_ctrl_letter() {
    let unknown = PhysicalKey::Code(KeyCode::F24);
    let of = |text: &str, mods, action| {
        let key = Key::Character(text.into());
        classify(&key, unknown, mods, action, Platform::Linux)
    };
    assert_eq!(of("c", CTRL, None), FieldKey::Copy);
    assert_eq!(of("x", CTRL, None), FieldKey::Cut);
    assert_eq!(of("v", CTRL, None), FieldKey::Paste);
    assert_eq!(of("a", CTRL, None), FieldKey::SelectAll);
    assert_eq!(of("c", NONE, None), FieldKey::Edit);
    assert_eq!(of("V", CTRL | SHIFT, None), FieldKey::Edit);
    assert_eq!(of("V", CTRL | SHIFT, Some(Action::Paste)), FieldKey::Paste);
    assert_eq!(of("y", CTRL, Some(Action::Copy)), FieldKey::Copy);
    assert_eq!(of("c", CTRL, Some(Action::NewTab)), FieldKey::Edit);
    // A non-Latin layout matches the physical key, like the shortcuts.
    assert_eq!(
        classify(
            &Key::Character("м".into()),
            PhysicalKey::Code(KeyCode::KeyV),
            CTRL,
            None,
            Platform::Linux
        ),
        FieldKey::Paste
    );
    assert_eq!(
        classify(
            &Key::Named(NamedKey::Shift),
            unknown,
            CTRL,
            None,
            Platform::Linux
        ),
        FieldKey::Edit
    );
}

#[test]
fn a_click_places_the_caret_on_a_boundary_and_drops_the_selection() {
    let mut field = LineEdit::with_selected("héllo");
    field.click(2);
    assert_eq!(field.caret(), 1, "inside `é`");
    assert_eq!(field.selection(), None);
    field.click(99);
    assert_eq!(field.caret(), "héllo".len());
}

#[test]
fn a_position_gives_the_closest_boundary() {
    let measure = |text: &str| 10.0 * text.chars().count() as f32;
    let at = |x| offset_at("aé€", x, measure);
    assert_eq!(at(-5.0), 0);
    assert_eq!(at(4.0), 0);
    assert_eq!(at(6.0), 1);
    assert_eq!(at(16.0), 3, "after the two bytes of `é`");
    assert_eq!(at(99.0), 6);
    assert_eq!(offset_at("", 5.0, measure), 0);
}

#[test]
fn a_view_scrolls_until_the_caret_fits() {
    let measure = |t: &str| t.chars().count() as f32 * 10.0;
    let short = view("abc", 1, Some(0..3), 100.0, measure);
    assert_eq!((short.start, short.caret), (0, 10.0));
    assert_eq!(short.selection, Some((0.0, 30.0)));

    let long = view("éééééé", 12, Some(0..4), 30.0, measure);
    assert_eq!((long.start, long.caret), (6, 30.0));
    assert_eq!(long.selection, None, "the selection scrolled out");

    let back = view("abcdef", 0, Some(0..6), 30.0, measure);
    assert_eq!((back.start, back.caret), (0, 0.0));
    assert_eq!(back.selection, Some((0.0, 30.0)), "cut at the width");
}

fn mac_held(field: &mut LineEdit, key: NamedKey, mods: ModifiersState) -> bool {
    field.key(&Key::Named(key), None, mods, Platform::Mac)
}

const OPTION: ModifiersState = ModifiersState::ALT;
const CMD: ModifiersState = ModifiersState::SUPER;

#[test]
fn on_mac_option_works_by_word() {
    let mut field = field("git log  --oneline");
    mac_held(&mut field, NamedKey::ArrowLeft, OPTION);
    assert_eq!(field.caret(), 9);
    mac_held(&mut field, NamedKey::ArrowLeft, OPTION | SHIFT);
    assert_eq!(field.selected_text(), Some("log  "));
    mac_held(&mut field, NamedKey::ArrowRight, OPTION);
    assert_eq!((field.selection(), field.caret()), (None, 7));
    assert!(mac_held(&mut field, NamedKey::Backspace, OPTION));
    assert_eq!(field.text(), "git   --oneline");
    assert!(mac_held(&mut field, NamedKey::Delete, OPTION));
    assert_eq!(field.text(), "git ");
}

#[test]
fn on_mac_cmd_arrows_go_to_both_ends() {
    let mut field = field("git log");
    for (to_start, to_end) in [
        (NamedKey::ArrowLeft, NamedKey::ArrowRight),
        (NamedKey::ArrowUp, NamedKey::ArrowDown),
    ] {
        mac_held(&mut field, to_start, CMD);
        assert_eq!(field.caret(), 0, "{to_start:?}");
        mac_held(&mut field, to_end, CMD);
        assert_eq!(field.caret(), 7, "{to_end:?}");
        mac_held(&mut field, to_start, CMD | SHIFT);
        assert_eq!(field.selected_text(), Some("git log"));
        mac_held(&mut field, to_end, CMD);
        assert_eq!((field.selection(), field.caret()), (None, 7));
    }
}

#[test]
fn on_mac_cmd_a_selects_all_and_ctrl_does_nothing_special() {
    let mut field = field("git log");
    let a = Key::Character("a".into());
    assert!(!field.key(&a, Some("\x01"), CTRL, Platform::Mac));
    assert_eq!(field.selection(), None);
    mac_held(&mut field, NamedKey::ArrowLeft, CTRL);
    assert_eq!(field.caret(), 6, "one character, not a word");
    assert!(mac_held(&mut field, NamedKey::Backspace, CTRL));
    assert_eq!(field.text(), "git lg");
    assert!(!field.key(&a, Some("a"), CMD, Platform::Mac));
    assert_eq!(field.selected_text(), Some("git lg"));
    // `Option` composes characters, which are typed.
    let composed = Key::Character("\u{e5}".into());
    assert!(field.key(&composed, Some("\u{e5}"), OPTION, Platform::Mac));
    assert_eq!(field.text(), "\u{e5}");
}

#[test]
fn on_mac_keys_are_classified_by_cmd_letter() {
    let unknown = PhysicalKey::Code(KeyCode::F24);
    let of = |text: &str, mods, action| {
        let key = Key::Character(text.into());
        classify(&key, unknown, mods, action, Platform::Mac)
    };
    assert_eq!(of("c", CMD, None), FieldKey::Copy);
    assert_eq!(of("x", CMD, None), FieldKey::Cut);
    assert_eq!(of("v", CMD, None), FieldKey::Paste);
    assert_eq!(of("a", CMD, None), FieldKey::SelectAll);
    for letter in ["c", "x", "v", "a"] {
        assert_eq!(of(letter, CTRL, None), FieldKey::Edit, "{letter}");
    }
    assert_eq!(of("a", CMD, Some(Action::NewTab)), FieldKey::Edit);
}

#[test]
fn a_click_gives_an_offset_from_the_shown_start() {
    let measure = |text: &str| 10.0 * text.chars().count() as f32;
    let field = LineEdit::new("hello");
    assert_eq!(field.offset_at(21.0, 100.0, measure), 2);
    // Only "llo" fits before the caret.
    assert_eq!(field.offset_at(11.0, 30.0, measure), 3);
}

#[test]
fn only_a_field_of_several_lines_keeps_the_line_breaks() {
    let mut area = LineEdit::multiline();
    area.insert("a\r\nb\rc\t");
    assert_eq!(area.text(), "a\nb\nc");
    let mut line = field("");
    line.insert("a\nb");
    assert_eq!(line.text(), "a b");
}

#[test]
fn the_arrows_home_and_end_follow_the_lines() {
    let mut area = LineEdit::multiline();
    area.insert("abcd\né\nxyz");
    named(&mut area, NamedKey::ArrowUp);
    assert_eq!(area.caret(), "abcd\né".len());
    named(&mut area, NamedKey::ArrowUp);
    assert_eq!(area.caret(), 1);
    named(&mut area, NamedKey::ArrowUp);
    assert_eq!(area.caret(), 0);
    named(&mut area, NamedKey::End);
    assert_eq!(area.caret(), 4);
    named(&mut area, NamedKey::ArrowDown);
    named(&mut area, NamedKey::ArrowDown);
    assert_eq!(area.caret(), "abcd\né\nx".len());
    named(&mut area, NamedKey::Home);
    assert_eq!(area.caret(), "abcd\né\n".len());
    held(&mut area, NamedKey::Home, ModifiersState::CONTROL);
    assert_eq!(area.caret(), 0);
    held(&mut area, NamedKey::ArrowDown, ModifiersState::SHIFT);
    assert_eq!(area.selected_text(), Some("abcd\n"));
}
