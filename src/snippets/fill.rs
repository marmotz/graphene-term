//! Filling a snippet in place (pure): the command with its values edited where they
//! stand, the keys that edit and move between them, and the pieces the popup draws.
//!
//! One value per parameter, however many times its name appears in the command. A
//! parameter is required as soon as it has no default: while empty it shows its name as
//! `{{name}}`, which is never part of the filled command.

use std::collections::BTreeMap;

use winit::keyboard::{Key, NamedKey};

use super::template::{self, Segment};
use super::{Param, Snippet};

/// What a key asks of the open popup.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the snippet popup once it replaces the form"
    )
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FillOutcome {
    /// Close the popup and paste this text, the command with its values filled.
    Insert(String),
    /// Close the popup and paste nothing.
    Cancel,
}

/// One value being edited: its text, the caret in it, and whether all of it is selected.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the snippet popup once it replaces the form"
    )
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueField {
    text: String,
    /// Byte offset of the caret, always on a character boundary.
    caret: usize,
    /// The whole text is selected: the next edit replaces it.
    selected: bool,
}

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the snippet popup once it replaces the form"
    )
)]
impl ValueField {
    /// A value holding `text`, the caret after it, not selected.
    fn new(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            caret: text.len(),
            selected: false,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// Byte offset of the caret in the text.
    pub fn caret(&self) -> usize {
        self.caret
    }

    pub fn selected(&self) -> bool {
        self.selected
    }

    /// Selects the whole text, the caret after it. An empty text has nothing to select.
    fn select_all(&mut self) {
        self.caret = self.text.len();
        self.selected = !self.text.is_empty();
    }

    /// Replaces a selected text by nothing. Returns whether there was one.
    fn drop_selection(&mut self) -> bool {
        if !std::mem::take(&mut self.selected) {
            return false;
        }
        self.text.clear();
        self.caret = 0;
        true
    }

    /// Inserts `typed`, control characters left out, at the caret, over a selected text.
    fn insert(&mut self, typed: &str) {
        let typed: String = typed.chars().filter(|c| !c.is_control()).collect();
        if typed.is_empty() {
            return;
        }
        self.drop_selection();
        self.text.insert_str(self.caret, &typed);
        self.caret += typed.len();
    }

    fn previous_boundary(&self) -> usize {
        self.text[..self.caret]
            .char_indices()
            .next_back()
            .map_or(0, |(index, _)| index)
    }

    fn next_boundary(&self) -> usize {
        self.text[self.caret..]
            .chars()
            .next()
            .map_or(self.caret, |c| self.caret + c.len_utf8())
    }

    /// Applies an editing or moving key. A selected text is replaced by `Backspace` and
    /// `Delete`, and `Left`/`Home` and `Right`/`End` only drop the selection, the caret
    /// going to the start or to the end of the text.
    fn key(&mut self, key: &Key, text: Option<&str>) {
        let named = match key {
            Key::Named(named) => Some(named),
            _ => None,
        };
        match named {
            Some(NamedKey::ArrowLeft | NamedKey::Home) => {
                let to_start = self.selected || matches!(named, Some(NamedKey::Home));
                self.caret = if to_start {
                    0
                } else {
                    self.previous_boundary()
                };
                self.selected = false;
            }
            Some(NamedKey::ArrowRight | NamedKey::End) => {
                let to_end = self.selected || matches!(named, Some(NamedKey::End));
                self.caret = if to_end {
                    self.text.len()
                } else {
                    self.next_boundary()
                };
                self.selected = false;
            }
            Some(NamedKey::Backspace) => {
                if !self.drop_selection() {
                    let start = self.previous_boundary();
                    self.text.replace_range(start..self.caret, "");
                    self.caret = start;
                }
            }
            Some(NamedKey::Delete) => {
                if !self.drop_selection() {
                    let end = self.next_boundary();
                    self.text.replace_range(self.caret..end, "");
                }
            }
            Some(_) | None => self.insert(text.unwrap_or_default()),
        }
    }
}

/// A piece of the command as the popup draws it.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the snippet popup once it replaces the form"
    )
)]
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
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the snippet popup once it replaces the form"
    )
)]
#[derive(Debug, Clone, PartialEq)]
pub struct SnippetFill {
    name: String,
    description: String,
    command: String,
    params: Vec<Param>,
    values: Vec<ValueField>,
    active: usize,
}

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by the snippet popup once it replaces the form"
    )
)]
impl SnippetFill {
    /// The popup for the parameters of `snippet`: each value starts with the default of
    /// its parameter, the first one active and selected, so that typing replaces it.
    pub fn new(snippet: &Snippet) -> Self {
        let params = snippet.fields();
        let values = params
            .iter()
            .map(|param| ValueField::new(&param.default))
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
    pub fn active_value(&self) -> Option<&ValueField> {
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

    /// Whether the parameter `index` has no default, so that it must be filled.
    fn required(&self, index: usize) -> bool {
        self.params
            .get(index)
            .is_some_and(|param| param.default.is_empty())
    }

    /// Whether a required parameter is still empty.
    fn is_missing(&self, index: usize) -> bool {
        self.required(index) && self.values.get(index).is_some_and(|v| v.text.is_empty())
    }

    /// The command with each parameter replaced by its value; an empty required one
    /// leaves nothing, not its placeholder.
    pub fn filled(&self) -> String {
        let values: BTreeMap<String, String> = self
            .params
            .iter()
            .zip(&self.values)
            .map(|(param, value)| (param.name.clone(), value.text.clone()))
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
                        self.values[param].text.clone()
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
    /// becomes active), `Escape` cancels, the other keys edit the active value. `Up`,
    /// `Down` and the keys that type nothing are ignored. `None` while the popup stays
    /// open.
    pub fn key(&mut self, key: &Key, text: Option<&str>, shift: bool) -> Option<FillOutcome> {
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
                let target = if shift {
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
                if let Some(value) = self.values.get_mut(self.active) {
                    value.key(key, text);
                }
                None
            }
        }
    }

    /// Inserts `typed`, committed by the input method, at the caret of the active value.
    pub fn insert(&mut self, typed: &str) {
        if let Some(value) = self.values.get_mut(self.active) {
            value.insert(typed);
        }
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

    fn named(fill: &mut SnippetFill, key: NamedKey) -> Option<FillOutcome> {
        fill.key(&Key::Named(key), None, false)
    }

    fn type_text(fill: &mut SnippetFill, text: &str) {
        for c in text.chars() {
            let typed = c.to_string();
            fill.key(&Key::Character(typed.as_str().into()), Some(&typed), false);
        }
    }

    fn value(fill: &SnippetFill) -> (&str, usize, bool) {
        let v = fill.active_value().expect("an active value");
        (v.text(), v.caret(), v.selected())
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
    fn control_characters_and_other_keys_type_nothing() {
        let mut fill = SnippetFill::new(&snippet("{{x}}", &[("x", "")]));
        fill.key(&Key::Character("p".into()), Some("\x10"), false);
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
        assert_eq!(fill.key(&Key::Named(NamedKey::Tab), None, true), None);
        assert_eq!(fill.active(), 0, "no wrap before the first");
        named(&mut fill, NamedKey::Tab);
        assert_eq!(fill.active(), 1);
        named(&mut fill, NamedKey::Tab);
        assert_eq!(fill.active(), 1, "no wrap after the last");
        fill.key(&Key::Named(NamedKey::Tab), None, true);
        assert_eq!(fill.active(), 0);
    }

    #[test]
    fn arriving_on_a_value_selects_all_of_it_even_when_edited() {
        let mut fill = SnippetFill::new(&snippet("{{x}} {{y}}", &[("x", ""), ("y", "")]));
        type_text(&mut fill, "abc");
        named(&mut fill, NamedKey::Tab);
        fill.key(&Key::Named(NamedKey::Tab), None, true);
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
    fn focus_selects_and_rejects_unknown_values() {
        let mut fill = SnippetFill::new(&snippet("{{x}} {{y}}", &[("x", "1"), ("y", "2")]));
        assert!(fill.focus(1));
        assert_eq!(fill.active_param().map(|p| p.name.as_str()), Some("y"));
        assert_eq!(value(&fill), ("2", 1, true));
        assert!(!fill.focus(2));
        assert_eq!(fill.active(), 1);
    }
}
