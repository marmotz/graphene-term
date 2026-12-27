//! Layout of a tmux window (pure): the string `csum,WxH,X,Y,id`, where the panes of a
//! split are in `{...}` (side by side) or `[...]` (stacked).

use std::fmt;

use crate::terminal::PaneId;
use crate::workspace::tree::{Axis, Node};

/// Most cells of a layout. Bounds the depth of the trees built from what a remote host
/// writes.
const MAX_CELLS: usize = 1000;

/// A pane or a split. Positions and sizes are in character cells, from the top left of
/// the window; one empty column or line separates two neighbours.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub content: Content,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    /// Identifier of the pane, without its `%`.
    Pane(u32),
    /// At least one cell, in order along the axis.
    Split { axis: Axis, cells: Vec<Cell> },
}

/// Why a layout is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutError {
    Syntax,
    Checksum,
    TooManyCells,
    /// The same pane is there twice.
    DuplicatePane,
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            LayoutError::Syntax => "invalid syntax",
            LayoutError::Checksum => "wrong checksum",
            LayoutError::TooManyCells => "too many cells",
            LayoutError::DuplicatePane => "pane present twice",
        })
    }
}

impl std::error::Error for LayoutError {}

/// Reads a layout string, its checksum included.
pub fn parse(layout: &str) -> Result<Cell, LayoutError> {
    let (sum, cells) = layout.split_once(',').ok_or(LayoutError::Syntax)?;
    let sum = u16::from_str_radix(sum, 16).map_err(|_| LayoutError::Syntax)?;
    if sum != checksum(cells) {
        return Err(LayoutError::Checksum);
    }
    let mut reader = Reader {
        rest: cells,
        cells: 0,
    };
    let root = reader.cell()?;
    if !reader.rest.is_empty() {
        return Err(LayoutError::Syntax);
    }
    let mut panes: Vec<u32> = root.panes().iter().map(|(pane, _)| *pane).collect();
    panes.sort_unstable();
    if panes.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(LayoutError::DuplicatePane);
    }
    Ok(root)
}

/// `layout_checksum` of tmux.
pub(crate) fn checksum(cells: &str) -> u16 {
    cells.bytes().fold(0u16, |sum, byte| {
        sum.rotate_right(1).wrapping_add(u16::from(byte))
    })
}

struct Reader<'a> {
    rest: &'a str,
    /// Cells read so far.
    cells: usize,
}

impl Reader<'_> {
    fn cell(&mut self) -> Result<Cell, LayoutError> {
        self.cells += 1;
        if self.cells > MAX_CELLS {
            return Err(LayoutError::TooManyCells);
        }
        let width = self.number()?;
        self.expect('x')?;
        let height = self.number()?;
        self.expect(',')?;
        let x = self.number()?;
        self.expect(',')?;
        let y = self.number()?;
        let content = if self.take(',') {
            Content::Pane(self.number()?)
        } else if self.take('{') {
            self.split(Axis::Horizontal, '}')?
        } else {
            self.expect('[')?;
            self.split(Axis::Vertical, ']')?
        };
        Ok(Cell {
            x,
            y,
            width,
            height,
            content,
        })
    }

    fn split(&mut self, axis: Axis, close: char) -> Result<Content, LayoutError> {
        let mut cells = vec![self.cell()?];
        while self.take(',') {
            cells.push(self.cell()?);
        }
        self.expect(close)?;
        Ok(Content::Split { axis, cells })
    }

    fn number(&mut self) -> Result<u32, LayoutError> {
        let end = self
            .rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(self.rest.len());
        let (digits, rest) = self.rest.split_at(end);
        self.rest = rest;
        digits.parse().map_err(|_| LayoutError::Syntax)
    }

    fn take(&mut self, c: char) -> bool {
        match self.rest.strip_prefix(c) {
            Some(rest) => {
                self.rest = rest;
                true
            }
            None => false,
        }
    }

    fn expect(&mut self, c: char) -> Result<(), LayoutError> {
        self.take(c).then_some(()).ok_or(LayoutError::Syntax)
    }
}

impl Cell {
    /// The panes with their cell, in depth-first order.
    pub fn panes(&self) -> Vec<(u32, &Cell)> {
        let mut out = Vec::new();
        self.collect_panes(&mut out);
        out
    }

    fn collect_panes<'a>(&'a self, out: &mut Vec<(u32, &'a Cell)>) {
        match &self.content {
            Content::Pane(pane) => out.push((*pane, self)),
            Content::Split { cells, .. } => {
                for cell in cells {
                    cell.collect_panes(out);
                }
            }
        }
    }

    /// The binary tree of the layout: a split of more than two cells nests its first ones
    /// (`((a b) c)`). `pane_id` gives the pane that shows a tmux pane; `None` when one has
    /// none.
    pub fn to_node(&self, pane_id: &impl Fn(u32) -> Option<PaneId>) -> Option<Node> {
        let (axis, cells) = match &self.content {
            Content::Pane(pane) => return pane_id(*pane).map(Node::Leaf),
            Content::Split { axis, cells } => (*axis, cells),
        };
        let (first, others) = cells.split_first()?;
        let (start, mut end) = first.span(axis);
        let mut node = first.to_node(pane_id)?;
        for cell in others {
            let before = end.saturating_sub(start) as f32;
            let (cell_start, cell_end) = cell.span(axis);
            let length = cell_end.saturating_sub(cell_start) as f32;
            node = Node::Split {
                axis,
                // `max`: a broken layout can give empty cells.
                ratio: before / (before + length).max(1.0),
                first: Box::new(node),
                second: Box::new(cell.to_node(pane_id)?),
            };
            end = cell_end;
        }
        Some(node)
    }

    /// Start and end along `axis`.
    fn span(&self, axis: Axis) -> (u32, u32) {
        let (start, length) = match axis {
            Axis::Horizontal => (self.x, self.width),
            Axis::Vertical => (self.y, self.height),
        };
        (start, start.saturating_add(length))
    }
}

#[cfg(test)]
pub mod testing;

#[cfg(test)]
mod tests;
