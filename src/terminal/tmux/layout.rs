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
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the tmux tabs, not written yet")
)]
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
fn checksum(cells: &str) -> u16 {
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
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "used by the tmux tabs, not written yet")
    )]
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
mod tests {
    use super::*;
    use crate::terminal::layout::{CellSize, Rect};
    use crate::workspace::tree::Geometry;

    /// `cells` with its checksum.
    fn summed(cells: &str) -> String {
        format!("{:04x},{cells}", checksum(cells))
    }

    fn pane(id: u32, x: u32, y: u32, width: u32, height: u32) -> Cell {
        Cell {
            x,
            y,
            width,
            height,
            content: Content::Pane(id),
        }
    }

    fn some_id(pane: u32) -> Option<PaneId> {
        Some(PaneId(u64::from(pane) + 100))
    }

    /// Three columns, the middle one cut in three lines.
    const NESTED: &str = "160x48,0,0{53x48,0,0,1,53x48,54,0[53x24,54,0,2,53x11,54,25,3,53x11,54,37,4],52x48,108,0,5}";

    #[test]
    fn reads_the_layout_of_the_tmux_manual() {
        // `list-windows` example of tmux(1).
        assert_eq!(
            parse("bb62,159x48,0,0{79x48,0,0,79x48,80,0}"),
            Err(LayoutError::Syntax),
            "the manual leaves the pane identifiers out"
        );
        assert_eq!(parse("b25f,80x24,0,0,2"), Ok(pane(2, 0, 0, 80, 24)));
    }

    #[test]
    fn reads_nested_splits() {
        let root = parse(&summed(NESTED)).unwrap();
        assert_eq!((root.width, root.height), (160, 48));
        let Content::Split { axis, cells } = &root.content else {
            panic!("{root:?}");
        };
        assert_eq!((*axis, cells.len()), (Axis::Horizontal, 3));
        assert!(matches!(
            &cells[1].content,
            Content::Split { axis: Axis::Vertical, cells } if cells.len() == 3
        ));
        let panes = root.panes();
        assert_eq!(
            panes.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
            [1, 2, 3, 4, 5]
        );
        assert_eq!(panes[2].1, &pane(3, 54, 25, 53, 11));
    }

    #[test]
    fn refuses_a_wrong_checksum() {
        assert_eq!(parse("b25e,80x24,0,0,2"), Err(LayoutError::Checksum));
        assert_eq!(parse("b25f,80x25,0,0,2"), Err(LayoutError::Checksum));
    }

    #[test]
    fn refuses_a_broken_layout() {
        for cells in [
            "",
            "80x24",
            "80x24,0,0",
            "80x24,0,0,",
            "80x24,0,0,1 ",
            "80x24,0,0{}",
            "80x24,0,0{80x24,0,0,1]",
            "80x24,0,0{80x24,0,0,1",
            "80x24,0,0,99999999999",
            "-1x24,0,0,1",
        ] {
            assert_eq!(parse(&summed(cells)), Err(LayoutError::Syntax), "{cells}");
        }
        assert_eq!(parse("b25f"), Err(LayoutError::Syntax));
        assert_eq!(parse("zz,80x24,0,0,2"), Err(LayoutError::Syntax));
    }

    #[test]
    fn refuses_a_pane_present_twice() {
        assert_eq!(
            parse(&summed("81x24,0,0{40x24,0,0,1,40x24,41,0,1}")),
            Err(LayoutError::DuplicatePane)
        );
    }

    #[test]
    fn refuses_a_layout_too_deep() {
        let cells = "1x1,0,0{".repeat(MAX_CELLS + 1);
        assert_eq!(parse(&summed(&cells)), Err(LayoutError::TooManyCells));
    }

    #[test]
    fn nests_the_first_cells_of_a_split() {
        let root = parse(&summed("32x9,0,0{10x9,0,0,1,10x9,11,0,2,10x9,22,0,3}")).unwrap();
        let leaf = |id| Box::new(Node::Leaf(PaneId(id)));
        assert_eq!(
            root.to_node(&some_id),
            Some(Node::Split {
                axis: Axis::Horizontal,
                ratio: 21.0 / 31.0,
                first: Box::new(Node::Split {
                    axis: Axis::Horizontal,
                    ratio: 0.5,
                    first: leaf(101),
                    second: leaf(102),
                }),
                second: leaf(103),
            })
        );
    }

    #[test]
    fn the_tree_gives_back_the_cells_of_tmux() {
        let root = parse(&summed(NESTED)).unwrap();
        let node = root.to_node(&some_id).unwrap();
        // One pixel per cell, and a divider as thick as the border of tmux.
        let layout = node.layout(Geometry {
            area: Rect {
                x: 0.0,
                y: 0.0,
                width: 160.0,
                height: 48.0,
            },
            cell: CellSize {
                width: 1.0,
                height: 1.0,
            },
            divider: 1.0,
            title_bar: 0.0,
        });
        let expected: Vec<(PaneId, Rect)> = root
            .panes()
            .into_iter()
            .map(|(pane, cell)| {
                let rect = Rect {
                    x: cell.x as f32,
                    y: cell.y as f32,
                    width: cell.width as f32,
                    height: cell.height as f32,
                };
                (PaneId(u64::from(pane) + 100), rect)
            })
            .collect();
        assert_eq!(layout.panes, expected);
    }

    #[test]
    fn a_pane_not_shown_gives_no_tree() {
        let root = parse(&summed("21x9,0,0{10x9,0,0,1,10x9,11,0,2}")).unwrap();
        assert_eq!(root.to_node(&|pane| (pane == 1).then_some(PaneId(1))), None);
    }
}
