//! Conversion of a [`Frame`] into GPU-ready primitives (pure, no GPU access).

use crate::renderer::frame::FrameCell;
use unicode_width::UnicodeWidthChar;

use std::sync::Arc;

use alacritty_terminal::vte::ansi::{CursorShape, Rgb};

use super::glyphs::{GlyphKey, GridFont, GridSize, is_builtin};
use super::progress_bar::progress_rects;
use crate::i18n::{self, Msg, TerminalMsg};
use crate::platform::notifications::format_duration;
use crate::renderer::frame::{
    self, BookmarkMark, CARD_ALPHA, CARD_SELECTED_ALPHA, Card, CardButton, ExplanationContent,
    Frame, FrameImage, HeaderBar, ScrollBar,
};
use crate::renderer::graphics::{ImageCell, Pixels};
use crate::renderer::rects::{RectInstance, Shape};
use crate::terminal::layout::{BUTTON_COLUMNS, BarButton};
use crate::terminal::layout::{GridLayout, Rect};
use crate::terminal::progress;
use crate::theme::contrast::luminance;
use crate::timeline::Status;
use crate::timeline::explanation::INDENT;
use crate::timeline::fold_animation;

/// A glyph to draw: the character of one cell (or of the banner), anchored at the
/// top-left corner of its cell. Spaces never produce one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlyphInstance {
    /// Cell origin, in pixels. The glyph placement offsets are added by the renderer.
    pub origin: [f32; 2],
    pub key: GlyphKey,
    /// Linear RGBA color (ignored by color glyphs such as emoji).
    pub color: [f32; 4],
}

/// A cell of a [`TextRun`]: its character and linear RGBA color.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RunCell {
    pub c: char,
    pub color: [f32; 4],
}

/// Consecutive cells of a grid row shaped together, so that the font can form its
/// ligatures: one column each, no space, of one style.
#[derive(Debug, Clone, PartialEq)]
pub struct TextRun {
    /// Origin of the first cell, in pixels.
    pub origin: [f32; 2],
    /// Width of a cell, in pixels: the cell `i` starts `i * advance` after `origin`.
    pub advance: f32,
    pub cells: Vec<RunCell>,
    /// Grid font of the pane.
    pub font: GridFont,
    pub bold: bool,
    pub italic: bool,
    /// Cell of the terminal cursor, around which the ligatures are broken.
    pub cursor: Option<usize>,
}

/// A part of an image to draw: a screen rectangle and the texture coordinates of the
/// part of the image it shows.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageQuad {
    /// Top-left corner, in pixels.
    pub position: [f32; 2],
    pub size: [f32; 2],
    /// Texture coordinates (0 to 1) of the top-left and bottom-right corners.
    pub uv: [f32; 4],
    pub pixels: Arc<Pixels>,
}

#[derive(Debug, Clone)]
pub struct Scene {
    /// Clear color (linear or sRGB depending on the target).
    pub clear: [f32; 4],
    /// Rectangles drawn below the glyphs.
    pub under: Vec<RectInstance>,
    /// Rectangles drawn above the glyphs.
    pub over: Vec<RectInstance>,
    /// Images, drawn over `under` and below the glyphs.
    pub images: Vec<ImageQuad>,
    /// Glyphs of the grid cells drawn one by one.
    pub glyphs: Vec<GlyphInstance>,
    /// Runs of grid cells shaped together, with ligatures only.
    pub runs: Vec<TextRun>,
    /// Rectangles drawn after every pane and the interface (hint labels).
    pub overlay_rects: Vec<RectInstance>,
    /// Glyphs drawn after `overlay_rects` (hint labels).
    pub overlay: Vec<GlyphInstance>,
}

fn srgb_to_linear(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Converts a color for a render target, linearizing it when the target is sRGB.
pub fn gpu_color(rgb: Rgb, srgb_target: bool) -> [f32; 4] {
    if srgb_target {
        [
            srgb_to_linear(rgb.r),
            srgb_to_linear(rgb.g),
            srgb_to_linear(rgb.b),
            1.0,
        ]
    } else {
        [
            rgb.r as f32 / 255.0,
            rgb.g as f32 / 255.0,
            rgb.b as f32 / 255.0,
            1.0,
        ]
    }
}

/// `color` (already converted by [`gpu_color`]) with `opacity`, premultiplied as the
/// surface expects: `[r * a, g * a, b * a, a]`. Only the clear color carries the
/// window's background opacity; rects are drawn over it with their own alpha (opaque, except the block cards).
pub fn premultiplied(color: [f32; 4], opacity: f32) -> [f32; 4] {
    let [r, g, b, a] = color;
    let a = a * opacity;
    [r * a, g * a, b * a, a]
}

/// Top and bottom pixel edges of the rows of `card`, the top one unclipped.
fn card_edges(frame: &Frame, layout: &GridLayout, card: &Card) -> (f32, f32) {
    let top = layout.row_top(frame.row_tops[card.rows.start]);
    let bottom = layout.row_top(frame.row_tops[card.rows.end - 1] + 2);
    (top, bottom)
}

/// Corner radius of the block cards.
fn card_radius(layout: &GridLayout) -> f32 {
    (layout.cell.height / 4.0).round()
}

/// Rectangle `[x, y, width, height]` of a card of `frame`, in window pixels.
pub fn card_rect(frame: &Frame, layout: &GridLayout, card: &Card) -> [f32; 4] {
    let (mut top, bottom) = card_edges(frame, layout, card);
    // A card cut by the view top keeps its rounded corners above it.
    if card.clipped_top {
        top -= card_radius(layout);
    }
    let left = layout.grid_left() - layout.card_pad;
    [left, top, layout.card_right() - left, bottom - top]
}

/// Card backgrounds and status stripes, drawn below the cell backgrounds.
fn cards_under(frame: &Frame, layout: &GridLayout, srgb_target: bool) -> Vec<RectInstance> {
    let cell = layout.cell;
    let radius = card_radius(layout);
    let stripe = (cell.width / 6.0).round().max(2.0);
    let mut rects = Vec::new();
    for card in &frame.cards {
        let [left, top, width, height] = card_rect(frame, layout, card);
        let bottom = top + height;
        // The foreground over the background, not an opaque mix: a translucent window
        // background shows through the card.
        let alpha = if card.selected {
            CARD_SELECTED_ALPHA
        } else {
            CARD_ALPHA
        };
        let mut color = gpu_color(frame.block_colors.card_tint, srgb_target);
        color[3] = alpha;
        rects
            .push(RectInstance::new([left, top], [width, bottom - top], color).with_radius(radius));
        // A neutral card only shows its bar under the pointer.
        if card.status.is_some() || card.status_bar_hovered {
            let width = if card.status_bar_hovered {
                layout.margin.max(2.0 * stripe)
            } else {
                stripe
            };
            status_marks(
                &mut rects,
                frame,
                layout,
                (card.status, width),
                (top, bottom),
                srgb_target,
            );
        }
        if let Some(bar) = &card.scroll {
            rects.push(scroll_thumb(frame, layout, bar, stripe, srgb_target));
        }
        if let Some(view) = card.progress {
            // Along the bottom edge, between the rounded corners.
            let band = progress::bottom_band(
                Rect {
                    x: left + radius,
                    y: top,
                    width: (width - 2.0 * radius).max(0.0),
                    height: bottom - top,
                },
                frame.progress_thickness,
            );
            rects.extend(progress_rects(
                band,
                view,
                &frame.progress_colors,
                srgb_target,
            ));
        }
    }
    rects
}

/// The status stripe of a card, `stripe` pixels wide from `top` to `bottom`, dashed on a
/// failed one when `frame.failure_dashes` is set, dim without a status.
fn status_marks(
    rects: &mut Vec<RectInstance>,
    frame: &Frame,
    layout: &GridLayout,
    (status, stripe): (Option<Status>, f32),
    (mut top, bottom): (f32, f32),
    srgb_target: bool,
) {
    let cell = layout.cell;
    let color = status.map_or(frame.block_colors.dim, |status| {
        frame.block_colors.status(status)
    });
    let color = gpu_color(color, srgb_target);
    // Centered in the margin, with round ends.
    let x = layout.content_left() + ((layout.margin - stripe) / 2.0).max(0.0).round();
    let segment = |top: f32, height: f32| {
        RectInstance::new([x, top], [stripe, height], color).with_radius(stripe / 2.0)
    };
    if !(matches!(status, Some(Status::Failure(_))) && frame.failure_dashes) {
        rects.push(segment(top, bottom - top));
        return;
    }
    let dash = (cell.height / 3.0).round().max(1.0);
    let gap = (cell.height / 6.0).round().max(1.0);
    while top < bottom {
        rects.push(segment(top, dash.min(bottom - top)));
        top += dash + gap;
    }
}

/// Scroll indicator of a card: a thin bar with round ends in the card's right padding,
/// in the dim color, beside the output rows (the track), placed and sized after the
/// share of the output shown. Never shorter than it is wide.
fn scroll_thumb(
    frame: &Frame,
    layout: &GridLayout,
    bar: &ScrollBar,
    width: f32,
    srgb_target: bool,
) -> RectInstance {
    let track_top = layout.row_top(frame.row_tops[bar.rows.start]);
    let track_bottom = layout.row_top(frame.row_tops[bar.rows.end - 1] + 2);
    let track = track_bottom - track_top;
    let height = (bar.length * track).round().clamp(width, track);
    let top = (track_top + (bar.start * track).round()).min(track_bottom - height);
    let zone = layout.card_right() - layout.chevron_left();
    let x = layout.chevron_left() + ((zone - width) / 2.0).max(0.0).round();
    RectInstance::new(
        [x, top],
        [width, height],
        gpu_color(frame.block_colors.dim, srgb_target),
    )
    .with_radius(width / 2.0)
}

/// Size of the host label of a card, relative to the grid font of its pane.
const HOST_SCALE: f32 = 0.8;

/// The grid font and cell advance of the host labels.
fn host_font(layout: &GridLayout, font: GridFont) -> (GridFont, f32) {
    let font = GridFont {
        size: GridSize::new(font.size.pixels() * HOST_SCALE),
        ..font
    };
    (font, layout.cell.width * HOST_SCALE)
}

/// The `user@host` label of `card` and its left pixel edge: it ends at the grid edge of
/// the card's first row and is cut at a quarter of the card. None on a card whose first
/// row is off screen, or whose command (exit code, on a header bar) reaches the label.
/// A bookmark name takes the grid edge: the label goes left of it.
fn host_place(
    frame: &Frame,
    layout: &GridLayout,
    card: &Card,
    names: &[NameTag],
) -> Option<(f32, Vec<char>)> {
    if card.clipped_top
        || frame
            .explanations
            .iter()
            .any(|row| row.row == card.rows.start)
    {
        return None;
    }
    let advance = layout.cell.width * HOST_SCALE;
    let card_width = layout.card_right() - (layout.grid_left() - layout.card_pad);
    let max_chars = (card_width / 4.0 / advance) as usize;
    let mut label: Vec<char> = card.host.as_deref()?.chars().collect();
    if label.len() > max_chars {
        label.truncate(max_chars.checked_sub(1)?);
        label.push('…');
    }
    let line = card.rows.start;
    let used = used_columns(frame, card);
    let columns = frame.rows[line].len();
    let taken = card.right_columns(columns);
    let right = names.iter().find(|tag| tag.line == line).map_or_else(
        || layout.grid_right() - taken as f32 * layout.cell.width,
        |tag| layout.cell_x(tag.column.saturating_sub(1)),
    );
    let x = right - label.len() as f32 * advance;
    let badge_end = badge_place(frame, line, names)
        .map_or(0, |badge| badge.column + frame::badge_width(&badge.label));
    (layout.cell_x(used.max(badge_end)) <= x).then_some((x, label))
}

/// Columns taken by the content of the first row of `card`: its text, or what its
/// header bar never drops.
fn used_columns(frame: &Frame, card: &Card) -> usize {
    let cells = &frame.rows[card.rows.start];
    frame::summary_column(cells.iter().map(|c| c.c == ' ' && !c.spacer))
        .max(card.bar.map_or(0, HeaderBar::reserved))
}

/// `user@host` labels of the cards of remote blocks: small dim text, see [`host_place`].
fn host_labels(
    frame: &Frame,
    layout: &GridLayout,
    font: GridFont,
    names: &[NameTag],
    srgb_target: bool,
) -> Vec<GlyphInstance> {
    let (font, advance) = host_font(layout, font);
    let color = gpu_color(frame.block_colors.dim, srgb_target);
    let mut glyphs = Vec::new();
    for card in &frame.cards {
        let Some((x, label)) = host_place(frame, layout, card, names) else {
            continue;
        };
        let top = layout.row_top(frame.row_tops[card.rows.start]);
        let y = top + (layout.cell.height * (1.0 - HOST_SCALE) / 2.0).round();
        glyphs.extend(label.iter().enumerate().map(|(index, &c)| GlyphInstance {
            origin: [x + index as f32 * advance, y],
            key: GlyphKey::grid(c, font, false, false),
            color,
        }));
    }
    glyphs
}

/// Columns left between two elements of a header bar, and before what stands on its
/// right.
const BAR_GAP: usize = 2;

/// Header bars, from the left of the grid: the exit code in the failure color, then the
/// duration and the start time in the dim color. The buttons, the bookmark name and the
/// host take the right end: the start time goes when it would reach them, then the duration, the exit
/// code always stays.
fn bar_glyphs(
    frame: &Frame,
    layout: &GridLayout,
    font: GridFont,
    names: &[NameTag],
    srgb_target: bool,
) -> Vec<GlyphInstance> {
    let mut glyphs = Vec::new();
    for card in &frame.cards {
        let Some(bar) = card.bar else {
            continue;
        };
        let line = card.rows.start;
        let y = layout.row_top(frame.row_tops[line]);
        let mut push = |start: usize, text: &str, color: Rgb| {
            let color = gpu_color(color, srgb_target);
            let mut column = start;
            for c in text.chars() {
                // The times of some languages hold narrow or unbreakable spaces.
                if !c.is_whitespace() {
                    glyphs.push(GlyphInstance {
                        origin: [layout.cell_x(column), y],
                        key: GlyphKey::grid(c, font, false, false),
                        color,
                    });
                }
                column += c.width().unwrap_or(0);
            }
        };
        let mut column = 0;
        if let Some(code) = bar.exit_label() {
            push(0, &code, frame.block_colors.failure);
            column = bar.reserved() + BAR_GAP;
        }
        // In place of the exit code it does not have.
        let interrupted = bar.interrupted.then(|| {
            let msg = Msg::Terminal(TerminalMsg::HistoryWindowInterrupted);
            i18n::text(frame.lang, &msg).into_string()
        });
        let name = names
            .iter()
            .find(|tag| tag.line == line)
            .map(|tag| tag.column.saturating_sub(BAR_GAP));
        let host = host_place(frame, layout, card, names).map(|(x, _)| {
            let columns = ((x - layout.grid_left()) / layout.cell.width).max(0.0) as usize;
            columns.saturating_sub(BAR_GAP)
        });
        let limit = [name, host].into_iter().flatten().fold(
            frame.rows[line].len() - card.right_columns(frame.rows[line].len()),
            usize::min,
        );
        let duration = bar
            .duration
            .map(|duration| format_duration(duration, frame.lang).to_string());
        let start = bar
            .start
            .and_then(|start| i18n::format_start_time(frame.lang, start.at, start.today));
        // Most important first: what does not fit is left out with all that follows.
        let interrupted = interrupted.map(|text| (text, frame.block_colors.failure));
        let watching = bar.watching.then(|| {
            let msg = Msg::Terminal(TerminalMsg::WatchIndicator);
            let text = i18n::text(frame.lang, &msg).into_string();
            (text, frame.block_colors.running)
        });
        let dim = [duration, start].into_iter().flatten();
        let dim = dim.map(|text| (text, frame.block_colors.dim));
        for (text, color) in watching.into_iter().chain(interrupted).chain(dim) {
            let width: usize = text.chars().filter_map(UnicodeWidthChar::width).sum();
            if column + width > limit {
                break;
            }
            push(column, &text, color);
            column += width + BAR_GAP;
        }
    }
    glyphs
}

/// The bookmark name of a card, placed on its first row.
struct NameTag {
    line: usize,
    column: usize,
    text: String,
}

/// The bookmark names shown on the cards, see [`frame::name_label`].
fn name_tags(frame: &Frame) -> Vec<NameTag> {
    frame
        .cards
        .iter()
        .filter_map(|card| {
            let Some(BookmarkMark::Set { name: Some(name) }) = &card.bookmark else {
                return None;
            };
            let line = card.rows.start;
            let cells = frame.rows.get(line)?;
            let columns = cells.len() - card.right_columns(cells.len());
            let (column, text) = frame::name_label(name, used_columns(frame, card), columns)?;
            Some(NameTag { line, column, text })
        })
        .collect()
}

/// Where the structured view label of a row goes.
struct PlacedBadge {
    column: usize,
    /// The label covers text of the row.
    solid: bool,
    label: String,
}

/// The structured view label of view row `line`, placed after its text, left of the
/// bookmark name.
fn badge_place(frame: &Frame, line: usize, names: &[NameTag]) -> Option<PlacedBadge> {
    let (label, shown) = frame::labels(*frame.decorations.get(line)?, frame.lang);
    if shown.is_empty() {
        return None;
    }
    let cells = frame.rows.get(line)?;
    let used = frame::summary_column(cells.iter().map(|c| c.c == ' ' && !c.spacer));
    let right = frame
        .cards
        .iter()
        .find(|card| card.rows.start == line)
        .map_or(0, |card| card.right_columns(cells.len()));
    let limit = names
        .iter()
        .find(|tag| tag.line == line)
        .map_or(cells.len() - right, |tag| tag.column.saturating_sub(1));
    let (column, solid) = frame::badge_column(used, frame::badge_width(&label), limit);
    Some(PlacedBadge {
        column,
        solid,
        label,
    })
}

/// `cells` with those under the name starting at `column`, and the one before, emptied:
/// only the card shows behind the name.
fn cleared_for_name(cells: &[FrameCell], column: usize, background: Rgb) -> Vec<FrameCell> {
    let mut cells = cells.to_vec();
    let start = column.saturating_sub(1);
    // A wide character cut in two goes as a whole.
    let start = start - usize::from(start > 0 && cells.get(start).is_some_and(|c| c.spacer));
    for cell in cells.iter_mut().skip(start) {
        let fg = cell.fg;
        *cell = FrameCell::blank(fg, background);
    }
    cells
}

/// `cells` with those under a checkbox starting at `column` emptied, for a card without
/// a header bar, whose checkbox covers the end of its first row.
fn cleared_for_checkbox(cells: &[FrameCell], column: usize, background: Rgb) -> Vec<FrameCell> {
    let mut cells = cells.to_vec();
    // A wide character cut in two goes as a whole.
    let start = column - usize::from(column > 0 && cells.get(column).is_some_and(|c| c.spacer));
    for cell in cells.iter_mut().skip(start) {
        let fg = cell.fg;
        *cell = FrameCell::blank(fg, background);
    }
    cells
}

/// Checkboxes of the cards, centered in their columns: a rounded square, outlined, or
/// filled with a check mark on a selected block, over a faint background under the
/// pointer.
fn checkboxes(frame: &Frame, layout: &GridLayout, srgb_target: bool) -> Vec<RectInstance> {
    let width = BUTTON_COLUMNS as f32 * layout.cell.width;
    let side = (layout.cell.height * 0.7).min(width - 4.0).round();
    let stroke = (layout.cell.height / 16.0).max(1.2);
    let mut rects = Vec::new();
    for card in &frame.cards {
        let Some(checkbox) = card.checkbox else {
            continue;
        };
        let top = layout.row_top(frame.row_tops[card.rows.start]);
        let left = layout.cell_x(checkbox.column);
        let color = gpu_color(control_color(frame, card), srgb_target);
        if checkbox.hovered {
            rects.push(button_background(layout, left, top, color));
        }
        let x = (left + (width - side) / 2.0).round();
        let y = (top + (layout.cell.height - side) / 2.0).round();
        let square = RectInstance::new([x, y], [side, side], color);
        rects.push(square.checkbox(stroke, card.selected));
    }
    rects
}

/// The faint background of the header bar button or checkbox under the pointer, its
/// left edge at `left`, on the row starting at `top`.
fn button_background(
    layout: &GridLayout,
    left: f32,
    top: f32,
    mut color: [f32; 4],
) -> RectInstance {
    color[3] = BUTTON_HOVER_ALPHA;
    let width = BUTTON_COLUMNS as f32 * layout.cell.width;
    RectInstance::new(
        [left.round(), top],
        [width.round(), layout.cell.height],
        color,
    )
    .with_radius((layout.cell.height / 4.0).round())
}

/// Glyphs of the bookmark names, in the grid font.
fn name_glyphs(
    frame: &Frame,
    layout: &GridLayout,
    font: GridFont,
    tags: &[NameTag],
    srgb_target: bool,
) -> Vec<GlyphInstance> {
    let mut glyphs = Vec::new();
    for tag in tags {
        let Some(card) = frame.cards.iter().find(|c| c.rows.start == tag.line) else {
            continue;
        };
        let color = gpu_color(control_color(frame, card), srgb_target);
        let y = layout.row_top(frame.row_tops[tag.line]);
        let mut column = tag.column;
        for c in tag.text.chars() {
            let width = c.width().unwrap_or(0);
            if width > 0 && c != ' ' {
                glyphs.push(GlyphInstance {
                    origin: [layout.cell_x(column), y],
                    key: GlyphKey::grid(c, font, false, false),
                    color,
                });
            }
            column += width;
        }
    }
    glyphs
}

/// Color of the controls of `card`: its status color.
fn control_color(frame: &Frame, card: &Card) -> Rgb {
    match card.status {
        None | Some(Status::Unknown | Status::Cancelled | Status::Empty) => frame.block_colors.dim,
        Some(status) => frame.block_colors.status(status),
    }
}

/// Bookmark icons, drawn left of the chevrons on the card's first row: a ribbon, filled
/// on a marked block and outlined where marking is offered.
fn bookmarks(frame: &Frame, layout: &GridLayout, srgb_target: bool) -> Vec<RectInstance> {
    let width = (layout.bookmark_width * 0.65).round();
    let height = (layout.bookmark_width * 0.9).round();
    let stroke = (layout.cell.height / 12.0).max(1.0);
    let center_x = layout.grid_right() + layout.card_pad + layout.bookmark_width / 2.0;
    let mut rects = Vec::new();
    for card in &frame.cards {
        let Some(mark) = &card.bookmark else {
            continue;
        };
        let (top, _) = card_edges(frame, layout, card);
        let center_y = top + layout.cell.height / 2.0;
        let icon = RectInstance::new(
            [
                (center_x - width / 2.0).round(),
                (center_y - height / 2.0).round(),
            ],
            [width, height],
            gpu_color(control_color(frame, card), srgb_target),
        );
        rects.push(match mark {
            BookmarkMark::Set { .. } => icon.bookmark(0.0),
            BookmarkMark::Offered => icon.bookmark(stroke),
        });
    }
    rects
}

/// Fold chevrons, drawn above the glyphs: a stroke in the status color, centered in
/// the right card padding of the card's first row, bent into a V pointing down
/// (unfolded) or up (folded), and through a straight line while the fold changes.
fn chevrons(frame: &Frame, layout: &GridLayout, srgb_target: bool) -> Vec<RectInstance> {
    let width = layout.chevron_width;
    let stroke = (layout.cell.height / 10.0).max(1.5);
    let height = (width * 0.35).round() + stroke;
    let center_x = (layout.chevron_left() + layout.card_right()) / 2.0;
    let mut rects = Vec::new();
    for card in &frame.cards {
        let Some(fold) = card.chevron else {
            continue;
        };
        let (top, _) = card_edges(frame, layout, card);
        let center_y = top + layout.cell.height / 2.0;
        let color = control_color(frame, card);
        rects.push(
            RectInstance::new(
                [center_x - width / 2.0, center_y - height / 2.0],
                [width, height],
                gpu_color(color, srgb_target),
            )
            .chevron(stroke, fold_animation::bend(fold, card.fold_progress)),
        );
    }
    rects
}

/// Opacity of the background of the header bar button under the pointer.
const BUTTON_HOVER_ALPHA: f32 = 0.2;

/// Buttons of the header bar of the hovered card, in the color of its other controls:
/// each icon centered in its columns, over a faint background under the pointer.
fn bar_buttons(frame: &Frame, layout: &GridLayout, srgb_target: bool) -> Vec<RectInstance> {
    let width = BUTTON_COLUMNS as f32 * layout.cell.width;
    let side = (layout.cell.height * 0.75).min(width - 4.0).round();
    let stroke = (layout.cell.height / 16.0).max(1.2);
    let mut rects = Vec::new();
    for card in &frame.cards {
        let Some(buttons) = card.buttons else {
            continue;
        };
        let top = layout.row_top(frame.row_tops[card.rows.start]);
        let color = gpu_color(control_color(frame, card), srgb_target);
        for (index, button) in buttons.shown.right_to_left().enumerate() {
            let left = layout.bar_button_left(index + usize::from(buttons.shown.before_checkbox));
            let disabled = button == BarButton::Rerun && buttons.rerun_disabled;
            if buttons.hovered == Some(button) && !disabled {
                rects.push(button_background(layout, left, top, color));
            }
            let x = (left + (width - side) / 2.0).round();
            let y = (top + (layout.cell.height - side) / 2.0).round();
            let icon = RectInstance::new([x, y], [side, side], color);
            match button {
                BarButton::StopWatch => {
                    let stop = (side * 0.6).round();
                    let inset = ((side - stop) / 2.0).round();
                    rects.push(RectInstance::new(
                        [x + inset, y + inset],
                        [stop, stop],
                        gpu_color(frame.block_colors.running, srgb_target),
                    ));
                }
                BarButton::Rerun => {
                    let mut color = icon.color;
                    if disabled {
                        color[3] *= DISABLED_ALPHA;
                    }
                    let faded = RectInstance::new(icon.position, icon.size, color);
                    rects.push(faded.rerun_icon(stroke));
                }
                BarButton::CopyCommand => {
                    rects.push(icon.copy_icon(Shape::CopyCommand, stroke));
                }
                BarButton::CopyOutput => rects.push(icon.copy_icon(Shape::CopyOutput, stroke)),
                BarButton::Menu => {
                    let dot = (side / 5.0).round().max(2.0);
                    let middle = (y + (side - dot) / 2.0).round();
                    rects.extend([0.0, 1.0, 2.0].map(|step| {
                        let dot_x = (x + step * (side - dot) / 2.0).round();
                        RectInstance::new([dot_x, middle], [dot, dot], color).with_radius(dot / 2.0)
                    }));
                }
            }
        }
    }
    rects
}

/// Opacity of the icon of a button which cannot act.
const DISABLED_ALPHA: f32 = 0.35;

/// Opacity of the disc behind the assistant and reconnect buttons, at rest and under
/// the pointer.
const CARD_BUTTON_ALPHA: f32 = 0.12;
const CARD_BUTTON_HOVER_ALPHA: f32 = 0.35;

/// The side of the disc of a button in the chevron's column, and the column's center.
fn card_button_zone(layout: &GridLayout) -> (f32, f32) {
    let zone = layout.card_right() - layout.chevron_left();
    let side = zone.min(layout.cell.height);
    (side, layout.chevron_left() + zone / 2.0)
}

/// The faint disc of `button`, in `color`, stronger under the pointer.
fn card_button_disc(
    layout: &GridLayout,
    top: f32,
    button: CardButton,
    mut color: [f32; 4],
) -> RectInstance {
    let (side, center_x) = card_button_zone(layout);
    color[3] = if button.hovered {
        CARD_BUTTON_HOVER_ALPHA
    } else {
        CARD_BUTTON_ALPHA
    };
    RectInstance::new(
        [
            (center_x - side / 2.0).round(),
            (top + (layout.cell.height - side) / 2.0).round(),
        ],
        [side.round(), side.round()],
        color,
    )
    .with_radius((side / 2.0).round())
}

/// Assistant buttons: a `?` over a faint disc of the status color, centered in the
/// chevron's column.
fn assistant_buttons(
    frame: &Frame,
    layout: &GridLayout,
    font: GridFont,
    srgb_target: bool,
) -> (Vec<RectInstance>, Vec<GlyphInstance>) {
    let (_, center_x) = card_button_zone(layout);
    let mut discs = Vec::new();
    let mut marks = Vec::new();
    for card in &frame.cards {
        let Some(button) = card.assistant else {
            continue;
        };
        let top = layout.row_top(frame.row_tops[button.row]);
        let color = gpu_color(control_color(frame, card), srgb_target);
        marks.push(GlyphInstance {
            origin: [(center_x - layout.cell.width / 2.0).round(), top],
            key: GlyphKey::grid('?', font, true, false),
            color,
        });
        discs.push(card_button_disc(layout, top, button, color));
    }
    (discs, marks)
}

/// Reconnect buttons: the circular arrow of Rerun over the same disc as the assistant
/// button.
fn reconnect_buttons(frame: &Frame, layout: &GridLayout, srgb_target: bool) -> Vec<RectInstance> {
    let (disc, center_x) = card_button_zone(layout);
    let side = (disc * 0.7).round();
    let stroke = (layout.cell.height / 16.0).max(1.2);
    let mut rects = Vec::new();
    for card in &frame.cards {
        let Some(button) = card.reconnect else {
            continue;
        };
        let top = layout.row_top(frame.row_tops[button.row]);
        let color = gpu_color(control_color(frame, card), srgb_target);
        rects.push(card_button_disc(layout, top, button, color));
        let icon = RectInstance::new(
            [
                (center_x - side / 2.0).round(),
                (top + (layout.cell.height - side) / 2.0).round(),
            ],
            [side, side],
            color,
        );
        rects.push(icon.rerun_icon(stroke));
    }
    rects
}

/// Opacity of the panel behind a failure explanation, in the failure color, on a dark
/// and on a light background: a pale tint all but vanishes into a light one.
const EXPLANATION_ALPHA: f32 = 0.035;
const EXPLANATION_LIGHT_ALPHA: f32 = 0.28;
/// Below this luminance the foreground is dark: the background is light.
const DARK_FOREGROUND_LUMINANCE: f64 = 0.18;
/// Opacity of the buttons of an explanation, in the foreground color: at rest, under
/// the pointer, and while they cannot be pressed.
const PILL_ALPHA: f32 = 0.14;
const PILL_HOVER_ALPHA: f32 = 0.3;
const PILL_DISABLED_ALPHA: f32 = 0.06;

/// The failure explanation: a tinted panel with an accent bar on its left, the text and
/// the suggested command in the foreground color, and its buttons as pills, faint and
/// dim while they cannot be pressed.
fn explanations(
    frame: &Frame,
    layout: &GridLayout,
    font: GridFont,
    srgb_target: bool,
) -> (Vec<RectInstance>, Vec<GlyphInstance>) {
    let mut rects = Vec::new();
    let mut glyphs = Vec::new();
    let (Some(first), Some(last)) = (frame.explanations.first(), frame.explanations.last()) else {
        return (rects, glyphs);
    };
    let cell = layout.cell;
    let top = layout.row_top(frame.row_tops[first.row]);
    let bottom = layout.row_top(frame.row_tops[last.row] + 2);
    let radius = card_radius(layout);
    let mut panel = gpu_color(frame.block_colors.failure, srgb_target);
    let accent = (cell.width / 6.0).round().max(2.0);
    rects.push(
        RectInstance::new([layout.grid_left(), top], [accent, bottom - top], panel)
            .with_radius(accent / 2.0),
    );
    panel[3] = if luminance(frame.block_colors.card_tint) < DARK_FOREGROUND_LUMINANCE {
        EXPLANATION_LIGHT_ALPHA
    } else {
        EXPLANATION_ALPHA
    };
    rects.push(
        RectInstance::new(
            [layout.grid_left(), top],
            [layout.grid_right() - layout.grid_left(), bottom - top],
            panel,
        )
        .with_radius(radius),
    );

    let foreground = gpu_color(frame.block_colors.card_tint, srgb_target);
    let dim = gpu_color(frame.block_colors.dim, srgb_target);
    let mut write = |text: &str, column: usize, y: f32, bold: bool, color: [f32; 4]| {
        let mut column = column;
        for c in text.chars() {
            let width = c.width().unwrap_or(0);
            if width > 0 && c != ' ' {
                glyphs.push(GlyphInstance {
                    origin: [layout.cell_x(column), y],
                    key: GlyphKey::grid(c, font, bold, false),
                    color,
                });
            }
            column += width;
        }
    };
    for row in &frame.explanations {
        let y = layout.row_top(frame.row_tops[row.row]);
        match &row.content {
            ExplanationContent::Text(text) => write(text, INDENT, y, false, foreground),
            ExplanationContent::Command {
                command,
                enabled,
                hovered,
            } => {
                write(&command.shown, INDENT, y, true, foreground);
                for button in &command.buttons {
                    let mut pill = foreground;
                    pill[3] = match (*enabled, *hovered == Some(button.kind)) {
                        (false, _) => PILL_DISABLED_ALPHA,
                        (true, false) => PILL_ALPHA,
                        (true, true) => PILL_HOVER_ALPHA,
                    };
                    rects.push(
                        RectInstance::new(
                            [layout.cell_x(button.column), y + 1.0],
                            [button.width as f32 * cell.width, cell.height - 2.0],
                            pill,
                        )
                        .with_radius(radius),
                    );
                    // One column of padding inside the pill.
                    write(
                        &button.label,
                        button.column + 1,
                        y,
                        false,
                        if *enabled { foreground } else { dim },
                    );
                }
            }
        }
    }
    (rects, glyphs)
}

/// Quads of the image cells of `cells`, frame row `line`: one per run of cells showing
/// consecutive columns of one row of one placement. The image is scaled to fit its
/// placement's box of cells, keeping its aspect ratio, and centered in it; each quad
/// shows the part of the image that falls in its cells.
fn image_quads(
    frame: &Frame,
    layout: &GridLayout,
    line: usize,
    cells: &[frame::FrameCell],
) -> Vec<ImageQuad> {
    let cell_size = layout.cell;
    let y = layout.row_top(frame.row_tops[line]);
    let mut quads = Vec::new();
    let mut column = 0;
    while column < cells.len() {
        let Some(first) = cells[column].image else {
            column += 1;
            continue;
        };
        let start = column;
        column += 1;
        let continues = |cell: Option<ImageCell>, offset: usize| {
            cell.is_some_and(|cell| {
                cell.image == first.image
                    && cell.placement == first.placement
                    && cell.row == first.row
                    && cell.col == first.col + offset as u32
            })
        };
        while column < cells.len() && continues(cells[column].image, column - start) {
            column += 1;
        }
        let Some(image) = frame
            .images
            .iter()
            .find(|image| image.image == first.image && image.placement == first.placement)
        else {
            continue;
        };
        let run = first.col..first.col + (column - start) as u32;
        if let Some(quad) = image_quad(image, cell_size.width, cell_size.height, first.row, run) {
            let x = layout.cell_x(start);
            quads.push(ImageQuad {
                position: [x + quad.0[0], y + quad.0[1]],
                ..quad.1
            });
        }
    }
    quads
}

/// The part of `image` shown by the cells `cols` of row `row` of its box: its offset
/// from the top-left corner of the first cell, and the quad (position left at 0).
/// `None` when the image does not reach these cells.
fn image_quad(
    image: &FrameImage,
    cell_width: f32,
    cell_height: f32,
    row: u32,
    cols: std::ops::Range<u32>,
) -> Option<([f32; 2], ImageQuad)> {
    let source = image.source;
    let (box_width, box_height) = (
        image.cols as f32 * cell_width,
        image.rows as f32 * cell_height,
    );
    let scale = (box_width / source.width as f32).min(box_height / source.height as f32);
    let (width, height) = (source.width as f32 * scale, source.height as f32 * scale);
    // The image, inside the box.
    let left = (box_width - width) / 2.0;
    let top = (box_height - height) / 2.0;
    // The cells, inside the box.
    let cells_left = cols.start as f32 * cell_width;
    let cells_top = row as f32 * cell_height;
    let cells_right = cols.end as f32 * cell_width;
    let cells_bottom = cells_top + cell_height;

    let x0 = left.max(cells_left);
    let y0 = top.max(cells_top);
    let x1 = (left + width).min(cells_right);
    let y1 = (top + height).min(cells_bottom);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let (image_width, image_height) = (image.pixels.width as f32, image.pixels.height as f32);
    let u = |x: f32| (source.x as f32 + (x - left) / scale) / image_width;
    let v = |y: f32| (source.y as f32 + (y - top) / scale) / image_height;
    Some((
        [x0 - cells_left, y0 - cells_top],
        ImageQuad {
            position: [0.0, 0.0],
            size: [x1 - x0, y1 - y0],
            uv: [u(x0), v(y0), u(x1), v(y1)],
            pixels: image.pixels.clone(),
        },
    ))
}

/// How the grid text of a pane is drawn.
#[derive(Debug, Clone, Copy)]
struct GridText {
    /// Grid font of the pane.
    font: GridFont,
    /// Width of a cell, in pixels.
    advance: f32,
    srgb_target: bool,
}

/// The glyph of the grid cell `c` at `origin`.
fn cell_glyph(c: &frame::FrameCell, origin: [f32; 2], text: GridText) -> GlyphInstance {
    GlyphInstance {
        origin,
        key: GlyphKey::grid(c.c, text.font, c.bold, c.italic),
        color: gpu_color(c.fg, text.srgb_target),
    }
}

/// Whether the cell `column` of `cells` can be part of a [`TextRun`]: a drawn character
/// of one column, outside images, that the font draws.
fn runnable(cells: &[frame::FrameCell], column: usize) -> bool {
    let c = &cells[column];
    !c.spacer
        && c.c != ' '
        && c.image.is_none()
        && !is_builtin(c.c)
        && !cells.get(column + 1).is_some_and(|next| next.spacer)
}

/// Whether two cells have the same style, so that they belong to the same run. With
/// `colors` false, only the attributes are compared: the colors of the block cursor's
/// cell are baked by the cursor, which does not cut the run.
fn same_style(a: &frame::FrameCell, b: &frame::FrameCell, colors: bool) -> bool {
    (a.bold, a.italic, a.underline, a.strikeout) == (b.bold, b.italic, b.underline, b.strikeout)
        && (!colors || (a.fg, a.bg) == (b.fg, b.bg))
}

/// Glyphs of the row `cells` starting at `origin`, with ligatures: maximal runs of
/// runnable cells of one style go to `runs`, the other drawn cells (and the runs of a
/// single cell) to `glyphs`, one each. The column `cursor` holds the terminal cursor:
/// its colors are left out of the style comparison, and its run records it.
fn push_runs(
    text: GridText,
    origin: [f32; 2],
    cells: &[frame::FrameCell],
    cursor: Option<usize>,
    glyphs: &mut Vec<GlyphInstance>,
    runs: &mut Vec<TextRun>,
) {
    let x = |column: usize| origin[0] + column as f32 * text.advance;
    let mut column = 0;
    while column < cells.len() {
        let c = &cells[column];
        if !runnable(cells, column) {
            if !c.spacer && c.c != ' ' {
                glyphs.push(cell_glyph(c, [x(column), origin[1]], text));
            }
            column += 1;
            continue;
        }
        let start = column;
        // The first cell of the run outside the cursor, whose colors the others match.
        let mut reference = (cursor != Some(start)).then_some(c);
        column += 1;
        while column < cells.len() && runnable(cells, column) {
            let next = &cells[column];
            let fits = match reference {
                _ if cursor == Some(column) => same_style(c, next, false),
                Some(reference) => same_style(reference, next, true),
                None => same_style(c, next, false),
            };
            if !fits {
                break;
            }
            if cursor != Some(column) {
                reference.get_or_insert(next);
            }
            column += 1;
        }
        if column - start == 1 {
            glyphs.push(cell_glyph(c, [x(start), origin[1]], text));
            continue;
        }
        runs.push(TextRun {
            origin: [x(start), origin[1]],
            advance: text.advance,
            cells: cells[start..column]
                .iter()
                .map(|cell| RunCell {
                    c: cell.c,
                    color: gpu_color(cell.fg, text.srgb_target),
                })
                .collect(),
            font: text.font,
            bold: c.bold,
            italic: c.italic,
            cursor: cursor
                .filter(|cursor| (start..column).contains(cursor))
                .map(|cursor| cursor - start),
        });
    }
}

/// Who draws the cursor of a pane.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum CursorPaint {
    /// The scene.
    #[default]
    Scene,
    /// A cursor effect: its shape is left out of the scene, and the block baked into
    /// the cell is shown at `block_opacity`.
    Effect { block_opacity: f32 },
}

/// The scene of `frame`, its grid drawn with the grid font `font`. With `ligatures`, the
/// grid cells are grouped into [`TextRun`]s shaped together; otherwise each cell is drawn
/// on its own.
#[expect(
    clippy::too_many_lines,
    reason = "scene elements are appended in drawing order"
)]
pub fn build(
    frame: &Frame,
    layout: &GridLayout,
    font: GridFont,
    srgb_target: bool,
    ligatures: bool,
    cursor_paint: CursorPaint,
) -> Scene {
    let faded = match cursor_paint {
        CursorPaint::Effect { block_opacity } if block_opacity < 1.0 => {
            frame.faded_block(block_opacity)
        }
        _ => None,
    };
    let cell = layout.cell;
    let text = GridText {
        font,
        advance: cell.width,
        srgb_target,
    };
    let thickness = (cell.height / 16.0).round().max(1.0);
    let mut under = cards_under(frame, layout, srgb_target);
    let mut over = Vec::new();
    let mut glyphs = Vec::new();
    let mut runs = Vec::new();
    let mut images = Vec::new();

    let names = name_tags(frame);
    for (line, cells) in frame.rows.iter().enumerate() {
        let cells = match &faded {
            Some((faded_line, row)) if *faded_line == line => row,
            _ => cells,
        };
        let cleared = names
            .iter()
            .find(|tag| tag.line == line)
            .map(|tag| cleared_for_name(cells, tag.column, frame.background));
        let cells = cleared.as_deref().unwrap_or(cells);
        // Without a header bar, the checkbox covers the end of the first row.
        let under_checkbox = frame
            .cards
            .iter()
            .find(|card| card.rows.start == line && card.bar.is_none())
            .and_then(|card| card.checkbox)
            .map(|checkbox| cleared_for_checkbox(cells, checkbox.column, frame.background));
        let cells = under_checkbox.as_deref().unwrap_or(cells);
        // A badge over the text of a full row takes its place.
        let badge = badge_place(frame, line, &names);
        let under_badge = badge
            .as_ref()
            .filter(|badge| badge.solid)
            .map(|badge| cleared_for_name(cells, badge.column, frame.background));
        let cells = under_badge.as_deref().unwrap_or(cells);
        let y = layout.row_top(frame.row_tops[line]);
        if let Some(badge) = &badge {
            let color = gpu_color(frame.block_colors.dim, srgb_target);
            for (column, c) in (badge.column..cells.len()).zip(badge.label.chars()) {
                if c != ' ' {
                    glyphs.push(GlyphInstance {
                        origin: [layout.cell_x(column), y],
                        key: GlyphKey::grid(c, font, false, false),
                        color,
                    });
                }
            }
        }
        if !frame.images.is_empty() {
            images.extend(image_quads(frame, layout, line, cells));
        }
        // Backgrounds: merge consecutive cells with the same non-default color.
        let mut column = 0;
        while column < cells.len() {
            let bg = cells[column].bg;
            let start = column;
            while column < cells.len() && cells[column].bg == bg {
                column += 1;
            }
            if bg != frame.background {
                let x = layout.cell_x(start);
                under.push(RectInstance::new(
                    [x, y],
                    [(column - start) as f32 * cell.width, cell.height],
                    gpu_color(bg, srgb_target),
                ));
            }
        }

        // Hidden-rows summary in dim text after the row's content, cut at the grid edge.
        let decoration = frame.decorations.get(line).copied().unwrap_or_default();
        if let Some(hidden) = decoration.summary {
            let label = i18n::text(
                frame.lang,
                &Msg::Terminal(TerminalMsg::LinesHidden { rows: hidden }),
            );
            let start = frame::summary_column(cells.iter().map(|c| c.c == ' ' && !c.spacer));
            let color = gpu_color(frame.block_colors.dim, srgb_target);
            for (column, c) in (start..cells.len()).zip(label.chars()) {
                if c != ' ' {
                    let x = layout.cell_x(column);
                    glyphs.push(GlyphInstance {
                        origin: [x, y],
                        key: GlyphKey::grid(c, font, false, false),
                        color,
                    });
                }
            }
        }

        // Decorations.
        for (column, c) in cells.iter().enumerate() {
            let x = layout.cell_x(column);
            let color = gpu_color(c.fg, srgb_target);
            if c.underline {
                over.push(RectInstance::new(
                    [x, y + cell.height - 2.0 * thickness],
                    [cell.width, thickness],
                    color,
                ));
            }
            if c.strikeout {
                over.push(RectInstance::new(
                    [x, y + (cell.height - thickness) / 2.0],
                    [cell.width, thickness],
                    color,
                ));
            }
        }

        if ligatures {
            push_runs(
                text,
                [layout.cell_x(0), y],
                cells,
                frame
                    .ligature_break
                    .filter(|(cursor_line, _)| *cursor_line == line)
                    .map(|(_, column)| column),
                &mut glyphs,
                &mut runs,
            );
        } else {
            // Glyphs: one per drawn cell. A wide character is drawn once, from its first
            // cell; its spacer draws nothing.
            for (column, c) in cells.iter().enumerate() {
                if c.spacer || c.c == ' ' {
                    continue;
                }
                glyphs.push(cell_glyph(c, [layout.cell_x(column), y], text));
            }
        }
    }

    let (panels, text) = explanations(frame, layout, font, srgb_target);
    under.extend(panels);
    glyphs.extend(text);
    over.extend(chevrons(frame, layout, srgb_target));
    over.extend(bookmarks(frame, layout, srgb_target));
    over.extend(bar_buttons(frame, layout, srgb_target));
    over.extend(checkboxes(frame, layout, srgb_target));
    let (discs, marks) = assistant_buttons(frame, layout, font, srgb_target);
    over.extend(discs);
    over.extend(reconnect_buttons(frame, layout, srgb_target));
    glyphs.extend(marks);
    glyphs.extend(name_glyphs(frame, layout, font, &names, srgb_target));
    glyphs.extend(host_labels(frame, layout, font, &names, srgb_target));
    glyphs.extend(bar_glyphs(frame, layout, font, &names, srgb_target));

    if let Some(cursor) = frame.cursor.filter(|_| cursor_paint == CursorPaint::Scene) {
        let (x, y) = (
            layout.cell_x(cursor.column),
            layout.row_top(frame.row_tops[cursor.line]),
        );
        let color = gpu_color(cursor.color, srgb_target);
        let beam = (cell.width / 8.0).round().max(2.0);
        let rect = |position: [f32; 2], size: [f32; 2]| RectInstance::new(position, size, color);
        match cursor.shape {
            CursorShape::Beam => over.push(rect([x, y], [beam, cell.height])),
            CursorShape::Underline => {
                over.push(rect([x, y + cell.height - beam], [cell.width, beam]))
            }
            CursorShape::HollowBlock | CursorShape::Block => {
                over.push(rect([x, y], [cell.width, thickness]));
                over.push(rect(
                    [x, y + cell.height - thickness],
                    [cell.width, thickness],
                ));
                over.push(rect([x, y], [thickness, cell.height]));
                over.push(rect(
                    [x + cell.width - thickness, y],
                    [thickness, cell.height],
                ));
            }
            CursorShape::Hidden => {}
        }
    }

    let mut overlay_rects = Vec::new();
    let mut overlay = Vec::new();

    // The labels of the hint mode, over the cells and the margin of the pane.
    for badge in &frame.badges {
        let Some(&units) = frame.row_tops.get(badge.row) else {
            continue;
        };
        let x = layout.cell_x(0) + badge.column as f32 * cell.width;
        let y = layout.row_top(units);
        // A cell reaching out of the pane is pushed back inside, under the next one.
        let left = layout.rect.x;
        let end = x + badge.text.len() as f32 * cell.width;
        overlay_rects.push(RectInstance::new(
            [x.max(left), y],
            [end - x.max(left), cell.height],
            gpu_color(badge.background, srgb_target),
        ));
        overlay.extend(
            badge
                .text
                .iter()
                .enumerate()
                .map(|(index, &(c, color))| GlyphInstance {
                    origin: [(x + index as f32 * cell.width).max(left), y],
                    key: GlyphKey::grid(c, font.size, true, false),
                    color: gpu_color(color, srgb_target),
                }),
        );
    }

    Scene {
        clear: gpu_color(frame.background, srgb_target),
        under,
        over,
        images,
        glyphs,
        runs,
        overlay_rects,
        overlay,
    }
}

#[cfg(test)]
mod tests;
