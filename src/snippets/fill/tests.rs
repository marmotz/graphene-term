use super::*;
use crate::snippets::Origin;

fn snippet(command: &str, params: &[(&str, &str)]) -> Snippet {
    Snippet {
        name: "s".into(),
        command: command.into(),
        description: " two\n lines ".into(),
        tags: Vec::new(),
        author: None,
        url: None,
        mail: None,
        updated: None,
        params: params
            .iter()
            .map(|(name, default)| Param {
                name: (*name).into(),
                default: (*default).into(),
                description: String::new(),
            })
            .collect(),
        origin: Origin::Global,
    }
}

const NONE: ModifiersState = ModifiersState::empty();
const CTRL: ModifiersState = ModifiersState::CONTROL;
const SHIFT: ModifiersState = ModifiersState::SHIFT;

fn named(fill: &mut SnippetFill, key: NamedKey) -> Option<FillOutcome> {
    fill.key(&Key::Named(key), None, NONE, Platform::Linux)
}

fn type_text(fill: &mut SnippetFill, text: &str) {
    for c in text.chars() {
        let typed = c.to_string();
        fill.key(
            &Key::Character(typed.as_str().into()),
            Some(&typed),
            NONE,
            Platform::Linux,
        );
    }
}

fn value(fill: &SnippetFill) -> (&str, usize, bool) {
    let v = fill.active_value().expect("an active value");
    (v.text(), v.caret(), v.selection().is_some())
}

#[test]
fn opens_on_the_first_value_with_its_default_selected() {
    let fill = SnippetFill::new(&snippet("a {{x}} {{y}}", &[("x", "dev"), ("y", "")]));
    assert_eq!(fill.active(), 0);
    assert_eq!(value(&fill), ("dev", 3, true));
    assert_eq!(fill.description(), "two lines");
    assert_eq!(fill.name(), "s");
}

#[test]
fn typing_replaces_a_selected_default() {
    let mut fill = SnippetFill::new(&snippet("{{x}}", &[("x", "dev")]));
    type_text(&mut fill, "ab");
    assert_eq!(value(&fill), ("ab", 2, false));
    assert_eq!(fill.filled(), "ab");
}

#[test]
fn backspace_and_delete_replace_a_selected_value() {
    for key in [NamedKey::Backspace, NamedKey::Delete] {
        let mut fill = SnippetFill::new(&snippet("{{x}}", &[("x", "dev")]));
        named(&mut fill, key);
        assert_eq!(value(&fill), ("", 0, false));
    }
}

#[test]
fn left_and_home_go_to_the_start_of_a_selected_value() {
    for key in [NamedKey::ArrowLeft, NamedKey::Home] {
        let mut fill = SnippetFill::new(&snippet("{{x}}", &[("x", "dev")]));
        named(&mut fill, key);
        assert_eq!(value(&fill), ("dev", 0, false));
        type_text(&mut fill, ">");
        assert_eq!(fill.filled(), ">dev");
    }
}

#[test]
fn right_and_end_go_to_the_end_of_a_selected_value() {
    for key in [NamedKey::ArrowRight, NamedKey::End] {
        let mut fill = SnippetFill::new(&snippet("{{x}}", &[("x", "dev")]));
        named(&mut fill, key);
        assert_eq!(value(&fill), ("dev", 3, false));
        type_text(&mut fill, "!");
        assert_eq!(fill.filled(), "dev!");
    }
}

#[test]
fn the_caret_moves_and_edits_by_character() {
    let mut fill = SnippetFill::new(&snippet("{{x}}", &[("x", "")]));
    type_text(&mut fill, "aéb");
    named(&mut fill, NamedKey::ArrowLeft);
    assert_eq!(value(&fill), ("aéb", 3, false));
    named(&mut fill, NamedKey::ArrowLeft);
    assert_eq!(value(&fill), ("aéb", 1, false));
    named(&mut fill, NamedKey::Delete);
    assert_eq!(value(&fill), ("ab", 1, false));
    type_text(&mut fill, "日");
    assert_eq!(value(&fill), ("a日b", 4, false));
    named(&mut fill, NamedKey::Backspace);
    assert_eq!(value(&fill), ("ab", 1, false));
    named(&mut fill, NamedKey::Home);
    named(&mut fill, NamedKey::Backspace);
    assert_eq!(value(&fill), ("ab", 0, false), "nothing before the caret");
    named(&mut fill, NamedKey::End);
    named(&mut fill, NamedKey::Delete);
    assert_eq!(value(&fill), ("ab", 2, false), "nothing after the caret");
    named(&mut fill, NamedKey::ArrowRight);
    assert_eq!(value(&fill).1, 2);
}

#[test]
fn part_of_a_value_is_selected_replaced_and_erased_by_word() {
    for (platform, word) in [
        (Platform::Linux, CTRL),
        (Platform::Mac, ModifiersState::ALT),
    ] {
        let mut fill = SnippetFill::new(&snippet("{{x}}", &[("x", "one two")]));
        let press = |fill: &mut SnippetFill, key, mods| {
            fill.key(&Key::Named(key), None, mods, platform);
        };
        press(&mut fill, NamedKey::End, NONE);
        press(&mut fill, NamedKey::ArrowLeft, word | SHIFT);
        assert_eq!(
            fill.active_value().and_then(LineEdit::selected_text),
            Some("two")
        );
        type_text(&mut fill, "six");
        assert_eq!(fill.filled(), "one six");
        press(&mut fill, NamedKey::Backspace, word);
        assert_eq!(fill.filled(), "one ");
        press(&mut fill, NamedKey::PageUp, NONE);
        press(&mut fill, NamedKey::Delete, word);
        assert_eq!(fill.filled(), " ");
        press(&mut fill, NamedKey::PageDown, NONE);
        assert_eq!(value(&fill), (" ", 1, false));
    }
}

#[test]
fn edit_reaches_the_active_value_only() {
    let mut fill = SnippetFill::new(&snippet("{{x}} {{y}}", &[("x", "1"), ("y", "2")]));
    assert!(fill.edit(|value| value.insert("a")));
    assert_eq!(fill.filled(), "a 2");
    let mut empty = SnippetFill::new(&snippet("ls", &[]));
    assert!(!empty.edit(|value| value.insert("a")));
}

#[test]
fn control_characters_and_other_keys_type_nothing() {
    let mut fill = SnippetFill::new(&snippet("{{x}}", &[("x", "")]));
    fill.key(
        &Key::Character("p".into()),
        Some("\x10"),
        NONE,
        Platform::Linux,
    );
    named(&mut fill, NamedKey::Shift);
    named(&mut fill, NamedKey::ArrowUp);
    named(&mut fill, NamedKey::ArrowDown);
    assert_eq!(value(&fill), ("", 0, false));
}

#[test]
fn input_method_text_goes_at_the_caret() {
    let mut fill = SnippetFill::new(&snippet("{{x}}", &[("x", "ab")]));
    named(&mut fill, NamedKey::Home);
    fill.insert("日\n");
    assert_eq!(fill.filled(), "日ab");
}

#[test]
fn tab_moves_between_values_and_stops_at_the_ends() {
    let mut fill = SnippetFill::new(&snippet("{{x}} {{y}}", &[("x", "1"), ("y", "2")]));
    assert_eq!(
        fill.key(&Key::Named(NamedKey::Tab), None, SHIFT, Platform::Linux),
        None
    );
    assert_eq!(fill.active(), 0, "no wrap before the first");
    named(&mut fill, NamedKey::Tab);
    assert_eq!(fill.active(), 1);
    named(&mut fill, NamedKey::Tab);
    assert_eq!(fill.active(), 1, "no wrap after the last");
    fill.key(&Key::Named(NamedKey::Tab), None, SHIFT, Platform::Linux);
    assert_eq!(fill.active(), 0);
}

#[test]
fn arriving_on_a_value_selects_all_of_it_even_when_edited() {
    let mut fill = SnippetFill::new(&snippet("{{x}} {{y}}", &[("x", ""), ("y", "")]));
    type_text(&mut fill, "abc");
    named(&mut fill, NamedKey::Tab);
    fill.key(&Key::Named(NamedKey::Tab), None, SHIFT, Platform::Linux);
    assert_eq!(value(&fill), ("abc", 3, true));
    type_text(&mut fill, "z");
    assert_eq!(fill.filled(), "z ");
}

#[test]
fn enter_goes_to_the_first_empty_required_value() {
    let mut fill = SnippetFill::new(&snippet(
        "{{a}} {{b}} {{c}} {{d}}",
        &[("a", "1"), ("b", ""), ("c", ""), ("d", "")],
    ));
    assert_eq!(named(&mut fill, NamedKey::Enter), None);
    assert_eq!(fill.active(), 1);
    type_text(&mut fill, "x");
    assert_eq!(named(&mut fill, NamedKey::Enter), None);
    assert_eq!(fill.active(), 2);
}

#[test]
fn enter_inserts_once_every_required_value_is_filled() {
    let mut fill = SnippetFill::new(&snippet("git {{a}} {{b}}", &[("a", ""), ("b", "m")]));
    type_text(&mut fill, "co");
    assert_eq!(
        named(&mut fill, NamedKey::Enter),
        Some(FillOutcome::Insert("git co m".into()))
    );
}

#[test]
fn a_value_with_a_default_may_be_emptied() {
    let mut fill = SnippetFill::new(&snippet("a{{x}}b", &[("x", "d")]));
    named(&mut fill, NamedKey::Backspace);
    assert_eq!(
        named(&mut fill, NamedKey::Enter),
        Some(FillOutcome::Insert("ab".into()))
    );
}

#[test]
fn a_command_without_parameter_inserts_as_written() {
    let mut fill = SnippetFill::new(&snippet("ls", &[]));
    assert!(fill.active_value().is_none());
    named(&mut fill, NamedKey::Tab);
    type_text(&mut fill, "x");
    assert_eq!(
        named(&mut fill, NamedKey::Enter),
        Some(FillOutcome::Insert("ls".into()))
    );
}

#[test]
fn escape_cancels() {
    let mut fill = SnippetFill::new(&snippet("{{x}}", &[]));
    assert_eq!(
        named(&mut fill, NamedKey::Escape),
        Some(FillOutcome::Cancel)
    );
}

#[test]
fn a_repeated_name_is_one_value() {
    let mut fill = SnippetFill::new(&snippet("{{x}}-{{ x }}-{{y}}", &[("x", "")]));
    assert_eq!(fill.params().len(), 2);
    type_text(&mut fill, "a");
    assert_eq!(fill.filled(), "a-a-");
    let values: Vec<_> = fill
        .pieces()
        .into_iter()
        .filter_map(|piece| match piece {
            Piece::Value { param, text, .. } => Some((param, text)),
            Piece::Text(_) => None,
        })
        .collect();
    assert_eq!(
        values,
        [
            (0, "a".to_owned()),
            (0, "a".to_owned()),
            (1, "{{y}}".to_owned())
        ]
    );
}

#[test]
fn an_empty_required_value_shows_its_name_but_fills_nothing() {
    let mut fill = SnippetFill::new(&snippet("a {{x}} {{y}}", &[("y", "d")]));
    assert_eq!(
        fill.pieces(),
        [
            Piece::Text("a ".into()),
            Piece::Value {
                param: 0,
                text: "{{x}}".into(),
                placeholder: true
            },
            Piece::Text(" ".into()),
            Piece::Value {
                param: 1,
                text: "d".into(),
                placeholder: false
            },
        ]
    );
    assert_eq!(fill.filled(), "a  d");
    type_text(&mut fill, "v");
    assert!(matches!(
        &fill.pieces()[1],
        Piece::Value { text, placeholder: false, .. } if text == "v"
    ));
}

#[test]
fn a_click_makes_a_value_active_with_the_caret_where_clicked() {
    let mut fill = SnippetFill::new(&snippet("{{a}} {{b}}", &[("a", "one"), ("b", "two")]));
    assert!(fill.click(1, Some(1)));
    assert_eq!(fill.active(), 1);
    let value = fill.active_value().unwrap();
    assert_eq!((value.caret(), value.selection()), (1, None));
    assert!(fill.click(1, None));
    assert_eq!(fill.active_value().unwrap().caret(), 1);
    assert!(!fill.click(2, Some(0)));
}

#[test]
fn focus_selects_and_rejects_unknown_values() {
    let mut fill = SnippetFill::new(&snippet("{{x}} {{y}}", &[("x", "1"), ("y", "2")]));
    assert!(fill.focus(1));
    assert_eq!(fill.active_param().map(|p| p.name.as_str()), Some("y"));
    assert_eq!(value(&fill), ("2", 1, true));
    assert!(!fill.focus(2));
    assert_eq!(fill.active(), 1);
}
