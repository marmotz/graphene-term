use super::*;
use crate::timeline::export::testing::document;
use crate::timeline::testing::Session;

fn html(session: &Session, palette: &Palette) -> String {
    render(&document(session), Lang::EnUs, palette, &Colors::default())
}

#[test]
fn text_is_escaped_and_each_block_has_its_pre() {
    let mut session = Session::new(1000);
    session.command("a && b", &["<i>&"], 0);
    session.command("two", &[], 1);
    let html = html(&session, &Palette::default());
    assert!(html.contains("$ a &amp;&amp; b\n&lt;i&gt;&amp;\nSucceeded"));
    assert!(!html.contains("<i>"));
    assert_eq!(html.matches("<pre ").count(), 2);
    assert_eq!(html.matches("</pre>").count(), 2);
}

#[test]
fn colors_are_those_of_the_theme() {
    let mut session = Session::new(1000);
    session.command("x", &["\x1b[1;4;31mred\x1b[0m plain \x1b[7minv\x1b[0m"], 0);
    let palette = Palette::default();
    let html = html(&session, &palette);
    assert!(html.contains(&format!(
        "<pre style=\"color:{};background-color:{};",
        hex(palette.foreground),
        hex(palette.background)
    )));
    assert!(html.contains(&format!(
        "<span style=\"color:{};font-weight:bold;text-decoration:underline\">red</span> plain ",
        hex(palette.indexed[1])
    )));
    assert!(html.contains(&format!(
        "<span style=\"color:{};background-color:{}\">inv</span>",
        hex(palette.background),
        hex(palette.foreground)
    )));
}
