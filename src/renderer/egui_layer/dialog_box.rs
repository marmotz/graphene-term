//! The egui drawing of a dialog in the common modal box: its title and message, its
//! framed preview, its "Don't ask again" box, then its buttons, the default one in the
//! accent color. The window handles the keys and edits the model.

use alacritty_terminal::vte::ansi::Rgb;
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{
    Color32, Context, CornerRadius, FontFamily, FontId, Id, Painter, Rect, Response, Sense, Stroke,
    StrokeKind, Ui, pos2, vec2,
};

use super::fonts;
use super::modal::{ModalBox, Placement};
use crate::i18n::{self, Lang, Msg, TerminalMsg, UiText};
use crate::renderer::UiFont;
use crate::renderer::chrome::command_palette::MARGIN;
use crate::renderer::chrome::dialog::{Answer, DialogContent, PreviewText, guard};
use crate::theme::palette::UiColors;

/// Space between the box edges and its content, in points.
const PADDING: f32 = 16.0;
/// Space between the lines of the box, in points.
const GAP: f32 = 8.0;
/// Space around a button label, in points.
const BUTTON_PADDING: f32 = 12.0;
/// Space above and below a button label, in points.
const BUTTON_VERTICAL_PADDING: f32 = 6.0;
/// Narrowest box, in points.
const MIN_WIDTH: f32 = 320.0;

/// What the mouse asked of a dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogClick {
    Button(Answer),
    /// The "Don't ask again" box or its label.
    DontAsk,
}

/// The preview cut to what the window has room for.
struct Preview {
    lines: Vec<String>,
    /// How many lines are left out.
    notice: Option<UiText>,
    /// Width of the widest line, frame padding left out.
    width: f32,
    /// Height of the frame.
    height: f32,
}

/// The fonts of a dialog and the height of their lines.
struct Fonts {
    text: FontId,
    mono: FontId,
    line: f32,
    mono_line: f32,
}

impl Fonts {
    fn new(ctx: &Context) -> Self {
        let text = FontId::proportional(UiFont::Chrome.size());
        let mono = FontId::new(UiFont::Mono.size(), FontFamily::Name(fonts::GRID.into()));
        let (line, mono_line) = ctx.fonts_mut(|fonts| {
            (
                fonts.row_height(&text).round(),
                fonts.row_height(&mono).round(),
            )
        });
        Self {
            text,
            mono,
            line,
            mono_line,
        }
    }
}

fn width_of(ctx: &Context, text: &str, font: &FontId) -> f32 {
    ctx.fonts_mut(|fonts| {
        fonts
            .layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE)
            .size()
            .x
    })
}

/// The sizes of the parts of a dialog, in points.
struct Sizes {
    button_width: f32,
    button_height: f32,
    check_width: f32,
    origin_row: f32,
    /// Height of the box without the preview, padding included.
    fixed: f32,
}

impl Sizes {
    fn new(content: &DialogContent, line: f32, measure: impl Fn(&str) -> f32) -> Self {
        let button_width = (content
            .answers
            .iter()
            .map(|(_, label)| measure(label))
            .fold(0.0, f32::max)
            + 2.0 * BUTTON_PADDING)
            .ceil();
        let button_height = line + 2.0 * BUTTON_VERTICAL_PADDING;
        // The square is as tall as a line of text, then a gap before its label.
        let check_width = content
            .check
            .as_ref()
            .map_or(0.0, |(label, _)| line + GAP + measure(label));
        let check_row = if content.check.is_some() {
            line + 2.0 * GAP
        } else {
            0.0
        };
        let origin_row = if content.origin.is_some() {
            line + GAP
        } else {
            0.0
        };
        let fixed = 2.0 * PADDING + 2.0 * line + 3.0 * GAP + origin_row + check_row + button_height;
        Self {
            button_width,
            button_height,
            check_width,
            origin_row,
            fixed,
        }
    }
}

/// What the parts of a dialog are drawn with.
struct View<'a> {
    content: &'a DialogContent,
    colors: &'a UiColors,
    fonts: Fonts,
    sizes: Sizes,
    preview: Option<Preview>,
}

/// Shows `content` in a box in the middle of the window, as wide as its texts up to the
/// window. A click beside it does nothing.
pub fn dialog_box(
    ctx: &Context,
    content: &DialogContent,
    lang: Lang,
    colors: &UiColors,
) -> Option<DialogClick> {
    let fonts = Fonts::new(ctx);
    let measure = |text: &str| width_of(ctx, text, &fonts.text);
    let sizes = Sizes::new(content, fonts.line, measure);
    let preview = content.preview.as_ref().and_then(|text| {
        let room = ctx.content_rect().height() - 2.0 * MARGIN - sizes.fixed - 2.0 * GAP;
        fit_preview(ctx, text, room, &fonts, lang)
    });
    let preview_width = preview.as_ref().map_or(0.0, |preview| {
        let notice = preview.notice.as_ref().map_or(0.0, |n| measure(n));
        preview.width.max(notice) + 2.0 * GAP
    });
    let count = content.answers.len() as f32;
    let widest = measure(&content.title)
        .max(content.origin.as_ref().map_or(0.0, |o| measure(o)))
        .max(measure(&content.message))
        .max(count * sizes.button_width + (count - 1.0) * GAP)
        .max(sizes.check_width)
        .max(preview_width);
    let modal = ModalBox {
        id: "dialog",
        // Never rounded down: the widest line would be cut.
        width: (widest + 2.0 * PADDING).ceil().max(MIN_WIDTH),
        padding: PADDING as i8,
        placement: Placement::Center,
    };
    let view = View {
        content,
        colors,
        fonts,
        sizes,
        preview,
    };
    modal.show(ctx, |ui| view.show(ui)).inner
}

impl View<'_> {
    fn show(&self, ui: &mut Ui) -> Option<DialogClick> {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        let preview_row = self.preview.as_ref().map_or(0.0, |p| p.height + 2.0 * GAP);
        let height = self.sizes.fixed - 2.0 * PADDING + preview_row;
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let painter = ui.painter().clone();
        let line = self.fonts.line;
        let text = color(self.colors.palette_text);
        let dim = color(self.colors.tab_inactive_text);
        let write = |y: f32, content: &str, ink: Color32| {
            let at = pos2(rect.left(), y);
            paint_line(&painter, at, rect.width(), content, &self.fonts.text, ink);
        };
        let mut y = rect.top();
        write(y, &self.content.title, text);
        y += line + GAP;
        if let Some(origin) = &self.content.origin {
            write(y, origin, text);
            y += self.sizes.origin_row;
        }
        let ink = if self.content.secondary_message {
            dim
        } else {
            text
        };
        write(y, &self.content.message, ink);
        y += line + 2.0 * GAP;
        if let Some(preview) = &self.preview {
            let frame =
                Rect::from_min_size(pos2(rect.left(), y), vec2(rect.width(), preview.height));
            self.paint_preview(&painter, frame, preview);
            y += preview_row;
        }
        let checked = self.check_box(ui, rect, y);
        self.buttons(ui, rect).or(checked)
    }

    /// The framed lines, then the count of those left out.
    fn paint_preview(&self, painter: &Painter, frame: Rect, preview: &Preview) {
        painter.rect(
            frame,
            CornerRadius::ZERO,
            color(self.colors.tab_bar_background),
            Stroke::new(1.0, color(self.colors.pane_border)),
            StrokeKind::Inside,
        );
        let inner = frame.shrink(GAP);
        let mut y = inner.top();
        let text = color(self.colors.palette_text);
        for line in &preview.lines {
            let at = pos2(inner.left(), y);
            paint_line(painter, at, inner.width(), line, &self.fonts.mono, text);
            y += self.fonts.mono_line;
        }
        if let Some(notice) = &preview.notice {
            let at = pos2(inner.left(), y);
            let dim = color(self.colors.tab_inactive_text);
            paint_line(painter, at, inner.width(), notice, &self.fonts.text, dim);
        }
    }

    /// The "Don't ask again" box at `y`, when offered: a square, filled in the accent
    /// color when checked, then its label.
    fn check_box(&self, ui: &Ui, rect: Rect, y: f32) -> Option<DialogClick> {
        let (label, checked) = self.content.check.as_ref()?;
        let line = self.fonts.line;
        let width = self.sizes.check_width.min(rect.width());
        let area = Rect::from_min_size(pos2(rect.left(), y), vec2(width, line));
        let response = interact(ui, area, ui.scope_id().with("dont_ask"));
        let painter = ui.painter();
        let square = Rect::from_min_size(area.min, vec2(line, line));
        painter.rect_stroke(
            square,
            CornerRadius::ZERO,
            Stroke::new(1.0, color(self.colors.pane_border)),
            StrokeKind::Inside,
        );
        if *checked {
            painter.rect_filled(
                square.shrink((line / 4.0).round()),
                CornerRadius::ZERO,
                color(self.colors.palette_match),
            );
        }
        let at = pos2(square.right() + GAP, y);
        let room = rect.right() - at.x;
        let text = color(self.colors.palette_text);
        paint_line(painter, at, room, label, &self.fonts.text, text);
        response.clicked().then_some(DialogClick::DontAsk)
    }

    /// The buttons along the bottom of `rect`, the last one at its right edge.
    fn buttons(&self, ui: &Ui, rect: Rect) -> Option<DialogClick> {
        let Sizes {
            button_width,
            button_height,
            ..
        } = self.sizes;
        let mut clicked = None;
        let mut right = rect.right();
        for (index, (answer, label)) in self.content.answers.iter().enumerate().rev() {
            let button = Rect::from_min_size(
                pos2(right - button_width, rect.bottom() - button_height),
                vec2(button_width, button_height),
            );
            right = button.left() - GAP;
            let response = interact(ui, button, ui.scope_id().with(("button", index)));
            if response.clicked() {
                clicked = Some(DialogClick::Button(*answer));
            }
            let default = *answer == self.content.default;
            let (fill, ink, stroke) = self.button_colors(default, response.hovered());
            let painter = ui.painter();
            painter.rect(
                button,
                CornerRadius::same(4),
                fill,
                stroke,
                StrokeKind::Inside,
            );
            let width = width_of(ui.ctx(), label, &self.fonts.text);
            let indent = ((button_width - width) / 2.0).round();
            let at = pos2(
                button.left() + indent,
                button.top() + BUTTON_VERTICAL_PADDING,
            );
            let room = button_width - indent;
            paint_line(painter, at, room, label, &self.fonts.text, ink);
        }
        clicked
    }

    /// The fill, label color and border of a button.
    fn button_colors(&self, default: bool, hovered: bool) -> (Color32, Color32, Stroke) {
        let colors = self.colors;
        let text = color(colors.palette_text);
        match (default, hovered) {
            (true, hovered) => (
                color(colors.palette_match),
                color(colors.palette_background),
                if hovered {
                    Stroke::new(1.0, text)
                } else {
                    Stroke::NONE
                },
            ),
            (false, false) => (color(colors.tab_bar_background), text, Stroke::NONE),
            (false, true) => (
                color(colors.tab_active_background),
                color(colors.tab_active_text),
                Stroke::new(1.0, color(colors.palette_match)),
            ),
        }
    }
}

/// A clickable area egui does not give the keyboard to.
fn interact(ui: &Ui, area: Rect, id: Id) -> Response {
    ui.interact(area, id, Sense::click() - Sense::FOCUSABLE)
}

/// `text` on one line at `at`, cut with an ellipsis at `width`.
fn paint_line(
    painter: &Painter,
    at: egui::Pos2,
    width: f32,
    text: &str,
    font: &FontId,
    ink: Color32,
) {
    let mut job = LayoutJob::single_section(text.to_owned(), TextFormat::simple(font.clone(), ink));
    job.wrap = TextWrapping::truncate_at_width(width.max(0.0));
    painter.galley(at, painter.layout_job(job), ink);
}

/// The lines of the preview `room` has room for, the others counted; `None` when not one
/// line fits.
fn fit_preview(
    ctx: &Context,
    text: &PreviewText,
    room: f32,
    fonts: &Fonts,
    lang: Lang,
) -> Option<Preview> {
    let mono_line = fonts.mono_line;
    let (mut lines, more) = match text {
        PreviewText::Lines(preview) => (preview.lines.clone(), preview.more),
        PreviewText::Addresses(addresses) => {
            // The width the margins and paddings of the widest dialog of this window
            // leave to the lines, one point less for rounding.
            let width = ctx.content_rect().width() - 2.0 * (MARGIN + PADDING) - 2.0 * GAP - 1.0;
            let char_width = width_of(ctx, "0000000000", &fonts.mono) / 10.0;
            let columns = ((width / char_width) as usize).clamp(1, guard::ADDRESS_COLUMNS);
            // Fewer lines per address until they all fit, so that a short window cuts
            // their middle rather than their end.
            let mut limit = guard::ADDRESS_LINES;
            let lines = loop {
                let lines = guard::fold_addresses(addresses, columns, limit);
                if lines.len() as f32 * mono_line + 2.0 * GAP <= room || limit == 1 {
                    break lines;
                }
                limit -= 1;
            };
            (lines, 0)
        }
    };
    let width = lines
        .iter()
        .map(|line| width_of(ctx, line, &fonts.mono))
        .fold(0.0, f32::max)
        .ceil();
    let count = lines.len() + more;
    let height = |shown: usize| {
        let notice = if count > shown { fonts.line } else { 0.0 };
        shown as f32 * mono_line + notice + 2.0 * GAP
    };
    let mut shown = lines.len();
    while shown > 0 && height(shown) > room {
        shown -= 1;
    }
    lines.truncate(shown);
    (shown > 0).then(|| Preview {
        lines,
        notice: (count > shown).then(|| {
            i18n::text(
                lang,
                &Msg::Terminal(TerminalMsg::PreviewMoreLines {
                    count: count - shown,
                }),
            )
        }),
        width,
        height: height(shown),
    })
}

fn color(rgb: Rgb) -> Color32 {
    Color32::from_rgb(rgb.r, rgb.g, rgb.b)
}

#[cfg(test)]
mod tests;
