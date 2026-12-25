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
mod tests {
    use super::*;

    #[test]
    fn a_text_is_typed_with_enter_at_its_line_breaks() {
        assert_eq!(typed_text("ls\n"), "ls\r");
        assert_eq!(typed_text("a\r\nb\rc \u{e9}"), "a\rb\rc \u{e9}");
    }

    #[test]
    fn keys_are_encoded_for_the_mode_of_the_program() {
        let press = |keys: &[&str], mode| {
            let keys: Vec<_> = keys.iter().map(|key| (*key).to_owned()).collect();
            key_presses(&keys, mode, 0).map(|bytes| bytes.concat())
        };
        let plain = TermMode::empty();
        assert_eq!(
            press(
                &["ctrl+c", "enter", "a", "shift+a", "alt+x", "space"],
                plain
            ),
            Ok(b"\x03\raA\x1bx ".to_vec())
        );
        assert_eq!(press(&["up"], plain), Ok(b"\x1b[A".to_vec()));
        assert_eq!(press(&["up"], TermMode::APP_CURSOR), Ok(b"\x1bOA".to_vec()));
        assert_eq!(
            press(&["ctrl+c", "alt+1"], TermMode::DISAMBIGUATE_ESC_CODES),
            Ok(b"\x1b[99;5u\x1b[49;3u".to_vec())
        );
        for wrong in ["foo", "copy"] {
            assert_eq!(
                press(&["a", wrong], plain),
                Err(ControlError::InvalidKey { key: wrong.into() })
            );
        }
    }
}
