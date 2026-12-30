//! What the keys pressed in the settings are for: the settings themselves, a focused
//! text field, or the window holding them.

use winit::keyboard::{ModifiersState, NamedKey};

use crate::input::Action;
use crate::input::keybindings::{KeyId, Shortcut};

/// Whether `key` pressed with `mods` types or edits the text of a focused field.
pub fn edits_text(key: KeyId, mods: ModifiersState) -> bool {
    let control = mods.control_key() || mods.super_key();
    if !control && !mods.alt_key() {
        return !matches!(key, KeyId::Named(named) if is_function_key(named));
    }
    match key {
        // Select all, copy, cut, paste, undo and redo.
        KeyId::Char('a' | 'c' | 'x' | 'v' | 'z' | 'y') => control && !mods.alt_key(),
        // Moving and deleting by word or line.
        KeyId::Named(named) => matches!(
            named,
            NamedKey::ArrowLeft
                | NamedKey::ArrowRight
                | NamedKey::ArrowUp
                | NamedKey::ArrowDown
                | NamedKey::Home
                | NamedKey::End
                | NamedKey::Backspace
                | NamedKey::Delete
        ),
        _ => false,
    }
}

/// Whether the key press of `shortcut`, bound to `action`, closes the settings: the
/// shortcut closing a tab does, unless a focused field (`field_focused`) edits its text
/// with it.
pub(super) fn closes_settings(
    action: Option<Action>,
    shortcut: Option<Shortcut>,
    field_focused: bool,
) -> bool {
    action == Some(Action::CloseTab)
        && !(field_focused
            && shortcut.is_some_and(|shortcut| edits_text(shortcut.key(), shortcut.mods())))
}

fn is_function_key(key: NamedKey) -> bool {
    use NamedKey::*;
    matches!(
        key,
        F1 | F2
            | F3
            | F4
            | F5
            | F6
            | F7
            | F8
            | F9
            | F10
            | F11
            | F12
            | F13
            | F14
            | F15
            | F16
            | F17
            | F18
            | F19
            | F20
            | F21
            | F22
            | F23
            | F24
    )
}

#[cfg(test)]
mod tests;
