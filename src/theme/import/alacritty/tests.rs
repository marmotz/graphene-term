use super::*;
use crate::theme::import::{Warning, parse_color};

#[test]
fn every_color_table_is_read() {
    let mut source = Source::default();
    read(
        r##"
[general]
import = ["base.toml"]

[colors.primary]
foreground = "#111111"
background = "0x222222"

[colors.cursor]
cursor = "#333333"
text = "CellBackground"

[colors.selection]
background = "#555555"
text = "#666666"

[colors.normal]
black = "#000001"
white = "#000002"

[colors.bright]
black = "#000003"
white = 4

[colors.dim]
black = "#999999"
"##,
        &mut source,
    )
    .unwrap();
    assert_eq!(source.foreground, parse_color("#111111"));
    assert_eq!(source.background, parse_color("#222222"));
    assert_eq!(source.cursor, parse_color("#333333"));
    assert_eq!(source.cursor_text, None);
    assert_eq!(source.selection_background, parse_color("#555555"));
    assert_eq!(source.selection_foreground, parse_color("#666666"));
    assert_eq!(source.ansi[0], parse_color("#000001"));
    assert_eq!(source.ansi[7], parse_color("#000002"));
    assert_eq!(source.ansi[8], parse_color("#000003"));
    assert_eq!(source.ansi.iter().flatten().count(), 3);
    assert_eq!(
        source.warnings,
        [
            Warning::IncludeIgnored("base.toml".to_owned()),
            Warning::UnsupportedColor {
                key: "colors.bright.white".to_owned(),
                value: "4".to_owned()
            },
        ]
    );
}

#[test]
fn a_broken_document_is_a_syntax_error() {
    let result = read("[colors", &mut Source::default());
    assert!(matches!(result, Err(ImportError::Syntax(_))), "{result:?}");
}
