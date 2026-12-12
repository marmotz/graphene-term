//! HTML with the colors of the active theme: a `<pre>` per block, with inline styles
//! since mail clients strip style sheets.

use std::fmt::Write;

use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};

use crate::i18n::Lang;
use crate::theme::palette::Palette;
use crate::timeline::export::{Document, ExportBlock, Span};

/// What the colors of a document come from.
struct Theme<'a> {
    palette: &'a Palette,
    overrides: &'a Colors,
    foreground: Rgb,
    background: Rgb,
}

#[cfg_attr(not(test), expect(dead_code, reason = "used by the export window"))]
pub fn render(document: &Document, lang: Lang, palette: &Palette, overrides: &Colors) -> String {
    let theme = Theme {
        palette,
        overrides,
        foreground: palette.resolve(Color::Named(NamedColor::Foreground), overrides),
        background: palette.resolve(Color::Named(NamedColor::Background), overrides),
    };
    let mut html = String::from("<meta charset=\"utf-8\">\n");
    for block in &document.blocks {
        render_block(&mut html, block, lang, &theme);
    }
    html
}

fn render_block(html: &mut String, block: &ExportBlock, lang: Lang, theme: &Theme<'_>) {
    let mut lines: Vec<String> = block
        .prompted_command()
        .iter()
        .map(|command| escape(command))
        .collect();
    lines.extend(block.lines.iter().map(|spans| {
        spans
            .iter()
            .map(|span| render_span(span, theme))
            .collect::<String>()
    }));
    lines.extend(block.status_line(lang).map(|status| escape(&status)));
    let _ignored = writeln!(
        html,
        "<pre style=\"color:{};background-color:{};font-family:monospace;padding:8px\">{}</pre>",
        hex(theme.foreground),
        hex(theme.background),
        lines.join("\n")
    );
}

fn render_span(span: &Span, theme: &Theme<'_>) -> String {
    let (fg, bg) = theme
        .palette
        .cell_colors(span.fg, span.bg, span.flags, theme.overrides);
    let mut styles = Vec::new();
    if fg != theme.foreground {
        styles.push(format!("color:{}", hex(fg)));
    }
    if bg != theme.background {
        styles.push(format!("background-color:{}", hex(bg)));
    }
    if span.flags.contains(Flags::BOLD) {
        styles.push("font-weight:bold".to_owned());
    }
    if span.flags.contains(Flags::ITALIC) {
        styles.push("font-style:italic".to_owned());
    }
    let decorations: Vec<&str> = [
        (Flags::ALL_UNDERLINES, "underline"),
        (Flags::STRIKEOUT, "line-through"),
    ]
    .into_iter()
    .filter(|(flags, _)| span.flags.intersects(*flags))
    .map(|(_, name)| name)
    .collect();
    if !decorations.is_empty() {
        styles.push(format!("text-decoration:{}", decorations.join(" ")));
    }
    if styles.is_empty() {
        escape(&span.text)
    } else {
        format!(
            "<span style=\"{}\">{}</span>",
            styles.join(";"),
            escape(&span.text)
        )
    }
}

fn hex(color: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r, color.g, color.b)
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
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
}
