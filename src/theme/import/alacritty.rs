//! Alacritty theme files: the `[colors]` tables of a TOML document.

use toml::{Table, Value};

use super::{ImportError, Slot, Source};

/// The ANSI color names, in index order.
const NAMES: [&str; 8] = [
    "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
];

/// Reads an Alacritty theme into `source`.
pub(super) fn read(text: &str, source: &mut Source) -> Result<(), ImportError> {
    let document: Table = text
        .parse()
        .map_err(|error: toml::de::Error| ImportError::Syntax(error.to_string()))?;

    // `general.import`, and `import` before Alacritty 0.14.
    let general = document
        .get("general")
        .and_then(|table| table.get("import"));
    for import in [document.get("import"), general].into_iter().flatten() {
        let files = import.as_array().map_or(&[][..], Vec::as_slice);
        for file in files.iter().filter_map(Value::as_str) {
            source.include(file);
        }
    }

    let Some(colors) = document.get("colors") else {
        return Ok(());
    };
    let mut keys = vec![
        ("primary", "foreground", Slot::Foreground),
        ("primary", "background", Slot::Background),
        ("cursor", "cursor", Slot::Cursor),
        ("cursor", "text", Slot::CursorText),
        ("selection", "background", Slot::SelectionBackground),
        ("selection", "text", Slot::SelectionForeground),
    ];
    for (table, first) in [("normal", 0), ("bright", 8)] {
        keys.extend(
            (first..)
                .zip(NAMES)
                .map(|(index, name)| (table, name, Slot::Ansi(index))),
        );
    }
    for (table, name, slot) in keys {
        let Some(value) = colors.get(table).and_then(|table| table.get(name)) else {
            continue;
        };
        let key = format!("colors.{table}.{name}");
        match value.as_str() {
            Some(text) => source.set_text(slot, &key, text),
            None => source.unsupported(&key, &value.to_string()),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
