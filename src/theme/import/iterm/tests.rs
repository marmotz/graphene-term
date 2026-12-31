use super::*;
use crate::theme::import::{Warning, parse_color};

fn entry(key: &str, red: &str, green: &str, blue: &str) -> String {
    format!(
        "<key>{key}</key><dict><key>Color Space</key><string>P3</string>\
         <key>Red Component</key>{red}<key>Green Component</key>{green}\
         <key>Blue Component</key>{blue}</dict>"
    )
}

fn preset(entries: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <plist version=\"1.0\"><dict>{entries}</dict></plist>"
    )
}

#[test]
fn components_are_read_into_their_colors() {
    let (zero, one) = ("<integer>0</integer>", "<real>1.0</real>");
    let entries = [
        entry("Foreground Color", one, zero, zero),
        entry("Background Color", zero, one, zero),
        entry("Cursor Color", zero, zero, one),
        entry("Cursor Text Color", one, one, zero),
        entry("Selection Color", zero, one, one),
        entry("Selected Text Color", one, zero, one),
        entry("Ansi 0 Color", "<real>0.5</real>", zero, "<real>1.5</real>"),
        entry("Ansi 15 Color", one, one, one),
        "<key>Ansi 1 Color</key><dict></dict>".to_owned(),
    ];
    let mut source = Source::default();
    read(preset(&entries.concat()).as_bytes(), &mut source).unwrap();

    assert_eq!(source.foreground, parse_color("#ff0000"));
    assert_eq!(source.background, parse_color("#00ff00"));
    assert_eq!(source.cursor, parse_color("#0000ff"));
    assert_eq!(source.cursor_text, parse_color("#ffff00"));
    assert_eq!(source.selection_background, parse_color("#00ffff"));
    assert_eq!(source.selection_foreground, parse_color("#ff00ff"));
    assert_eq!(source.ansi[0], parse_color("#8000ff"));
    assert_eq!(source.ansi[15], parse_color("#ffffff"));
    assert_eq!(source.ansi[1], None);
    assert!(
        matches!(
            source.warnings.as_slice(),
            [Warning::UnsupportedColor { key, .. }] if key == "Ansi 1 Color"
        ),
        "{:?}",
        source.warnings
    );
}

#[test]
fn a_file_which_is_not_a_dictionary_is_a_syntax_error() {
    for bytes in ["not a plist <", "<plist version=\"1.0\"><array/></plist>"] {
        let result = read(bytes.as_bytes(), &mut Source::default());
        assert!(matches!(result, Err(ImportError::Syntax(_))), "{bytes}");
    }
}
