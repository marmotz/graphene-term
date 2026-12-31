//! Ghostty theme files: `key = value` lines, the ANSI colors as `palette = N=color`.

use super::{Slot, Source};

/// Reads the lines of a Ghostty theme into `source`.
pub(super) fn read(text: &str, source: &mut Source) {
    for line in super::lines(text) {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        let slot = match key {
            "foreground" => Slot::Foreground,
            "background" => Slot::Background,
            "cursor-color" => Slot::Cursor,
            "cursor-text" => Slot::CursorText,
            "selection-background" => Slot::SelectionBackground,
            "selection-foreground" => Slot::SelectionForeground,
            "palette" => {
                if let Some((index, color)) = super::unquote(value).split_once('=')
                    && let Ok(index) = index.trim().parse()
                {
                    source.set_text(Slot::Ansi(index), &format!("palette {index}"), color);
                }
                continue;
            }
            "config-file" => {
                source.include(value);
                continue;
            }
            _ => continue,
        };
        source.set_text(slot, key, value);
    }
}

#[cfg(test)]
mod tests;
