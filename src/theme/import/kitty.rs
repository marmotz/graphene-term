//! Kitty theme files: `key value` lines. The colors of its interface are left out.

use super::{Slot, Source};

/// Reads the lines of a Kitty theme into `source`.
pub(super) fn read(text: &str, source: &mut Source) {
    for line in super::lines(text) {
        let Some((key, value)) = line.split_once(char::is_whitespace) else {
            continue;
        };
        let value = value.trim();
        let slot = match key {
            "foreground" => Slot::Foreground,
            "background" => Slot::Background,
            "cursor" => Slot::Cursor,
            "cursor_text_color" => Slot::CursorText,
            "selection_background" => Slot::SelectionBackground,
            "selection_foreground" => Slot::SelectionForeground,
            "include" | "globinclude" | "envinclude" | "geninclude" => {
                source.include(value);
                continue;
            }
            _ => match key
                .strip_prefix("color")
                .and_then(|index| index.parse().ok())
            {
                Some(index) => Slot::Ansi(index),
                None => continue,
            },
        };
        source.set_text(slot, key, value);
    }
}

#[cfg(test)]
mod tests;
