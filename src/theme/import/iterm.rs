//! iTerm2 color presets (`.itermcolors`): a property list with one dictionary of real
//! components, from 0 to 1, per color. They are read as sRGB, whatever color space they
//! name.

use std::io::Cursor;

use alacritty_terminal::vte::ansi::Rgb;
use plist::{Dictionary, Value};

use super::{ImportError, Slot, Source};

/// The keys of the colors other than the ANSI ones (`Ansi N Color`).
const KEYS: [(&str, Slot); 6] = [
    ("Foreground Color", Slot::Foreground),
    ("Background Color", Slot::Background),
    ("Cursor Color", Slot::Cursor),
    ("Cursor Text Color", Slot::CursorText),
    ("Selection Color", Slot::SelectionBackground),
    ("Selected Text Color", Slot::SelectionForeground),
];

/// Reads an iTerm2 preset into `source`.
pub(super) fn read(bytes: &[u8], source: &mut Source) -> Result<(), ImportError> {
    let value = Value::from_reader(Cursor::new(bytes))
        .map_err(|error| ImportError::Syntax(error.to_string()))?;
    let colors = value
        .as_dictionary()
        .ok_or_else(|| ImportError::Syntax("the property list is not a dictionary".to_owned()))?;

    let ansi = (0..16).map(|index| (format!("Ansi {index} Color"), Slot::Ansi(index)));
    let others = KEYS.map(|(key, slot)| (key.to_owned(), slot));
    for (key, slot) in others.into_iter().chain(ansi) {
        let Some(value) = colors.get(&key) else {
            continue;
        };
        match value.as_dictionary().and_then(color) {
            Some(color) => source.set(slot, Some(color)),
            None => source.unsupported(&key, "missing or invalid components"),
        }
    }
    Ok(())
}

fn color(components: &Dictionary) -> Option<Rgb> {
    let component = |name: &str| {
        let value = components.get(name)?;
        let value = value
            .as_real()
            .or_else(|| value.as_signed_integer().map(|value| value as f64))?;
        value
            .is_finite()
            .then(|| (value.clamp(0.0, 1.0) * 255.0).round() as u8)
    };
    Some(Rgb {
        r: component("Red Component")?,
        g: component("Green Component")?,
        b: component("Blue Component")?,
    })
}

#[cfg(test)]
mod tests;
