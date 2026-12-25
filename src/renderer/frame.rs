//! Snapshot of the visible terminal content, decoupled from the GPU renderer.
//!
//! Building a [`Frame`] only requires the terminal and timeline locks for a short time;
//! the renderer then works on this plain data. Each view row takes its cells from its
//! source: a frozen block's grid, or the session's live grid.

use std::ops::{Range, RangeInclusive};
use std::sync::Arc;

use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::{Dimensions, Row};
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::selection::SelectionRange;
use alacritty_terminal::term::Term;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor, Rgb};

use unicode_width::UnicodeWidthChar;

use crate::i18n::{self, Lang, Msg};
use crate::input::ime::Preedit;
use crate::renderer::banner::BannerLayout;
use crate::renderer::graphics::placeholder::{self, PLACEHOLDER};
use crate::renderer::graphics::{ImageCell, ImageStore, Pixels, SourceRect};
use crate::terminal::hints::{HintLabel, HintView};
use crate::terminal::progress::{ProgressColors, ProgressView};
use crate::theme::palette::{Palette, UiColors};
use crate::timeline::block_selection::BlockSelection;
use crate::timeline::export::{Document, ExportBlock};
use crate::timeline::structured::{Detection, Format, WARN_SIZE};
use crate::timeline::triggers::highlights::Highlight;
use crate::timeline::view::{self, RowSource, ViewRow};
use crate::timeline::{BlockId, Phase, Status, Timeline};

/// A single cell ready to be drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameCell {
    pub c: char,
    pub fg: Rgb,
    pub bg: Rgb,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikeout: bool,
    /// Second half of a double-width character: nothing to draw.
    pub spacer: bool,
    /// Part of an image shown by this cell (a placeholder cell): no text and no
    /// background, the image is drawn over it.
    pub image: Option<ImageCell>,
}

/// What the renderer needs to draw one placement of an image, taken from the image
/// store when the frame is captured.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameImage {
    pub image: u32,
    /// Placement id named by the cells (0 for none).
    pub placement: u32,
    /// Size of the placement's box, in cells.
    pub cols: u32,
    pub rows: u32,
    /// Part of `pixels` shown, inside the image.
    pub source: SourceRect,
    pub pixels: Arc<Pixels>,
}

/// Cursor drawn on top of the grid (block cursors are baked into the cells).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameCursor {
    pub column: usize,
    pub line: usize,
    pub shape: CursorShape,
    pub color: Rgb,
}

/// Cell of the terminal cursor in a [`Frame`], where a composition of the input method
/// is drawn (see [`Frame::with_preedit`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CursorAnchor {
    /// Line in the rows of the frame.
    pub line: usize,
    pub column: usize,
    /// The block cursor baked into the cell, `None` for the other shapes or a cursor
    /// hidden by its blink.
    pub block: Option<BakedBlock>,
    /// Shape of the cursor, also while it is hidden by its blink.
    pub shape: CursorShape,
}

/// A block cursor baked into the colors of its cell: the cursor colors, and the colors
/// the cell had before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BakedBlock {
    pub color: Rgb,
    pub text: Rgb,
    pub fg: Rgb,
    pub bg: Rgb,
}

/// Banners drawn at the top of the window, stacked in the strip left above the tab bar and
/// panes.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameBanner {
    /// One per banner, top to bottom.
    pub layouts: Vec<BannerLayout>,
    pub background: Rgb,
    pub text: Rgb,
}

/// Fold state shown by a block's chevron.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fold {
    Folded,
    Unfolded,
}

/// Bookmark icon shown on a card's first row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BookmarkMark {
    /// The pointer is over an unmarked block that can be marked.
    Offered,
    /// The block is marked, maybe under a name shown on the right of its first row.
    Set { name: Option<Arc<str>> },
}

/// Where a bookmark name goes on a row of `columns` cells whose content takes `used` of
/// them: right aligned, over the free cells and at least a third of the row, cut with an
/// ellipsis. Returns its first column and the text shown, `None` without room.
pub fn name_label(name: &str, used: usize, columns: usize) -> Option<(usize, String)> {
    let width = |c: char| c.width().unwrap_or(0);
    // One cell is left between the content and the name.
    let room = columns.saturating_sub(used + 1).max(columns / 3);
    let total: usize = name.chars().map(width).sum();
    if total == 0 || room == 0 {
        return None;
    }
    if total <= room {
        return Some((columns - total, name.to_owned()));
    }
    let mut shown = String::new();
    let mut taken = 1;
    for c in name.chars() {
        if taken + width(c) > room {
            break;
        }
        taken += width(c);
        shown.push(c);
    }
    shown.push('…');
    Some((columns - taken, shown))
}

/// The block whose bookmark name covers `column` of view row `row` of `view`.
pub fn bookmark_name_under<T>(
    live: &Term<T>,
    timeline: &Timeline,
    view: &[ViewRow],
    row: usize,
    column: usize,
) -> Option<BlockId> {
    let (_, cards) = marks(live, timeline, view);
    let card = cards.iter().find(|card| card.rows.start == row)?;
    let Some(BookmarkMark::Set { name: Some(name) }) = &card.bookmark else {
        return None;
    };
    let shown = view[row];
    let grid = match shown.source {
        RowSource::Live => live.grid(),
        source => view::frozen_term(timeline, source)?.grid(),
    };
    let cells = &grid[shown.line];
    let used = summary_column((0..live.columns().min(grid.columns())).map(|index| {
        let cell = &cells[Column(index)];
        matches!(cell.c, ' ' | '\t' | '\0') && !cell.flags.contains(Flags::WIDE_CHAR_SPACER)
    }));
    let (start, _) = name_label(name, used, live.columns())?;
    (column >= start).then_some(view[row].block?)
}

/// Command block mark of one row, drawn after its content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RowDecoration {
    /// On the summary row of a folded block, the output rows it hides.
    pub summary: Option<usize>,
    /// On the last header row of a block with a format found, the label switching
    /// between its structured view and its text.
    pub badge: Option<Badge>,
}

/// The label switching a block between its text and its structured view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Badge {
    pub format: Format,
    /// The view is open: the label goes back to the text.
    pub open: bool,
    /// The output is large enough for the view to be slow.
    pub warn: bool,
}

impl Badge {
    /// The text of the label.
    pub fn label(self, lang: Lang) -> String {
        let name = if self.open {
            i18n::text(lang, &Msg::StructuredText).to_string()
        } else {
            format_name(self.format, lang)
        };
        if self.warn {
            format!("{name} ⚠")
        } else {
            name
        }
    }
}

/// Name of `format`, as shown on the labels and in the menu.
pub fn format_name(format: Format, lang: Lang) -> String {
    match format {
        Format::Json => "JSON".to_owned(),
        Format::JsonLines => "JSONL".to_owned(),
        Format::Yaml => "YAML".to_owned(),
        Format::Toml => "TOML".to_owned(),
        Format::Csv => "CSV".to_owned(),
        Format::Tsv => "TSV".to_owned(),
        Format::Aligned => i18n::text(lang, &Msg::StructuredTable).to_string(),
    }
}

/// The badge of the view row showing `line` of the header of block `id`: its last one.
fn badge(timeline: &Timeline, id: BlockId, line: Line) -> Option<Badge> {
    let header = match timeline.block(id) {
        Some(block) => &block.header,
        None => {
            let current = timeline.current();
            current.header.as_ref().filter(|_| current.id == id)?
        }
    };
    let structured = timeline.structured(id)?;
    let Detection::Found(format, _, size) = &structured.detection else {
        return None;
    };
    (line.0 + 1 == header.screen_lines() as i32).then_some(Badge {
        format: *format,
        open: structured.view.is_some(),
        warn: *size > WARN_SIZE,
    })
}

/// Column where a label of `width` cells goes on a row whose text ends before column
/// `used` (see [`summary_column`]) and which is free before column `limit`: after the
/// text, or else at the right end, over it, on a solid ground. The second value tells
/// which.
pub fn badge_column(used: usize, width: usize, limit: usize) -> (usize, bool) {
    if used + width <= limit {
        (used, false)
    } else {
        (limit.saturating_sub(width), true)
    }
}

/// Cells of `label`, a badge label.
pub fn badge_width(label: &str) -> usize {
    text_width(label)
}

/// The badge covering `column` of view row `row` of `view`: its block.
pub fn badge_under<T>(
    live: &Term<T>,
    timeline: &Timeline,
    view: &[ViewRow],
    row: usize,
    column: usize,
    lang: Lang,
) -> Option<(BlockId, Badge)> {
    let shown = *view.get(row)?;
    let RowSource::Header(id) = shown.source else {
        return None;
    };
    let badge = badge(timeline, id, shown.line)?;
    let grid = view::frozen_term(timeline, shown.source)?.grid();
    let cells = &grid[shown.line];
    let used = summary_column((0..live.columns()).map(|index| {
        index >= grid.columns() || {
            let cell = &cells[Column(index)];
            matches!(cell.c, ' ' | '\t' | '\0') && !cell.flags.contains(Flags::WIDE_CHAR_SPACER)
        }
    }));
    let (_, cards) = marks(live, timeline, view);
    let name_column = cards
        .iter()
        .find(|card| card.rows.start == row)
        .and_then(|card| match &card.bookmark {
            Some(BookmarkMark::Set { name: Some(name) }) => {
                name_label(name, used, live.columns()).map(|(column, _)| column - 1)
            }
            _ => None,
        });
    let width = badge_width(&badge.label(lang));
    let (start, _) = badge_column(used, width, name_column.unwrap_or(live.columns()));
    (start..start + width)
        .contains(&column)
        .then_some((id, badge))
}

/// Button of the assistant on the card of a failed command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssistantButton {
    /// View row it is drawn on.
    pub row: usize,
    pub hovered: bool,
}

/// Card drawn behind the consecutive view rows of one block.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    /// View rows covered.
    pub rows: Range<usize>,
    /// The block's first row is not shown (above the view, or cut by the block's cap):
    /// the card's top corners stay off screen.
    pub clipped_top: bool,
    /// Status shown by the stripe and the chevron. `None` for the current block at its
    /// prompt, and for the only block of a shell that sends no signal: a neutral card.
    pub status: Option<Status>,
    /// Fold chevron on the right of the card's first row: a finished block with output
    /// whose first row is in the card.
    pub chevron: Option<Fold>,
    /// Bookmark icon left of the chevron, on a card whose first row is shown.
    pub bookmark: Option<BookmarkMark>,
    /// Button asking the assistant about a failed command, under the chevron.
    pub assistant: Option<AssistantButton>,
    /// How far the chevron went from the other fold to `chevron`, from 0 (the fold just
    /// changed) to 1 (settled).
    pub fold_progress: f32,
    /// The block is the selected one.
    pub selected: bool,
    /// Scroll indicator of a block showing only part of its output.
    pub scroll: Option<ScrollBar>,
    /// Progress reported by the command of the current block while it runs, drawn on
    /// the card's bottom edge.
    pub progress: Option<ProgressView>,
    /// `user@host` of a block run on a remote host, written small on the right of the
    /// card's first row.
    pub host: Option<Arc<str>>,
}

/// Scroll indicator drawn on a card's right edge, beside its output rows.
#[derive(Debug, Clone, PartialEq)]
pub struct ScrollBar {
    /// View rows of the block's output in the card: the track.
    pub rows: Range<usize>,
    /// Where the shown output rows start in the whole output, as a share of it (0 to 1).
    pub start: f32,
    /// Share of the whole output shown.
    pub length: f32,
}

/// Column where the hidden-rows summary of a row starts: two columns after its last
/// non-blank cell, 0 on a blank row. `blank` tells, cell by cell, whether it is blank.
pub fn summary_column(blank: impl DoubleEndedIterator<Item = bool> + ExactSizeIterator) -> usize {
    let mut blank = blank;
    let len = blank.len();
    blank
        .rposition(|is_blank| !is_blank)
        .map_or(0, |last| (last + 2).min(len))
}

/// Colors of the block marks, resolved from the palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockColors {
    pub success: Rgb,
    pub failure: Rgb,
    pub running: Rgb,
    /// `Unknown` status, neutral chevrons and fold summaries.
    pub dim: Rgb,
    /// Tint of the card backgrounds: the foreground, drawn over the terminal background
    /// at [`CARD_ALPHA`] (or [`CARD_SELECTED_ALPHA`] for the selected block), so a
    /// translucent window background shows through the cards.
    pub card_tint: Rgb,
}

/// Calls `paint` on each element of `rows`, one per cell of the view rows, that is in
/// `range` of the grid of `source`.
fn cells_in<T>(
    rows: &mut [Vec<T>],
    view: &[ViewRow],
    source: RowSource,
    range: &RangeInclusive<Point>,
    mut paint: impl FnMut(&mut T),
) {
    let (start, end) = (*range.start(), *range.end());
    for (row, view_row) in rows.iter_mut().zip(view) {
        let line = view_row.line;
        if view_row.source != source || line < start.line || line > end.line {
            continue;
        }
        let first = if line == start.line {
            start.column.0
        } else {
            0
        };
        let last = if line == end.line {
            end.column.0
        } else {
            usize::MAX
        };
        for cell in row.iter_mut().take(last.saturating_add(1)).skip(first) {
            paint(cell);
        }
    }
}

/// How far the background of a highlighted cell moves toward its trigger's color.
pub const TRIGGER_TINT: f32 = 0.35;

/// Opacity of the card tint over the background.
pub const CARD_ALPHA: f32 = 0.02;
/// Opacity of the tint of the selected block's card.
pub const CARD_SELECTED_ALPHA: f32 = 0.06;

/// `from` moved toward `to` by `amount` (0 to 1), per sRGB channel.
pub fn blend(from: Rgb, to: Rgb, amount: f32) -> Rgb {
    let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * amount).round() as u8;
    Rgb {
        r: mix(from.r, to.r),
        g: mix(from.g, to.g),
        b: mix(from.b, to.b),
    }
}

impl BlockColors {
    fn resolve(palette: &Palette, overrides: &Colors) -> Self {
        let named = |color| palette.resolve(Color::Named(color), overrides);
        let foreground = named(NamedColor::Foreground);
        Self {
            success: named(NamedColor::Green),
            failure: named(NamedColor::Red),
            running: named(NamedColor::Yellow),
            dim: named(NamedColor::DimForeground),
            card_tint: foreground,
        }
    }

    pub fn status(&self, status: Status) -> Rgb {
        match status {
            Status::Success => self.success,
            Status::Failure(_) => self.failure,
            Status::Running => self.running,
            Status::Unknown | Status::Cancelled | Status::Empty => self.dim,
        }
    }
}

/// A label of the hint mode, over the frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HintBadge {
    /// Row of [`Frame::rows`] it is on.
    pub row: usize,
    /// Its first column; negative in the margin left of the grid.
    pub column: isize,
    /// Its characters and their colors, one per cell.
    pub text: Vec<(char, Rgb)>,
    pub background: Rgb,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    /// The labels of the hint mode, drawn over the cells.
    pub badges: Vec<HintBadge>,
    /// Visible rows, top to bottom.
    pub rows: Vec<Vec<FrameCell>>,
    /// Block marks of each row of `rows`.
    pub decorations: Vec<RowDecoration>,
    /// Block cards, top to bottom.
    pub cards: Vec<Card>,
    /// Offset of each row of `rows` from the view top, in half-lines (see
    /// [`ViewRow::top`]).
    pub row_tops: Vec<u32>,
    pub block_colors: BlockColors,
    pub cursor: Option<FrameCursor>,
    /// Cell `(line, column)` of `rows` holding the terminal cursor, set while the
    /// cursor is in the view and the application has not hidden it, whatever the blink
    /// phase or the focus. The ligature covering it is drawn as isolated characters.
    pub ligature_break: Option<(usize, usize)>,
    /// Cell of the terminal cursor, set like [`Self::ligature_break`]: where the
    /// composition of the input method starts.
    pub anchor: Option<CursorAnchor>,
    pub background: Rgb,
    pub banner: Option<FrameBanner>,
    /// Language of the fold summaries.
    pub lang: Lang,
    /// The image placements shown by the cells of `rows`, once [`Frame::attach_images`]
    /// has run. Cells naming an image or placement not listed here draw nothing.
    pub images: Vec<FrameImage>,
    /// Colors of the progress bar of a card.
    pub progress_colors: ProgressColors,
    /// Thickness of the progress bar of a card, in physical pixels.
    pub progress_thickness: f32,
}

impl Frame {
    /// Captures the rows shown by `view` (see [`crate::timeline::view::rows`]): frozen rows from
    /// their block's grid in `timeline`, live rows and the cursor from `live`, the
    /// session's terminal. The cards of the blocks of `selection` are `selected`. A focused cursor
    /// is hidden when `cursor_visible` is false (the hidden phase of a blink).
    pub fn capture<T: EventListener>(
        live: &Term<T>,
        timeline: &Timeline,
        view: &[ViewRow],
        palette: &Palette,
        focused: bool,
        cursor_visible: bool,
        selection: &BlockSelection,
    ) -> Self {
        let content = live.renderable_content();
        let overrides = content.colors;
        let columns = live.columns();
        let live_selection = content.selection;

        let background = palette.resolve(Color::Named(NamedColor::Background), overrides);
        let foreground = palette.resolve(Color::Named(NamedColor::Foreground), overrides);
        let blank = FrameCell::blank(foreground, background);
        let style = RowStyle {
            columns,
            palette,
            overrides,
            blank,
        };
        // Selection of each frozen source met so far.
        let mut selections: Vec<(RowSource, Option<SelectionRange>)> = Vec::new();
        let mut rows = Vec::with_capacity(view.len());
        for view_row in view {
            let row = match view_row.source {
                RowSource::Live => {
                    style.row(&live.grid()[view_row.line], view_row.line, live_selection)
                }
                source => match view::frozen_term(timeline, source) {
                    Some(term) => {
                        let selection = match selections.iter().find(|(s, _)| *s == source) {
                            Some((_, selection)) => *selection,
                            None => {
                                let selection =
                                    term.selection.as_ref().and_then(|s| s.to_range(term));
                                selections.push((source, selection));
                                selection
                            }
                        };
                        style.row(&term.grid()[view_row.line], view_row.line, selection)
                    }
                    // A summary row: its text is drawn by the renderer.
                    None => vec![blank; columns],
                },
            };
            rows.push(row);
        }

        let cursor_color = palette.resolve(Color::Named(NamedColor::Cursor), overrides);
        let cursor_point = content.cursor.point;
        let cursor_line = view
            .iter()
            .position(|row| row.source == RowSource::Live && row.line == cursor_point.line);
        let cursor_column = cursor_point.column.0;
        let mut shape = content.cursor.shape;
        let ligature_break = cursor_line
            .filter(|_| shape != CursorShape::Hidden && cursor_column < columns)
            .map(|line| (line, cursor_column));
        if !focused && shape != CursorShape::Hidden {
            shape = CursorShape::HollowBlock;
        }
        let mut anchor = ligature_break.map(|(line, column)| CursorAnchor {
            line,
            column,
            block: None,
            shape,
        });
        if focused && !cursor_visible {
            shape = CursorShape::Hidden;
        }

        let cursor = match cursor_line {
            _ if shape == CursorShape::Hidden || cursor_column >= columns => None,
            None => None,
            Some(line) if shape == CursorShape::Block => {
                let block = bake_block(
                    &mut rows[line],
                    cursor_column,
                    cursor_color,
                    palette.cursor_text,
                );
                if let Some(anchor) = &mut anchor {
                    anchor.block = Some(block);
                }
                None
            }
            Some(line) => Some(FrameCursor {
                column: cursor_column,
                line,
                shape,
                color: cursor_color,
            }),
        };

        let (decorations, mut cards) = marks(live, timeline, view);
        for card in &mut cards {
            card.selected = view[card.rows.start]
                .block
                .is_some_and(|id| selection.contains(id));
        }
        Self {
            badges: Vec::new(),
            rows,
            decorations,
            cards,
            row_tops: view.iter().map(|row| row.top).collect(),
            block_colors: BlockColors::resolve(palette, overrides),
            cursor,
            ligature_break,
            anchor,
            background,
            banner: None,
            lang: Lang::default(),
            images: Vec::new(),
            progress_colors: ProgressColors::resolve(palette, overrides),
            progress_thickness: 0.0,
        }
    }

    /// The blocks of `document` as a picture: for each, the command after a bare `$`,
    /// the whole output and the status, in a card of its own, `columns` wide. No cursor,
    /// selection, fold nor host. The blocks are reflowed to `columns` in `timeline`; the
    /// images of their output come from `images`.
    pub fn export(
        timeline: &mut Timeline,
        document: &Document,
        palette: &Palette,
        overrides: &Colors,
        columns: usize,
        lang: Lang,
        images: &ImageStore,
    ) -> Self {
        let background = palette.resolve(Color::Named(NamedColor::Background), overrides);
        let foreground = palette.resolve(Color::Named(NamedColor::Foreground), overrides);
        let block_colors = BlockColors::resolve(palette, overrides);
        let blank = FrameCell::blank(foreground, background);
        let style = RowStyle {
            columns,
            palette,
            overrides,
            blank,
        };
        let status_style = FrameCell {
            fg: block_colors.dim,
            ..blank
        };
        let mut rows = Vec::new();
        let mut row_tops = Vec::new();
        let mut cards = Vec::new();
        for exported in &document.blocks {
            timeline.reflow(exported.id, columns);
            let block_rows = export_rows(timeline, exported, &style, status_style, lang);
            if block_rows.is_empty() {
                continue;
            }
            let start = rows.len();
            // Half a line between two cards.
            let gaps = cards.len();
            rows.extend(block_rows);
            row_tops.extend((start..rows.len()).map(|row| (2 * row + gaps) as u32));
            cards.push(Card {
                rows: start..rows.len(),
                clipped_top: false,
                status: Some(exported.status),
                chevron: None,
                bookmark: None,
                assistant: None,
                fold_progress: 1.0,
                selected: false,
                scroll: None,
                progress: None,
                host: None,
            });
        }
        let mut frame = Self {
            badges: Vec::new(),
            decorations: vec![RowDecoration::default(); rows.len()],
            rows,
            cards,
            row_tops,
            block_colors,
            cursor: None,
            ligature_break: None,
            anchor: None,
            background,
            banner: None,
            lang,
            images: Vec::new(),
            progress_colors: ProgressColors::resolve(palette, overrides),
            progress_thickness: 0.0,
        };
        frame.attach_images(images);
        frame
    }

    /// Line of the baked block cursor, and its cells with the cursor shown at
    /// `opacity`: from the colors the cell had (0) to the cursor colors (1). `None`
    /// without a baked block.
    pub fn faded_block(&self, opacity: f32) -> Option<(usize, Vec<FrameCell>)> {
        let anchor = self.anchor?;
        let block = anchor.block?;
        let mut row = self.rows.get(anchor.line)?.clone();
        let cell = row.get_mut(anchor.column)?;
        cell.fg = blend(block.fg, block.text, opacity);
        cell.bg = blend(block.bg, block.color, opacity);
        if let Some(next) = row.get_mut(anchor.column + 1).filter(|next| next.spacer) {
            next.bg = blend(block.bg, block.color, opacity);
        }
        Some((anchor.line, row))
    }

    /// Shows `progress` on the card of the current block while its command runs (the
    /// card with the [`Status::Running`] status), with a bar `thickness` pixels thick.
    pub fn show_progress(&mut self, progress: ProgressView, thickness: f32) {
        if let Some(card) = self
            .cards
            .iter_mut()
            .find(|card| card.status == Some(Status::Running))
        {
            card.progress = Some(progress);
            self.progress_thickness = thickness;
        }
    }

    /// Looks up in `store` each image placement shown by the cells and records what the
    /// renderer needs to draw it in [`Self::images`].
    pub fn attach_images(&mut self, store: &ImageStore) {
        self.images.clear();
        for image in self.rows.iter().flatten().filter_map(|cell| cell.image) {
            let known = self
                .images
                .iter()
                .any(|known| known.image == image.image && known.placement == image.placement);
            if known {
                continue;
            }
            let Some(stored) = store.get(image.image) else {
                continue;
            };
            let Some(placement) = store.placement(image.image, image.placement) else {
                continue;
            };
            let pixels = stored.frame().clone();
            let Some(source) = SourceRect::resolve(placement.source, pixels.width, pixels.height)
            else {
                continue;
            };
            self.images.push(FrameImage {
                image: image.image,
                placement: image.placement,
                cols: placement.cols,
                rows: placement.rows,
                source,
                pixels,
            });
        }
    }
}

/// Rows of one exported block: its command, its output, its status.
fn export_rows(
    timeline: &Timeline,
    exported: &ExportBlock,
    style: &RowStyle<'_>,
    status_style: FrameCell,
    lang: Lang,
) -> Vec<Vec<FrameCell>> {
    let mut rows = Vec::new();
    if let Some(command) = exported.prompted_command() {
        rows.extend(text_rows(&command, style.blank, style.columns));
    }
    let output = timeline
        .block(exported.id)
        .filter(|block| !block.output_is_empty())
        .map(|block| block.output.grid());
    if let Some(grid) = output {
        let start = rows.len();
        for line in 0..grid.screen_lines() as i32 {
            rows.push(style.row(&grid[Line(line)], Line(line), None));
        }
        let shows = |row: &Vec<FrameCell>| row.iter().any(|cell| *cell != style.blank);
        let end = rows.iter().rposition(shows).map_or(0, |last| last + 1);
        rows.truncate(end.max(start));
    }
    if let Some(status) = exported.status_line(lang) {
        rows.extend(text_rows(&status, status_style, style.columns));
    }
    rows
}

/// `text` as rows of `columns` cells drawn like `blank`, cut by the width and at its
/// line breaks. Characters of no width (combining marks) are left out.
fn text_rows(text: &str, blank: FrameCell, columns: usize) -> Vec<Vec<FrameCell>> {
    let mut rows = Vec::new();
    for line in text.split('\n') {
        let mut row = Vec::with_capacity(columns);
        for c in line.chars() {
            let c = if c == '\t' { ' ' } else { c };
            let width = c.width().unwrap_or(0).min(2);
            if width == 0 || width > columns {
                continue;
            }
            if row.len() + width > columns {
                row.resize(columns, blank);
                rows.push(std::mem::replace(&mut row, Vec::with_capacity(columns)));
            }
            row.push(FrameCell { c, ..blank });
            if width > 1 {
                row.push(FrameCell {
                    spacer: true,
                    ..blank
                });
            }
        }
        row.resize(columns, blank);
        rows.push(row);
    }
    rows
}

/// The cells drawing `text`, composed by the input method, in the colors of `origin`,
/// underlined: one per character, two for a wide one (the second a spacer). Characters
/// of no width (combining marks, controls) are left out.
fn preedit_cells(text: &str, origin: FrameCell) -> Vec<FrameCell> {
    let mut cells = Vec::with_capacity(text.len());
    for c in text.chars() {
        let width = c.width().unwrap_or(0);
        if width == 0 {
            continue;
        }
        cells.push(FrameCell {
            c,
            underline: true,
            ..origin
        });
        if width > 1 {
            cells.push(FrameCell {
                c: ' ',
                underline: true,
                spacer: true,
                ..origin
            });
        }
    }
    cells
}

/// Width of `text` in cells, as drawn by [`preedit_cells`].
fn text_width(text: &str) -> usize {
    text.chars().map(|c| c.width().unwrap_or(0).min(2)).sum()
}

/// Bakes a block cursor of `color`, with its text in `text`, into the cell `column` of
/// `row` (and the second half of a wide character). Returns what it baked.
fn bake_block(row: &mut [FrameCell], column: usize, color: Rgb, text: Rgb) -> BakedBlock {
    let cell = &mut row[column];
    let block = BakedBlock {
        color,
        text,
        fg: cell.fg,
        bg: cell.bg,
    };
    cell.bg = color;
    cell.fg = text;
    if let Some(next) = row.get_mut(column + 1).filter(|next| next.spacer) {
        next.bg = color;
    }
    block
}

/// Takes back the block cursor `block` baked into the cell `column` of `row`, unless
/// something painted the cell over it since.
fn unbake_block(row: &mut [FrameCell], column: usize, block: &BakedBlock) {
    let cell = &mut row[column];
    if (cell.fg, cell.bg) != (block.text, block.color) {
        return;
    }
    cell.fg = block.fg;
    cell.bg = block.bg;
    if let Some(next) = row
        .get_mut(column + 1)
        .filter(|next| next.spacer && next.bg == block.color)
    {
        next.bg = block.bg;
    }
}

impl FrameCell {
    pub fn blank(fg: Rgb, bg: Rgb) -> Self {
        Self {
            c: ' ',
            fg,
            bg,
            bold: false,
            italic: false,
            underline: false,
            strikeout: false,
            spacer: false,
            image: None,
        }
    }
}

/// What turns a grid row into frame cells.
struct RowStyle<'a> {
    /// Columns of the live grid: a frozen row frozen with fewer is padded with blanks.
    columns: usize,
    palette: &'a Palette,
    overrides: &'a Colors,
    blank: FrameCell,
}

impl RowStyle<'_> {
    /// Cells of `row`, grid line `line` of its source, with the cells of `selection`
    /// highlighted.
    fn row(
        &self,
        row: &Row<Cell>,
        line: Line,
        selection: Option<SelectionRange>,
    ) -> Vec<FrameCell> {
        let width = self.columns.min(row.len());
        let images = row[..]
            .iter()
            .take(width)
            .any(|cell| cell.c == PLACEHOLDER)
            .then(|| placeholder::row_cells(row[..].iter().take(width)));
        (0..self.columns)
            .map(|column| {
                if column >= row.len() {
                    return self.blank;
                }
                if let Some(image) = images.as_ref().and_then(|images| images[column]) {
                    return FrameCell {
                        image: Some(image),
                        ..self.blank
                    };
                }
                let point = Point::new(line, Column(column));
                let cell = &row[Column(column)];
                let flags = cell.flags;
                let (mut fg, mut bg) =
                    self.palette
                        .cell_colors(cell.fg, cell.bg, flags, self.overrides);
                if selection.is_some_and(|range| is_selected(&range, point, flags)) {
                    bg = self.palette.selection_background;
                    fg = self.palette.selection_foreground.unwrap_or(fg);
                }
                let spacer =
                    flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER);
                FrameCell {
                    c: if spacer || cell.c == '\t' {
                        ' '
                    } else {
                        cell.c
                    },
                    fg,
                    bg,
                    bold: flags.contains(Flags::BOLD),
                    italic: flags.contains(Flags::ITALIC),
                    underline: flags.intersects(Flags::ALL_UNDERLINES),
                    strikeout: flags.contains(Flags::STRIKEOUT),
                    spacer,
                    image: None,
                }
            })
            .collect()
    }
}

/// Block marks of the rows of `view` and the cards behind them, one card per block,
/// from the blocks of `timeline` whose current one lives in `live`. The alternate
/// screen's rows belong to no block: no card.
pub fn marks<T>(
    live: &Term<T>,
    timeline: &Timeline,
    view: &[ViewRow],
) -> (Vec<RowDecoration>, Vec<Card>) {
    let decorations = view
        .iter()
        .map(|row| RowDecoration {
            summary: matches!(row.source, RowSource::Summary(_)).then_some(row.hidden),
            badge: match row.source {
                RowSource::Header(id) => badge(timeline, id, row.line),
                _ => None,
            },
        })
        .collect();
    let live_top = view::live_part(timeline, live).0;
    let mut cards: Vec<Card> = Vec::new();
    for (index, row) in view.iter().enumerate() {
        let Some(id) = row.block else {
            continue;
        };
        match cards.last_mut() {
            Some(card) if card.rows.end == index && view[card.rows.start].block == Some(id) => {
                card.rows.end = index + 1;
            }
            _ => {
                // The block's first row is above the view, or cut by its cap.
                let clipped_top = !match row.source {
                    RowSource::Header(_) => row.line == Line(0),
                    RowSource::Live => {
                        timeline.current().phase == Phase::Prompt && row.line == live_top
                    }
                    RowSource::Output(_) | RowSource::Summary(_) | RowSource::Structured(_) => {
                        false
                    }
                };
                cards.push(Card {
                    rows: index..index + 1,
                    clipped_top,
                    status: card_status(timeline, id),
                    chevron: chevron(timeline, id).filter(|_| !clipped_top),
                    bookmark: timeline
                        .bookmark(id)
                        .filter(|_| !clipped_top)
                        .map(|bookmark| BookmarkMark::Set {
                            name: bookmark.name.as_deref().map(Arc::from),
                        }),
                    assistant: None,
                    fold_progress: 1.0,
                    selected: false,
                    scroll: None,
                    progress: None,
                    host: card_host(timeline, id),
                });
            }
        }
    }
    for card in &mut cards {
        card.scroll = scroll_bar(live, timeline, view, card.rows.clone());
    }
    (decorations, cards)
}

/// Scroll indicator of the card over the view rows `rows`: its block's output rows in
/// the card, when the block shows only part of its output.
fn scroll_bar<T>(
    live: &Term<T>,
    timeline: &Timeline,
    view: &[ViewRow],
    rows: Range<usize>,
) -> Option<ScrollBar> {
    let id = view[rows.start].block?;
    let max = view::max_block_scroll(timeline, live, id, live.screen_lines());
    if max == 0 {
        return None;
    }
    let output = |row: &ViewRow| match row.source {
        RowSource::Output(of) | RowSource::Structured(of) => of == id,
        RowSource::Live => timeline.current().id == id,
        RowSource::Header(_) | RowSource::Summary(_) => false,
    };
    let first = rows.clone().find(|&row| output(&view[row]))?;
    let last = rows.clone().rev().find(|&row| output(&view[row]))?;
    let shown = timeline.structured(id).and_then(|s| s.view.as_ref());
    let (total, scroll) = match timeline.block(id) {
        Some(block) => {
            let grid = shown.map_or(&block.output, |view| &view.grid);
            (grid.screen_lines(), block.scroll)
        }
        None => (
            shown.map_or_else(
                || view::live_part(timeline, live).1,
                |view| view.grid.screen_lines(),
            ),
            timeline.current().scroll,
        ),
    };
    let shown = total - max;
    let start = total - shown - scroll.min(max);
    Some(ScrollBar {
        rows: first..last + 1,
        start: start as f32 / total as f32,
        length: shown as f32 / total as f32,
    })
}

/// Whether the card starting on view row `row` of `view` has a fold chevron.
pub fn has_chevron<T>(live: &Term<T>, timeline: &Timeline, view: &[ViewRow], row: usize) -> bool {
    let (_, cards) = marks(live, timeline, view);
    cards
        .iter()
        .any(|card| card.rows.start == row && card.chevron.is_some())
}

/// Whether the card starting on view row `row` of `view` can show the bookmark icon:
/// its first row is shown and its block can be marked, or is.
pub fn has_bookmark_control<T>(
    live: &Term<T>,
    timeline: &Timeline,
    view: &[ViewRow],
    row: usize,
) -> bool {
    let (_, cards) = marks(live, timeline, view);
    cards
        .iter()
        .filter(|card| card.rows.start == row && !card.clipped_top)
        .filter_map(|card| view[card.rows.start].block)
        .any(|id| timeline.is_bookmarkable(id) || timeline.bookmark(id).is_some())
}

/// Offers to mark block `id` on its card in `cards`, over the rows `view`, when its
/// first row is shown and it is not marked yet.
pub fn offer_bookmark(cards: &mut [Card], timeline: &Timeline, view: &[ViewRow], id: BlockId) {
    if !timeline.is_bookmarkable(id) {
        return;
    }
    for card in cards {
        if view[card.rows.start].block == Some(id) && !card.clipped_top {
            card.bookmark.get_or_insert(BookmarkMark::Offered);
        }
    }
}

/// Puts the assistant button on the cards of the failed commands of `cards`, over the
/// rows `view`: in the chevron's column, on the first row of a card without a chevron,
/// else on the second one. The scroll indicator starts below it. `hovered` is the block
/// whose button is under the pointer.
pub fn offer_assistant(
    cards: &mut [Card],
    timeline: &Timeline,
    view: &[ViewRow],
    hovered: Option<BlockId>,
) {
    for card in cards {
        let Some(id) = view[card.rows.start].block else {
            continue;
        };
        let failed = timeline
            .block(id)
            .is_some_and(|block| matches!(block.status, Status::Failure(_)));
        let row = card.rows.start + usize::from(card.chevron.is_some());
        if !failed || row >= card.rows.end {
            continue;
        }
        card.assistant = Some(AssistantButton {
            row,
            hovered: hovered == Some(id),
        });
        if let Some(scroll) = &mut card.scroll
            && scroll.rows.contains(&row)
        {
            scroll.rows.start = row + 1;
            if scroll.rows.is_empty() {
                card.scroll = None;
            }
        }
    }
}

/// The view rows of `view` holding an assistant button, with their block.
pub fn assistant_buttons<T>(
    live: &Term<T>,
    timeline: &Timeline,
    view: &[ViewRow],
) -> Vec<(usize, BlockId)> {
    let (_, mut cards) = marks(live, timeline, view);
    offer_assistant(&mut cards, timeline, view, None);
    cards
        .iter()
        .filter_map(|card| {
            let row = card.assistant?.row;
            Some((row, view[row].block?))
        })
        .collect()
}

/// Host of block `id`, `None` for a local one.
fn card_host(timeline: &Timeline, id: BlockId) -> Option<Arc<str>> {
    match timeline.block(id) {
        Some(block) => block.host.clone(),
        None => timeline.current().host.clone(),
    }
}

/// Status shown by the card of block `id`: none for the current block at its prompt
/// (a neutral card, also the only card of a shell that sends no signal).
fn card_status(timeline: &Timeline, id: BlockId) -> Option<Status> {
    match timeline.block(id) {
        Some(block) => Some(block.status),
        None => (timeline.current().phase == Phase::Running).then_some(Status::Running),
    }
}

/// Fold chevron of block `id`: a finished block with output.
fn chevron(timeline: &Timeline, id: BlockId) -> Option<Fold> {
    let block = timeline
        .block(id)
        .filter(|block| !block.output_is_empty())?;
    Some(if block.folded {
        Fold::Folded
    } else {
        Fold::Unfolded
    })
}

/// Whether the cell at `point` is highlighted by `range`. Both halves of a wide
/// character are highlighted as soon as either half is selected.
fn is_selected(range: &SelectionRange, point: Point, flags: Flags) -> bool {
    range.contains(point)
        || (flags.contains(Flags::WIDE_CHAR)
            && range.contains(Point::new(point.line, point.column + 1)))
        || (flags.contains(Flags::WIDE_CHAR_SPACER)
            && point.column.0 > 0
            && range.contains(Point::new(point.line, point.column - 1)))
}

/// How far the colors of an inactive pane move toward its background, when its tab
/// shows several panes.
pub const INACTIVE_PANE_DIM: f32 = 0.3;

/// How far the letters of a hint label already typed move toward its background.
const HINT_TYPED_DIM: f32 = 0.55;

/// Background of the badge of a checked target: green, the labels being amber.
const HINT_CHECKED_BADGE: Rgb = Rgb {
    r: 0x4c,
    g: 0xd9,
    b: 0x7b,
};

/// Mark of the badge of a checked target.
const HINT_CHECK: char = '✓';

/// How much the text that is no target fades into its background in the hint mode.
const HINT_OTHER_DIM: f32 = 0.55;

/// The badge of `hint`, on the first row of `view` its target is on. It goes in the
/// blank cells just before the target, the margin left of the first column counting as
/// one, so that it covers no character; over the start of the target for what does not
/// fit there. `taken` are the badges already placed.
fn hint_badge(
    view: &[ViewRow],
    original: &[Vec<FrameCell>],
    taken: &[HintBadge],
    hint: &HintLabel,
    colors: &UiColors,
) -> Option<HintBadge> {
    let (start, end) = (*hint.range.start(), *hint.range.end());
    let (row, view_row) = view.iter().enumerate().find(|(_, view_row)| {
        view_row.source == hint.source && view_row.line >= start.line && view_row.line <= end.line
    })?;
    let cells = original.get(row)?;
    let column = if view_row.line == start.line {
        start.column.0
    } else {
        0
    };
    let background = if hint.checked {
        HINT_CHECKED_BADGE
    } else {
        colors.hint_label_background
    };
    let typed_fg = blend(colors.hint_label_foreground, background, HINT_TYPED_DIM);
    let check = hint
        .marked
        .then_some((HINT_CHECK, colors.hint_label_foreground));
    let label = hint.label.as_deref().unwrap_or_default();
    let mut text: Vec<(char, Rgb)> = label
        .chars()
        .enumerate()
        .map(|(index, c)| {
            let typed = index < hint.typed;
            (
                c,
                if typed {
                    typed_fg
                } else {
                    colors.hint_label_foreground
                },
            )
        })
        .collect();
    // The mark goes left of the label, which stays where it is unchecked; alone, it
    // takes the place of the label.
    let mut mark = check;
    if text.is_empty() {
        text.extend(mark.take());
    }
    if text.is_empty() {
        return None;
    }
    let taken_end = taken
        .iter()
        .filter(|badge| badge.row == row)
        .map(|badge| badge.column + badge.text.len() as isize)
        .max()
        .unwrap_or(-1);
    let mut first = column as isize;
    while column as isize - first < text.len() as isize && first > taken_end {
        let before = first - 1;
        let blank = before < 0
            || cells
                .get(before as usize)
                .is_some_and(|cell| cell.c == ' ' && !cell.spacer);
        if !blank {
            break;
        }
        first = before;
    }
    let last = cells.len() as isize - text.len() as isize;
    let mut column = first.min(last);
    if let Some(mark) = mark {
        text.insert(0, mark);
        column -= 1;
    }
    Some(HintBadge {
        row,
        column,
        text,
        background,
    })
}

impl Frame {
    /// Underlines the cells of `range` in the grid of `source`, the link under the
    /// pointer. `view` is the view the frame was captured from.
    pub fn underline_link(
        &mut self,
        view: &[ViewRow],
        source: RowSource,
        range: &RangeInclusive<Point>,
    ) {
        cells_in(&mut self.rows, view, source, range, |cell| {
            cell.underline = true
        });
    }

    /// Paints the background of the search matches, each one in the grid of its
    /// source, `current` (an index in `matches`) with `search_current_background`, the
    /// others with `search_match_background`. The text keeps its colors, and a match
    /// whose source is not in `view` changes nothing. `view` is the view the frame was
    /// captured from, and the ranges are in the lines of its rows.
    pub fn highlight_matches(
        &mut self,
        view: &[ViewRow],
        matches: &[(RowSource, RangeInclusive<Point>)],
        current: Option<usize>,
        colors: &UiColors,
    ) {
        for (index, (source, range)) in matches.iter().enumerate() {
            let bg = if Some(index) == current {
                colors.search_current_background
            } else {
                colors.search_match_background
            };
            cells_in(&mut self.rows, view, *source, range, |cell| cell.bg = bg);
        }
    }

    /// Tints the background of the cells matched by the triggers with their color of
    /// the theme. Where two cover a cell, the last one wins. Applied before
    /// [`Self::highlight_matches`], which the search paints over it.
    pub fn highlight_triggers(
        &mut self,
        view: &[ViewRow],
        highlights: &[Highlight],
        palette: &Palette,
    ) {
        if highlights.is_empty() {
            return;
        }
        let mut tints: Vec<Vec<Option<Rgb>>> =
            self.rows.iter().map(|row| vec![None; row.len()]).collect();
        for highlight in highlights {
            let color = palette.named(highlight.color.named());
            cells_in(
                &mut tints,
                view,
                highlight.source,
                &highlight.range,
                |tint| *tint = Some(color),
            );
        }
        for (cell, tint) in self.rows.iter_mut().flatten().zip(tints.iter().flatten()) {
            if let Some(color) = tint {
                cell.bg = blend(cell.bg, *color, TRIGGER_TINT);
            }
        }
    }

    /// Draws the hint mode over the frame: the text out of the targets is dimmed, the
    /// targets get their background, and each label is a badge over the frame (see
    /// [`HintBadge`]): no cell moves. The cursor is hidden.
    pub fn with_hints(&mut self, view: &[ViewRow], hints: &HintView, colors: &UiColors) {
        self.cursor = None;
        let original = self.rows.clone();
        for cell in self.rows.iter_mut().flatten() {
            cell.fg = blend(cell.fg, cell.bg, HINT_OTHER_DIM);
        }
        for hint in &hints.labels {
            let bg = if hint.checked {
                colors.hint_checked_background
            } else {
                colors.hint_target_background
            };
            // The dimmed cells of a target take their own color back.
            let (start, end) = (*hint.range.start(), *hint.range.end());
            for ((row, old), view_row) in self.rows.iter_mut().zip(&original).zip(view) {
                let line = view_row.line;
                if view_row.source != hint.source || line < start.line || line > end.line {
                    continue;
                }
                let first = if line == start.line {
                    start.column.0
                } else {
                    0
                };
                let last = if line == end.line {
                    end.column.0
                } else {
                    usize::MAX
                };
                let cells = row.iter_mut().zip(old).take(last.saturating_add(1));
                for (cell, old) in cells.skip(first) {
                    cell.fg = old.fg;
                    cell.bg = bg;
                }
            }
        }
        let mut badges: Vec<HintBadge> = Vec::new();
        for hint in &hints.labels {
            if let Some(badge) = hint_badge(view, &original, &badges, hint, colors) {
                badges.push(badge);
            }
        }
        self.badges = badges;
    }

    /// Draws `preedit`, the text being composed by the input method, from the cell of
    /// the terminal cursor: underlined cells in the colors of that cell, a wide
    /// character on two. With `shift` (the prompt editor) the cells right of the cursor
    /// move right by the width of the composition; otherwise it is drawn over them.
    /// What passes the right edge is cut, without wrapping. The cursor moves to the
    /// cursor of the composition, or is hidden when it has none. Nothing is drawn while
    /// the terminal cursor is out of the view or hidden by the application. Applied
    /// once, to a frame just captured.
    pub fn with_preedit(&mut self, preedit: &Preedit, shift: bool) {
        let Some(anchor) = self.anchor else {
            return;
        };
        let (line, column) = (anchor.line, anchor.column);
        let Some(row) = self.rows.get_mut(line) else {
            return;
        };
        let columns = row.len();
        if column >= columns {
            return;
        }
        if let Some(block) = &anchor.block {
            unbake_block(row, column, block);
        }
        let origin = FrameCell {
            c: ' ',
            spacer: false,
            image: None,
            underline: false,
            strikeout: false,
            ..row[column]
        };
        let composed = preedit_cells(&preedit.text, origin);

        let last = columns - 1;
        // Set when the right edge cuts a wide character in half: its first half, on
        // the last column, is drawn blank.
        let cut = if shift {
            let tail = row.split_off(column);
            row.extend(composed.iter().copied());
            row.extend(tail);
            let cut = row.get(columns).is_some_and(|cell| cell.spacer);
            row.truncate(columns);
            cut
        } else {
            for (target, cell) in row[column..].iter_mut().zip(&composed) {
                *target = *cell;
            }
            // The second half of a wide character drawn over loses its first half.
            let end = column + composed.len();
            if let Some(next) = row.get_mut(end).filter(|next| next.spacer) {
                *next = FrameCell::blank(next.fg, next.bg);
            }
            composed
                .get(columns - column)
                .is_some_and(|cell| cell.spacer)
        };
        if cut {
            let cell = &mut row[last];
            *cell = FrameCell::blank(cell.fg, cell.bg);
        }

        let caret = preedit.cursor.map(|(start, _)| {
            let before = preedit.text.get(..start).unwrap_or(&preedit.text);
            (column + text_width(before)).min(last)
        });
        self.ligature_break = caret.map(|caret| (line, caret));
        match (caret, anchor.block) {
            (None, _) => self.cursor = None,
            (Some(caret), Some(block)) => {
                bake_block(row, caret, block.color, block.text);
            }
            (Some(caret), None) => {
                if let Some(cursor) = &mut self.cursor {
                    cursor.column = caret;
                }
            }
        }
        if let Some(anchor) = &mut self.anchor {
            anchor.block = None;
        }
    }

    /// This frame with every color moved `factor` (0 to 1) toward the background: cell
    /// text and backgrounds, block marks and the cursor. The banner is left as is, and
    /// a factor of 0 changes nothing.
    pub fn dimmed(mut self, factor: f32) -> Self {
        let background = self.background;
        let dim = |color: Rgb| blend(color, background, factor);
        for cell in self.rows.iter_mut().flatten() {
            cell.fg = dim(cell.fg);
            cell.bg = dim(cell.bg);
        }
        let colors = &mut self.block_colors;
        for color in [
            &mut colors.success,
            &mut colors.failure,
            &mut colors.running,
            &mut colors.dim,
            &mut colors.card_tint,
        ] {
            *color = dim(*color);
        }
        self.progress_colors = self.progress_colors.map(dim);
        if let Some(cursor) = &mut self.cursor {
            cursor.color = dim(cursor.color);
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::triggers::TriggerColor;
    use alacritty_terminal::index::Side;
    use alacritty_terminal::selection::{Selection, SelectionType};

    use crate::timeline::testing::{Session, end, start};

    /// A 10x3 session fed with `bytes`, without any signal.
    fn session_with(bytes: &str) -> Session {
        let mut session = Session::sized(10, 3, 100);
        session.feed(bytes);
        session
    }

    fn view_rows(session: &Session) -> Vec<ViewRow> {
        view::rows(
            &session.timeline,
            &session.term,
            session.term.screen_lines(),
        )
    }

    fn capture_selected(session: &Session, selected_block: Option<BlockId>) -> Frame {
        let selection = selected_block.map_or_else(BlockSelection::default, BlockSelection::single);
        capture_selection(session, &selection)
    }

    fn capture_selection(session: &Session, selection: &BlockSelection) -> Frame {
        let rows = view_rows(session);
        Frame::capture(
            &session.term,
            &session.timeline,
            &rows,
            &Palette::default(),
            true,
            true,
            selection,
        )
    }

    fn capture(session: &Session, palette: &Palette, focused: bool) -> Frame {
        let rows = view_rows(session);
        Frame::capture(
            &session.term,
            &session.timeline,
            &rows,
            palette,
            focused,
            true,
            &BlockSelection::default(),
        )
    }

    fn row_text(frame: &Frame, line: usize) -> String {
        frame.rows[line]
            .iter()
            .filter(|c| !c.spacer)
            .map(|c| c.c)
            .collect()
    }

    fn texts(frame: &Frame) -> Vec<String> {
        (0..frame.rows.len())
            .map(|line| row_text(frame, line).trim_end().to_owned())
            .collect()
    }

    fn image_cell(image: u32, placement: u32, row: u32, col: u32) -> Option<ImageCell> {
        Some(ImageCell {
            image,
            placement,
            row,
            col,
        })
    }

    #[test]
    fn placeholder_cells_become_image_cells_without_text_or_background() {
        // Image 9, placement 3: the first cell gives its row and column, the next one
        // gives nothing and continues it.
        let session = session_with(&format!(
            "a\x1b[38;2;0;0;9;48;5;1m\x1b[58;2;0;0;3m{PLACEHOLDER}\u{030D}\u{0305}{PLACEHOLDER}\x1b[0mb"
        ));
        let frame = capture(&session, &Palette::default(), true);
        let cells = &frame.rows[0];
        assert_eq!(cells[0].image, None);
        assert_eq!(cells[1].image, image_cell(9, 3, 1, 0));
        // Column inferred from the left neighbour.
        assert_eq!(cells[2].image, image_cell(9, 3, 1, 1));
        assert_eq!(cells[3].image, None);
        for cell in &cells[1..3] {
            assert_eq!(cell.c, ' ');
            assert_eq!(cell.bg, frame.background);
            assert!(!cell.underline);
        }
        assert_eq!(row_text(&frame, 0).trim_end(), "a  b");
    }

    #[test]
    fn attach_images_lists_each_shown_placement_once() {
        use crate::renderer::graphics::{self, CursorMove, Placement, PlacementKind};

        let mut session = session_with("");
        graphics::place(&mut session.term, 9, 3, 2, 2, CursorMove::After);
        graphics::place(&mut session.term, 8, 1, 1, 1, CursorMove::After);
        let mut frame = capture(&session, &Palette::default(), true);
        assert!(frame.images.is_empty());

        let mut store = ImageStore::new();
        let pixels = Pixels::new(2, 1, vec![0; 8]).unwrap();
        store.insert(9, vec![pixels.clone()]);
        store.place(
            9,
            3,
            Placement {
                cols: 2,
                rows: 2,
                source: None,
                kind: PlacementKind::Internal,
                z: 0,
            },
        );
        frame.attach_images(&store);
        // Image 8 is not in the store: its cells draw nothing.
        assert_eq!(
            frame.images,
            vec![FrameImage {
                image: 9,
                placement: 3,
                cols: 2,
                rows: 2,
                source: SourceRect {
                    x: 0,
                    y: 0,
                    width: 2,
                    height: 1
                },
                pixels,
            }]
        );
    }

    #[test]
    fn an_export_carries_the_images_of_the_output() {
        use crate::renderer::graphics::{self, CursorMove, Placement, PlacementKind};
        use crate::timeline::testing::{COLUMNS, Session, end, start};

        let mut session = Session::new(100);
        session.feed(&format!("$ icat\r\n{}", start("icat")));
        graphics::place(&mut session.term, 9, 3, 2, 2, CursorMove::After);
        session.feed(&format!("\r\n{}", end(0)));
        let mut store = ImageStore::new();
        store.insert(9, vec![Pixels::new(2, 1, vec![0; 8]).unwrap()]);
        store.place(
            9,
            3,
            Placement {
                cols: 2,
                rows: 2,
                source: None,
                kind: PlacementKind::Internal,
                z: 0,
            },
        );
        let document = crate::timeline::export::testing::document(&session);
        let frame = Frame::export(
            &mut session.timeline,
            &document,
            &Palette::default(),
            &Colors::default(),
            COLUMNS,
            Lang::EnUs,
            &store,
        );
        assert_eq!(frame.images.len(), 1);
        assert!(frame.rows[1][0].image.is_some());
    }

    #[test]
    fn dimmed_by_zero_is_the_identity() {
        let session = session_with("\x1b[31;44mR\x1b[0m plain");
        let frame = capture(&session, &Palette::default(), true);
        assert_eq!(frame.clone().dimmed(0.0), frame);
    }

    #[test]
    fn dimmed_moves_colors_toward_the_background() {
        let session = session_with("\x1b[31;44mR\x1b[0m plain");
        let mut frame = capture(&session, &Palette::default(), true);
        frame.cursor = Some(FrameCursor {
            column: 0,
            line: 0,
            shape: CursorShape::Beam,
            color: Rgb {
                r: 255,
                g: 255,
                b: 255,
            },
        });
        let background = frame.background;
        let toward = |color: Rgb| blend(color, background, 0.3);
        let dimmed = frame.clone().dimmed(0.3);

        let (cell, before) = (dimmed.rows[0][0], frame.rows[0][0]);
        assert_eq!((cell.fg, cell.bg), (toward(before.fg), toward(before.bg)));
        assert_ne!(cell.fg, before.fg);
        // Default-background cells keep the background, so they still draw no rect.
        assert_eq!(dimmed.rows[0][5].bg, background);
        assert_eq!(dimmed.background, background);
        assert_eq!(
            dimmed.block_colors.card_tint,
            toward(frame.block_colors.card_tint)
        );
        assert_eq!(
            dimmed.block_colors.failure,
            toward(frame.block_colors.failure)
        );
        assert_eq!(
            dimmed.cursor.unwrap().color,
            toward(Rgb {
                r: 255,
                g: 255,
                b: 255
            })
        );
        // Text and layout are untouched.
        assert_eq!(texts(&dimmed), texts(&frame));
        assert_eq!(dimmed.row_tops, frame.row_tops);
    }

    #[test]
    fn captures_text_and_dimensions() {
        let frame = capture(&session_with("hello\r\nworld"), &Palette::default(), true);
        assert_eq!((frame.rows[0].len(), frame.rows.len()), (10, 2));
        assert_eq!(row_text(&frame, 0), "hello     ");
        assert_eq!(row_text(&frame, 1), "world     ");
    }

    #[test]
    fn applies_sgr_attributes() {
        let p = Palette::default();
        let frame = capture(&session_with("\x1b[1;31mR\x1b[0m\x1b[4mU"), &p, true);
        let r = frame.rows[0][0];
        assert!(r.bold);
        assert_eq!(r.fg, p.indexed[1]);
        assert!(frame.rows[0][1].underline);
        assert!(!frame.rows[0][1].bold);
    }

    #[test]
    fn truecolor_background() {
        let frame = capture(
            &session_with("\x1b[48;2;1;2;3mX"),
            &Palette::default(),
            true,
        );
        assert_eq!(frame.rows[0][0].bg, Rgb { r: 1, g: 2, b: 3 });
    }

    #[test]
    fn block_cursor_is_baked_into_cell() {
        let p = Palette::default();
        let frame = capture(&session_with("ab"), &p, true);
        assert_eq!(frame.cursor, None);
        assert_eq!(frame.rows[0][2].bg, p.cursor);
        assert_eq!(frame.rows[0][2].fg, p.cursor_text);
    }

    #[test]
    fn unfocused_cursor_is_hollow() {
        let frame = capture(&session_with("ab"), &Palette::default(), false);
        let cursor = frame.cursor.expect("cursor visible");
        assert_eq!((cursor.column, cursor.line), (2, 0));
        assert_eq!(cursor.shape, CursorShape::HollowBlock);
    }

    #[test]
    fn hidden_cursor_is_not_drawn() {
        let p = Palette::default();
        let frame = capture(&session_with("\x1b[?25l"), &p, true);
        assert_eq!(frame.cursor, None);
        assert_eq!(frame.rows[0][0].bg, p.background);
    }

    fn capture_blink(session: &Session, focused: bool, cursor_visible: bool) -> Frame {
        let rows = view_rows(session);
        Frame::capture(
            &session.term,
            &session.timeline,
            &rows,
            &Palette::default(),
            focused,
            cursor_visible,
            &BlockSelection::default(),
        )
    }

    #[test]
    fn hidden_blink_phase_hides_the_cursor() {
        let p = Palette::default();
        let block = capture_blink(&session_with("ab"), true, false);
        assert_eq!(block.cursor, None);
        assert_eq!(block.rows[0][2].bg, p.background);

        let beam = capture_blink(&session_with("ab\x1b[5 q"), true, false);
        assert_eq!(beam.cursor, None);
    }

    #[test]
    fn visible_blink_phase_draws_the_cursor() {
        let beam = capture_blink(&session_with("ab\x1b[5 q"), true, true);
        assert_eq!(
            beam.cursor.expect("cursor visible").shape,
            CursorShape::Beam
        );
    }

    #[test]
    fn unfocused_cursor_ignores_the_blink_phase() {
        let frame = capture_blink(&session_with("ab"), false, false);
        assert_eq!(
            frame.cursor.expect("cursor visible").shape,
            CursorShape::HollowBlock
        );
    }

    #[test]
    fn ligature_break_follows_the_cursor_whatever_the_blink_and_focus() {
        let session = session_with("ab");
        for (focused, cursor_visible) in [(true, true), (true, false), (false, false)] {
            let frame = capture_blink(&session, focused, cursor_visible);
            assert_eq!(
                frame.ligature_break,
                Some((0, 2)),
                "{focused} {cursor_visible}"
            );
        }
    }

    #[test]
    fn ligature_break_is_unset_when_the_cursor_is_hidden_or_out_of_view() {
        let hidden = capture(&session_with("\x1b[?25l"), &Palette::default(), true);
        assert_eq!(hidden.ligature_break, None);

        let mut session = session_with("1\r\n2\r\n3\r\n4\r\n5");
        let id = session.timeline.current().id;
        view::scroll_block(&mut session.timeline, &session.term, id, 3, 2);
        let scrolled = capture(&session, &Palette::default(), true);
        assert_eq!(scrolled.ligature_break, None);
    }

    fn select<L>(term: &mut Term<L>, start: (i32, usize), end: (i32, usize)) {
        let start = Point::new(Line(start.0), Column(start.1));
        let end = Point::new(Line(end.0), Column(end.1));
        let mut selection = Selection::new(SelectionType::Simple, start, Side::Left);
        selection.update(end, Side::Right);
        term.selection = Some(selection);
    }

    #[test]
    fn selected_cells_use_the_selection_background() {
        let p = Palette::default();
        assert_eq!(p.selection_foreground, None);
        let mut session = session_with("\x1b[31mhe\x1b[0mllo\r\n");
        select(&mut session.term, (0, 1), (0, 2));
        let frame = capture(&session, &p, true);
        // Each cell keeps its own foreground.
        assert_eq!(frame.rows[0][1].fg, p.indexed[1]);
        assert_eq!(frame.rows[0][2].fg, p.foreground);
        for column in [1, 2] {
            assert_eq!(frame.rows[0][column].bg, p.selection_background);
        }
        for column in [0, 3] {
            assert_eq!(frame.rows[0][column].bg, p.background);
        }
    }

    #[test]
    fn selection_foreground_overrides_the_cell_foreground() {
        let mut p = Palette::default();
        let white = Rgb {
            r: 255,
            g: 255,
            b: 255,
        };
        p.selection_foreground = Some(white);
        let mut session = session_with("\x1b[31mhello\r\n");
        select(&mut session.term, (0, 1), (0, 2));
        let frame = capture(&session, &p, true);
        assert_eq!(frame.rows[0][1].fg, white);
        assert_eq!(frame.rows[0][0].fg, p.indexed[1]);
    }

    #[test]
    fn selected_wide_char_is_fully_highlighted() {
        let p = Palette::default();
        let mut session = session_with("x日\r\n");
        select(&mut session.term, (0, 1), (0, 1));
        let frame = capture(&session, &p, true);
        assert!(frame.rows[0][2].spacer);
        for column in [1, 2] {
            assert_eq!(frame.rows[0][column].bg, p.selection_background);
        }
        assert_eq!(frame.rows[0][0].bg, p.background);

        // Selecting only the spacer highlights the whole character too.
        select(&mut session.term, (0, 2), (0, 2));
        let frame = capture(&session, &p, true);
        for column in [1, 2] {
            assert_eq!(frame.rows[0][column].bg, p.selection_background);
        }
    }

    #[test]
    fn block_cursor_wins_over_selection() {
        let p = Palette::default();
        let mut session = session_with("ab");
        select(&mut session.term, (0, 0), (0, 4));
        let frame = capture(&session, &p, true);
        assert_eq!(frame.rows[0][2].bg, p.cursor);
        assert_eq!(frame.rows[0][2].fg, p.cursor_text);
        assert_eq!(frame.rows[0][1].bg, p.selection_background);
    }

    #[test]
    fn wide_chars_mark_spacer() {
        let frame = capture(&session_with("日x"), &Palette::default(), true);
        assert_eq!(frame.rows[0][0].c, '日');
        assert!(frame.rows[0][1].spacer);
        assert_eq!(frame.rows[0][2].c, 'x');
    }

    #[test]
    fn scrolled_block_shows_older_rows_and_hides_the_cursor() {
        let mut session = session_with("1\r\n2\r\n3\r\n4\r\n5");
        let id = session.timeline.current().id;
        view::scroll_block(&mut session.timeline, &session.term, id, 3, 2);
        let frame = capture(&session, &Palette::default(), false);
        assert_eq!(texts(&frame), ["2", "3"]);
        assert_eq!(frame.cursor, None);
    }

    #[test]
    fn selection_follows_scrolled_rows() {
        let p = Palette::default();
        let mut session = session_with("1\r\n2\r\n3\r\n4\r\n5");
        // Grid line -1 holds "2", history line of the live grid.
        select(&mut session.term, (-1, 0), (-1, 0));
        let id = session.timeline.current().id;
        view::scroll_block(&mut session.timeline, &session.term, id, 3, 2);
        let frame = capture(&session, &p, true);
        assert_eq!(texts(&frame), ["2", "3"]);
        assert_eq!(frame.rows[0][0].bg, p.selection_background);
        assert_eq!(frame.rows[1][0].bg, p.background);
    }

    fn card(rows: Range<usize>, status: Option<Status>, chevron: Option<Fold>) -> Card {
        Card {
            rows,
            clipped_top: false,
            status,
            chevron,
            bookmark: None,
            assistant: None,
            fold_progress: 1.0,
            selected: false,
            scroll: None,
            progress: None,
            host: None,
        }
    }

    #[test]
    fn without_signals_the_session_is_one_neutral_card() {
        let frame = capture(&session_with("hello\r\nworld"), &Palette::default(), true);
        assert_eq!(frame.decorations, vec![RowDecoration::default(); 2]);
        assert_eq!(frame.cards, [card(0..2, None, None)]);
    }

    /// Two finished commands ("ls" printing "out", "false" printing nothing), then a
    /// prompt, in a 10x8 session.
    fn two_blocks() -> Session {
        let mut session = Session::sized(10, 8, 1000);
        session.command("ls", &["out"], 0);
        session.command("false", &[], 1);
        session.feed("$ ");
        session
    }

    fn underlined(frame: &Frame) -> Vec<String> {
        frame
            .rows
            .iter()
            .map(|row| {
                row.iter()
                    .map(|c| if c.underline { 'u' } else { '.' })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn the_hovered_link_range_is_underlined_across_wrapped_rows() {
        let session = session_with("ab https://x.y/z");
        let rows = view_rows(&session);
        let mut frame = capture(&session, &Palette::default(), true);
        let range = Point::new(Line(0), Column(3))..=Point::new(Line(1), Column(5));
        frame.underline_link(&rows, RowSource::Live, &range);
        assert_eq!(underlined(&frame), ["...uuuuuuu", "uuuuuu...."]);
    }

    #[test]
    fn the_hovered_link_only_underlines_its_own_source() {
        let session = two_blocks();
        let rows = view_rows(&session);
        let mut frame = capture(&session, &Palette::default(), true);
        let range = Point::new(Line(0), Column(0))..=Point::new(Line(0), Column(2));
        frame.underline_link(&rows, RowSource::Output(BlockId(0)), &range);
        assert_eq!(
            underlined(&frame),
            ["..........", "uuu.......", "..........", ".........."]
        );
    }

    const MATCH_BG: Rgb = Rgb { r: 1, g: 2, b: 3 };
    const CURRENT_BG: Rgb = Rgb { r: 4, g: 5, b: 6 };

    fn search_colors() -> UiColors {
        let mut colors = UiColors::uniform(Rgb { r: 9, g: 9, b: 9 });
        colors.search_match_background = MATCH_BG;
        colors.search_current_background = CURRENT_BG;
        colors
    }

    /// Each cell: `m` on a match background, `c` on the current one, `.` otherwise.
    fn highlighted(frame: &Frame) -> Vec<String> {
        frame
            .rows
            .iter()
            .map(|row| {
                row.iter()
                    .map(|c| match c.bg {
                        MATCH_BG => 'm',
                        CURRENT_BG => 'c',
                        _ => '.',
                    })
                    .collect()
            })
            .collect()
    }

    fn span(line: i32, first: usize, last: usize) -> RangeInclusive<Point> {
        Point::new(Line(line), Column(first))..=Point::new(Line(line), Column(last))
    }

    const LABEL_FG: Rgb = Rgb {
        r: 200,
        g: 200,
        b: 200,
    };
    const LABEL_BG: Rgb = Rgb {
        r: 10,
        g: 20,
        b: 30,
    };
    const TARGET_BG: Rgb = Rgb {
        r: 11,
        g: 21,
        b: 31,
    };
    const CHECKED_BG: Rgb = Rgb {
        r: 12,
        g: 22,
        b: 32,
    };

    fn hint_colors() -> UiColors {
        let mut colors = UiColors::uniform(Rgb { r: 9, g: 9, b: 9 });
        colors.hint_label_foreground = LABEL_FG;
        colors.hint_label_background = LABEL_BG;
        colors.hint_target_background = TARGET_BG;
        colors.hint_checked_background = CHECKED_BG;
        colors
    }

    fn hint(first: usize, last: usize, label: Option<&str>, typed: usize) -> HintLabel {
        HintLabel {
            source: RowSource::Live,
            range: span(0, first, last),
            label: label.map(str::to_owned),
            typed,
            checked: false,
            marked: false,
        }
    }

    fn with_labels(text: &str, labels: Vec<HintLabel>) -> Frame {
        let session = session_with(text);
        let rows = view_rows(&session);
        let mut frame = capture(&session, &Palette::default(), true);
        frame.with_hints(&rows, &HintView { labels }, &hint_colors());
        frame
    }

    /// Each cell: `t` a target, `c` a checked one, `.` otherwise.
    fn hinted(frame: &Frame) -> String {
        frame.rows[0]
            .iter()
            .map(|c| match c.bg {
                TARGET_BG => 't',
                CHECKED_BG => 'c',
                _ => '.',
            })
            .collect()
    }

    fn text_of(frame: &Frame) -> String {
        frame.rows[0].iter().map(|c| c.c).collect()
    }

    /// Column and text of each badge.
    fn badges(frame: &Frame) -> Vec<(isize, String)> {
        frame
            .badges
            .iter()
            .map(|b| (b.column, b.text.iter().map(|&(c, _)| c).collect()))
            .collect()
    }

    #[test]
    fn a_hint_label_goes_before_its_target_without_moving_the_text() {
        let frame = with_labels("ab 12345", vec![hint(3, 7, Some("a"), 0)]);
        assert_eq!(text_of(&frame), "ab 12345  ");
        assert_eq!(hinted(&frame), "...ttttt..");
        assert_eq!(badges(&frame), [(2, "a".to_owned())]);
        assert_eq!(frame.badges[0].background, LABEL_BG);
        assert_eq!(frame.cursor, None);
    }

    #[test]
    fn a_hint_label_takes_the_margin_or_else_covers_its_target() {
        // The margin counts as a blank cell.
        let frame = with_labels("12345", vec![hint(0, 4, Some("a"), 0)]);
        assert_eq!(badges(&frame), [(-1, "a".to_owned())]);
        // Two letters after one blank cell: one of them on the target.
        let frame = with_labels("x 12345", vec![hint(2, 6, Some("ab"), 0)]);
        assert_eq!(badges(&frame), [(1, "ab".to_owned())]);
        // Text glued to the target: the label covers its start.
        let frame = with_labels("(12345", vec![hint(1, 5, Some("a"), 0)]);
        assert_eq!(badges(&frame), [(1, "a".to_owned())]);
    }

    #[test]
    fn hint_labels_of_a_row_do_not_overlap() {
        let labels = vec![hint(0, 1, Some("ab"), 0), hint(3, 4, Some("cd"), 0)];
        let frame = with_labels("12 34", labels);
        assert_eq!(
            badges(&frame),
            [(-1, "ab".to_owned()), (2, "cd".to_owned())]
        );
    }

    #[test]
    fn the_text_out_of_the_hint_targets_is_dimmed() {
        let session = session_with("ab 12345");
        let rows = view_rows(&session);
        let plain = capture(&session, &Palette::default(), true);
        let mut frame = plain.clone();
        let labels = vec![hint(3, 7, None, 0)];
        frame.with_hints(&rows, &HintView { labels }, &hint_colors());
        assert_ne!(frame.rows[0][0].fg, plain.rows[0][0].fg);
        assert_eq!(frame.rows[0][3].fg, plain.rows[0][3].fg);
    }

    #[test]
    fn typed_hint_letters_are_dimmed() {
        let frame = with_labels("12345", vec![hint(0, 4, Some("as"), 1)]);
        let [typed, left] = [frame.badges[0].text[0].1, frame.badges[0].text[1].1];
        assert_eq!(typed, blend(LABEL_FG, LABEL_BG, HINT_TYPED_DIM));
        assert_eq!(left, LABEL_FG);
    }

    #[test]
    fn a_checked_target_is_marked_with_or_without_a_label() {
        let mut labelled = hint(2, 4, Some("a"), 0);
        labelled.checked = true;
        labelled.marked = true;
        let mut unlabelled = hint(7, 9, None, 0);
        unlabelled.checked = true;
        unlabelled.marked = true;
        let frame = with_labels("  345  890", vec![labelled, unlabelled]);
        assert_eq!(hinted(&frame), "..ccc..ccc");
        assert_eq!(badges(&frame), [(0, "✓a".to_owned()), (6, "✓".to_owned())]);
        assert_eq!(frame.badges[0].background, HINT_CHECKED_BADGE);
    }

    #[test]
    fn checking_a_target_leaves_its_label_in_place() {
        // One blank cell before the target, then none before the margin.
        for (text, first, column) in [("x(12", 2, 2), ("12", 0, -1)] {
            let mut label = hint(first, first + 1, Some("a"), 0);
            let plain = with_labels(text, vec![label.clone()]);
            assert_eq!(badges(&plain), [(column, "a".to_owned())], "{text}");
            label.checked = true;
            label.marked = true;
            label.marked = true;
            let checked = with_labels(text, vec![label]);
            assert_eq!(badges(&checked), [(column - 1, "✓a".to_owned())], "{text}");
        }
    }

    #[test]
    fn a_target_starting_above_the_view_is_labelled_on_its_first_visible_row() {
        let session = session_with("x");
        let rows = view_rows(&session);
        let mut frame = capture(&session, &Palette::default(), true);
        let mut label = hint(5, 0, Some("a"), 0);
        label.range = Point::new(Line(-1), Column(5))..=Point::new(Line(0), Column(0));
        frame.with_hints(
            &rows,
            &HintView {
                labels: vec![label],
            },
            &hint_colors(),
        );
        assert_eq!((frame.badges[0].row, frame.badges[0].column), (0, -1));
    }

    #[test]
    fn a_hint_of_a_source_missing_from_the_view_changes_nothing() {
        let mut label = hint(0, 2, Some("a"), 0);
        label.source = RowSource::Output(BlockId(0));
        let frame = with_labels("123", vec![label]);
        assert_eq!(hinted(&frame), "..........");
        assert!(frame.badges.is_empty());
    }

    #[test]
    fn search_matches_get_their_background_and_the_current_one_its_own() {
        let session = session_with("foo bar foo");
        let rows = view_rows(&session);
        let mut frame = capture(&session, &Palette::default(), true);
        let before = frame.clone();
        let matches = [
            (RowSource::Live, span(0, 0, 2)),
            (RowSource::Live, span(0, 8, 9)),
        ];
        frame.highlight_matches(&rows, &matches, Some(1), &search_colors());
        assert_eq!(highlighted(&frame), ["mmm.....cc", ".........."]);
        // Only the backgrounds change: the text keeps its colors.
        for (row, old) in frame.rows.iter().zip(&before.rows) {
            for (cell, old) in row.iter().zip(old) {
                assert_eq!((cell.c, cell.fg), (old.c, old.fg));
            }
        }
    }

    fn highlight(
        source: RowSource,
        range: RangeInclusive<Point>,
        color: TriggerColor,
    ) -> Highlight {
        Highlight {
            source,
            range,
            color,
        }
    }

    #[test]
    fn triggers_tint_the_background_and_the_last_one_wins() {
        let session = session_with("foo bar");
        let rows = view_rows(&session);
        let palette = Palette::default();
        let mut frame = capture(&session, &palette, true);
        let before = frame.clone();
        let highlights = [
            highlight(RowSource::Live, span(0, 0, 6), TriggerColor::Red),
            highlight(RowSource::Live, span(0, 4, 6), TriggerColor::Green),
        ];
        frame.highlight_triggers(&rows, &highlights, &palette);
        let tint = |color| blend(before.rows[0][0].bg, palette.named(color), TRIGGER_TINT);
        assert_eq!(frame.rows[0][0].bg, tint(NamedColor::Red));
        assert_eq!(frame.rows[0][4].bg, tint(NamedColor::Green));
        assert_eq!(frame.rows[0][7], before.rows[0][7]);
        assert_eq!(frame.rows[0][0].fg, before.rows[0][0].fg);
    }

    #[test]
    fn the_search_paints_over_the_triggers() {
        let session = session_with("foo bar");
        let rows = view_rows(&session);
        let palette = Palette::default();
        let mut frame = capture(&session, &palette, true);
        let line = highlight(RowSource::Live, span(0, 0, 6), TriggerColor::Red);
        frame.highlight_triggers(&rows, &[line], &palette);
        frame.highlight_matches(
            &rows,
            &[(RowSource::Live, span(0, 0, 2))],
            None,
            &search_colors(),
        );
        assert_eq!(highlighted(&frame)[0], "mmm.......");
    }

    #[test]
    fn a_search_match_is_highlighted_across_wrapped_rows() {
        let session = session_with("ab foo-barbaz");
        let rows = view_rows(&session);
        let mut frame = capture(&session, &Palette::default(), true);
        let range = Point::new(Line(0), Column(3))..=Point::new(Line(1), Column(2));
        frame.highlight_matches(&rows, &[(RowSource::Live, range)], None, &search_colors());
        assert_eq!(highlighted(&frame), ["...mmmmmmm", "mmm......."]);
    }

    #[test]
    fn a_search_match_of_a_source_missing_from_the_view_changes_nothing() {
        let session = two_blocks();
        let rows = view_rows(&session);
        let mut frame = capture(&session, &Palette::default(), true);
        let before = frame.clone();
        let matches = [
            (RowSource::Output(BlockId(7)), span(0, 0, 2)),
            (RowSource::Header(BlockId(9)), span(0, 0, 2)),
        ];
        frame.highlight_matches(&rows, &matches, Some(0), &search_colors());
        assert_eq!(frame, before);
        // The same range in a source of the view is highlighted, on its rows only.
        let matches = [(RowSource::Output(BlockId(0)), span(0, 0, 2))];
        frame.highlight_matches(&rows, &matches, Some(0), &search_colors());
        assert_eq!(
            highlighted(&frame),
            ["..........", "ccc.......", "..........", ".........."]
        );
    }

    #[test]
    fn rows_come_from_frozen_and_live_sources() {
        let session = two_blocks();
        let rows = view_rows(&session);
        let sources: Vec<RowSource> = rows.iter().map(|row| row.source).collect();
        assert_eq!(
            sources,
            [
                RowSource::Header(BlockId(0)),
                RowSource::Output(BlockId(0)),
                RowSource::Header(BlockId(1)),
                RowSource::Live,
            ]
        );
        let frame = capture(&session, &Palette::default(), true);
        assert_eq!(texts(&frame), ["$ ls", "out", "$ false", "$"]);
        // The cursor is on the live row.
        assert_eq!(frame.rows[3][2].bg, Palette::default().cursor);
    }

    #[test]
    fn cards_of_finished_failed_and_active_prompt_blocks() {
        let frame = capture(&two_blocks(), &Palette::default(), true);
        assert_eq!(
            frame.cards,
            vec![
                // A finished block with output: an unfolded chevron.
                card(0..2, Some(Status::Success), Some(Fold::Unfolded)),
                // No output: no chevron.
                card(2..3, Some(Status::Failure(1)), None),
                // The active prompt: a neutral card.
                card(3..4, None, None),
            ]
        );
        assert!(frame.decorations.iter().all(|d| d.summary.is_none()));
        let p = Palette::default();
        assert_eq!(frame.block_colors.success, p.indexed[2]);
        assert_eq!(frame.block_colors.failure, p.indexed[1]);
        assert_eq!(frame.block_colors.running, p.indexed[3]);
        assert_eq!(frame.block_colors.dim, p.named(NamedColor::DimForeground));
        assert_eq!(frame.block_colors.card_tint, p.foreground);
    }

    #[test]
    fn blend_moves_each_channel_toward_the_target() {
        let black = Rgb { r: 0, g: 0, b: 0 };
        let white = Rgb {
            r: 255,
            g: 255,
            b: 255,
        };
        assert_eq!(blend(black, white, 0.0), black);
        assert_eq!(blend(black, white, 1.0), white);
        assert_eq!(
            blend(black, white, 0.06),
            Rgb {
                r: 15,
                g: 15,
                b: 15
            }
        );
        assert_eq!(
            blend(white, black, 0.14),
            Rgb {
                r: 219,
                g: 219,
                b: 219
            }
        );
    }

    #[test]
    fn card_of_a_block_continuing_above_the_view_is_clipped() {
        let mut session = Session::sized(10, 4, 100);
        session.command("seq", &["1", "2", "3"], 0);
        session.feed("$ ");
        let frame = capture(&session, &Palette::default(), true);
        // The block's header and first rows are above the view: no chevron. Capped at
        // 3 rows, it shows its last 2 output rows of 3: a scroll indicator.
        assert_eq!(texts(&frame), ["2", "3", "$"]);
        assert_eq!(
            frame.cards,
            vec![
                Card {
                    clipped_top: true,
                    scroll: Some(ScrollBar {
                        rows: 0..2,
                        start: 1.0 / 3.0,
                        length: 2.0 / 3.0,
                    }),
                    ..card(0..2, Some(Status::Success), None)
                },
                card(2..3, None, None),
            ]
        );
    }

    /// A finished `seq` printing 1 to 6 then a prompt, in a 10x6 session: capped at 5
    /// rows, the block shows its header and its last 4 output rows of 6; with the
    /// prompt's card below, its header is above the view.
    fn tall_block() -> Session {
        let mut session = Session::sized(10, 6, 100);
        session.command("seq", &["1", "2", "3", "4", "5", "6"], 0);
        session.feed("$ ");
        session
    }

    #[test]
    fn scroll_indicator_beside_the_output_of_a_capped_block() {
        let mut session = tall_block();
        let frame = capture(&session, &Palette::default(), true);
        assert_eq!(texts(&frame), ["3", "4", "5", "6", "$"]);
        let bar = ScrollBar {
            rows: 0..4,
            start: 2.0 / 6.0,
            length: 4.0 / 6.0,
        };
        assert_eq!(frame.cards[0].scroll, Some(bar.clone()));
        // The prompt's card does not scroll.
        assert_eq!(frame.cards[1].scroll, None);

        // Scrolled to its top, the whole block is revealed, its command back at the
        // top, and the thumb moves up beside the output rows.
        let lines = session.term.screen_lines();
        view::scroll_block(&mut session.timeline, &session.term, BlockId(0), lines, 5);
        let frame = capture(&session, &Palette::default(), true);
        assert_eq!(texts(&frame), ["$ seq", "1", "2", "3", "4"]);
        assert_eq!(
            frame.cards[0].scroll,
            Some(ScrollBar {
                rows: 1..5,
                start: 0.0,
                ..bar
            })
        );
    }

    #[test]
    fn no_scroll_indicator_on_a_folded_block() {
        let mut session = tall_block();
        session.timeline.toggle_fold(BlockId(0));
        let frame = capture(&session, &Palette::default(), true);
        assert!(frame.cards.iter().all(|card| card.scroll.is_none()));
    }

    #[test]
    fn scroll_indicator_on_the_live_output_of_a_tall_current_block() {
        // No signal: one block holding the whole session, capped at 2 rows of 3 lines.
        let frame = capture(
            &session_with("1\r\n2\r\n3\r\n4\r\n5"),
            &Palette::default(),
            true,
        );
        assert_eq!(
            frame.cards[0].scroll,
            Some(ScrollBar {
                rows: 0..2,
                start: 3.0 / 5.0,
                length: 2.0 / 5.0,
            })
        );
    }

    #[test]
    fn block_selection_marks_the_card() {
        let session = two_blocks();
        let frame = capture_selected(&session, Some(BlockId(0)));
        let selected: Vec<_> = frame.cards.iter().map(|card| card.selected).collect();
        assert_eq!(selected, [true, false, false]);
        let p = Palette::default();
        assert!(
            frame
                .rows
                .iter()
                .flatten()
                .all(|cell| cell.bg != p.selection_background)
        );
    }

    #[test]
    fn every_block_of_the_selection_has_a_selected_card() {
        let mut session = Session::sized(20, 10, 1000);
        session.command("a", &["1"], 0);
        session.command("b", &["2"], 0);
        session.command("c", &["3"], 0);
        session.feed("$ ");
        let mut selection = BlockSelection::default();
        for id in [0, 2] {
            selection.press(&session.timeline, BlockId(id), false, true);
        }
        let frame = capture_selection(&session, &selection);
        let selected: Vec<bool> = frame.cards.iter().map(|card| card.selected).collect();
        assert_eq!(selected, [true, false, true, false]);
    }

    #[test]
    fn selected_block_no_longer_in_the_timeline_marks_no_card() {
        let session = two_blocks();
        let frame = capture_selected(&session, Some(BlockId(7)));
        assert!(frame.cards.iter().all(|card| !card.selected));
    }

    #[test]
    fn selected_current_block_marks_its_card() {
        let session = two_blocks();
        let frame = capture_selected(&session, Some(session.timeline.current().id));
        let selected: Vec<_> = frame.cards.iter().map(|card| card.selected).collect();
        assert_eq!(selected, [false, false, true]);
    }

    #[test]
    fn selection_in_a_frozen_block_highlights_its_cells() {
        let mut session = two_blocks();
        let output = &mut session.timeline.block_mut(BlockId(0)).unwrap().output;
        select(output, (0, 0), (0, 1));
        let p = Palette::default();
        let frame = capture(&session, &p, true);
        assert_eq!(frame.rows[1][0].bg, p.selection_background);
        assert_eq!(frame.rows[1][1].bg, p.selection_background);
        assert_eq!(frame.rows[1][2].bg, p.background);
        // Same lines in other sources are not highlighted.
        assert_eq!(frame.rows[0][0].bg, p.background);
        assert_eq!(frame.rows[2][0].bg, p.background);
    }

    #[test]
    fn folded_block_shows_a_summary_row_and_a_folded_chevron() {
        let mut session = Session::sized(10, 8, 1000);
        session.command("seq", &["1", "2", "3"], 0);
        session.feed("$ ");
        session.timeline.toggle_fold(BlockId(0));
        let frame = capture(&session, &Palette::default(), true);
        assert_eq!(texts(&frame), ["$ seq", "", "$"]);
        assert_eq!(
            frame.cards,
            [
                card(0..2, Some(Status::Success), Some(Fold::Folded)),
                card(2..3, None, None)
            ]
        );
        let summaries: Vec<_> = frame.decorations.iter().map(|d| d.summary).collect();
        assert_eq!(summaries, [None, Some(3), None]);
    }

    #[test]
    fn the_card_of_a_prompt_with_leading_blank_rows_is_not_clipped() {
        let mut session = Session::sized(10, 6, 100);
        session.feed(&format!("$ a\r\n{}a1\r\n{}\r\n$ ", start("a"), end(0)));
        let frame = capture(&session, &Palette::default(), true);
        assert_eq!(texts(&frame), ["$ a", "a1", "$"]);
        assert_eq!(frame.cards[1], card(2..3, None, None));
    }

    #[test]
    fn the_bookmark_icon_shows_on_a_marked_card_and_is_offered_on_the_hovered_one() {
        let mut session = Session::sized(10, 8, 1000);
        session.command("ls", &["out"], 0);
        session.command("pwd", &["out"], 0);
        session.feed("$ ");
        session.timeline.add_bookmark(BlockId(0));
        let current = session.timeline.current().id;
        let rows = view_rows(&session);
        let (term, timeline) = (&session.term, &session.timeline);
        let (_, mut cards) = marks(term, timeline, &rows);
        let shown = |cards: &[Card]| cards.iter().map(|c| c.bookmark.clone()).collect::<Vec<_>>();
        assert_eq!(
            shown(&cards),
            [Some(BookmarkMark::Set { name: None }), None, None]
        );
        // The prompt cannot be marked, a marked block stays filled.
        offer_bookmark(&mut cards, timeline, &rows, current);
        offer_bookmark(&mut cards, timeline, &rows, BlockId(0));
        offer_bookmark(&mut cards, timeline, &rows, BlockId(1));
        assert_eq!(
            shown(&cards),
            [
                Some(BookmarkMark::Set { name: None }),
                Some(BookmarkMark::Offered),
                None
            ]
        );
        let prompt = cards[2].rows.start;
        assert!(has_bookmark_control(term, timeline, &rows, 0));
        assert!(!has_bookmark_control(term, timeline, &rows, 1));
        assert!(!has_bookmark_control(term, timeline, &rows, prompt));
    }

    #[test]
    fn has_chevron_only_on_the_first_row_of_a_card_with_one() {
        let session = two_blocks();
        let rows = view_rows(&session);
        let (term, timeline) = (&session.term, &session.timeline);
        assert!(has_chevron(term, timeline, &rows, 0));
        assert!(!has_chevron(term, timeline, &rows, 1));
        assert!(!has_chevron(term, timeline, &rows, 2));
        assert!(!has_chevron(term, timeline, &rows, 3));
    }

    #[test]
    fn running_block_has_a_running_card_and_no_chevron() {
        let mut session = Session::sized(10, 6, 100);
        session.feed(&format!("$ yes\r\n{}y\r\ny\r\n", start("yes")));
        let frame = capture(&session, &Palette::default(), true);
        assert_eq!(texts(&frame), ["$ yes", "y", "y", ""]);
        assert_eq!(frame.cards, [card(0..4, Some(Status::Running), None)]);
        session.feed(&end(0));
        let frame = capture(&session, &Palette::default(), true);
        assert_eq!(frame.cards[0].status, Some(Status::Success));
    }

    fn indeterminate() -> ProgressView {
        ProgressView {
            state: crate::terminal::progress::ProgressState::Indeterminate,
            value: 0,
            offset: 0.5,
        }
    }

    #[test]
    fn progress_goes_on_the_card_of_the_running_block() {
        let mut session = two_blocks();
        session.feed(&format!("$ yes\r\n{}y\r\n", start("yes")));
        let mut frame = capture(&session, &Palette::default(), true);
        frame.show_progress(indeterminate(), 3.0);
        let running: Vec<_> = frame
            .cards
            .iter()
            .map(|card| (card.status, card.progress.is_some()))
            .filter(|(_, shown)| *shown)
            .collect();
        assert_eq!(running, [(Some(Status::Running), true)]);
        assert_eq!(frame.progress_thickness, 3.0);
    }

    #[test]
    fn progress_is_not_shown_without_a_running_block() {
        let mut frame = capture(&two_blocks(), &Palette::default(), true);
        frame.show_progress(indeterminate(), 3.0);
        assert!(frame.cards.iter().all(|card| card.progress.is_none()));
        assert_eq!(frame.progress_thickness, 0.0);
    }

    #[test]
    fn progress_colors_come_from_the_palette_and_dim_with_the_frame() {
        let p = Palette::default();
        let frame = capture(&two_blocks(), &p, true);
        assert_eq!(
            frame.progress_colors,
            ProgressColors::resolve(&p, &Colors::default())
        );
        let dimmed = frame.clone().dimmed(0.5);
        assert_eq!(
            dimmed.progress_colors.error,
            blend(frame.progress_colors.error, frame.background, 0.5)
        );
    }

    #[test]
    fn a_name_takes_the_free_cells_and_at_least_a_third_of_the_row() {
        let label = |name, used| name_label(name, used, 30);
        assert_eq!(label("build", 4), Some((25, "build".to_owned())));
        // Content up to the edge leaves a third of the row.
        assert_eq!(
            label("a very long bookmark name", 30),
            Some((20, "a very lo…".to_owned()))
        );
        // Free room beyond a third is used.
        assert_eq!(
            label("a very long bookmark name", 2),
            Some((5, "a very long bookmark name".to_owned()))
        );
        // Wide characters take two cells and are never cut in two.
        assert_eq!(name_label("漢漢漢", 0, 4), Some((1, "漢…".to_owned())));
        assert_eq!(name_label("", 0, 30), None);
        assert_eq!(name_label("x", 0, 1), None);
        assert_eq!(name_label("x", 0, 2), Some((1, "x".to_owned())));
    }

    #[test]
    fn a_folded_block_keeps_its_name_and_answers_under_it() {
        let mut session = Session::new(100);
        session.command("echo hello", &["hello"], 0);
        let id = BlockId(0);
        session.timeline.name_bookmark(id, "build");
        session.timeline.toggle_fold(id);
        let view = view_rows(&session);
        let (_, cards) = marks(&session.term, &session.timeline, &view);
        assert_eq!(
            cards[0].bookmark,
            Some(BookmarkMark::Set {
                name: Some("build".into())
            })
        );
        let columns = session.term.columns();
        let under =
            |row, column| bookmark_name_under(&session.term, &session.timeline, &view, row, column);
        assert_eq!(under(0, columns - 1), Some(id));
        assert_eq!(under(0, columns - 5), Some(id));
        assert_eq!(under(0, columns - 6), None);
        assert_eq!(under(1, columns - 1), None);
    }

    #[test]
    fn the_structured_view_label_sits_on_the_last_header_row() {
        let mut session = Session::sized(40, 10, 1000);
        session.timeline.set_filter_label("Filter:");
        session.command("cat", &["{\"a\": 1}"], 0);
        let queued = session.timeline.queue_detection([BlockId(0)]);
        let (format, data) =
            crate::timeline::structured::detect::detect(&queued[0].1).expect("structured");
        session.timeline.set_detection(
            BlockId(0),
            Detection::Found(format, Arc::new(data), WARN_SIZE + 1),
        );
        let view = view::rows(&session.timeline, &session.term, 10);
        let (decorations, _) = marks(&session.term, &session.timeline, &view);
        let badge = Badge {
            format,
            open: false,
            warn: true,
        };
        assert_eq!(decorations[0].badge, Some(badge));
        assert!(decorations[1..].iter().all(|d| d.badge.is_none()));
        assert_eq!(badge.label(Lang::EnUs), "JSON ⚠");

        // "$ cat", a space, then the label.
        let under = |column| {
            badge_under(
                &session.term,
                &session.timeline,
                &view,
                0,
                column,
                Lang::EnUs,
            )
            .map(|(id, _)| id)
        };
        assert_eq!(under(5), None);
        assert_eq!(under(6), Some(BlockId(0)));
        assert_eq!(under(11), Some(BlockId(0)));
        assert_eq!(under(12), None);

        assert!(session.timeline.toggle_structured(BlockId(0), 40));
        let view = view::rows(&session.timeline, &session.term, 10);
        let (decorations, _) = marks(&session.term, &session.timeline, &view);
        assert_eq!(
            decorations[0].badge.map(|badge| badge.label(Lang::Fr)),
            Some("Texte ⚠".to_owned())
        );
    }

    #[test]
    fn a_running_command_has_its_label_on_its_header() {
        use crate::timeline::structured::detect::detect;
        use std::time::Instant;

        let mut session = Session::sized(40, 10, 1000);
        session.feed(&format!("$ cat\r\n{}a,b\r\n1,2\r\n", start("cat")));
        let (id, text, _) = session
            .timeline
            .queue_live(&session.term, Instant::now())
            .expect("queued");
        let (format, data) = detect(&text).expect("table");
        session.timeline.set_live_detection(
            id,
            Detection::Found(format, Arc::new(data), text.len()),
            40,
        );
        let view = view::rows(&session.timeline, &session.term, 10);
        let (decorations, _) = marks(&session.term, &session.timeline, &view);
        assert_eq!(decorations[0].badge.map(|badge| badge.open), Some(false));
        assert!(session.timeline.toggle_structured(id, 40));
        let view = view::rows(&session.timeline, &session.term, 10);
        let (decorations, _) = marks(&session.term, &session.timeline, &view);
        assert_eq!(decorations[0].badge.map(|badge| badge.open), Some(true));
    }

    #[test]
    fn summary_column_follows_the_last_non_blank_cell() {
        let blank = |text: &str| text.chars().map(|c| c == ' ').collect::<Vec<_>>();
        assert_eq!(summary_column(blank("$ ls      ").into_iter()), 5);
        assert_eq!(summary_column(blank("          ").into_iter()), 0);
        // Clamped to the row width.
        assert_eq!(summary_column(blank("         x").into_iter()), 10);
    }

    #[test]
    fn alternate_screen_is_not_decorated() {
        let mut session = Session::sized(10, 3, 100);
        session.feed(&format!("$ vim\r\n{}\x1b[?1049hx", start("vim")));
        let frame = capture(&session, &Palette::default(), true);
        assert_eq!(frame.rows.len(), 3);
        assert_eq!(row_text(&frame, 0), "x         ");
        assert_eq!(frame.decorations, vec![RowDecoration::default(); 3]);
        assert!(frame.cards.is_empty());
    }

    #[test]
    fn frozen_rows_narrower_than_the_live_grid_are_padded() {
        let mut session = Session::sized(10, 8, 1000);
        session.command("ls", &["out"], 0);
        session
            .term
            .resize(alacritty_terminal::term::test::TermSize::new(14, 8));
        let frame = capture(&session, &Palette::default(), true);
        assert_eq!(frame.rows[0].len(), 14);
        assert_eq!(row_text(&frame, 1), "out           ");
    }

    fn preedit(text: &str, cursor: Option<usize>) -> Preedit {
        Preedit {
            text: text.to_owned(),
            cursor: cursor.map(|at| (at, at)),
        }
    }

    /// Which cells of `line` are underlined, as a string of `_` and spaces.
    fn underlined_cells(frame: &Frame, line: usize) -> String {
        frame.rows[line]
            .iter()
            .map(|c| if c.underline { '_' } else { ' ' })
            .collect()
    }

    /// The column of `line` whose background is the cursor color, if any.
    fn block_column(frame: &Frame, line: usize) -> Option<usize> {
        let color = Palette::default().cursor;
        frame.rows[line]
            .iter()
            .position(|c| c.bg == color && !c.spacer)
    }

    #[test]
    fn capture_anchors_the_cursor_cell() {
        let frame = capture(&session_with("abcd\x1b[2D"), &Palette::default(), true);
        let anchor = frame.anchor.unwrap();
        assert_eq!((anchor.line, anchor.column), (0, 2));
        assert!(anchor.block.is_some());
        // A cursor hidden by the application anchors nothing.
        let hidden = capture(&session_with("ab\x1b[?25l"), &Palette::default(), true);
        assert_eq!(hidden.anchor, None);
    }

    #[test]
    fn preedit_shifts_the_cells_right_at_the_prompt() {
        let mut frame = capture(&session_with("abcd\x1b[2D"), &Palette::default(), true);
        let background = frame.background;
        frame.with_preedit(&preedit("xy", Some(2)), true);
        assert_eq!(row_text(&frame, 0), "abxycd    ");
        assert_eq!(underlined_cells(&frame, 0), "  __      ");
        // The composed cells take the colors of the cell, not of the block cursor.
        assert_eq!(frame.rows[0][2].bg, background);
        // The cursor follows the cursor of the composition.
        assert_eq!(block_column(&frame, 0), Some(4));
        assert_eq!(frame.ligature_break, Some((0, 4)));
    }

    #[test]
    fn preedit_is_drawn_over_the_cells_outside_the_prompt() {
        let mut frame = capture(&session_with("abcd\x1b[2D"), &Palette::default(), true);
        frame.with_preedit(&preedit("x", Some(1)), false);
        assert_eq!(row_text(&frame, 0), "abxd      ");
        assert_eq!(underlined_cells(&frame, 0), "  _       ");
        assert_eq!(block_column(&frame, 0), Some(3));
    }

    #[test]
    fn preedit_is_cut_at_the_right_edge() {
        for shift in [true, false] {
            let mut frame = capture(&session_with("abcdefgh"), &Palette::default(), true);
            frame.with_preedit(&preedit("xyz", Some(3)), shift);
            assert_eq!(row_text(&frame, 0), "abcdefghxy", "shift: {shift}");
            // Nothing wraps to another row.
            assert_eq!(frame.rows.len(), 1);
            assert_eq!(frame.rows[0].len(), 10);
            // The cursor stays on the last column.
            assert_eq!(block_column(&frame, 0), Some(9), "shift: {shift}");
        }
    }

    #[test]
    fn shifted_cells_past_the_right_edge_are_cut() {
        let mut frame = capture(&session_with("abcdefgh\x1b[6D"), &Palette::default(), true);
        frame.with_preedit(&preedit("xyz", Some(3)), true);
        assert_eq!(row_text(&frame, 0), "abxyzcdefg");
    }

    #[test]
    fn wide_composed_characters_take_two_cells() {
        let mut frame = capture(&session_with(""), &Palette::default(), true);
        frame.with_preedit(&preedit("日本", Some("日本".len())), false);
        let row = &frame.rows[0];
        assert_eq!((row[0].c, row[1].spacer), ('日', true));
        assert_eq!((row[2].c, row[3].spacer), ('本', true));
        assert_eq!(underlined_cells(&frame, 0), "____      ");
        assert_eq!(block_column(&frame, 0), Some(4));
        // A cursor inside the composition counts the wide characters as two cells.
        let mut frame = capture(&session_with(""), &Palette::default(), true);
        frame.with_preedit(&preedit("日本", Some("日".len())), false);
        assert_eq!(block_column(&frame, 0), Some(2));
    }

    #[test]
    fn wide_composed_character_cut_by_the_edge_is_drawn_blank() {
        for shift in [true, false] {
            let mut frame = capture(&session_with("abcdefghi"), &Palette::default(), true);
            frame.with_preedit(&preedit("日", None), shift);
            let last = frame.rows[0][9];
            assert_eq!((last.c, last.spacer, last.underline), (' ', false, false));
        }
    }

    #[test]
    fn preedit_over_half_a_wide_character_blanks_the_other_half() {
        let mut frame = capture(&session_with("日x\r"), &Palette::default(), true);
        frame.with_preedit(&preedit("a", Some(1)), false);
        assert_eq!(row_text(&frame, 0), "a x       ");
        assert!(!frame.rows[0][1].spacer);
    }

    #[test]
    fn preedit_without_a_cursor_hides_it() {
        let mut frame = capture(&session_with("ab"), &Palette::default(), true);
        frame.with_preedit(&preedit("x", None), true);
        assert_eq!(block_column(&frame, 0), None);
        assert_eq!(frame.cursor, None);
        assert_eq!(frame.ligature_break, None);
    }

    #[test]
    fn preedit_moves_a_beam_cursor() {
        let mut frame = capture(&session_with("\x1b[6 qab"), &Palette::default(), true);
        assert_eq!(frame.cursor.map(|c| c.column), Some(2));
        frame.with_preedit(&preedit("xyz", Some(2)), true);
        assert_eq!(frame.cursor.map(|c| c.column), Some(4));
        assert_eq!(block_column(&frame, 0), None);
    }

    #[test]
    fn preedit_in_the_hidden_phase_of_the_blink_shows_no_cursor() {
        let mut frame = capture_blink(&session_with("ab"), true, false);
        frame.with_preedit(&preedit("x", Some(1)), true);
        assert_eq!(row_text(&frame, 0), "abx       ");
        assert_eq!(block_column(&frame, 0), None);
        assert_eq!(frame.cursor, None);
    }

    #[test]
    fn preedit_is_not_drawn_while_the_application_hides_the_cursor() {
        let mut frame = capture(&session_with("ab\x1b[?25l"), &Palette::default(), true);
        let before = frame.clone();
        frame.with_preedit(&preedit("x", Some(1)), true);
        assert_eq!(frame, before);
    }

    #[test]
    fn the_assistant_button_sits_under_the_chevron_of_a_failed_command() {
        let mut session = Session::sized(20, 20, 100);
        session.command("false", &[], 1);
        session.command("make", &["a", "b"], 2);
        session.command("true", &[], 0);
        session.feed("$ ");
        let timeline = &session.timeline;
        let rows = view_rows(&session);
        let (_, mut cards) = marks(&session.term, timeline, &rows);
        offer_assistant(&mut cards, timeline, &rows, Some(BlockId(1)));
        let buttons: Vec<_> = cards.iter().map(|card| card.assistant).collect();
        let at = |index: usize, offset, hovered| {
            Some(AssistantButton {
                row: cards[index].rows.start + offset,
                hovered,
            })
        };
        // No output: first row. Output: second row. A success and the prompt: none.
        assert_eq!(buttons, [at(0, 0, false), at(1, 1, true), None, None]);
    }

    #[test]
    fn the_assistant_button_of_folded_and_clipped_cards() {
        let mut session = Session::sized(20, 20, 100);
        session.command("make", &["a", "b"], 2);
        session.timeline.toggle_fold(BlockId(0));
        session.feed("$ ");
        let timeline = &session.timeline;
        let rows = view_rows(&session);
        // Folded: under the chevron, on the summary row.
        assert_eq!(
            assistant_buttons(&session.term, timeline, &rows),
            [(1, BlockId(0))]
        );
        // Cut at the top: no chevron, so the first row shown holds it.
        assert_eq!(
            assistant_buttons(&session.term, timeline, &rows[1..]),
            [(0, BlockId(0))]
        );
    }

    #[test]
    fn the_scroll_indicator_starts_below_the_assistant_button() {
        let mut session = Session::sized(20, 20, 100);
        session.command("make", &["a", "b"], 2);
        session.feed("$ ");
        let timeline = &session.timeline;
        let rows = view_rows(&session);
        let (_, mut cards) = marks(&session.term, timeline, &rows);
        cards[0].scroll = Some(ScrollBar {
            rows: 1..3,
            start: 0.0,
            length: 0.5,
        });
        offer_assistant(&mut cards, timeline, &rows, None);
        assert_eq!(cards[0].scroll.as_ref().map(|s| s.rows.clone()), Some(2..3));
    }
}
