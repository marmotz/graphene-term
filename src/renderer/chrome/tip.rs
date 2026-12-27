//! The bubble of a contextual tip (see [`help::tips`](crate::help::tips)): a card in the
//! bottom right corner of the panes, over them, with a small "Tip" label and its close
//! button, a title, a short text, the shortcuts it is about drawn as key caps, and a
//! "Learn more" link. Laid out in pixels here, for the drawing and the mouse alike.

use crate::renderer::UiFont;
use crate::terminal::layout::Rect;

use super::tab_bar::UiMetrics;

/// Widest the card gets, in logical pixels.
const WIDTH: f32 = 360.0;
/// Narrowest the card gets: in a smaller area, no bubble.
const MIN_WIDTH: f32 = 220.0;
/// Space between the card and the edges of the panes, in logical pixels.
const MARGIN: f32 = 16.0;
/// Space inside the card, around its content, in logical pixels.
const PADDING: f32 = 16.0;
/// Corner radius of the card, in logical pixels.
pub const RADIUS: f32 = 10.0;
/// Side of the close button, in logical pixels.
const CLOSE: f32 = 22.0;
/// Space between the close button and the top right corner, in logical pixels.
const CLOSE_INSET: f32 = 10.0;
/// Space on each side of the "Tip" label inside its pill, in logical pixels.
const BADGE_PAD: f32 = 7.0;
/// Space under the "Tip" label, in logical pixels.
const BADGE_GAP: f32 = 8.0;
/// Space between the title and the text, in logical pixels.
const TITLE_GAP: f32 = 4.0;
/// Space added between two lines of the text, for an easier read, in logical pixels.
const LEADING: f32 = 3.0;
/// Space above and below the line over the shortcuts, in logical pixels.
const SECTION_GAP: f32 = 12.0;
/// Space between two rows of shortcuts, in logical pixels.
const ROW_GAP: f32 = 6.0;
/// Space on each side of the text of a key cap, in logical pixels.
const CAP_PAD: f32 = 6.0;
/// Space above and below the text of a key cap, in logical pixels.
const CAP_VERTICAL_PAD: f32 = 2.0;
/// Space between two key caps, and between a label and its caps, in logical pixels.
const CAP_GAP: f32 = 4.0;
/// Corner radius of a key cap, in logical pixels.
pub const CAP_RADIUS: f32 = 4.0;
/// Space above the "Learn more" link, in logical pixels.
const LINK_GAP: f32 = 14.0;
/// Space around the "Learn more" text that still clicks it, in logical pixels.
const LINK_SLOP: f32 = 4.0;

/// What a tip shows, translated and with its shortcuts read from the keybindings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TipContent {
    /// The small label above the title: "Tip".
    pub badge: String,
    pub title: String,
    pub text: String,
    pub rows: Vec<TipRow>,
    /// The link opening the help on the topic of the tip.
    pub learn_more: String,
}

/// An action of a tip: its name, then its key caps on the right.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TipRow {
    pub label: String,
    /// A word before the key caps, dimmed: the action has no shortcut and the caps are
    /// those of the command palette, which finds it.
    pub note: Option<String>,
    /// The keys of the shortcut, each in its cap; none when no key opens it at all.
    pub keys: Vec<String>,
}

/// A line of text placed in the card.
#[derive(Debug, Clone, PartialEq)]
pub struct TextLine {
    pub text: String,
    /// Top-left corner of the line box.
    pub x: f32,
    pub y: f32,
    /// Width the text is truncated to.
    pub width: f32,
}

/// A key cap of a row.
#[derive(Debug, Clone, PartialEq)]
pub struct CapLayout {
    pub rect: Rect,
    pub text: TextLine,
}

/// A row of shortcuts placed in the card.
#[derive(Debug, Clone, PartialEq)]
pub struct RowLayout {
    /// The name of the action, wrapped.
    pub label: Vec<TextLine>,
    pub note: Option<TextLine>,
    pub caps: Vec<CapLayout>,
}

/// What the mouse is over in the bubble.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipHit {
    Close,
    LearnMore,
    /// Anywhere else on the card: the click goes nowhere, not to the pane under it.
    Body,
}

/// The bubble laid out in the window, in physical pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct TipLayout {
    pub rect: Rect,
    /// Scale factor of the window, for the radii and the shadow.
    pub scale: f32,
    /// The pill of the "Tip" label, and the label.
    pub badge: Rect,
    pub badge_text: TextLine,
    /// The close button, and its `×`, in the palette font.
    pub close: Rect,
    pub close_text: TextLine,
    /// The title, in the palette font, wrapped.
    pub title: Vec<TextLine>,
    /// The text, wrapped.
    pub text: Vec<TextLine>,
    /// The line over the shortcuts; `None` without shortcuts.
    pub separator: Option<Rect>,
    pub rows: Vec<RowLayout>,
    /// The "Learn more" link: its text and the area that clicks it.
    pub link: Rect,
    pub link_text: TextLine,
    /// The control under the mouse, drawn hovered.
    pub hovered: Option<TipHit>,
}

/// `text` cut into lines no wider than `width` as `measure` finds them, at the spaces.
/// A word wider than `width` gets a line of its own (truncated when drawn).
pub fn wrap(text: &str, width: f32, mut measure: impl FnMut(&str) -> f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if line.is_empty() {
            line.push_str(word);
            continue;
        }
        let candidate = format!("{line} {word}");
        if measure(&candidate) <= width {
            line = candidate;
        } else {
            lines.push(std::mem::replace(&mut line, word.to_owned()));
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

impl TipLayout {
    /// Lays `content` out in the bottom right corner of `area`, the panes, with the
    /// interface font of `chrome` and the larger one of `title` (line heights in
    /// physical pixels), the texts measured by `measure`. `None` when `area` has no
    /// room for the card.
    pub fn new(
        content: &TipContent,
        area: Rect,
        chrome: UiMetrics,
        title: UiMetrics,
        mut measure: impl FnMut(UiFont, &str) -> f32,
    ) -> Option<Self> {
        let scale = chrome.scale;
        let px = |logical: f32| (logical * scale).round();
        let margin = px(MARGIN);
        let width = px(WIDTH).min(area.width - 2.0 * margin).floor();
        if width < px(MIN_WIDTH) {
            return None;
        }
        let x = (area.x + area.width - margin - width).round();
        let mut layout = Self::stacked(content, x, width, chrome, title, &mut measure);
        let height = layout.rect.height;
        if height > area.height - 2.0 * margin {
            return None;
        }
        layout.translate((area.y + area.height - margin - height).round());
        Some(layout)
    }

    /// The card at `x`, `width` wide, its top at 0.
    #[expect(clippy::too_many_lines, reason = "geometry of every part of the card")]
    fn stacked(
        content: &TipContent,
        x: f32,
        width: f32,
        chrome: UiMetrics,
        title: UiMetrics,
        measure: &mut impl FnMut(UiFont, &str) -> f32,
    ) -> Self {
        let scale = chrome.scale;
        let px = |logical: f32| (logical * scale).round();
        let (line, title_line) = (chrome.line_height, title.line_height);
        let padding = px(PADDING);
        let left = x + padding;
        let inner = width - 2.0 * padding;
        let right = left + inner;
        let mut y = padding;

        // The label and the close button, on the first line.
        let close_side = px(CLOSE);
        let close = Rect {
            x: x + width - px(CLOSE_INSET) - close_side,
            y: px(CLOSE_INSET),
            width: close_side,
            height: close_side,
        };
        // In the larger font: the `×` of the interface one is tiny.
        let close_glyph = measure(UiFont::Palette, CLOSE_GLYPH);
        let close_text = TextLine {
            text: CLOSE_GLYPH.to_owned(),
            x: (close.x + (close.width - close_glyph) / 2.0).round(),
            y: (close.y + (close.height - title_line) / 2.0).round(),
            width: close.width,
        };
        let badge_pad = px(BADGE_PAD);
        let badge_width = (measure(UiFont::Chrome, &content.badge) + 2.0 * badge_pad)
            .min(close.x - left - px(CAP_GAP))
            .round();
        let badge = Rect {
            x: left,
            y: (close.y + (close.height - line) / 2.0).round(),
            width: badge_width,
            height: line,
        };
        let badge_text = TextLine {
            text: content.badge.clone(),
            x: left + badge_pad,
            y: badge.y,
            width: (badge_width - 2.0 * badge_pad).max(0.0),
        };
        y = y.max(badge.y + badge.height) + px(BADGE_GAP);

        let mut lines = |text: &str, font: UiFont, height: f32, y: &mut f32| {
            wrap(text, inner, |candidate| measure(font, candidate))
                .into_iter()
                .map(|text| {
                    let line = TextLine {
                        text,
                        x: left,
                        y: *y,
                        width: inner,
                    };
                    *y += height;
                    line
                })
                .collect::<Vec<_>>()
        };
        let title_lines = lines(&content.title, UiFont::Palette, title_line, &mut y);
        y += px(TITLE_GAP);
        let text = lines(&content.text, UiFont::Chrome, line + px(LEADING), &mut y);

        let mut separator = None;
        let mut rows = Vec::new();
        if !content.rows.is_empty() {
            y += px(SECTION_GAP);
            separator = Some(Rect {
                x: left,
                y,
                width: inner,
                height: px(1.0).max(1.0),
            });
            y += px(SECTION_GAP);
            let cap_height = line + 2.0 * px(CAP_VERTICAL_PAD);
            let row_height = line.max(cap_height);
            for (index, row) in content.rows.iter().enumerate() {
                if index > 0 {
                    y += px(ROW_GAP);
                }
                let text_y = (y + (row_height - line) / 2.0).round();
                let cap_y = (y + (row_height - cap_height) / 2.0).round();
                // The caps from the right edge, leftward.
                let mut caps = Vec::new();
                let mut edge = right;
                for key in row.keys.iter().rev() {
                    let text_width = measure(UiFont::Chrome, key);
                    let cap_width = (text_width + 2.0 * px(CAP_PAD)).max(cap_height).round();
                    let cap_x = edge - cap_width;
                    caps.push(CapLayout {
                        rect: Rect {
                            x: cap_x,
                            y: cap_y,
                            width: cap_width,
                            height: cap_height,
                        },
                        text: TextLine {
                            text: key.clone(),
                            x: (cap_x + (cap_width - text_width) / 2.0).round(),
                            y: (cap_y + (cap_height - line) / 2.0).round(),
                            width: cap_width,
                        },
                    });
                    edge = cap_x - px(CAP_GAP);
                }
                caps.reverse();
                let note = row.note.as_ref().map(|note| {
                    let note_width = measure(UiFont::Chrome, note).min(inner / 2.0).ceil();
                    let note_x = edge - note_width;
                    edge = note_x - px(CAP_GAP);
                    TextLine {
                        text: note.clone(),
                        x: note_x,
                        y: text_y,
                        width: note_width,
                    }
                });
                // A name too long for the room the caps leave goes on several lines,
                // the caps beside the first.
                let label_width = (edge - px(CAP_GAP) - left).max(0.0);
                let label: Vec<TextLine> = wrap(&row.label, label_width, |text| {
                    measure(UiFont::Chrome, text)
                })
                .into_iter()
                .enumerate()
                .map(|(index, text)| TextLine {
                    text,
                    x: left,
                    y: text_y + index as f32 * line,
                    width: label_width,
                })
                .collect();
                let label_height = line * label.len().max(1) as f32;
                rows.push(RowLayout { label, note, caps });
                y += row_height.max(text_y - y + label_height);
            }
        }

        y += px(LINK_GAP);
        let link_width = measure(UiFont::Chrome, &content.learn_more)
            .min(inner)
            .ceil();
        let link_text = TextLine {
            text: content.learn_more.clone(),
            x: left,
            y,
            width: link_width,
        };
        let slop = px(LINK_SLOP);
        let link = Rect {
            x: left - slop,
            y: y - slop,
            width: link_width + 2.0 * slop,
            height: line + 2.0 * slop,
        };
        y += line + padding;

        Self {
            rect: Rect {
                x,
                y: 0.0,
                width,
                height: y.round(),
            },
            scale,
            badge,
            badge_text,
            close,
            close_text,
            title: title_lines,
            text,
            separator,
            rows,
            link,
            link_text,
            hovered: None,
        }
    }

    /// Moves the card down by `dy`.
    fn translate(&mut self, dy: f32) {
        let rect = |r: &mut Rect| r.y += dy;
        let line = |l: &mut TextLine| l.y += dy;
        rect(&mut self.rect);
        rect(&mut self.badge);
        line(&mut self.badge_text);
        rect(&mut self.close);
        line(&mut self.close_text);
        self.title.iter_mut().for_each(line);
        self.text.iter_mut().for_each(line);
        if let Some(separator) = &mut self.separator {
            rect(separator);
        }
        for row in &mut self.rows {
            row.label.iter_mut().for_each(line);
            if let Some(note) = &mut row.note {
                line(note);
            }
            for cap in &mut row.caps {
                rect(&mut cap.rect);
                line(&mut cap.text);
            }
        }
        rect(&mut self.link);
        line(&mut self.link_text);
    }

    /// What the pixel `(x, y)` is over, `None` off the card.
    pub fn hit(&self, x: f32, y: f32) -> Option<TipHit> {
        if self.close.contains(x, y) {
            Some(TipHit::Close)
        } else if self.link.contains(x, y) {
            Some(TipHit::LearnMore)
        } else if self.rect.contains(x, y) {
            Some(TipHit::Body)
        } else {
            None
        }
    }
}

/// The glyph of the close button.
pub const CLOSE_GLYPH: &str = "×";

#[cfg(test)]
mod tests;
