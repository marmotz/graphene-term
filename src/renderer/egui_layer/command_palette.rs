//! The egui drawing of a [`CommandPalette`]: its search field, the shown rows with the
//! matching characters in the accent color, the description of the selected one and the
//! foot. The window handles the keys and the input method, and edits the model: this
//! view only reports the clicks and the wheel.

use alacritty_terminal::vte::ansi::Rgb;
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{
    Align2, Color32, CornerRadius, Event, FontId, Frame, Id, Margin, MouseWheelUnit, Rect, Sense,
    Stroke, StrokeKind, TextStyle, Ui, pos2, vec2,
};

use crate::i18n::{self, ActionMsg, Lang, Msg};
use crate::renderer::UiFont;
use crate::renderer::chrome::command_palette::{CommandPalette, PADDING, VISIBLE_ROWS};
use crate::theme::palette::UiColors;

use super::text_field::{ROW_PADDING, TEXT_PADDING, text_field};

/// Space between an entry label and its shortcut, in points.
const SHORTCUT_GAP: f32 = 16.0;
/// Width of the accent bar on the left edge of the selected row, in points: the width of
/// the active pane border.
const MARKER_WIDTH: f32 = 2.0;
/// Space above and below the text of the foot, in points.
const FOOTER_PADDING: f32 = 6.0;
/// Space left and right of the text of a key cap, in points.
const KEY_PADDING: f32 = 5.0;
/// How far a key cap reaches above and below its text, in points.
const KEY_INSET: f32 = 2.0;
/// Space between a key cap and what the key does, in points.
const KEY_GAP: f32 = 6.0;
/// The key opening the help of the selected entry.
const HELP_KEY: &str = "F1";

/// What a click in the palette asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteClick {
    /// The row of the match of this index.
    Row(usize),
    /// The `F1` key of the foot or what it does.
    Help,
    /// The field, at this byte offset of the query.
    Caret(usize),
}

/// What a frame of the palette gave.
#[derive(Debug)]
pub struct PaletteFrame {
    pub clicked: Option<PaletteClick>,
    /// Rows the wheel scrolls by, positive toward the end of the list.
    pub scroll: isize,
    /// Where the input method places its candidate window, in points.
    pub ime_area: Rect,
}

/// The colors of the palette, from the theme.
struct Colors {
    text: Color32,
    dim: Color32,
    accent: Color32,
    selected: Color32,
    border: Color32,
    cap: Color32,
}

impl Colors {
    fn new(colors: &UiColors) -> Self {
        let color = |rgb: Rgb| Color32::from_rgb(rgb.r, rgb.g, rgb.b);
        Self {
            text: color(colors.palette_text),
            dim: color(colors.tab_inactive_text),
            accent: color(colors.palette_match),
            selected: color(colors.palette_selection_background),
            border: color(colors.pane_border),
            cap: color(colors.tab_bar_background),
        }
    }
}

/// Draws `palette` over the whole width of `ui`, with the text being composed by the
/// input method.
pub fn command_palette(
    ui: &mut Ui,
    palette: &CommandPalette,
    preedit: Option<&str>,
    lang: Lang,
    colors: &UiColors,
) -> PaletteFrame {
    let colors = Colors::new(colors);
    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
    let font = TextStyle::Body.resolve(ui.style());
    let line = ui.fonts_mut(|fonts| fonts.row_height(&font));
    let mut clicked = None;
    let field = Frame::NONE
        .inner_margin(Margin::same(PADDING as i8))
        .show(ui, |ui| {
            let hint = i18n::text(lang, palette.placeholder());
            let field = text_field(ui, palette.field(), preedit, &hint);
            let shown = palette
                .matches()
                .iter()
                .enumerate()
                .skip(palette.scroll())
                .take(VISIBLE_ROWS);
            for (index, _) in shown {
                if index == palette.scroll() {
                    ui.add_space(PADDING);
                }
                if row(ui, palette, index, &colors) {
                    clicked = Some(PaletteClick::Row(index));
                }
            }
            field
        })
        .inner;
    if footer(ui, lang, &colors) {
        clicked = Some(PaletteClick::Help);
    }
    PaletteFrame {
        clicked: clicked.or(field.clicked.map(PaletteClick::Caret)),
        scroll: wheel_rows(ui, line),
        ime_area: field.ime_area,
    }
}

/// The rows the wheel events of the frame scroll by, a row being `line` points of a
/// touchpad.
fn wheel_rows(ui: &Ui, line: f32) -> isize {
    ui.input(|input| {
        input
            .events
            .iter()
            .filter_map(|event| match event {
                Event::MouseWheel { unit, delta, .. } => {
                    let rows = match unit {
                        MouseWheelUnit::Line => delta.y,
                        MouseWheelUnit::Point => delta.y / line,
                        MouseWheelUnit::Page => delta.y * VISIBLE_ROWS as f32,
                    };
                    // Wheel up shows the rows above.
                    Some(-rows.round() as isize)
                }
                _ => None,
            })
            .sum()
    })
}

/// `text` on one line in `font` and `color`, cut with an ellipsis past `width`.
fn one_line(text: &str, font: FontId, color: Color32, width: f32) -> LayoutJob {
    let mut job = LayoutJob::single_section(text.to_owned(), TextFormat::simple(font, color));
    job.wrap = TextWrapping::truncate_at_width(width);
    job
}

/// The label of an entry, the characters at the indices `found` in `accent`, cut past
/// `width`.
fn label_job(
    label: &str,
    found: &[usize],
    font: &FontId,
    colors: &Colors,
    width: f32,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    let mut piece = String::new();
    let mut matching = false;
    let mut push = |piece: &mut String, matching: bool| {
        if !piece.is_empty() {
            let color = if matching { colors.accent } else { colors.text };
            job.append(piece, 0.0, TextFormat::simple(font.clone(), color));
            piece.clear();
        }
    };
    for (index, c) in label.chars().enumerate() {
        let now = found.binary_search(&index).is_ok();
        if now != matching {
            push(&mut piece, matching);
            matching = now;
        }
        piece.push(c);
    }
    push(&mut piece, matching);
    job.wrap = TextWrapping::truncate_at_width(width.max(0.0));
    job
}

/// The row of match `index`: its label, its shortcut at the right edge, and when it is
/// selected the description of its entry on a line under them. Returns whether it was
/// clicked.
fn row(ui: &mut Ui, palette: &CommandPalette, index: usize, colors: &Colors) -> bool {
    let found = &palette.matches()[index];
    let entry = palette.entry(found);
    let selected = index == palette.selected();
    let description = entry.description.as_ref().filter(|_| selected);
    let font = TextStyle::Body.resolve(ui.style());
    let small = FontId::proportional(UiFont::Chrome.size());
    let (line, small_line) =
        ui.fonts_mut(|fonts| (fonts.row_height(&font), fonts.row_height(&small)));
    let height = line + 2.0 * ROW_PADDING + description.map_or(0.0, |_| small_line);
    // Not focusable: egui must not take the keyboard from the window.
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), height),
        Sense::click() - Sense::FOCUSABLE,
    );
    let painter = ui.painter().clone();
    if selected {
        painter.rect_filled(rect, CornerRadius::ZERO, colors.selected);
        painter.rect_filled(
            Rect::from_min_size(rect.min, vec2(MARKER_WIDTH, rect.height())),
            CornerRadius::ZERO,
            colors.accent,
        );
    }
    let left = rect.left() + TEXT_PADDING;
    let right = rect.right() - TEXT_PADDING;
    let top = rect.top() + ROW_PADDING;
    let label_right = match &entry.shortcut {
        Some(shortcut) => {
            let drawn = painter.text(
                pos2(right, top),
                Align2::RIGHT_TOP,
                shortcut,
                font.clone(),
                colors.dim,
            );
            drawn.left() - SHORTCUT_GAP
        }
        None => right,
    };
    let job = label_job(
        &entry.label,
        &found.indices,
        &font,
        colors,
        label_right - left,
    );
    painter.galley(pos2(left, top), painter.layout_job(job), colors.text);
    if let Some(description) = description {
        let job = one_line(description.as_str(), small, colors.dim, right - left);
        painter.galley(pos2(left, top + line), painter.layout_job(job), colors.dim);
    }
    response.clicked()
}

/// The foot, under a line across the box: the `F1` key in its cap and what it does, at
/// the right edge. Returns whether it was clicked.
fn footer(ui: &mut Ui, lang: Lang, colors: &Colors) -> bool {
    let small = FontId::proportional(UiFont::Chrome.size());
    let line = ui.fonts_mut(|fonts| fonts.row_height(&small));
    let width = ui.available_width();
    let (separator, _) = ui.allocate_exact_size(vec2(width, 1.0), Sense::hover());
    let (rect, _) =
        ui.allocate_exact_size(vec2(width, line + 2.0 * FOOTER_PADDING), Sense::hover());
    let painter = ui.painter().clone();
    painter.rect_filled(separator, CornerRadius::ZERO, colors.border);
    let top = rect.top() + FOOTER_PADDING;
    let right = rect.right() - PADDING - TEXT_PADDING;
    let label = painter.text(
        pos2(right, top),
        Align2::RIGHT_TOP,
        i18n::text(lang, &Msg::Action(ActionMsg::PaletteHelp)),
        small.clone(),
        colors.dim,
    );
    let key = painter.layout_no_wrap(HELP_KEY.to_owned(), small, colors.text);
    let cap_width = key.size().x + 2.0 * KEY_PADDING;
    let cap = Rect::from_min_size(
        pos2(label.left() - KEY_GAP - cap_width, top - KEY_INSET),
        vec2(cap_width, line + 2.0 * KEY_INSET),
    );
    painter.rect(
        cap,
        CornerRadius::same(2),
        colors.cap,
        Stroke::new(1.0, colors.border),
        StrokeKind::Inside,
    );
    painter.galley(pos2(cap.left() + KEY_PADDING, top), key, colors.text);
    let hit = Rect::from_min_max(pos2(cap.left(), rect.top()), pos2(right, rect.bottom()));
    ui.interact(
        hit,
        Id::unique("palette_help"),
        Sense::click() - Sense::FOCUSABLE,
    )
    .clicked()
}

#[cfg(test)]
mod tests;
