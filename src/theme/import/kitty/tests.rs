use alacritty_terminal::vte::ansi::Rgb;

use super::*;
use crate::theme::import::{Warning, parse_color};

fn color(text: &str) -> Option<Rgb> {
    parse_color(text)
}

#[test]
fn every_color_is_read_and_the_others_are_left_out() {
    let mut source = Source::default();
    read(
        "# vim:ft=kitty\nforeground #111111\nbackground   #222222\ncursor #333333\n\
         cursor_text_color #444444\nselection_background #555555\n\
         selection_foreground #666666\ncolor0 #000001\ncolor15 #000002\ncolor16 #000003\n\
         active_tab_background #999999\nurl_color blue\ninclude other.conf\n",
        &mut source,
    );
    assert_eq!(source.foreground, color("#111111"));
    assert_eq!(source.background, color("#222222"));
    assert_eq!(source.cursor, color("#333333"));
    assert_eq!(source.cursor_text, color("#444444"));
    assert_eq!(source.selection_background, color("#555555"));
    assert_eq!(source.selection_foreground, color("#666666"));
    assert_eq!(source.ansi[0], color("#000001"));
    assert_eq!(source.ansi[15], color("#000002"));
    assert_eq!(source.ansi.iter().flatten().count(), 2);
    assert_eq!(
        source.warnings,
        [Warning::IncludeIgnored("other.conf".to_owned())]
    );
}
