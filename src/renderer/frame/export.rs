//! The picture of exported blocks: their output rows, captured when the export window
//! opens, and the [`Frame`] built from them, as they are or masked.

use std::mem;

use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::{Dimensions, Grid, Row};
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::Term;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color, NamedColor};
use unicode_width::UnicodeWidthChar;

use super::{BlockColors, Card, Frame, FrameCell, RowDecoration, RowStyle, text_rows};
use crate::i18n::Lang;
use crate::renderer::graphics::ImageStore;
use crate::renderer::graphics::placeholder::PLACEHOLDER;
use crate::terminal::progress::ProgressColors;
use crate::theme::palette::Palette;
use crate::timeline::export::Document;
use crate::timeline::export::redact::{BlockMarks, Mark, replaced};
use crate::timeline::{BlockId, Status, Timeline};

/// Where the capture of an export reads the output of its blocks.
pub trait ExportOutputs {
    /// The output of block `id` at `columns`, `None` when it has none.
    fn output(&mut self, id: BlockId, columns: usize) -> Option<&Grid<Cell>>;
}

impl ExportOutputs for Timeline {
    fn output(&mut self, id: BlockId, columns: usize) -> Option<&Grid<Cell>> {
        self.reflow(id, columns);
        self.block(id)
            .filter(|block| !block.output_is_empty())
            .map(|block| block.output.grid())
    }
}

/// The output of a single block replayed at the width of the picture.
impl ExportOutputs for Term<VoidListener> {
    fn output(&mut self, _: BlockId, _: usize) -> Option<&Grid<Cell>> {
        Some(self.grid())
    }
}

/// The blocks of a document with their output rows, copied at the width of the picture:
/// what [`Frame::export`] draws, whatever the terminal does next.
pub struct CapturedBlocks {
    columns: usize,
    /// In the order of the blocks of the document.
    blocks: Vec<CapturedBlock>,
}

struct CapturedBlock {
    command: Option<String>,
    status: Status,
    /// The output as logical lines, with the indices of the lines of the document: the
    /// rows each one takes, all but the last ending with `WRAPLINE`.
    lines: Vec<Vec<Row<Cell>>>,
}

impl CapturedBlocks {
    /// Copies the rows of the blocks of `document`, their output read from `outputs` at
    /// `columns`.
    pub fn capture(outputs: &mut dyn ExportOutputs, document: &Document, columns: usize) -> Self {
        let blocks = document
            .blocks
            .iter()
            .map(|block| CapturedBlock {
                command: block.command.clone(),
                status: block.status,
                lines: outputs
                    .output(block.id, columns)
                    .map(logical_lines)
                    .unwrap_or_default(),
            })
            .collect();
        Self { columns, blocks }
    }
}

/// The rows of `grid` grouped by line, cut as by [`crate::timeline::export::styled_lines`].
fn logical_lines(grid: &Grid<Cell>) -> Vec<Vec<Row<Cell>>> {
    let last = Column(grid.columns() - 1);
    let mut lines = Vec::new();
    let mut rows = Vec::new();
    for line in grid.topmost_line().0..=grid.bottommost_line().0 {
        let row = &grid[Line(line)];
        rows.push(row.clone());
        if !row[last].flags.contains(Flags::WRAPLINE) {
            lines.push(mem::take(&mut rows));
        }
    }
    if !rows.is_empty() {
        lines.push(rows);
    }
    lines
}

impl Frame {
    /// The `captured` blocks as a picture: for each, the command after a bare `$`, the
    /// whole output and the status, in a card of its own. No cursor, selection, fold nor
    /// host. `marks` hold the parts to replace, by block; empty draws everything as it
    /// was. The images of the output come from `images`.
    pub fn export(
        captured: &CapturedBlocks,
        marks: &[BlockMarks],
        palette: &Palette,
        overrides: &Colors,
        lang: Lang,
        images: &ImageStore,
    ) -> Self {
        let background = palette.resolve(Color::Named(NamedColor::Background), overrides);
        let foreground = palette.resolve(Color::Named(NamedColor::Foreground), overrides);
        let block_colors = BlockColors::resolve(palette, overrides);
        let style = RowStyle {
            columns: captured.columns,
            palette,
            overrides,
            blank: FrameCell::blank(foreground, background),
        };
        let mut rows = Vec::new();
        let mut row_tops = Vec::new();
        let mut cards = Vec::new();
        for (index, block) in captured.blocks.iter().enumerate() {
            let block_rows = block_rows(block, marks.get(index), &style);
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
                bar: None,
                buttons: None,
                checkbox: None,
                status: Some(block.status),
                chevron: None,
                bookmark: None,
                assistant: None,
                reconnect: None,
                fold_progress: 1.0,
                selected: false,
                status_bar_hovered: false,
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
            explanations: Vec::new(),
            row_tops,
            block_colors,
            cursor: None,
            ligature_break: None,
            anchor: None,
            background,
            lang,
            images: Vec::new(),
            progress_colors: ProgressColors::resolve(palette, overrides),
            progress_thickness: 0.0,
            failure_dashes: false,
        };
        frame.attach_images(images);
        frame
    }
}

/// Rows of one exported block: its command and its output.
fn block_rows(
    block: &CapturedBlock,
    marks: Option<&BlockMarks>,
    style: &RowStyle<'_>,
) -> Vec<Vec<FrameCell>> {
    let mut rows = Vec::new();
    if let Some(command) = &block.command {
        let command = replaced(command, marks.map_or(&[], |marks| &marks.command));
        rows.extend(text_rows(
            &format!("$ {command}"),
            style.blank,
            style.columns,
        ));
    }
    let start = rows.len();
    for (index, line) in block.lines.iter().enumerate() {
        match marks.and_then(|marks| marks.lines.get(index)) {
            // Swallowed by a value started above.
            Some(None) => {}
            Some(Some(marks)) if marks.iter().any(|mark| !mark.restored) => {
                rows.extend(recomposed(line, marks, style));
            }
            _ => rows.extend(line.iter().map(|row| style.row(row, Line(0), None))),
        }
    }
    let shows = |row: &Vec<FrameCell>| row.iter().any(|cell| *cell != style.blank);
    let end = rows.iter().rposition(shows).map_or(0, |last| last + 1);
    rows.truncate(end.max(start));
    rows
}

/// A character to draw: its cell, and the second one of a wide character.
type Glyph = (FrameCell, Option<FrameCell>);

/// The rows of the logical `line` with its `marks` applied, cut again by the width. A
/// replacement takes the style of the first cell it hides.
fn recomposed(line: &[Row<Cell>], marks: &[Mark], style: &RowStyle<'_>) -> Vec<Vec<FrameCell>> {
    // A restored mark leaves its cells as they are.
    let marks: Vec<&Mark> = marks.iter().filter(|mark| !mark.restored).collect();
    let mut glyphs: Vec<Glyph> = Vec::new();
    // First mark not yet passed.
    let mut next = 0;
    // Position in the characters of the line, counted as the spans of the document do.
    let mut at = 0;
    for row in line {
        let cells = style.row(row, Line(0), None);
        for (column, (cell, &drawn)) in row[..].iter().zip(&cells).enumerate() {
            if cell
                .flags
                .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            {
                continue;
            }
            let combining = match cell.c {
                PLACEHOLDER => 0,
                _ => cell.zerowidth().map_or(0, <[char]>::len),
            };
            let end = at + 1 + combining;
            while marks.get(next).is_some_and(|mark| mark.source.end <= at) {
                next += 1;
            }
            let here = marks[next..]
                .iter()
                .take_while(|mark| mark.source.start < end);
            if !here.clone().any(|mark| mark.source.start <= at) {
                let second = cell.flags.contains(Flags::WIDE_CHAR);
                glyphs.push((drawn, cells.get(column + 1).copied().filter(|_| second)));
            }
            for mark in here.filter(|mark| mark.source.start >= at) {
                glyphs.extend(mark.text.chars().filter_map(|c| glyph(c, drawn)));
            }
            at = end;
        }
    }
    // The blanks ending the original rows must not make a row of their own.
    while glyphs.last() == Some(&(style.blank, None)) {
        glyphs.pop();
    }
    wrapped(glyphs, style)
}

/// `c` drawn like `origin`, `None` for a character of no width.
fn glyph(c: char, origin: FrameCell) -> Option<Glyph> {
    let c = if c == '\t' { ' ' } else { c };
    let width = c.width().unwrap_or(0);
    let cell = FrameCell {
        c,
        spacer: false,
        image: None,
        ..origin
    };
    let second = FrameCell {
        c: ' ',
        spacer: true,
        ..cell
    };
    (width > 0).then(|| (cell, (width > 1).then_some(second)))
}

/// `glyphs` as rows of the width of `style`, one at least.
fn wrapped(glyphs: Vec<Glyph>, style: &RowStyle<'_>) -> Vec<Vec<FrameCell>> {
    let columns = style.columns;
    let mut rows = Vec::new();
    let mut row = Vec::with_capacity(columns);
    for (cell, second) in glyphs {
        let width = 1 + usize::from(second.is_some());
        if width > columns {
            continue;
        }
        if row.len() + width > columns {
            row.resize(columns, style.blank);
            rows.push(mem::replace(&mut row, Vec::with_capacity(columns)));
        }
        row.push(cell);
        row.extend(second);
    }
    row.resize(columns, style.blank);
    rows.push(row);
    rows
}

#[cfg(test)]
mod tests;
