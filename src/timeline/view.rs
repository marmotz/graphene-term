//! Rows shown in the window over the timeline: which row of which block each view row
//! displays.
//!
//! The timeline is a column of cards, oldest at the top, the current block at the
//! bottom. A card holds its block's header bar (a row without grid, for a command which
//! runs or ran), its header rows, then its output rows, or one summary row when the
//! block is folded, then the rows explaining its failure (see
//! [`explanation`](crate::timeline::explanation)). A block never takes more than [`cap`]
//! rows: a taller one shows its bar, its header and the last output rows that fit,
//! shifted up by its own scroll.
//!
//! Heights are counted in half-lines: a row takes two, the gap between two cards one.
//! Positions are measured from the bottom of the timeline: the view shows the half-lines
//! from `view_top - budget` to `view_top`, and only whole rows. At rest (`scroll` 0),
//! `view_top` is the timeline height when it fits in the view (the cards start at the
//! top, blank rows below), the view height otherwise (anchored at the bottom), or the
//! top of the pinned block when a screen clear pinned one and the rest fits. Scrolling
//! adds to it.
//!
//! On the alternate screen the view is the live screen, full window, with no card.
//!
//! While the view is frozen ([`Timeline::freeze_view`]), it ends with the block which
//! was current then, read from its copy, and the live grid is not looked at.

use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::{Term, TermMode};

use crate::timeline::frozen_view::FrozenView;
use crate::timeline::{BlockId, Phase, Timeline, content_rows, leading_blank_rows};

/// Where a view row takes its cells from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RowSource {
    /// The header bar of a block, its first row: no grid, the renderer draws it.
    Bar(BlockId),
    /// The frozen header of a block (finished, or the current one once it runs).
    Header(BlockId),
    /// The frozen output of a finished block.
    Output(BlockId),
    /// The session's live grid: the current block's prompt, or its output once it runs.
    Live,
    /// The summary row of a folded block, which stands for its hidden output rows.
    Summary(BlockId),
    /// The structured view of a finished block, shown in place of its output.
    Structured(BlockId),
    /// The filter of a finished block and what it leaves of the output, shown in place
    /// of the output.
    Filtered(BlockId),
    /// A row explaining why a block failed, at the bottom of its card: no grid, the
    /// renderer draws it.
    Explanation(BlockId),
}

/// One view row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewRow {
    pub source: RowSource,
    /// Block the row belongs to; `None` on the alternate screen, where there is no card.
    pub block: Option<BlockId>,
    /// Line shown in the source's grid (live history lines are negative). Meaningless on
    /// a bar or summary row; on an explanation row, its rank in the explanation.
    pub line: Line,
    /// On a summary row, the output rows the fold hides.
    pub hidden: usize,
    /// Offset of the row from the view top, in half-lines.
    pub top: u32,
    /// A gap of half a line separates the row from the row above: it starts a card
    /// below a row of another card.
    pub gap_before: bool,
}

/// Half-lines taken by a row.
const ROW_UNITS: usize = 2;
/// Half-lines taken by the gap between two cards.
const GAP_UNITS: usize = 1;
/// View lines kept out of a block's cap: room for the gap above its card, so a capped
/// block always fits whole in the view.
const CAP_MARGIN: usize = 1;

/// Most rows a block shows: the view lines minus the room for a gap, at least two (a
/// header row and an output row).
pub fn cap(lines: usize) -> usize {
    lines.saturating_sub(CAP_MARGIN).max(2)
}

/// Consecutive rows of one source.
#[derive(Debug, Clone, Copy)]
struct Part {
    source: RowSource,
    /// Line of the first row.
    first: Line,
    rows: usize,
}

impl Part {
    fn line(&self, index: usize) -> Line {
        Line(self.first.0 + index as i32)
    }
}

/// A block as the view sees it, finished or current.
#[derive(Debug, Clone, Copy)]
struct Shape {
    id: BlockId,
    /// The block has a header bar, when its cap leaves room for it.
    bar: bool,
    header: Option<Part>,
    /// The controls of an open filter: they stay above the output like header rows.
    tools: Option<Part>,
    /// Output rows; for the current block, the live grid (its prompt before it runs).
    body: Option<Part>,
    folded: bool,
    /// Body rows hidden below.
    scroll: usize,
    /// Rows of the explanation of its failure.
    explanation: usize,
}

/// What a block shows under its cap.
#[derive(Debug, Clone, Copy)]
struct Shown {
    /// First header row shown, and how many.
    header: (usize, usize),
    body: Body,
}

#[derive(Debug, Clone, Copy)]
enum Body {
    None,
    /// The summary row of a folded block, with the rows it hides.
    Summary(usize),
    /// First body row shown, and how many.
    Rows(usize, usize),
}

impl Shape {
    fn header_rows(&self) -> usize {
        self.command_rows() + self.tools_rows()
    }

    fn command_rows(&self) -> usize {
        self.header.map_or(0, |part| part.rows)
    }

    /// A fold hides the controls of the filter with the output.
    fn tools_rows(&self) -> usize {
        match self.tools {
            Some(tools) if !self.is_folded() => tools.rows,
            _ => 0,
        }
    }

    /// Source and line of the row `index` of the command header then the controls.
    fn header_row(&self, index: usize) -> Option<(RowSource, Line)> {
        let command = self.command_rows();
        let (part, index) = if index < command {
            (self.header?, index)
        } else {
            (self.tools?, index - command)
        };
        Some((part.source, part.line(index)))
    }

    fn body_rows(&self) -> usize {
        self.body.map_or(0, |part| part.rows)
    }

    /// Folded only with a header to show above the summary and output to hide.
    fn foldable(&self) -> bool {
        self.header.is_some() && (self.body_rows() > 0 || self.tools.is_some())
    }

    fn is_folded(&self) -> bool {
        self.folded && self.foldable()
    }

    /// Body rows shown under `cap`, and the most the body can scroll.
    fn body_window(&self, cap: usize) -> (usize, usize) {
        let header = self.header_shown(cap) + usize::from(self.bar_shown(cap));
        let shown = self
            .body_rows()
            .min(cap - header - self.explanation_shown(cap));
        (shown, self.body_rows() - shown)
    }

    /// Rows the cap keeps under the header.
    fn below(&self) -> usize {
        usize::from(self.body_rows() > 0)
    }

    /// The bar comes first under the cap, as long as it leaves a header row.
    fn bar_shown(&self, cap: usize) -> bool {
        self.bar && cap - self.below() >= 2
    }

    /// Header rows shown: all of them, or the last ones leaving room for the bar and
    /// one row below.
    fn header_shown(&self, cap: usize) -> usize {
        let bar = usize::from(self.bar_shown(cap));
        self.header_rows().min(cap - self.below() - bar)
    }

    /// Explanation rows shown: all of them when they leave the bar, the header and one
    /// output row under `cap`, else none.
    fn explanation_shown(&self, cap: usize) -> usize {
        let above = usize::from(self.bar_shown(cap)) + self.header_shown(cap) + self.below();
        Some(self.explanation)
            .filter(|rows| above + rows <= cap)
            .unwrap_or(0)
    }

    fn shown(&self, cap: usize) -> Shown {
        let header = self.header_shown(cap);
        let body = if self.is_folded() {
            Body::Summary(self.body_rows())
        } else if self.body_rows() == 0 {
            Body::None
        } else {
            let (shown, max_scroll) = self.body_window(cap);
            let scroll = self.scroll.min(max_scroll);
            Body::Rows(self.body_rows() - shown - scroll, shown)
        };
        Shown {
            header: (self.header_rows() - header, header),
            body,
        }
    }

    fn rows(&self, cap: usize) -> usize {
        let shown = self.shown(cap);
        usize::from(self.bar_shown(cap))
            + shown.header.1
            + match shown.body {
                Body::None => 0,
                Body::Summary(_) => 1,
                Body::Rows(_, count) => count,
            }
            + self.explanation_shown(cap)
    }

    fn units(&self, cap: usize) -> usize {
        self.rows(cap) * ROW_UNITS
    }

    /// The rows shown, top to bottom, as `(source, line, hidden)`.
    fn row_sources(&self, cap: usize) -> Vec<(RowSource, Line, usize)> {
        let shown = self.shown(cap);
        let mut rows = Vec::new();
        if self.bar_shown(cap) {
            rows.push((RowSource::Bar(self.id), Line(0), 0));
        }
        let (first, count) = shown.header;
        rows.extend(
            (first..first + count)
                .filter_map(|i| self.header_row(i))
                .map(|(source, line)| (source, line, 0)),
        );
        match (shown.body, self.body) {
            (Body::Summary(hidden), _) => rows.push((RowSource::Summary(self.id), Line(0), hidden)),
            (Body::Rows(first, count), Some(body)) => {
                rows.extend((first..first + count).map(|i| (body.source, body.line(i), 0)))
            }
            _ => {}
        }
        rows.extend(
            (0..self.explanation_shown(cap))
                .map(|i| (RowSource::Explanation(self.id), Line(i as i32), 0)),
        );
        rows
    }
}

/// Rows of the live grid that belong to the current block: its history, then the
/// screen down to the cursor row or the last row holding text, at least one.
pub fn live_rows<L>(live: &Term<L>) -> usize {
    let grid = live.grid();
    let cursor = grid.history_size() + grid.cursor.point.line.0.max(0) as usize + 1;
    content_rows(grid).max(cursor)
}

/// First line and number of the live grid rows shown for the current block. Before
/// the command runs, the blank rows above the prompt are left out, as in its frozen
/// header ([`leading_blank_rows`]); the cursor row always shows.
pub fn live_part<L>(timeline: &Timeline, live: &Term<L>) -> (Line, usize) {
    current_part(timeline.current().phase, live)
}

/// [`live_part`] of the grid of `live` for a current block in `phase`.
fn current_part<L>(phase: Phase, live: &Term<L>) -> (Line, usize) {
    let grid = live.grid();
    let top = -(grid.history_size() as i32);
    let rows = live_rows(live);
    let lead = match phase {
        Phase::Prompt => {
            let cursor = (grid.cursor.point.line.0 - top).max(0) as usize;
            leading_blank_rows(grid, cursor.min(rows - 1))
        }
        Phase::Running => 0,
    };
    (Line(top + lead as i32), rows - lead)
}

/// [`live_part`] of the grid the view reads its live rows from: the copy while frozen.
pub fn shown_live_part<L>(timeline: &Timeline, live: &Term<L>) -> (Line, usize) {
    timeline.frozen_view.as_ref().map_or_else(
        || live_part(timeline, live),
        |frozen| current_part(frozen.phase, &frozen.live),
    )
}

/// The blocks, oldest first, the current one last. A frozen view stops at the block
/// which was current when it was frozen.
fn shapes<L>(timeline: &Timeline, live: &Term<L>) -> Vec<Shape> {
    let explanation = timeline.explanation(live.columns());
    let limit = timeline.frozen_view.as_ref().map(|frozen| frozen.id);
    let mut shapes: Vec<Shape> = timeline
        .blocks()
        .iter()
        .take_while(|block| limit.is_none_or(|limit| block.id < limit))
        .map(|block| Shape {
            id: block.id,
            bar: timeline.has_bar(block.id),
            header: Some(Part {
                source: RowSource::Header(block.id),
                first: Line(0),
                rows: block.header.screen_lines(),
            }),
            tools: block
                .filter
                .view
                .as_ref()
                .map(|view| controls_part(block.id, view.control_rows())),
            body: match (&block.filter.view, &block.structured.view) {
                (Some(view), _) => result_part(block.id, &view.grid, view.control_rows()),
                (None, Some(view)) => Some(Part {
                    source: RowSource::Structured(block.id),
                    first: Line(0),
                    rows: view.grid.screen_lines(),
                }),
                (None, None) => (!block.output_is_empty()).then(|| Part {
                    source: RowSource::Output(block.id),
                    first: Line(0),
                    rows: block.output.screen_lines(),
                }),
            },
            folded: block.folded,
            scroll: block.scroll,
            explanation: explanation
                .as_ref()
                .filter(|explanation| explanation.block == block.id)
                .map_or(0, |explanation| explanation.rows()),
        })
        .collect();
    if let Some(frozen) = &timeline.frozen_view {
        shapes.push(frozen_shape(timeline, frozen));
        return shapes;
    }
    let current = timeline.current();
    let (first, rows) = live_part(timeline, live);
    let header = match current.phase {
        Phase::Prompt => None,
        Phase::Running => current.header.as_ref().map(|header| Part {
            source: RowSource::Header(current.id),
            first: Line(0),
            rows: header.screen_lines(),
        }),
    };
    shapes.push(Shape {
        id: current.id,
        bar: timeline.has_bar(current.id),
        header,
        tools: current
            .filter
            .view
            .as_ref()
            .map(|view| controls_part(current.id, view.control_rows())),
        body: match (&current.filter.view, &current.structured.view) {
            (Some(view), _) => result_part(current.id, &view.grid, view.control_rows()),
            (None, Some(view)) => Some(Part {
                source: RowSource::Structured(current.id),
                first: Line(0),
                rows: view.grid.screen_lines(),
            }),
            (None, None) => Some(Part {
                source: RowSource::Live,
                first,
                rows,
            }),
        },
        folded: current.folded,
        scroll: current.scroll,
        explanation: 0,
    });
    shapes
}

/// The rows of the controls of the filter of block `id`.
fn controls_part(id: BlockId, controls: usize) -> Part {
    Part {
        source: RowSource::Filtered(id),
        first: Line(0),
        rows: controls,
    }
}

/// The rows of the result of the filter of block `id`, under its `controls` rows.
fn result_part(id: BlockId, grid: &Term<VoidListener>, controls: usize) -> Option<Part> {
    let rows = grid.screen_lines() - controls;
    (rows > 0).then_some(Part {
        source: RowSource::Filtered(id),
        first: Line(controls as i32),
        rows,
    })
}

/// The block which was current when the view was frozen, from its copy. Its fold and
/// scroll are still those of the block while it is in the timeline.
fn frozen_shape(timeline: &Timeline, frozen: &FrozenView) -> Shape {
    let id = frozen.id;
    let whole = |source, term: &Term<VoidListener>| Part {
        source,
        first: Line(0),
        rows: term.screen_lines(),
    };
    let header = match frozen.phase {
        Phase::Prompt => None,
        Phase::Running => frozen
            .header
            .as_ref()
            .map(|header| whole(RowSource::Header(id), header)),
    };
    let body = match (&frozen.filtered, &frozen.structured) {
        (Some((grid, controls)), _) => result_part(id, grid, *controls),
        (None, Some(view)) => Some(whole(RowSource::Structured(id), view)),
        (None, None) => {
            let (first, rows) = current_part(frozen.phase, &frozen.live);
            Some(Part {
                source: RowSource::Live,
                first,
                rows,
            })
        }
    };
    let scroll = if id == timeline.current().id {
        timeline.current().scroll
    } else {
        timeline
            .block(id)
            .map_or(frozen.scroll, |block| block.scroll)
    };
    Shape {
        id,
        bar: frozen.bar,
        header,
        tools: frozen
            .filtered
            .as_ref()
            .map(|(_, controls)| controls_part(id, *controls)),
        body,
        folded: timeline.is_folded(id),
        scroll,
        explanation: 0,
    }
}

/// The block the view shows at its top after a screen clear.
fn pinned(timeline: &Timeline) -> Option<BlockId> {
    timeline
        .frozen_view
        .as_ref()
        .map_or_else(|| timeline.pinned(), |frozen| frozen.pinned)
}

/// Heights of the timeline for a view of `lines` lines.
struct Geometry {
    cap: usize,
    /// View height, in half-lines.
    budget: usize,
    /// Height of the timeline, in half-lines.
    total: usize,
    /// Top of the view at rest, in half-lines from the timeline bottom.
    rest_top: usize,
}

impl Geometry {
    fn new(shapes: &[Shape], pinned: Option<BlockId>, lines: usize) -> Self {
        let cap = cap(lines);
        let budget = lines * ROW_UNITS;
        let total = tail_units(shapes, shapes.first().map(|shape| shape.id), cap);
        let anchor = pinned
            .filter(|id| shapes.iter().any(|shape| shape.id == *id))
            .map_or(total, |id| tail_units(shapes, Some(id), cap));
        Geometry {
            cap,
            budget,
            total,
            rest_top: anchor.min(budget),
        }
    }

    fn max_scroll(&self) -> usize {
        self.total - self.rest_top
    }
}

/// Height in half-lines from the top of block `from` to the bottom of the timeline,
/// the gaps included; 0 without `from`.
fn tail_units(shapes: &[Shape], from: Option<BlockId>, cap: usize) -> usize {
    let Some(from) = from else {
        return 0;
    };
    let tail = shapes.iter().filter(|shape| shape.id >= from);
    let count = tail.clone().count();
    tail.map(|shape| shape.units(cap)).sum::<usize>() + count.saturating_sub(1) * GAP_UNITS
}

/// Whether the view shows the alternate screen.
pub fn alternate<L>(timeline: &Timeline, live: &Term<L>) -> bool {
    timeline.frozen_view.as_ref().map_or_else(
        || live.mode().contains(TermMode::ALT_SCREEN),
        |frozen| frozen.alternate,
    )
}

/// Rows of the view, top to bottom, for a view of `lines` lines over `timeline`, whose
/// current block lives in `live`. Blank space is left out: below the cards when they
/// do not fill the view, and in the gaps.
pub fn rows<L>(timeline: &Timeline, live: &Term<L>, lines: usize) -> Vec<ViewRow> {
    if alternate(timeline, live) {
        return (0..live.screen_lines())
            .map(|index| ViewRow {
                source: RowSource::Live,
                block: None,
                line: Line(index as i32),
                hidden: 0,
                top: (ROW_UNITS * index) as u32,
                gap_before: false,
            })
            .collect();
    }
    let shapes = shapes(timeline, live);
    let geometry = Geometry::new(&shapes, pinned(timeline), lines);
    let view_top = geometry.rest_top + timeline.scroll.min(geometry.max_scroll());
    let view_bottom = view_top as isize - geometry.budget as isize;

    // Newest block first, each block's rows top to bottom.
    let mut cards: Vec<Vec<ViewRow>> = Vec::new();
    let mut bottom = 0;
    for shape in shapes.iter().rev() {
        if bottom >= view_top {
            break;
        }
        let upper = bottom + shape.units(geometry.cap);
        if upper as isize > view_bottom {
            let mut card = Vec::new();
            for (index, (source, line, hidden)) in
                shape.row_sources(geometry.cap).into_iter().enumerate()
            {
                let row_top = upper - ROW_UNITS * index;
                let row_bottom = row_top - ROW_UNITS;
                if row_top <= view_top && row_bottom as isize >= view_bottom {
                    card.push(ViewRow {
                        source,
                        block: Some(shape.id),
                        line,
                        hidden,
                        top: (view_top - row_top) as u32,
                        gap_before: false,
                    });
                }
            }
            if !card.is_empty() {
                cards.push(card);
            }
        }
        bottom = upper + GAP_UNITS;
    }
    let mut rows: Vec<ViewRow> = Vec::new();
    for mut card in cards.into_iter().rev() {
        card[0].gap_before = !rows.is_empty();
        rows.append(&mut card);
    }
    rows
}

/// What the view looked like at the last [`follow`], to keep it still while output
/// arrives.
#[derive(Debug, Clone, Copy, Default)]
pub struct Anchor {
    /// The block that was current, and the height from its top to the timeline bottom.
    tail: Option<(BlockId, usize)>,
    /// The block at the top of the view, and the height from its top to the timeline
    /// bottom: the reference after an eviction, which can remove blocks below the view.
    first: Option<(BlockId, usize)>,
    /// [`Timeline::evictions`] at that time.
    evictions: u64,
    /// Top of the view at rest.
    rest_top: usize,
    /// The current block, its phase and its body rows.
    current: Option<(BlockId, Phase, usize)>,
}

/// Keeps the view still while the timeline grows, before the rows are computed for a
/// new frame: when scrolled up, the timeline scroll grows by the half-lines added below
/// the view since the last call; when the current block is scrolled up, its scroll
/// grows by the rows its output gained. Both scrolls are clamped to their range.
/// Nothing moves while the view is frozen.
pub fn follow<L>(timeline: &mut Timeline, live: &Term<L>, lines: usize, anchor: &mut Anchor) {
    if timeline.frozen_view.is_some() || alternate(timeline, live) {
        return;
    }
    let shapes = shapes(timeline, live);
    #[expect(
        clippy::expect_used,
        reason = "`shapes` always ends with the current block"
    )]
    let current = *shapes.last().expect("the current block is always there");
    let geometry = Geometry::new(&shapes, pinned(timeline), lines);
    let phase = timeline.current().phase;

    // The current block first: its scroll does not change its height.
    let body_rows = current.body_rows();
    let block = timeline.current_mut();
    if let Some((id, was_phase, rows)) = anchor.current
        && block.scroll > 0
        && id == block.id
        && was_phase == phase
    {
        block.scroll = block
            .scroll
            .saturating_add_signed(body_rows as isize - rows as isize);
    }
    block.scroll = block.scroll.min(current.body_window(geometry.cap).1);

    let first = anchor
        .first
        .filter(|(id, _)| anchor.evictions != timeline.evictions() && timeline.contains(*id));
    if let Some((id, units)) = first.or(anchor.tail)
        && timeline.scroll > 0
    {
        let grown = tail_units(&shapes, Some(id), geometry.cap) as isize - units as isize;
        let rest_moved = geometry.rest_top as isize - anchor.rest_top as isize;
        timeline.scroll = timeline.scroll.saturating_add_signed(grown - rest_moved);
    }
    timeline.scroll = timeline.scroll.min(geometry.max_scroll());

    let view_top = geometry.rest_top + timeline.scroll;
    *anchor = Anchor {
        tail: Some((current.id, current.units(geometry.cap))),
        first: top_block(&shapes, geometry.cap, view_top),
        evictions: timeline.evictions(),
        rest_top: geometry.rest_top,
        current: Some((current.id, phase, body_rows)),
    };
}

/// The oldest block reaching into a view whose top is `view_top` half-lines above the
/// timeline bottom, and the height from its top to that bottom.
fn top_block(shapes: &[Shape], cap: usize, view_top: usize) -> Option<(BlockId, usize)> {
    let mut bottom = 0;
    let mut found = None;
    for shape in shapes.iter().rev() {
        if bottom >= view_top {
            break;
        }
        let top = bottom + shape.units(cap);
        found = Some((shape.id, top));
        bottom = top + GAP_UNITS;
    }
    found
}

/// The shape of block `id`, if it is still in the timeline.
fn shape<L>(timeline: &Timeline, live: &Term<L>, id: BlockId) -> Option<Shape> {
    shapes(timeline, live)
        .into_iter()
        .find(|shape| shape.id == id)
}

/// The blocks the view can show, oldest first.
pub fn block_ids<L>(timeline: &Timeline, live: &Term<L>) -> Vec<BlockId> {
    shapes(timeline, live)
        .iter()
        .map(|shape| shape.id)
        .collect()
}

/// Consecutive rows with text, or the summary row, of a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub source: RowSource,
    /// Line of the first row in its grid, 0 on a summary row.
    pub first: Line,
    /// At least 1.
    pub rows: usize,
}

impl Span {
    pub fn last(&self) -> Line {
        Line(self.first.0 + self.rows as i32 - 1)
    }
}

/// The rows of block `id` scrolling can bring into view, top to bottom: its header rows
/// (those the cap leaves), then its whole output, or the summary row once folded. On the
/// alternate screen, the screen alone. Empty for a block no longer in the view.
pub fn block_spans<L>(timeline: &Timeline, live: &Term<L>, id: BlockId) -> Vec<Span> {
    if alternate(timeline, live) {
        return vec![Span {
            source: RowSource::Live,
            first: Line(0),
            rows: live.screen_lines(),
        }];
    }
    let Some(shape) = shape(timeline, live, id) else {
        return Vec::new();
    };
    let mut spans = Vec::new();
    // The last rows of the command header then the controls, as many as the cap leaves.
    let first = shape.header_rows() - shape.header_shown(cap(live.screen_lines()));
    let command = shape.command_rows();
    if let Some(header) = shape.header {
        let skipped = first.min(command);
        spans.push(Span {
            source: header.source,
            first: header.line(skipped),
            rows: command - skipped,
        });
    }
    if let Some(tools) = shape.tools {
        let skipped = first.saturating_sub(command);
        spans.push(Span {
            source: tools.source,
            first: tools.line(skipped),
            rows: shape.tools_rows().saturating_sub(skipped),
        });
    }
    if shape.is_folded() {
        spans.push(Span {
            source: RowSource::Summary(id),
            first: Line(0),
            rows: 1,
        });
    } else if let Some(body) = shape.body {
        spans.push(Span {
            source: body.source,
            first: body.first,
            rows: body.rows,
        });
    }
    spans.retain(|span| span.rows > 0);
    spans
}

/// Whether block `id` has output a fold can hide, under its command line.
pub fn can_fold<L>(timeline: &Timeline, live: &Term<L>, id: BlockId) -> bool {
    shape(timeline, live, id).is_some_and(|shape| shape.foldable())
}

/// Output rows of block `id` as the view shows it, and how many of them its own scroll
/// hides below.
pub fn body_scroll<L>(timeline: &Timeline, live: &Term<L>, id: BlockId) -> Option<(usize, usize)> {
    shape(timeline, live, id).map(|shape| (shape.body_rows(), shape.scroll))
}

/// Whether the card of block `id` starts with a header bar in a view of `lines` lines.
pub fn bar_shown<L>(timeline: &Timeline, live: &Term<L>, id: BlockId, lines: usize) -> bool {
    shape(timeline, live, id).is_some_and(|shape| shape.bar_shown(cap(lines)))
}

/// Most body rows block `id` can hide below: 0 when its output fits under its cap, or
/// when it is folded.
pub fn max_block_scroll<L>(
    timeline: &Timeline,
    live: &Term<L>,
    id: BlockId,
    lines: usize,
) -> usize {
    shape(timeline, live, id)
        .filter(|shape| !shape.is_folded())
        .map_or(0, |shape| shape.body_window(cap(lines)).1)
}

/// Whether block `id` shows only part of its output, so its own scroll can move.
pub fn can_scroll<L>(timeline: &Timeline, live: &Term<L>, id: BlockId, lines: usize) -> bool {
    max_block_scroll(timeline, live, id, lines) > 0
}

/// Scrolls the output of block `id` by `delta` rows (positive shows older rows),
/// stopping at its ends, and reveals the whole block: a capped block anchored at the
/// bottom has its header cut by the view top, and scrolling its output must not leave
/// the command out of sight. A step past either end of the output moves the timeline
/// instead, on to the blocks above or below. Returns the rows of output actually
/// scrolled.
pub fn scroll_block<L>(
    timeline: &mut Timeline,
    live: &Term<L>,
    id: BlockId,
    lines: usize,
    delta: isize,
) -> isize {
    let scrolled = scroll_output(timeline, live, id, lines, delta);
    if scrolled == 0 {
        scroll_timeline(timeline, live, lines, delta * ROW_UNITS as isize);
    } else {
        reveal(timeline, live, lines, id);
    }
    scrolled
}

fn scroll_output<L>(
    timeline: &mut Timeline,
    live: &Term<L>,
    id: BlockId,
    lines: usize,
    delta: isize,
) -> isize {
    let max = max_block_scroll(timeline, live, id, lines);
    let Some(scroll) = timeline.block_scroll_mut(id) else {
        return 0;
    };
    let before = (*scroll).min(max);
    *scroll = before.saturating_add_signed(delta).min(max);
    *scroll as isize - before as isize
}

/// What a wheel step or a page key scrolls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollTarget {
    /// The output of a block that shows only part of it.
    Block(BlockId),
    /// The whole timeline.
    Timeline,
}

/// What `Shift+PageUp/PageDown` scrolls: the selected block when it can scroll
/// (`scrollable`), otherwise the timeline.
pub fn page_target(
    selected: Option<BlockId>,
    scrollable: impl Fn(BlockId) -> bool,
) -> ScrollTarget {
    match selected {
        Some(id) if scrollable(id) => ScrollTarget::Block(id),
        _ => ScrollTarget::Timeline,
    }
}

/// Most half-lines the timeline can scroll up from rest.
pub fn max_timeline_scroll<L>(timeline: &Timeline, live: &Term<L>, lines: usize) -> usize {
    if alternate(timeline, live) {
        return 0;
    }
    let shapes = shapes(timeline, live);
    Geometry::new(&shapes, pinned(timeline), lines).max_scroll()
}

/// Scrolls the timeline by `delta` half-lines (positive shows older blocks), stopping at
/// its ends. Returns the half-lines actually scrolled.
pub fn scroll_timeline<L>(
    timeline: &mut Timeline,
    live: &Term<L>,
    lines: usize,
    delta: isize,
) -> isize {
    let max = max_timeline_scroll(timeline, live, lines);
    let before = timeline.scroll.min(max);
    timeline.scroll = before.saturating_add_signed(delta).min(max);
    timeline.scroll as isize - before as isize
}

/// Rows of the view for a frame or an input event: the view follows the timeline
/// ([`follow`]), and the frozen blocks it shows are reflowed for the live columns
/// first, never every block at once.
pub fn prepare<L>(
    timeline: &mut Timeline,
    live: &Term<L>,
    lines: usize,
    anchor: &mut Anchor,
) -> Vec<ViewRow> {
    let columns = live.columns();
    loop {
        follow(timeline, live, lines, anchor);
        let rows = rows(timeline, live, lines);
        let mut reflowed = false;
        let mut previous = None;
        for id in rows.iter().filter_map(|row| row.block) {
            if previous != Some(id) {
                reflowed |= timeline.reflow(id, columns);
                previous = Some(id);
            }
        }
        if !reflowed {
            return rows;
        }
    }
}

/// Scrolls the timeline the least so that block `id` is in the view, its top first.
pub fn reveal<L>(timeline: &mut Timeline, live: &Term<L>, lines: usize, id: BlockId) {
    if alternate(timeline, live) {
        return;
    }
    let shapes = shapes(timeline, live);
    let Some(shape) = shapes.iter().find(|shape| shape.id == id) else {
        return;
    };
    let geometry = Geometry::new(&shapes, pinned(timeline), lines);
    let top = tail_units(&shapes, Some(id), geometry.cap);
    let bottom = top - shape.units(geometry.cap);
    let view_top = geometry.rest_top + timeline.scroll.min(geometry.max_scroll());
    let new_top = if top > view_top {
        top
    } else if bottom + geometry.budget < view_top {
        // A block always fits under its cap: its bottom on the view bottom.
        bottom + geometry.budget
    } else {
        return;
    };
    timeline.scroll = new_top
        .saturating_sub(geometry.rest_top)
        .min(geometry.max_scroll());
}

/// Block of the cards shown by `source`: the current block for the live grid; `None`
/// for a bar or explanation row.
fn source_block(timeline: &Timeline, source: RowSource) -> Option<BlockId> {
    match source {
        RowSource::Header(id)
        | RowSource::Output(id)
        | RowSource::Structured(id)
        | RowSource::Filtered(id)
        | RowSource::Summary(id) => Some(id),
        RowSource::Live => Some(
            timeline
                .frozen_view
                .as_ref()
                .map_or(timeline.current().id, |frozen| frozen.id),
        ),
        RowSource::Bar(_) | RowSource::Explanation(_) => None,
    }
}

/// Body scroll that shows body row `index` of `shape` under `cap`, moving the least from
/// its current scroll.
fn scroll_to_body_row(shape: &Shape, cap: usize, index: usize) -> usize {
    let (shown, max) = shape.body_window(cap);
    let rows = shape.body_rows();
    let scroll = shape.scroll.min(max);
    let new = if index < rows - shown - scroll {
        // Above the rows shown: it becomes the first one.
        rows - shown - index
    } else if index >= rows - scroll {
        // Below the rows shown: it becomes the last one.
        rows - 1 - index
    } else {
        scroll
    };
    new.min(max)
}

/// Makes line `line` of `source` visible, for a search match: unfolds its block when
/// the line is in its hidden output, scrolls the block's output so the line is in the
/// rows it shows, reveals the block ([`reveal`]), then scrolls the timeline the least so
/// the line itself is in the view. A header row cut by the cap stays out of sight; the
/// block is still revealed. Nothing moves on the alternate screen or for a block no
/// longer in the timeline.
pub fn reveal_line<L>(
    timeline: &mut Timeline,
    live: &Term<L>,
    lines: usize,
    source: RowSource,
    line: Line,
) {
    if alternate(timeline, live) {
        return;
    }
    let Some(id) = source_block(timeline, source) else {
        return;
    };
    let Some(shape) = shape(timeline, live, id) else {
        return;
    };
    let cap = cap(lines);
    if let Some(body) = shape.body.filter(|body| body.source == source) {
        let Ok(index) = usize::try_from(line.0 - body.first.0) else {
            return;
        };
        if index >= body.rows {
            return;
        }
        if shape.is_folded() {
            timeline.toggle_fold(id);
        }
        let scroll = scroll_to_body_row(&shape, cap, index);
        if let Some(block_scroll) = timeline.block_scroll_mut(id) {
            *block_scroll = scroll;
        }
    }
    reveal(timeline, live, lines, id);

    // The block fits whole under its cap, so `reveal` shows the line already; the
    // timeline still moves to it when it did not.
    let shapes = shapes(timeline, live);
    let Some(shape) = shapes.iter().find(|shape| shape.id == id) else {
        return;
    };
    let geometry = Geometry::new(&shapes, pinned(timeline), lines);
    let Some(index) = shape
        .row_sources(geometry.cap)
        .iter()
        .position(|(row_source, row_line, _)| *row_source == source && *row_line == line)
    else {
        return;
    };
    let row_top = tail_units(&shapes, Some(id), geometry.cap) - ROW_UNITS * index;
    let row_bottom = row_top - ROW_UNITS;
    let view_top = geometry.rest_top + timeline.scroll.min(geometry.max_scroll());
    let new_top = if row_top > view_top {
        row_top
    } else if row_bottom + geometry.budget < view_top {
        row_bottom + geometry.budget
    } else {
        return;
    };
    timeline.scroll = new_top
        .saturating_sub(geometry.rest_top)
        .min(geometry.max_scroll());
}

/// Frozen terminal shown by `source`: a block's header, output or structured view.
/// `None` for the live grid, bar, summary and explanation rows, or a block no longer in
/// the timeline. While the view is frozen, the header and structured view of the block
/// which was current come from their copies.
pub fn frozen_term(timeline: &Timeline, source: RowSource) -> Option<&Term<VoidListener>> {
    if let Some(copy) = timeline
        .frozen_view
        .as_ref()
        .and_then(|frozen| frozen.term(source))
    {
        return copy;
    }
    match source {
        RowSource::Header(id) => match timeline.block(id) {
            Some(block) => Some(&block.header),
            None => {
                let current = timeline.current();
                current.header.as_ref().filter(|_| current.id == id)
            }
        },
        RowSource::Output(id) => timeline.block(id).map(|block| &block.output),
        RowSource::Structured(id) => timeline
            .structured(id)
            .and_then(|structured| structured.view.as_ref())
            .map(|view| &view.grid),
        RowSource::Filtered(id) => timeline.filtered_grid(id).map(|(grid, _)| grid),
        RowSource::Live | RowSource::Bar(_) | RowSource::Summary(_) | RowSource::Explanation(_) => {
            None
        }
    }
}

/// Grids shown by the view, top to bottom: each block's header, then its output when
/// it is not empty, the live grid last. Only the live grid on the alternate screen.
pub fn sources<L>(timeline: &Timeline, live: &Term<L>) -> Vec<RowSource> {
    if alternate(timeline, live) {
        return vec![RowSource::Live];
    }
    shapes(timeline, live)
        .into_iter()
        // The controls of a filter share the grid of its result.
        .flat_map(|shape| shape.header.into_iter().chain(shape.body.or(shape.tools)))
        .map(|part| part.source)
        .collect()
}

/// Source and point of the cell at `column` on view row `index`, clamped to the last
/// row; `None` for an empty view.
pub fn point(rows: &[ViewRow], index: usize, column: usize) -> Option<(RowSource, Point)> {
    let row = rows.get(index).or(rows.last())?;
    Some((row.source, Point::new(row.line, Column(column))))
}

#[cfg(test)]
mod tests;
