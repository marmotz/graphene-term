use super::*;
use crate::theme::import::{Warning, parse_color};

#[test]
fn every_color_is_read_and_the_others_are_left_out() {
    let mut source = Source::default();
    read(
        "foreground = 111111\nbackground = #222222\ncursor-color = #333333\n\
         cursor-text = \"#444444\"\nselection-background = 555555\n\
         selection-foreground = cell-foreground\npalette = 0=#000001\n\
         palette = 15=#000002\npalette = 16=#000003\npalette = 1=tomato\n\
         font-size = 12\nconfig-file = more\n",
        &mut source,
    );
    assert_eq!(source.foreground, parse_color("#111111"));
    assert_eq!(source.background, parse_color("#222222"));
    assert_eq!(source.cursor, parse_color("#333333"));
    assert_eq!(source.cursor_text, parse_color("#444444"));
    assert_eq!(source.selection_background, parse_color("#555555"));
    assert_eq!(source.selection_foreground, None);
    assert_eq!(source.ansi[0], parse_color("#000001"));
    assert_eq!(source.ansi[15], parse_color("#000002"));
    assert_eq!(source.ansi.iter().flatten().count(), 2);
    assert_eq!(
        source.warnings,
        [
            Warning::UnsupportedColor {
                key: "palette 1".to_owned(),
                value: "tomato".to_owned()
            },
            Warning::IncludeIgnored("more".to_owned()),
        ]
    );
}
