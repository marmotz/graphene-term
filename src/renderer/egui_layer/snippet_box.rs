//! The egui drawing of the box filling a snippet in place: the command with its values
//! edited where they stand, on a grid of fixed-width columns in the colors of the
//! terminal, the name and help of the active value and a reminder of the keys. The window
//! handles the keys and the input method, and edits the model.

pub mod grid;

use alacritty_terminal::vte::ansi::Rgb;
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Rect, Sense, Stroke, StrokeKind,
    TextStyle, Ui, pos2, vec2,
};

use self::grid::{CommandGrid, Placed, RunStyle};
use super::fonts;
use super::text_field::{ROW_PADDING, TEXT_PADDING};
use crate::i18n::{self, ActionMsg, Lang, Msg};
use crate::renderer::UiFont;
use crate::renderer::chrome::command_palette::PADDING;
use crate::snippets::fill::SnippetFill;
use crate::theme::palette::{Palette, UiColors};

/// Widest box, in points: wider than the palette, a command is long.
pub const WIDTH: f32 = 760.0;

/// Colors of the terminal the box borrows: the command is drawn like the terminal draws
/// text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PopupColors {
    /// Background of the command.
    pub background: Rgb,
    /// Text of the command, outside of the values.
    pub text: Rgb,
    /// Background of the selected value, as a selection of the terminal.
    pub selection: Rgb,
    /// Text on that selection.
    pub selected_text: Rgb,
}

impl PopupColors {
    pub fn of(palette: &Palette) -> Self {
        Self {
            background: palette.background,
            text: palette.foreground,
            selection: palette.selection_background,
            selected_text: palette.selection_foreground.unwrap_or(palette.foreground),
        }
    }
}

/// What a frame of the box gave.
pub struct SnippetFrame {
    /// The value clicked and the byte of it the click points to, if any.
    pub clicked: Option<(usize, Option<usize>)>,
    /// Where the input method places its candidate window, in points.
    pub ime_area: Rect,
}

fn color(rgb: Rgb) -> Color32 {
    Color32::from_rgb(rgb.r, rgb.g, rgb.b)
}

/// Draws the content of the box filling `fill`, as wide as `ui`, `preedit` being the
/// text composed by the input method.
pub fn snippet_box(
    ui: &mut Ui,
    fill: &SnippetFill,
    preedit: Option<&str>,
    lang: Lang,
    palette: &Palette,
) -> SnippetFrame {
    let colors = &palette.ui;
    let text = color(colors.palette_text);
    let dim = color(colors.tab_inactive_text);
    let body = TextStyle::Body.resolve(ui.style());
    let small = FontId::proportional(UiFont::Chrome.size());

    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
    ui.add_space(ROW_PADDING);
    line(ui, fill.name(), body.clone(), text, 0.0);
    ui.add_space(ROW_PADDING);
    let description = fill.description();
    if !description.is_empty() {
        line(ui, &description, small.clone(), dim, 0.0);
    }
    ui.add_space(PADDING);

    let (clicked, ime_area) = command(ui, fill, preedit, palette);
    ui.add_space(PADDING);

    if let Some(param) = fill.active_param() {
        ui.add_space(ROW_PADDING);
        let position = format!("{}/{}", fill.active() + 1, fill.params().len());
        // The name leaves room for the position at the right edge.
        let position = ui.fonts_mut(|fonts| fonts.layout_no_wrap(position, small.clone(), dim));
        let reserved = position.size().x + PADDING;
        let accent = color(colors.palette_match);
        let row = line(ui, &param.name, body.clone(), accent, reserved);
        let left = row.right() - TEXT_PADDING - position.size().x;
        ui.painter().galley(pos2(left, row.top()), position, dim);
        ui.add_space(ROW_PADDING);
        let help = param
            .description
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if !help.is_empty() {
            line(ui, &help, small.clone(), text, 0.0);
        }
    }
    ui.add_space(PADDING);
    let keys = i18n::text(lang, &Msg::Action(ActionMsg::SnippetPopupKeys));
    line(ui, &keys, small, dim, 0.0);

    SnippetFrame { clicked, ime_area }
}

/// `text` on one line of its own, cut with an ellipsis, `reserved` points being left
/// free at its end. Returns the row it takes.
fn line(ui: &mut Ui, text: &str, font: FontId, color: Color32, reserved: f32) -> Rect {
    let height = ui.fonts_mut(|fonts| fonts.row_height(&font));
    let width = ui.available_width();
    let (row, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let mut job = LayoutJob::single_section(text.to_owned(), TextFormat::simple(font, color));
    job.wrap = TextWrapping::truncate_at_width((width - 2.0 * TEXT_PADDING - reserved).max(0.0));
    let painter = ui.painter();
    painter.galley(
        pos2(row.left() + TEXT_PADDING, row.top()),
        painter.layout_job(job),
        color,
    );
    row
}

/// The frame of the command. Returns the value clicked and the area of the input method.
fn command(
    ui: &mut Ui,
    fill: &SnippetFill,
    preedit: Option<&str>,
    palette: &Palette,
) -> (Option<(usize, Option<usize>)>, Rect) {
    let font = FontId::new(UiFont::Mono.size(), FontFamily::Name(fonts::GRID.into()));
    let cell = ui.fonts_mut(|fonts| {
        vec2(
            fonts.glyph_width(&font, 'M').max(1.0),
            fonts.row_height(&font).round().max(1.0),
        )
    });
    let width = ui.available_width();
    let columns = ((width - 2.0 * TEXT_PADDING) / cell.x).floor().max(1.0) as usize;
    let grid = CommandGrid::new(fill, preedit, columns);
    let height = grid.rows() as f32 * cell.y + 2.0 * ROW_PADDING;
    // Not focusable: egui must not take the keyboard from the window.
    let (rect, response) =
        ui.allocate_exact_size(vec2(width, height), Sense::click() - Sense::FOCUSABLE);
    let placed = grid.place(rect.min + vec2(TEXT_PADDING, ROW_PADDING), cell);
    if response
        .hover_pos()
        .is_some_and(|at| placed.hit(at).is_some())
    {
        ui.ctx().set_cursor_icon(CursorIcon::Text);
    }
    let clicked = response
        .interact_pointer_pos()
        .filter(|_| response.clicked())
        .and_then(|at| placed.hit(at));
    paint(
        ui,
        rect,
        &placed,
        &font,
        &palette.ui,
        PopupColors::of(palette),
    );
    (clicked, placed.ime_area())
}

/// The command on the background of the terminal with its values on tags (the active one
/// framed, selected on the selection of the terminal), the text cursor and composition
/// line.
fn paint(
    ui: &Ui,
    rect: Rect,
    placed: &Placed,
    font: &FontId,
    colors: &UiColors,
    terminal: PopupColors,
) {
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect(
        rect,
        CornerRadius::ZERO,
        color(terminal.background),
        Stroke::new(1.0, color(colors.pane_border)),
        StrokeKind::Inside,
    );
    for chip in &placed.chips {
        let stroke = if chip.active {
            Stroke::new(1.0, color(colors.palette_match))
        } else {
            Stroke::NONE
        };
        painter.rect(
            chip.rect,
            CornerRadius::ZERO,
            color(colors.palette_selection_background),
            stroke,
            StrokeKind::Inside,
        );
    }
    for selection in &placed.selection {
        painter.rect_filled(*selection, CornerRadius::ZERO, color(terminal.selection));
    }
    for run in &placed.runs {
        let ink = match run.style {
            RunStyle::Plain => terminal.text,
            // Selected, the text is drawn as the terminal draws selected text.
            RunStyle::Value { selected: true, .. } => terminal.selected_text,
            RunStyle::Value {
                placeholder: true, ..
            } => colors.tab_inactive_text,
            RunStyle::Value { .. } => colors.palette_match,
        };
        painter.text(
            run.pos,
            Align2::LEFT_TOP,
            &run.text,
            font.clone(),
            color(ink),
        );
    }
    painter.rect_filled(placed.caret, CornerRadius::ZERO, color(terminal.text));
    if let Some(composition) = placed.composition {
        painter.rect_filled(composition, CornerRadius::ZERO, color(terminal.text));
    }
}

#[cfg(test)]
mod tests;
