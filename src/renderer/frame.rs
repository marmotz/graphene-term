//! Snapshot of the visible terminal content, decoupled from the GPU renderer.
//!
//! Building a [`Frame`] only requires the terminal and timeline locks for a short time;
//! the renderer then works on this plain data. Each view row takes its cells from its
//! source: a frozen block's grid, or the session's live grid.

use std::ops::{Range, RangeInclusive};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use alacritty_terminal::event::{EventListener, VoidListener};
use alacritty_terminal::grid::{Dimensions, Grid, Row};
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::selection::SelectionRange;
use alacritty_terminal::term::Term;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor, Rgb};

use unicode_width::UnicodeWidthChar;

use crate::i18n::{self, Lang, Msg, TerminalMsg};
use crate::input::ime::Preedit;
use crate::platform::clock::{self, LocalDate, LocalDateTime};
use crate::renderer::graphics::placeholder::{self, PLACEHOLDER};
use crate::renderer::graphics::{ImageCell, ImageStore, Pixels, SourceRect};
use crate::terminal::hints::{HintLabel, HintView};
use crate::terminal::layout::{BUTTON_COLUMNS, BarButton, BarButtons};
use crate::terminal::progress::{ProgressColors, ProgressView};
use crate::theme::contrast::readable_on;
use crate::theme::palette::{Palette, UiColors};
use crate::timeline::block_selection::BlockSelection;
use crate::timeline::explanation::{ButtonKind, CommandRow};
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
    selecting: bool,
) -> Option<BlockId> {
    let (_, cards) = marks(live, timeline, view);
    let card = cards.iter().find(|card| card.rows.start == row)?;
    let Some(BookmarkMark::Set { name: Some(name) }) = &card.bookmark else {
        return None;
    };
    let shown = view[row];
    // The checkbox and the buttons stand right of the name.
    let checkbox = view[row]
        .block
        .and_then(|id| checkbox_column(timeline, card, id, live.columns(), selecting));
    let columns = live.columns() - right_columns(card.bar, checkbox, live.columns());
    // A bar has no grid: only its exit code takes room before the name.
    let used = match card.bar {
        Some(bar) => bar.reserved(),
        None => {
            let grid = match shown.source {
                RowSource::Live => timeline.frozen_live().map_or(live.grid(), Term::grid),
                source => view::frozen_term(timeline, source)?.grid(),
            };
            let cells = &grid[shown.line];
            summary_column((0..live.columns().min(grid.columns())).map(|index| {
                let cell = &cells[Column(index)];
                matches!(cell.c, ' ' | '\t' | '\0') && !cell.flags.contains(Flags::WIDE_CHAR_SPACER)
            }))
        }
    };
    let (start, _) = name_label(name, used, columns)?;
    (column >= start && column < columns).then_some(view[row].block?)
}

/// Command block mark of one row, drawn after its content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RowDecoration {
    /// On the summary row of a folded block, the output rows it hides.
    pub summary: Option<usize>,
    /// On the last header row of a block with a format found, the label switching
    /// between its structured view and its text.
    pub badge: Option<Badge>,
    /// On the last header row of a block whose output can be filtered, the label
    /// switching between its filter and its text: whether the filter is open.
    pub filter: Option<bool>,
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
            i18n::text(lang, &Msg::Terminal(TerminalMsg::StructuredText)).to_string()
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
        Format::Aligned => {
            i18n::text(lang, &Msg::Terminal(TerminalMsg::StructuredTable)).to_string()
        }
    }
}

/// Cells between two labels of a row.
const LABEL_GAP: usize = 2;

/// Fewest output rows for the label of the filter to show: a single line has nothing to
/// filter.
const FILTER_LABEL_ROWS: usize = 2;

/// A label of a command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Label {
    /// Switches the structured view.
    Format(Badge),
    /// Switches the filter of the output.
    Filter { open: bool },
}

impl Label {
    /// The text of the label.
    pub fn text(self, lang: Lang) -> String {
        match self {
            Label::Format(badge) => badge.label(lang),
            Label::Filter { open } => {
                let msg = if open {
                    TerminalMsg::StructuredText
                } else {
                    TerminalMsg::FilterLabel
                };
                i18n::text(lang, &Msg::Terminal(msg)).to_string()
            }
        }
    }
}

/// The labels of a row side by side: their text as drawn, and the cells of each in it.
pub fn labels(decoration: RowDecoration, lang: Lang) -> (String, Vec<(Range<usize>, Label)>) {
    let shown = [
        decoration.badge.map(Label::Format),
        decoration.filter.map(|open| Label::Filter { open }),
    ];
    let mut text = String::new();
    let mut cells = Vec::new();
    for label in shown.into_iter().flatten() {
        if !text.is_empty() {
            text.push_str(&" ".repeat(LABEL_GAP));
        }
        let start = badge_width(&text);
        text.push_str(&label.text(lang));
        cells.push((start..badge_width(&text), label));
    }
    (text, cells)
}

/// Whether the filter of the output of block `id` is open, on the view row showing
/// `line` of its header when it takes the label: the last one of a block with something
/// to filter.
fn filter_label(timeline: &Timeline, id: BlockId, line: Line) -> Option<bool> {
    let (header, rows) = match timeline.block(id) {
        Some(block) => (&block.header, block.output.screen_lines()),
        None => {
            let current = timeline.current();
            let header = current.header.as_ref().filter(|_| current.id == id)?;
            (header, timeline.current_rows())
        }
    };
    if line.0 + 1 != header.screen_lines() as i32 || !timeline.filterable(id) {
        return None;
    }
    let open = timeline.filter_view(id).is_some();
    // A single line of JSON still has something a jq step can filter.
    let json = matches!(
        timeline
            .structured(id)
            .map(|structured| &structured.detection),
        Some(Detection::Found(Format::Json | Format::JsonLines, ..))
    );
    (open || json || rows >= FILTER_LABEL_ROWS).then_some(open)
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

/// The label covering `column` of view row `row` of `view`: its block.
pub fn badge_under<T>(
    live: &Term<T>,
    timeline: &Timeline,
    view: &[ViewRow],
    row: usize,
    column: usize,
    lang: Lang,
    selecting: bool,
) -> Option<(BlockId, Label)> {
    let shown = *view.get(row)?;
    let RowSource::Header(id) = shown.source else {
        return None;
    };
    let decoration = RowDecoration {
        summary: None,
        badge: badge(timeline, id, shown.line),
        filter: filter_label(timeline, id, shown.line),
    };
    let (text, cells_of_labels) = labels(decoration, lang);
    if cells_of_labels.is_empty() {
        return None;
    }
    let grid = view::frozen_term(timeline, shown.source)?.grid();
    let cells = &grid[shown.line];
    let used = summary_column((0..live.columns()).map(|index| {
        index >= grid.columns() || {
            let cell = &cells[Column(index)];
            matches!(cell.c, ' ' | '\t' | '\0') && !cell.flags.contains(Flags::WIDE_CHAR_SPACER)
        }
    }));
    let (_, cards) = marks(live, timeline, view);
    let card = cards.iter().find(|card| card.rows.start == row);
    let checkbox =
        card.and_then(|card| checkbox_column(timeline, card, id, live.columns(), selecting));
    let right = right_columns(card.and_then(|card| card.bar), checkbox, live.columns());
    let columns = live.columns() - right;
    let name_column = card.and_then(|card| match &card.bookmark {
        Some(BookmarkMark::Set { name: Some(name) }) => {
            name_label(name, used, columns).map(|(column, _)| column - 1)
        }
        _ => None,
    });
    let limit = name_column.unwrap_or(columns);
    let (start, _) = badge_column(used, badge_width(&text), limit);
    let at = column.checked_sub(start)?;
    cells_of_labels
        .into_iter()
        .find(|(cells, _)| cells.contains(&at))
        .map(|(_, label)| (id, label))
}

/// Button of the assistant on the card of a failed command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssistantButton {
    /// View row it is drawn on.
    pub row: usize,
    pub hovered: bool,
}

/// A row of the explanation of a failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExplanationRow {
    /// View row it is drawn on.
    pub row: usize,
    pub content: ExplanationContent,
}

/// What a row of an explanation shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExplanationContent {
    Text(String),
    /// The suggested command and its buttons.
    Command {
        command: CommandRow,
        /// The shell is at its prompt: the buttons can be pressed.
        enabled: bool,
        /// The button under the pointer.
        hovered: Option<ButtonKind>,
    },
}

/// The explanation rows of `view`.
fn explanation_rows(timeline: &Timeline, view: &[ViewRow], columns: usize) -> Vec<ExplanationRow> {
    let explained = view
        .iter()
        .any(|row| matches!(row.source, RowSource::Explanation(_)));
    let Some(explanation) = explained.then(|| timeline.explanation(columns)).flatten() else {
        return Vec::new();
    };
    view.iter()
        .enumerate()
        .filter(|(_, row)| row.source == RowSource::Explanation(explanation.block))
        .filter_map(|(index, row)| {
            let line = usize::try_from(row.line.0).ok()?;
            let content = match explanation.lines.get(line) {
                Some(text) => ExplanationContent::Text(text.clone()),
                None => ExplanationContent::Command {
                    command: explanation.command.clone()?,
                    enabled: timeline.can_use_suggestion(),
                    hovered: None,
                },
            };
            Some(ExplanationRow {
                row: index,
                content,
            })
        })
        .collect()
}

/// Durations shorter than this are not worth showing.
const SHOWN_DURATION: Duration = Duration::from_secs(1);

/// What the header bar of a block shows, left to right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeaderBar {
    /// Exit code of a failed command.
    pub exit_code: Option<i32>,
    /// A restored command which its pane closed on.
    pub interrupted: bool,
    /// How long the command ran, or has been running, one second or more.
    pub duration: Option<Duration>,
    /// When the command started.
    pub start: Option<StartTime>,
    /// Columns kept at the right of the bar for its buttons, see
    /// [`Self::button_columns`].
    pub buttons: usize,
    /// The block is watched: the bar says so.
    pub watching: bool,
}

/// The start of a command in local time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartTime {
    pub at: LocalDateTime,
    /// Started today: the date is left out.
    pub today: bool,
}

impl StartTime {
    /// `started_at` as seen on the day `today`; `None` if the local time is unknown.
    fn new(started_at: SystemTime, today: Option<LocalDate>) -> Option<Self> {
        let at = clock::local_datetime(started_at)?;
        Some(Self {
            at,
            today: today == Some(at.date),
        })
    }
}

impl HeaderBar {
    /// The label of the exit code, as in the list of bookmarks.
    pub fn exit_label(self) -> Option<String> {
        self.exit_code.map(|code| format!("✗ {code}"))
    }

    /// Columns the bar keeps whatever else its row holds: those of the exit code.
    pub fn reserved(self) -> usize {
        self.exit_label().map_or(0, |label| text_width(&label))
    }

    /// Columns the buttons and the one before them take at the right of a row of
    /// `columns` cells, shown or not, so nothing moves when the pointer arrives: none
    /// when they do not fit beside the exit code.
    pub fn button_columns(self, columns: usize) -> usize {
        if self.buttons == 0 {
            return 0;
        }
        let wanted = self.buttons * BUTTON_COLUMNS + 1;
        if self.reserved() + wanted <= columns {
            wanted
        } else {
            0
        }
    }

    /// Column of the checkbox, at the right end of a row of `columns` cells, right of
    /// the buttons: kept whether shown or not, `None` when it does not fit beside the
    /// exit code and the buttons.
    pub fn checkbox_column(self, columns: usize) -> Option<usize> {
        let buttons = self.button_columns(columns);
        // The gap before the buttons also sets them apart; alone, the checkbox has its own.
        let right = if buttons == 0 {
            BUTTON_COLUMNS + 1
        } else {
            buttons + BUTTON_COLUMNS
        };
        (self.reserved() + right <= columns).then(|| columns - BUTTON_COLUMNS)
    }

    /// Columns the checkbox, the buttons and the gap before them take at the right end.
    fn control_columns(self, columns: usize) -> usize {
        let buttons = self.button_columns(columns);
        match self.checkbox_column(columns) {
            Some(_) if buttons == 0 => BUTTON_COLUMNS + 1,
            Some(_) => buttons + BUTTON_COLUMNS,
            None => buttons,
        }
    }
}

/// The checkbox selecting a block, on the first row of its card: checked when the card
/// is selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Checkbox {
    /// Its first grid column.
    pub column: usize,
    /// The pointer is over it.
    pub hovered: bool,
}

/// Columns taken at the right end of the first row of a card with header bar `bar` and
/// a checkbox at column `checkbox`, the one before them included: what a bookmark name,
/// a label or a host stays left of.
fn right_columns(bar: Option<HeaderBar>, checkbox: Option<usize>, columns: usize) -> usize {
    match (bar, checkbox) {
        (Some(bar), _) => bar.control_columns(columns),
        (None, Some(column)) => columns + 1 - column,
        (None, None) => 0,
    }
}

/// Column of the checkbox of `card`, the card of block `id`, on a row of `columns`
/// cells: on its header bar, or without one at the end of its first row, only while
/// blocks are selected (`selecting`). Finished blocks and the running command have one.
fn checkbox_column(
    timeline: &Timeline,
    card: &Card,
    id: BlockId,
    columns: usize,
    selecting: bool,
) -> Option<usize> {
    let current = timeline.current();
    let running = id == current.id && current.phase == Phase::Running;
    if !running && timeline.block(id).is_none() {
        return None;
    }
    match card.bar {
        Some(bar) => bar.checkbox_column(columns),
        None => (selecting && !card.clipped_top)
            .then(|| columns.checked_sub(BUTTON_COLUMNS))
            .flatten(),
    }
}

/// Column of the checkbox of the card starting on view row `row` of `view`, if any.
pub fn checkbox_on_row<T>(
    live: &Term<T>,
    timeline: &Timeline,
    view: &[ViewRow],
    row: usize,
    selecting: bool,
) -> Option<usize> {
    let (_, cards) = marks(live, timeline, view);
    let card = cards.iter().find(|card| card.rows.start == row)?;
    let id = view[row].block?;
    checkbox_column(timeline, card, id, live.columns(), selecting)
}

/// Puts the checkboxes on `cards`, over the rows `view` of `columns` cells: on every
/// card while blocks are selected (`selecting`), else on the header bar of the card of
/// block `hovered`, the one under the pointer. `over` is the block whose checkbox is
/// under the pointer.
pub fn offer_checkboxes(
    cards: &mut [Card],
    timeline: &Timeline,
    view: &[ViewRow],
    columns: usize,
    selecting: bool,
    hovered: Option<BlockId>,
    over: Option<BlockId>,
) {
    for card in cards {
        let Some(id) = view[card.rows.start].block else {
            continue;
        };
        if !selecting && hovered != Some(id) {
            continue;
        }
        card.checkbox =
            checkbox_column(timeline, card, id, columns, selecting).map(|column| Checkbox {
                column,
                hovered: over == Some(id),
            });
    }
}

/// The buttons shown on the header bar of the hovered card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardButtons {
    pub shown: BarButtons,
    /// The one under the pointer.
    pub hovered: Option<BarButton>,
    /// The block cannot be run again now: its button is faded.
    pub rerun_disabled: bool,
}

/// Card drawn behind the consecutive view rows of one block.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    /// View rows covered.
    pub rows: Range<usize>,
    /// The block's first row is not shown (above the view, or cut by the block's cap):
    /// the card's top corners stay off screen.
    pub clipped_top: bool,
    /// Header bar of the block, on a card whose first row it is.
    pub bar: Option<HeaderBar>,
    /// Buttons of the header bar, on the hovered card.
    pub buttons: Option<CardButtons>,
    /// Checkbox selecting the block, on the hovered card and, while blocks are
    /// selected, on all of them.
    pub checkbox: Option<Checkbox>,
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
    /// The pointer is over the status bar, drawn wider, also on a neutral card.
    pub status_bar_hovered: bool,
    /// Scroll indicator of a block showing only part of its output.
    pub scroll: Option<ScrollBar>,
    /// Progress reported by the command of the current block while it runs, drawn on
    /// the card's bottom edge.
    pub progress: Option<ProgressView>,
    /// `user@host` of a block run on a remote host, written small on the right of the
    /// card's first row.
    pub host: Option<Arc<str>>,
}

impl Card {
    /// Columns taken at the right end of its first row of `columns` cells, see
    /// [`right_columns`].
    pub fn right_columns(&self, columns: usize) -> usize {
        right_columns(
            self.bar,
            self.checkbox.map(|checkbox| checkbox.column),
            columns,
        )
    }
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
    /// Rows of the failure explanation, top to bottom; their cells are blank.
    pub explanations: Vec<ExplanationRow>,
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
    /// Language of the fold summaries.
    pub lang: Lang,
    /// The image placements shown by the cells of `rows`, once [`Frame::attach_images`]
    /// has run. Cells naming an image or placement not listed here draw nothing.
    pub images: Vec<FrameImage>,
    /// Colors of the progress bar of a card.
    pub progress_colors: ProgressColors,
    /// Thickness of the progress bar of a card, in physical pixels.
    pub progress_thickness: f32,
    /// The status stripe of a failed card is dashed.
    pub failure_dashes: bool,
}

impl Frame {
    /// Captures the rows shown by `view` (see [`crate::timeline::view::rows`]): frozen rows from
    /// their block's grid in `timeline`, live rows and the cursor from `live`, the
    /// session's terminal. The cards of the blocks of `selection` are `selected`. A focused cursor
    /// is hidden when `cursor_visible` is false (the hidden phase of a blink).
    #[expect(clippy::too_many_lines, reason = "single pass over the visible cells")]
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
        // A frozen view shows the copy of the live grid, without its cursor.
        let frozen = timeline.frozen_live();
        let live_grid = frozen.map_or(live.grid(), Term::grid);
        let live_selection = content.selection.filter(|_| frozen.is_none());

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
                    // The selection of a frozen view is set on the copy.
                    let selection = live_selection.or_else(|| {
                        frozen.and_then(|term| term.selection.as_ref()?.to_range(term))
                    });
                    style.row(&live_grid[view_row.line], view_row.line, selection)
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
                    // A bar or summary row: its text is drawn by the renderer.
                    None => vec![blank; columns],
                },
            };
            rows.push(row);
        }

        let cursor_color = palette.resolve(Color::Named(NamedColor::Cursor), overrides);
        let cursor_point = content.cursor.point;
        let cursor_line = view
            .iter()
            .position(|row| row.source == RowSource::Live && row.line == cursor_point.line)
            .filter(|_| frozen.is_none());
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
            explanations: explanation_rows(timeline, view, columns),
            row_tops: view.iter().map(|row| row.top).collect(),
            block_colors: BlockColors::resolve(palette, overrides),
            cursor,
            ligature_break,
            anchor,
            background,
            lang: Lang::default(),
            images: Vec::new(),
            progress_colors: ProgressColors::resolve(palette, overrides),
            progress_thickness: 0.0,
            failure_dashes: timeline.bar().failure_dashes,
        }
    }

    /// The blocks of `document` as a picture: for each, the command after a bare `$`,
    /// the whole output and the status, in a card of its own, `columns` wide. No cursor,
    /// selection, fold nor host. Their output comes from `outputs` at this width, the
    /// images of their output from `images`.
    pub fn export(
        outputs: &mut dyn ExportOutputs,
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
        let mut rows = Vec::new();
        let mut row_tops = Vec::new();
        let mut cards = Vec::new();
        for exported in &document.blocks {
            let output = outputs.output(exported.id, columns);
            let block_rows = export_rows(output, exported, &style);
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
                status: Some(exported.status),
                chevron: None,
                bookmark: None,
                assistant: None,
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

    /// Marks the button `kind` of the explanation as under the pointer.
    pub fn hover_suggestion(&mut self, kind: ButtonKind) {
        for row in &mut self.explanations {
            if let ExplanationContent::Command { hovered, .. } = &mut row.content {
                *hovered = Some(kind);
            }
        }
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

/// Where the picture of an export reads the output of its blocks.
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

/// Rows of one exported block: its command and its output.
fn export_rows(
    output: Option<&Grid<Cell>>,
    exported: &ExportBlock,
    style: &RowStyle<'_>,
) -> Vec<Vec<FrameCell>> {
    let mut rows = Vec::new();
    if let Some(command) = exported.prompted_command() {
        rows.extend(text_rows(&command, style.blank, style.columns));
    }
    if let Some(grid) = output {
        let start = rows.len();
        for line in 0..grid.screen_lines() as i32 {
            rows.push(style.row(&grid[Line(line)], Line(line), None));
        }
        let shows = |row: &Vec<FrameCell>| row.iter().any(|cell| *cell != style.blank);
        let end = rows.iter().rposition(shows).map_or(0, |last| last + 1);
        rows.truncate(end.max(start));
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

/// Whether the color of `c` draws a shape rather than a text: box drawing, block
/// elements and Powerline separators.
fn draws_shape(c: char) -> bool {
    matches!(c, '\u{2500}'..='\u{259f}' | '\u{e0b0}'..='\u{e0bf}')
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
            filter: match row.source {
                RowSource::Header(id) => filter_label(timeline, id, row.line),
                _ => None,
            },
        })
        .collect();
    let live_top = view::shown_live_part(timeline, live).0;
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
                    RowSource::Bar(_) => true,
                    // Under a bar cut above the view or by the cap, the header is not
                    // the block's first row.
                    RowSource::Header(_) => {
                        row.line == Line(0)
                            && !view::bar_shown(timeline, live, id, live.screen_lines())
                    }
                    RowSource::Live => {
                        timeline.shown_phase() == Phase::Prompt && row.line == live_top
                    }
                    RowSource::Output(_)
                    | RowSource::Summary(_)
                    | RowSource::Structured(_)
                    | RowSource::Filtered(_)
                    | RowSource::Explanation(_) => false,
                };
                cards.push(Card {
                    rows: index..index + 1,
                    clipped_top,
                    bar: matches!(row.source, RowSource::Bar(_)).then(|| header_bar(timeline, id)),
                    buttons: None,
                    checkbox: None,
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
                    status_bar_hovered: false,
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

/// Whether `line` of the filter of block `id` shows its result, under the controls.
fn is_result(timeline: &Timeline, id: BlockId, line: Line) -> bool {
    timeline
        .filtered_grid(id)
        .is_some_and(|(_, controls)| line.0 >= controls as i32)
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
        RowSource::Filtered(of) => of == id && is_result(timeline, of, row.line),
        RowSource::Live => row.block == Some(id),
        RowSource::Bar(_)
        | RowSource::Header(_)
        | RowSource::Summary(_)
        | RowSource::Explanation(_) => false,
    };
    let first = rows.clone().find(|&row| output(&view[row]))?;
    let last = rows.clone().rev().find(|&row| output(&view[row]))?;
    let (total, scroll) = view::body_scroll(timeline, live, id)?;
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

/// The buttons the header bar of block `id` offers on a row of `columns` cells: those
/// turned on, with no output to copy while the command runs, or from a command which
/// wrote nothing.
pub fn bar_buttons(timeline: &Timeline, id: BlockId, columns: usize) -> BarButtons {
    let bar = header_bar(timeline, id);
    if bar.button_columns(columns) == 0 {
        return BarButtons::default();
    }
    let shown = timeline.bar();
    BarButtons {
        stop_watch: timeline.watches(id),
        // A command still running has nothing to run again yet.
        rerun: shown.rerun_button && timeline.block(id).is_some(),
        copy_command: shown.copy_command_button,
        copy_output: shown.copy_output_button
            && timeline
                .block(id)
                .is_some_and(|block| !block.output_is_empty()),
        menu: shown.menu_button,
        before_checkbox: bar.checkbox_column(columns).is_some(),
    }
}

/// Puts the buttons on the header bar of the card of block `id`, the one under the
/// pointer, over the rows `view` of `columns` cells; `hovered` is the button under it.
pub fn offer_buttons(
    cards: &mut [Card],
    timeline: &Timeline,
    view: &[ViewRow],
    id: BlockId,
    columns: usize,
    hovered: Option<BarButton>,
    rerun_disabled: bool,
) {
    for card in cards {
        if card.bar.is_some() && view[card.rows.start].block == Some(id) {
            card.buttons = Some(CardButtons {
                shown: bar_buttons(timeline, id, columns),
                hovered,
                rerun_disabled,
            });
        }
    }
}

/// Puts the button stopping the watch on the header bar of the watched card, hovered or
/// not, on rows of `columns` cells.
pub fn offer_stop_watch(cards: &mut [Card], timeline: &Timeline, view: &[ViewRow], columns: usize) {
    for card in cards {
        let Some(id) = view[card.rows.start].block else {
            continue;
        };
        if card.bar.is_none() || !timeline.watches(id) {
            continue;
        }
        let all = bar_buttons(timeline, id, columns);
        card.buttons = Some(CardButtons {
            shown: BarButtons {
                stop_watch: all.stop_watch,
                before_checkbox: all.before_checkbox,
                ..BarButtons::default()
            },
            hovered: None,
            rerun_disabled: false,
        });
    }
}

/// Highlights the status bar of the card of block `id`, the one under the pointer, over
/// the rows `view`.
pub fn hover_status_bar(cards: &mut [Card], view: &[ViewRow], id: BlockId) {
    for card in cards {
        if view[card.rows.start].block == Some(id) {
            card.status_bar_hovered = true;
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

/// Writes on the header bar of the running command, block `id`, how long it has been
/// running, from one second.
pub fn show_elapsed(cards: &mut [Card], view: &[ViewRow], id: BlockId, elapsed: Duration) {
    for card in cards {
        if view[card.rows.start].block == Some(id)
            && let Some(bar) = &mut card.bar
        {
            bar.duration = Some(elapsed).filter(|elapsed| *elapsed >= SHOWN_DURATION);
        }
    }
}

/// What the header bar of block `id` shows: the elements turned on. The duration of the
/// running command is written later, see [`show_elapsed`].
fn header_bar(timeline: &Timeline, id: BlockId) -> HeaderBar {
    let shown = timeline.bar();
    let block = timeline.block(id);
    let started_at = match block {
        Some(block) => block.started_at,
        None => timeline.current().started_at,
    };
    let watching = timeline.watches(id);
    HeaderBar {
        buttons: shown.button_count() + usize::from(watching),
        watching,
        exit_code: block
            .filter(|_| shown.show_exit_code)
            .and_then(|block| match block.status {
                Status::Failure(code) => Some(code),
                _ => None,
            }),
        interrupted: block
            .filter(|_| shown.show_exit_code)
            .is_some_and(|block| block.interrupted),
        duration: block
            .filter(|_| shown.show_duration)
            .and_then(|block| block.duration)
            .filter(|duration| *duration >= SHOWN_DURATION),
        start: started_at
            .filter(|_| shown.show_start_time)
            .and_then(|started_at| StartTime::new(started_at, clock::local_date())),
    }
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

    /// Draws the block cursor of the copy mode on the cell `point` of the grid of
    /// `source`, in the cursor colors of the theme, or on the summary row `source` is.
    /// Nothing while that cell is out of the view. `view` is the view the frame was
    /// captured from.
    pub fn with_copy_cursor(
        &mut self,
        view: &[ViewRow],
        source: RowSource,
        point: Point,
        palette: &Palette,
        overrides: &Colors,
    ) {
        self.cursor = None;
        self.anchor = None;
        self.ligature_break = None;
        let summary = matches!(source, RowSource::Summary(_));
        let line = view
            .iter()
            .position(|row| row.source == source && (summary || row.line == point.line));
        let Some(index) = line else {
            return;
        };
        let column = point.column.0;
        let Some(row) = self.rows.get_mut(index).filter(|row| column < row.len()) else {
            return;
        };
        let color = palette.resolve(Color::Named(NamedColor::Cursor), overrides);
        bake_block(row, column, color, palette.cursor_text);
        // A ligature would hide which of its characters the cursor is on.
        self.ligature_break = Some((index, column));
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

    /// Corrects the text of each cell to reach the contrast `ratio` on its background.
    /// Left as they are: a hidden text (the color of its background), the characters
    /// whose color draws a shape (box drawing, blocks, Powerline separators) and the
    /// cells of an image.
    pub fn ensure_contrast(&mut self, ratio: f64) {
        // Neighbor cells mostly share their colors: the last correction is reused.
        let mut last: Option<(Rgb, Rgb, Rgb)> = None;
        for cell in self.rows.iter_mut().flatten() {
            if cell.fg == cell.bg || cell.image.is_some() || draws_shape(cell.c) {
                continue;
            }
            cell.fg = match last {
                Some((fg, bg, fixed)) if fg == cell.fg && bg == cell.bg => fixed,
                _ => {
                    let fixed = readable_on(cell.fg, cell.bg, ratio);
                    last = Some((cell.fg, cell.bg, fixed));
                    fixed
                }
            };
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
mod tests;
