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
use crate::input::platform::Platform;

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
        platform: Platform,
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
            Key::Named(NamedKey::ArrowUp | NamedKey::ArrowDown) if !mods.super_key() => None,
            _ => {
                self.edit(|value| value.key(key, text, mods, platform));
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
mod tests;
