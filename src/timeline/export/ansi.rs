//! Text with ANSI SGR sequences, from the colors the program set: a named or indexed
//! color stays relative to the theme of whoever reads it.

use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::{Color, NamedColor};

use crate::i18n::Lang;
use crate::timeline::export::{Document, ExportBlock, Span};

pub fn render(document: &Document, lang: Lang) -> String {
    let blocks: Vec<String> = document
        .blocks
        .iter()
        .map(|block| render_block(block, lang))
        .collect();
    blocks.join("\n")
}

fn render_block(block: &ExportBlock, lang: Lang) -> String {
    let mut lines: Vec<String> = block.prompted_command().into_iter().collect();
    lines.extend(block.lines.iter().map(|spans| render_line(spans)));
    lines.extend(block.status_line(lang));
    lines.iter().map(|line| format!("{line}\n")).collect()
}

/// One line, its style reset at its end.
pub(crate) fn render_line(spans: &[Span]) -> String {
    spans.iter().map(render_span).collect()
}

fn render_span(span: &Span) -> String {
    let mut codes: Vec<String> = [
        (Flags::BOLD, "1"),
        (Flags::DIM, "2"),
        (Flags::ITALIC, "3"),
        (Flags::UNDERLINE, "4"),
        (Flags::DOUBLE_UNDERLINE, "4:2"),
        (Flags::UNDERCURL, "4:3"),
        (Flags::DOTTED_UNDERLINE, "4:4"),
        (Flags::DASHED_UNDERLINE, "4:5"),
        (Flags::INVERSE, "7"),
        (Flags::HIDDEN, "8"),
        (Flags::STRIKEOUT, "9"),
    ]
    .into_iter()
    .filter(|(flags, _)| span.flags.intersects(*flags))
    .map(|(_, code)| code.to_owned())
    .collect();
    codes.extend(color_code(span.fg, 0));
    codes.extend(color_code(span.bg, 10));
    if codes.is_empty() {
        span.text.clone()
    } else {
        format!("\x1b[{}m{}\x1b[0m", codes.join(";"), span.text)
    }
}

/// SGR parameters of `color`, `base` being 0 for the foreground and 10 for the
/// background. `None` for the default color.
fn color_code(color: Color, base: usize) -> Option<String> {
    match color {
        Color::Spec(rgb) => Some(format!("{};2;{};{};{}", 38 + base, rgb.r, rgb.g, rgb.b)),
        Color::Indexed(index) => Some(format!("{};5;{index}", 38 + base)),
        Color::Named(named) => {
            let index = named as usize;
            match named {
                _ if index < 8 => Some((30 + base + index).to_string()),
                _ if index < 16 => Some((90 + base + index - 8).to_string()),
                NamedColor::DimBlack
                | NamedColor::DimRed
                | NamedColor::DimGreen
                | NamedColor::DimYellow
                | NamedColor::DimBlue
                | NamedColor::DimMagenta
                | NamedColor::DimCyan
                | NamedColor::DimWhite => Some(format!(
                    "2;{}",
                    30 + base + index - NamedColor::DimBlack as usize
                )),
                _ => None,
            }
        }
    }
}

#[cfg(test)]
mod tests;
