//! The modes of the keyboard section: what they list and the changes of
//! `keybindings.toml` that edit them.

use super::{Change, SettingsModel, ShortcutConflict, Value};
use crate::i18n::ActionMsg;
use crate::i18n::{self, Lang, Msg, UiText};
use crate::input::keybindings::{
    self, KeySequence, NONE_ACTION, Shortcut, Target, default_mode_binding, is_mode_name,
    mode_value, parse_mode_binding,
};
use crate::theme::NameError;

/// A mode as the settings list it.
#[derive(Debug, Clone, PartialEq)]
pub struct ModeRow {
    pub name: String,
    pub title: UiText,
    /// Shipped with Graphene: it cannot be renamed nor deleted.
    pub builtin: bool,
    /// The file has a table for it.
    pub modified: bool,
    /// Its keys, what they run and whether they leave it, in declaration order.
    pub keys: Vec<(Shortcut, Target, bool)>,
}

/// What `target` runs, as the list names it.
pub fn target_label(lang: Lang, modes: &[ModeRow], target: &Target) -> UiText {
    match target {
        Target::Binding(binding) => i18n::text(lang, &binding.label()),
        Target::SwitchMode(name) => {
            let title = modes
                .iter()
                .find(|mode| mode.name == *name)
                .map_or_else(|| UiText::user(name), |mode| mode.title.clone());
            i18n::text(
                lang,
                &Msg::Action(ActionMsg::SwitchToMode {
                    name: title.to_string(),
                }),
            )
        }
        Target::ExitMode => i18n::text(lang, &Msg::Action(ActionMsg::ExitMode)),
    }
}

impl SettingsModel {
    /// Every mode: the shipped ones, then those of the file.
    pub fn mode_rows(&self, lang: Lang) -> Vec<ModeRow> {
        self.keybindings
            .modes()
            .map(|(_, mode)| ModeRow {
                name: mode.name.clone(),
                title: mode.title(lang),
                builtin: mode.builtin,
                modified: self.config.modes.contains_key(&mode.name),
                keys: mode
                    .bindings()
                    .map(|(key, binding)| {
                        let target = self.keybindings.target(&binding.command);
                        (key, target, binding.exit)
                    })
                    .collect(),
            })
            .collect()
    }

    /// What a key of a mode can run: the actions, the layouts and profiles, entering a
    /// mode, leaving it.
    pub fn mode_targets(&self) -> Vec<Target> {
        self.binding_rows()
            .into_iter()
            .map(|(binding, _)| Target::Binding(binding))
            .chain(
                self.keybindings
                    .modes()
                    .map(|(_, mode)| Target::SwitchMode(mode.name.clone())),
            )
            .chain([Target::ExitMode])
            .collect()
    }

    /// What `shortcut` runs in the mode `name`, and whether it leaves it.
    fn mode_bound_key(&self, name: &str, shortcut: Shortcut) -> Option<(Target, bool)> {
        let mode = self.keybindings.mode(self.keybindings.mode_id(name)?)?;
        mode.bindings().find_map(|(key, binding)| {
            (key == shortcut).then(|| (self.keybindings.target(&binding.command), binding.exit))
        })
    }

    /// Binds `shortcut` to `target` in the mode `name`; `Err` with what the key already
    /// runs there (see [`Self::set_mode_key`]).
    pub fn add_mode_key(
        &self,
        name: &str,
        shortcut: Shortcut,
        target: &Target,
    ) -> Result<Vec<Change>, Target> {
        match self.mode_bound_key(name, shortcut) {
            Some((bound, _)) if bound == *target => Ok(Vec::new()),
            Some((other, _)) => Err(other),
            None => Ok(self.set_mode_key(name, shortcut, target, false)),
        }
    }

    /// Makes `shortcut` run `target` in the mode `name`, over what it runs: the entries
    /// naming it are replaced, or just removed when that is its default.
    pub fn set_mode_key(
        &self,
        name: &str,
        shortcut: Shortcut,
        target: &Target,
        exit: bool,
    ) -> Vec<Change> {
        let label = shortcut.label_on(self.keybindings.platform());
        let mut changes = self.remove_mode_entries(name, shortcut, &label);
        let platform = self.keybindings.platform();
        if default_mode_binding(platform, name, shortcut) == Some((target.clone(), exit)) {
            if self.has_mode_entry(name, &label) {
                changes.push(Change::Remove(mode_key(name, &label)));
            }
        } else {
            let value = Value::Text(mode_value(target, exit));
            changes.push(Change::Set(mode_key(name, &label), value));
        }
        changes
    }

    /// Removes `shortcut` from the mode `name`: a default key is set to `"none"`.
    pub fn remove_mode_key(&self, name: &str, shortcut: Shortcut) -> Vec<Change> {
        let label = shortcut.label_on(self.keybindings.platform());
        let mut changes = self.remove_mode_entries(name, shortcut, &label);
        if default_mode_binding(self.keybindings.platform(), name, shortcut).is_some() {
            let value = Value::Text(NONE_ACTION.to_owned());
            changes.push(Change::Set(mode_key(name, &label), value));
        } else if self.has_mode_entry(name, &label) {
            changes.push(Change::Remove(mode_key(name, &label)));
        }
        changes
    }

    fn has_mode_entry(&self, name: &str, label: &str) -> bool {
        self.config
            .modes
            .get(name)
            .is_some_and(|keys| keys.contains_key(label))
    }

    /// Removals of the entries of the mode naming `shortcut` but written another way
    /// than `label`.
    fn remove_mode_entries(&self, name: &str, shortcut: Shortcut, label: &str) -> Vec<Change> {
        self.config
            .modes
            .get(name)
            .into_iter()
            .flat_map(|keys| keys.keys())
            .filter(|keys| {
                keys.as_str() != label
                    && keybindings::KeySequence::parse(keys).as_ref() == Ok(&shortcut.into())
            })
            .map(|keys| Change::Remove(mode_key(name, keys)))
            .collect()
    }

    /// The shortcuts entering the mode `name`.
    pub fn mode_shortcuts(&self, name: &str) -> Vec<KeySequence> {
        self.keybindings
            .mode_id(name)
            .map(|id| self.keybindings.mode_shortcuts(id))
            .unwrap_or_default()
    }

    /// Makes `shortcut` enter the mode `name`; `Err` with what it conflicts with, as
    /// [`Self::add_shortcut`].
    pub fn add_mode_shortcut(
        &self,
        name: &str,
        shortcut: &KeySequence,
    ) -> Result<Vec<Change>, ShortcutConflict> {
        if let Some(action) = self.bound(shortcut.clone()) {
            return Err(ShortcutConflict::Binding(action));
        }
        match self.keybindings.mode_bound(shortcut) {
            Some(mode) if Some(mode) == self.keybindings.mode_id(name) => Ok(Vec::new()),
            Some(mode) => Err(ShortcutConflict::Mode(mode)),
            None => match self.keybindings.prefix_conflict(shortcut) {
                Some(other) => Err(ShortcutConflict::Prefix(other)),
                None => Ok(self.replace_mode_shortcut(name, shortcut)),
            },
        }
    }

    /// Makes `shortcut` enter the mode `name`, over what it runs.
    pub fn replace_mode_shortcut(&self, name: &str, shortcut: &KeySequence) -> Vec<Change> {
        let label = shortcut.label_on(self.keybindings.platform());
        let mut changes = self.remove_entries(shortcut, &label);
        let value = Value::Text(Target::SwitchMode(name.to_owned()).id());
        changes.push(Change::Set(super::keybinding(&label), value));
        changes
    }

    /// Unbinds `shortcut` from the mode `name`.
    pub fn remove_mode_shortcut(&self, name: &str, shortcut: &KeySequence) -> Vec<Change> {
        if !self.mode_shortcuts(name).contains(shortcut) {
            return Vec::new();
        }
        let label = shortcut.label_on(self.keybindings.platform());
        let mut changes = self.remove_entries(shortcut, &label);
        if self.config.keybindings.contains_key(&label) {
            changes.push(Change::Remove(super::keybinding(&label)));
        }
        changes
    }

    /// `typed` as the name of a new mode, or the new name of the mode `renamed`, refused
    /// when it cannot name one or is taken, whatever the case.
    pub fn new_mode_name(&self, typed: &str, renamed: Option<&str>) -> Result<String, NameError> {
        let name = typed.trim();
        if name.is_empty() {
            return Err(NameError::Empty);
        }
        if !is_mode_name(name) {
            return Err(NameError::Invalid);
        }
        let taken = self.keybindings.modes().any(|(_, mode)| {
            mode.name.eq_ignore_ascii_case(name) && Some(mode.name.as_str()) != renamed
        });
        if taken {
            return Err(NameError::Taken);
        }
        Ok(name.to_owned())
    }

    /// Declares the empty mode `name`.
    pub fn add_mode(name: &str) -> Change {
        Change::AddTable(mode_table(name))
    }

    /// Restores a shipped mode: its table is removed from the file.
    pub fn restore_mode(name: &str) -> Change {
        Change::Remove(mode_table(name))
    }

    /// Deletes a mode of the user, with the shortcuts and keys entering it.
    pub fn delete_mode(&self, name: &str) -> Vec<Change> {
        let target = Target::SwitchMode(name.to_owned()).id();
        let shortcuts = self
            .config
            .keybindings
            .iter()
            .filter(|(_, value)| **value == target)
            .map(|(keys, _)| Change::Remove(super::keybinding(keys)));
        let mode_keys = self
            .config
            .modes
            .iter()
            .filter(|(mode, _)| mode.as_str() != name)
            .flat_map(|(mode, keys)| {
                keys.iter()
                    .filter(|(keys, value)| {
                        parse_mode_binding(keys, value).is_ok_and(|(_, binding)| {
                            binding.is_some_and(|(to, _)| to.id() == target)
                        })
                    })
                    .map(|(keys, _)| Change::Remove(mode_key(mode, keys)))
            });
        shortcuts
            .chain(mode_keys)
            .chain([Change::Remove(mode_table(name))])
            .collect()
    }
}

fn mode_table(name: &str) -> Vec<String> {
    vec!["modes".to_owned(), name.to_owned()]
}

/// Raw path of a `[modes.<name>]` entry.
fn mode_key(name: &str, keys: &str) -> Vec<String> {
    vec!["modes".to_owned(), name.to_owned(), keys.to_owned()]
}

#[cfg(test)]
mod tests;
