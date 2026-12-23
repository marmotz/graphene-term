//! Filling a snippet in place (pure): the command with its values edited where they
//! stand, the keys that edit and move between them, and the pieces the popup draws.
//!
//! One value per parameter, however many times its name appears in the command. A
//! parameter is required as soon as it has no default: while empty it shows its name as
//! `{{name}}`, which is never part of the filled command.

use std::collections::BTreeMap;

use winit::keyboard::{Key, ModifiersState, NamedKey};

use super::template::{self, Segment};
use super::{Param, Snippet};
use crate::input::line_edit::LineEdit;

/// What a key asks of the open popup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FillOutcome {
    /// Close the popup and paste this text, the command with its values filled.
    Insert(String),
    /// Close the popup and paste nothing.
    Cancel,
}

/// A piece of the command as the popup draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    /// Text of the command, as written.
    Text(String),
    /// One occurrence of a parameter.
    Value {
        /// Index of the parameter.
        param: usize,
        /// Its value, or `{{name}}` when `placeholder`.
        text: String,
        /// The value of a required parameter is empty: `text` is its name, not a value.
        placeholder: bool,
    },
}

/// A snippet being filled: its command, its parameters and their values.
#[derive(Debug, Clone, PartialEq)]
pub struct SnippetFill {
    name: String,
    description: String,
    command: String,
    params: Vec<Param>,
    values: Vec<LineEdit>,
    active: usize,
}

impl SnippetFill {
    /// The popup for the parameters of `snippet`: each value starts with the default of
    /// its parameter, the first one active and selected, so that typing replaces it.
    pub fn new(snippet: &Snippet) -> Self {
        let params = snippet.fields();
        let values = params
            .iter()
            .map(|param| LineEdit::new(&param.default))
            .collect();
        let mut fill = Self {
            name: snippet.name.clone(),
            description: snippet.description.clone(),
            command: snippet.command.clone(),
            params,
            values,
            active: 0,
        };
        if let Some(value) = fill.values.first_mut() {
            value.select_all();
        }
        fill
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// The description of the snippet, on one line.
    pub fn description(&self) -> String {
        self.description
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn params(&self) -> &[Param] {
        &self.params
    }

    /// The index of the parameter that takes the typed text.
    pub fn active(&self) -> usize {
        self.active
    }

    /// The value being edited, `None` for a command without parameter.
    pub fn active_value(&self) -> Option<&LineEdit> {
        self.values.get(self.active)
    }

    /// The parameter being edited.
    pub fn active_param(&self) -> Option<&Param> {
        self.params.get(self.active)
    }

    /// Makes the value `index` the active one, all selected, as when arriving with `Tab`.
    /// Returns whether `index` exists.
    pub fn focus(&mut self, index: usize) -> bool {
        let Some(value) = self.values.get_mut(index) else {
            return false;
        };
        value.select_all();
        self.active = index;
        true
    }

    /// A click on the value `index`: it becomes the active one, the caret at the byte
    /// `offset`, or where it was without one. Returns whether `index` exists.
    pub fn click(&mut self, index: usize, offset: Option<usize>) -> bool {
        let Some(value) = self.values.get_mut(index) else {
            return false;
        };
        if let Some(offset) = offset {
            value.click(offset);
        }
        self.active = index;
        true
    }

    /// Whether the parameter `index` has no default, so that it must be filled.
    fn required(&self, index: usize) -> bool {
        self.params
            .get(index)
            .is_some_and(|param| param.default.is_empty())
    }

    /// Whether a required parameter is still empty.
    fn is_missing(&self, index: usize) -> bool {
        self.required(index) && self.values.get(index).is_some_and(|v| v.text().is_empty())
    }

    /// The command with each parameter replaced by its value; an empty required one
    /// leaves nothing, not its placeholder.
    pub fn filled(&self) -> String {
        let values: BTreeMap<String, String> = self
            .params
            .iter()
            .zip(&self.values)
            .map(|(param, value)| (param.name.clone(), value.text().to_owned()))
            .collect();
        template::fill(&self.command, &values)
    }

    /// The command cut into the pieces to draw, one per occurrence of a parameter.
    pub fn pieces(&self) -> Vec<Piece> {
        template::segments(&self.command)
            .into_iter()
            .filter_map(|segment| match segment {
                Segment::Text(text) => Some(Piece::Text(text.to_owned())),
                Segment::Param(name) => {
                    let param = self.params.iter().position(|p| p.name == name)?;
                    let placeholder = self.is_missing(param);
                    let text = if placeholder {
                        format!("{{{{{name}}}}}")
                    } else {
                        self.values[param].text().to_owned()
                    };
                    Some(Piece::Value {
                        param,
                        text,
                        placeholder,
                    })
                }
            })
            .collect()
    }

    /// Handles a key: `Tab` and `Shift+Tab` go to the next and previous value, stopping at
    /// the ends, `Enter` inserts unless a required value is empty (the first empty one
    /// becomes active), `Escape` cancels, the other keys edit the active value as a
    /// [`LineEdit`] does, `mods` being the modifiers held. `Up`, `Down` and the keys
    /// that type nothing are ignored. `None` while the popup stays open.
    pub fn key(
        &mut self,
        key: &Key,
        text: Option<&str>,
        mods: ModifiersState,
    ) -> Option<FillOutcome> {
        match key {
            Key::Named(NamedKey::Escape) => Some(FillOutcome::Cancel),
            Key::Named(NamedKey::Enter) => {
                if let Some(missing) = (0..self.values.len()).find(|&i| self.is_missing(i)) {
                    self.focus(missing);
                    return None;
                }
                Some(FillOutcome::Insert(self.filled()))
            }
            Key::Named(NamedKey::Tab) => {
                let target = if mods.shift_key() {
                    self.active.checked_sub(1)
                } else {
                    Some(self.active + 1)
                };
                if let Some(target) = target {
                    self.focus(target);
                }
                None
            }
            Key::Named(NamedKey::ArrowUp | NamedKey::ArrowDown) => None,
            _ => {
                self.edit(|value| value.key(key, text, mods));
                None
            }
        }
    }

    /// Inserts `typed`, committed by the input method, at the caret of the active value.
    pub fn insert(&mut self, typed: &str) {
        self.edit(|value| value.insert(typed));
    }

    /// Runs `edit` on the active value, if the command has one; `edit` returns whether
    /// the text changed, which is returned.
    pub fn edit(&mut self, edit: impl FnOnce(&mut LineEdit) -> bool) -> bool {
        self.values.get_mut(self.active).is_some_and(edit)
    }
}

#[cfg(test)]
mod tests {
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
        fill.key(&Key::Named(key), None, NONE)
    }

    fn held(fill: &mut SnippetFill, key: NamedKey, mods: ModifiersState) {
        fill.key(&Key::Named(key), None, mods);
    }

    fn type_text(fill: &mut SnippetFill, text: &str) {
        for c in text.chars() {
            let typed = c.to_string();
            fill.key(&Key::Character(typed.as_str().into()), Some(&typed), NONE);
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
        let mut fill = SnippetFill::new(&snippet("{{x}}", &[("x", "one two")]));
        named(&mut fill, NamedKey::End);
        held(&mut fill, NamedKey::ArrowLeft, CTRL | SHIFT);
        assert_eq!(
            fill.active_value().and_then(LineEdit::selected_text),
            Some("two")
        );
        type_text(&mut fill, "six");
        assert_eq!(fill.filled(), "one six");
        held(&mut fill, NamedKey::Backspace, CTRL);
        assert_eq!(fill.filled(), "one ");
        named(&mut fill, NamedKey::PageUp);
        held(&mut fill, NamedKey::Delete, CTRL);
        assert_eq!(fill.filled(), " ");
        named(&mut fill, NamedKey::PageDown);
        assert_eq!(value(&fill), (" ", 1, false));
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
        fill.key(&Key::Character("p".into()), Some("\x10"), NONE);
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
        assert_eq!(fill.key(&Key::Named(NamedKey::Tab), None, SHIFT), None);
        assert_eq!(fill.active(), 0, "no wrap before the first");
        named(&mut fill, NamedKey::Tab);
        assert_eq!(fill.active(), 1);
        named(&mut fill, NamedKey::Tab);
        assert_eq!(fill.active(), 1, "no wrap after the last");
        fill.key(&Key::Named(NamedKey::Tab), None, SHIFT);
        assert_eq!(fill.active(), 0);
    }

    #[test]
    fn arriving_on_a_value_selects_all_of_it_even_when_edited() {
        let mut fill = SnippetFill::new(&snippet("{{x}} {{y}}", &[("x", ""), ("y", "")]));
        type_text(&mut fill, "abc");
        named(&mut fill, NamedKey::Tab);
        fill.key(&Key::Named(NamedKey::Tab), None, SHIFT);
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
}
