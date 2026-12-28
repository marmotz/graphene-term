//! What [`Action::SendText`](super::Action::SendText) and
//! [`Action::SendKey`](super::Action::SendKey) write to the program of a pane. Pure: the
//! same for a pane of a window and for a detached one.

use alacritty_terminal::term::TermMode;

use super::ControlError;
use crate::input::keybindings::Shortcut;
use crate::input::keyboard_protocol;

/// `text` as typed on a keyboard: a line break is the `Enter` key.
pub fn typed_text(text: &str) -> String {
    text.replace("\r\n", "\r").replace('\n', "\r")
}

/// What pressing `keys` in turn writes to a program in `mode`, with this modifyOtherKeys
/// level. Nothing is pressed when one of them is wrong.
pub fn key_presses(
    keys: &[String],
    mode: TermMode,
    modify_other_keys: u8,
) -> Result<Vec<Vec<u8>>, ControlError> {
    keys.iter()
        .map(|key| {
            Shortcut::parse(key)
                .ok()
                .and_then(|shortcut| {
                    keyboard_protocol::encode(&shortcut.press(), mode, modify_other_keys)
                })
                .ok_or_else(|| ControlError::InvalidKey { key: key.clone() })
        })
        .collect()
}

#[cfg(test)]
mod tests;
