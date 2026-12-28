//! Binary split tree: how a tab's area is divided between its panes.
//!
//! Every inner node splits its rectangle in two along one axis, at a ratio of the
//! length left once the divider is taken out. Positions are rounded to whole cells
//! when laid out, so the stored ratio survives window resizes without drifting.

use crate::i18n::Direction;
use crate::terminal::PaneId;
use crate::terminal::layout::{CellSize, Rect};

/// Fewest grid columns a pane may be split down to.
pub const MIN_PANE_COLUMNS: usize = 10;

/// Fewest grid lines a pane may be split down to.
pub const MIN_PANE_LINES: usize = 3;

/// Distance on each side of a divider that still hits it, in physical pixels.
pub const DIVIDER_HIT_MARGIN: f32 = 3.0;

/// Tolerance on pixel comparisons, which go through float sums.
const EPSILON: f32 = 0.01;

/// Axis a split divides its rectangle along.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Axis {
    /// Children side by side, separated by a vertical divider.
    Horizontal,
    /// Children stacked, separated by a horizontal divider.
    Vertical,
}

impl Axis {
    /// The axis a focus or resize in `direction` moves along.
    pub fn of(direction: Direction) -> Self {
        match direction {
            Direction::Left | Direction::Right => Axis::Horizontal,
            Direction::Up | Direction::Down => Axis::Vertical,
        }
    }

    /// Length of one cell along the axis.
    fn cell(self, cell: CellSize) -> f32 {
        match self {
            Axis::Horizontal => cell.width,
            Axis::Vertical => cell.height,
        }
    }

    /// Smallest length of a pane along the axis, in pixels: its minimum grid, plus its
    /// title bar along the vertical axis.
    fn min_pane(self, geometry: Geometry) -> f32 {
        match self {
            Axis::Horizontal => MIN_PANE_COLUMNS as f32 * geometry.cell.width,
            Axis::Vertical => MIN_PANE_LINES as f32 * geometry.cell.height + geometry.title_bar,
        }
    }

    /// Start of `rect` along the axis.
    fn start(self, rect: Rect) -> f32 {
        match self {
            Axis::Horizontal => rect.x,
            Axis::Vertical => rect.y,
        }
    }

    /// Length of `rect` along the axis.
    fn length(self, rect: Rect) -> f32 {
        match self {
            Axis::Horizontal => rect.width,
            Axis::Vertical => rect.height,
        }
    }

    /// The other axis.
    fn cross(self) -> Self {
        match self {
            Axis::Horizontal => Axis::Vertical,
            Axis::Vertical => Axis::Horizontal,
        }
    }

    /// `rect` cut along the axis into a first part of `first` pixels, the divider of
    /// `divider` pixels, and the rest.
    fn cut(self, rect: Rect, first: f32, divider: f32) -> (Rect, Rect, Rect) {
        match self {
            Axis::Horizontal => {
                let line = Rect {
                    x: rect.x + first,
                    width: divider,
                    ..rect
                };
                let second_x = line.x + divider;
                (
                    Rect {
                        width: first,
                        ..rect
                    },
                    line,
                    Rect {
                        x: second_x,
                        width: (rect.x + rect.width - second_x).max(0.0),
                        ..rect
                    },
                )
            }
            Axis::Vertical => {
                let line = Rect {
                    y: rect.y + first,
                    height: divider,
                    ..rect
                };
                let second_y = line.y + divider;
                (
                    Rect {
                        height: first,
                        ..rect
                    },
                    line,
                    Rect {
                        y: second_y,
                        height: (rect.y + rect.height - second_y).max(0.0),
                        ..rect
                    },
                )
            }
        }
    }
}

/// Child of a split, a step of a [`NodePath`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Branch {
    First,
    Second,
}

/// Steps from the root down to a node.
pub type NodePath = Vec<Branch>;

/// Size inputs of a layout: the area divided, the cell size, the divider thickness and
/// the height of the title bar at the top of every pane, all in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Geometry {
    pub area: Rect,
    pub cell: CellSize,
    pub divider: f32,
    pub title_bar: f32,
}

/// The line between the two children of a split.
#[derive(Debug, Clone, PartialEq)]
pub struct Divider {
    /// Path of the split it belongs to.
    pub node_path: NodePath,
    pub axis: Axis,
    /// Drawn rectangle, the divider's thickness across the axis.
    pub rect: Rect,
}

impl Divider {
    /// Whether the pixel (`x`, `y`) grabs the divider: its rectangle widened by
    /// [`DIVIDER_HIT_MARGIN`] on each side along its axis.
    pub fn hit(&self, x: f32, y: f32) -> bool {
        let r = self.rect;
        let area = match self.axis {
            Axis::Horizontal => Rect {
                x: r.x - DIVIDER_HIT_MARGIN,
                width: r.width + 2.0 * DIVIDER_HIT_MARGIN,
                ..r
            },
            Axis::Vertical => Rect {
                y: r.y - DIVIDER_HIT_MARGIN,
                height: r.height + 2.0 * DIVIDER_HIT_MARGIN,
                ..r
            },
        };
        area.contains(x, y)
    }
}

/// Rectangles of a tree's panes and dividers.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Layout {
    /// Panes in depth-first order.
    pub panes: Vec<(PaneId, Rect)>,
    pub dividers: Vec<Divider>,
    /// Divider thickness the layout was computed with.
    pub divider: f32,
    /// Height of the title bars when the layout imposes it, that of a tmux window. `None`
    /// for the one of the interface.
    pub title_bar: Option<f32>,
}

impl Layout {
    /// Rectangle of the pane `id`.
    pub fn rect_of(&self, id: PaneId) -> Option<Rect> {
        self.panes
            .iter()
            .find(|(pane, _)| *pane == id)
            .map(|(_, rect)| *rect)
    }

    /// The pane under the pixel (`x`, `y`).
    pub fn pane_at(&self, x: f32, y: f32) -> Option<PaneId> {
        self.panes
            .iter()
            .find(|(_, rect)| rect.contains(x, y))
            .map(|(pane, _)| *pane)
    }

    /// The divider the pixel (`x`, `y`) grabs.
    pub fn divider_at(&self, x: f32, y: f32) -> Option<&Divider> {
        self.dividers.iter().find(|divider| divider.hit(x, y))
    }
}

/// Where a pane sits in the tree, to put it back once removed.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    /// Panes of the other side of its split.
    pub neighbours: Vec<PaneId>,
    pub axis: Axis,
    /// Ratio of its split, the share of the first child.
    pub ratio: f32,
    /// The side of the split it was on.
    pub branch: Branch,
}

/// A node of the split tree.
#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Leaf(PaneId),
    Split {
        axis: Axis,
        /// Share of the length (divider excluded) given to `first`.
        ratio: f32,
        first: Box<Node>,
        second: Box<Node>,
    },
}

impl Node {
    /// Panes in depth-first order.
    pub fn leaves(&self) -> Vec<PaneId> {
        let mut out = Vec::new();
        self.collect_leaves(&mut out);
        out
    }

    fn collect_leaves(&self, out: &mut Vec<PaneId>) {
        match self {
            Node::Leaf(id) => out.push(*id),
            Node::Split { first, second, .. } => {
                first.collect_leaves(out);
                second.collect_leaves(out);
            }
        }
    }

    /// Whether the pane `id` is in the tree.
    pub fn contains(&self, id: PaneId) -> bool {
        self.path_of(id).is_some()
    }

    /// Path to the leaf of the pane `id`.
    pub fn path_of(&self, id: PaneId) -> Option<NodePath> {
        match self {
            Node::Leaf(leaf) => (*leaf == id).then(Vec::new),
            Node::Split { first, second, .. } => {
                let (branch, path) = first
                    .path_of(id)
                    .map(|path| (Branch::First, path))
                    .or_else(|| second.path_of(id).map(|path| (Branch::Second, path)))?;
                let mut full = Vec::with_capacity(path.len() + 1);
                full.push(branch);
                full.extend(path);
                Some(full)
            }
        }
    }

    /// The node at `path`.
    pub fn node(&self, path: &[Branch]) -> Option<&Node> {
        let Some((step, rest)) = path.split_first() else {
            return Some(self);
        };
        match (self, step) {
            (Node::Split { first, .. }, Branch::First) => first.node(rest),
            (Node::Split { second, .. }, Branch::Second) => second.node(rest),
            (Node::Leaf(_), _) => None,
        }
    }

    fn node_mut(&mut self, path: &[Branch]) -> Option<&mut Node> {
        let Some((step, rest)) = path.split_first() else {
            return Some(self);
        };
        match (self, step) {
            (Node::Split { first, .. }, Branch::First) => first.node_mut(rest),
            (Node::Split { second, .. }, Branch::Second) => second.node_mut(rest),
            (Node::Leaf(_), _) => None,
        }
    }

    /// Splits the pane `target` along `axis` in two halves, the pane `new` second.
    /// Refused (`false`) when `target` is not in the tree or either half would be
    /// under [`MIN_PANE_COLUMNS`] or [`MIN_PANE_LINES`].
    pub fn split(&mut self, target: PaneId, axis: Axis, new: PaneId, geometry: Geometry) -> bool {
        self.split_at(target, axis, new, 0.5, geometry)
    }

    /// [`Node::split`], the pane `new` taking the `share` of the length of `target`,
    /// between 0 and 1.
    pub fn split_at(
        &mut self,
        target: PaneId,
        axis: Axis,
        new: PaneId,
        share: f32,
        geometry: Geometry,
    ) -> bool {
        self.split_with(target, axis, (new, Branch::Second), 1.0 - share, geometry)
    }

    /// Splits the pane `target` in two halves along `Axis::of(side)`, the pane `moved`
    /// on `side`: first for `Left`/`Up`, second for `Right`/`Down`. Refused (`false`)
    /// like [`Node::split`].
    pub fn insert(
        &mut self,
        target: PaneId,
        side: Direction,
        moved: PaneId,
        geometry: Geometry,
    ) -> bool {
        let branch = match side {
            Direction::Left | Direction::Up => Branch::First,
            Direction::Right | Direction::Down => Branch::Second,
        };
        self.split_with(target, Axis::of(side), (moved, branch), 0.5, geometry)
    }

    /// Splits the pane `target` along `axis` at `ratio`, the length of the first child
    /// over the whole; the pane `new` is on the `branch` side.
    fn split_with(
        &mut self,
        target: PaneId,
        axis: Axis,
        (new, branch): (PaneId, Branch),
        ratio: f32,
        geometry: Geometry,
    ) -> bool {
        debug_assert!(!self.contains(new), "pane {new:?} is already in the tree");
        let Some(path) = self.path_of(target) else {
            return false;
        };
        let rect = self.rect_at(&path, geometry);
        let cell = axis.cell(geometry.cell);
        let min = axis.min_pane(geometry);
        let available = axis.length(rect) - geometry.divider;
        let first = round_to_cell(available * ratio, cell);
        if first + EPSILON < min || available - first + EPSILON < min {
            return false;
        }
        let (first, second) = match branch {
            Branch::First => (new, target),
            Branch::Second => (target, new),
        };
        if let Some(node) = self.node_mut(&path) {
            *node = Node::Split {
                axis,
                ratio,
                first: Box::new(Node::Leaf(first)),
                second: Box::new(Node::Leaf(second)),
            };
        }
        true
    }

    /// Where the pane `id` sits in its split. `None` for an unknown pane or the only one.
    pub fn place_of(&self, id: PaneId) -> Option<Place> {
        let path = self.path_of(id)?;
        let (&branch, parent) = path.split_last()?;
        let Node::Split {
            axis,
            ratio,
            first,
            second,
        } = self.node(parent)?
        else {
            return None;
        };
        let sibling = match branch {
            Branch::First => second,
            Branch::Second => first,
        };
        Some(Place {
            neighbours: sibling.leaves(),
            axis: *axis,
            ratio: *ratio,
            branch,
        })
    }

    /// Splits the smallest subtree holding the neighbours of `place` still in the tree,
    /// the pane `new` on its side. Refused (`false`) when none of them is left.
    pub fn insert_beside(&mut self, place: &Place, new: PaneId) -> bool {
        debug_assert!(!self.contains(new), "pane {new:?} is already in the tree");
        let shared = place
            .neighbours
            .iter()
            .filter_map(|&id| self.path_of(id))
            .reduce(|mut shared, path| {
                let length = shared.iter().zip(&path).take_while(|(a, b)| a == b).count();
                shared.truncate(length);
                shared
            });
        let Some(node) = shared.and_then(|path| self.node_mut(&path)) else {
            return false;
        };
        // Replaced at once below.
        let kept = Box::new(std::mem::replace(node, Node::Leaf(new)));
        let added = Box::new(Node::Leaf(new));
        let (first, second) = match place.branch {
            Branch::First => (added, kept),
            Branch::Second => (kept, added),
        };
        *node = Node::Split {
            axis: place.axis,
            ratio: place.ratio,
            first,
            second,
        };
        true
    }

    /// Whether every pane can keep its minimum size in `geometry.area`.
    pub fn fits(&self, geometry: Geometry) -> bool {
        [Axis::Horizontal, Axis::Vertical]
            .into_iter()
            .all(|axis| self.min_length(axis, geometry) <= axis.length(geometry.area) + EPSILON)
    }

    /// Puts the pane `new` in the place of the pane `old`. Refused (`false`) when
    /// `old` is not in the tree.
    pub fn replace(&mut self, old: PaneId, new: PaneId) -> bool {
        debug_assert!(
            old == new || !self.contains(new),
            "pane {new:?} is already in the tree"
        );
        match self.path_of(old).and_then(|path| self.node_mut(&path)) {
            Some(node) => {
                *node = Node::Leaf(new);
                true
            }
            None => false,
        }
    }

    /// Exchanges the places of the panes `a` and `b`. Refused (`false`) when either is
    /// not in the tree or they are the same pane.
    pub fn swap(&mut self, a: PaneId, b: PaneId) -> bool {
        if a == b {
            return false;
        }
        let (Some(path_a), Some(path_b)) = (self.path_of(a), self.path_of(b)) else {
            return false;
        };
        if let Some(node) = self.node_mut(&path_a) {
            *node = Node::Leaf(b);
        }
        if let Some(node) = self.node_mut(&path_b) {
            *node = Node::Leaf(a);
        }
        true
    }

    /// Removes the pane `target`: its sibling takes its parent's place. Refused
    /// (`false`) when `target` is not in the tree or is its only pane.
    pub fn remove(&mut self, target: PaneId) -> bool {
        let Some(path) = self.path_of(target) else {
            return false;
        };
        let Some((last, parent_path)) = path.split_last() else {
            return false;
        };
        let Some(parent) = self.node_mut(parent_path) else {
            return false;
        };
        let sibling = match std::mem::replace(parent, Node::Leaf(target)) {
            Node::Split { first, second, .. } => match last {
                Branch::First => *second,
                Branch::Second => *first,
            },
            leaf @ Node::Leaf(_) => leaf,
        };
        *parent = sibling;
        true
    }

    /// Rectangles of the panes and dividers in `geometry.area`.
    pub fn layout(&self, geometry: Geometry) -> Layout {
        let mut layout = Layout {
            divider: geometry.divider,
            title_bar: None,
            ..Layout::default()
        };
        let mut path = Vec::new();
        self.lay_out(geometry.area, geometry, &mut path, &mut layout);
        layout
    }

    fn lay_out(&self, rect: Rect, geometry: Geometry, path: &mut NodePath, out: &mut Layout) {
        match self {
            Node::Leaf(id) => out.panes.push((*id, rect)),
            Node::Split {
                axis,
                first,
                second,
                ..
            } => {
                let (first_rect, line, second_rect) = self.cut(rect, geometry);
                path.push(Branch::First);
                first.lay_out(first_rect, geometry, path, out);
                path.pop();
                out.dividers.push(Divider {
                    node_path: path.clone(),
                    axis: *axis,
                    rect: line,
                });
                path.push(Branch::Second);
                second.lay_out(second_rect, geometry, path, out);
                path.pop();
            }
        }
    }

    /// Rectangle of the node at `path` in `geometry.area`.
    fn rect_at(&self, path: &[Branch], geometry: Geometry) -> Rect {
        let mut node = self;
        let mut rect = geometry.area;
        for step in path {
            let Node::Split { first, second, .. } = node else {
                break;
            };
            let (first_rect, _, second_rect) = node.cut(rect, geometry);
            (node, rect) = match step {
                Branch::First => (first, first_rect),
                Branch::Second => (second, second_rect),
            };
        }
        rect
    }

    /// For a split, `rect` cut into its first child, divider and second child.
    fn cut(&self, rect: Rect, geometry: Geometry) -> (Rect, Rect, Rect) {
        match self {
            Node::Leaf(_) => (rect, Rect::default(), Rect::default()),
            Node::Split { axis, .. } => {
                let first = self.first_length(rect, geometry);
                axis.cut(rect, first, geometry.divider)
            }
        }
    }

    /// For a split laid out in `rect`, length of the first child at its ratio: rounded
    /// to whole cells, then clamped so both children keep their minimum size.
    fn first_length(&self, rect: Rect, geometry: Geometry) -> f32 {
        let Node::Split { axis, ratio, .. } = self else {
            return 0.0;
        };
        let available = (axis.length(rect) - geometry.divider).max(0.0);
        let rounded = round_to_cell(available * ratio, axis.cell(geometry.cell));
        self.clamp_first(rounded, available, geometry)
    }

    /// For a split, `length` clamped so both children keep their minimum size in
    /// `available` pixels. When even that does not fit, only kept within `available`.
    fn clamp_first(&self, length: f32, available: f32, geometry: Geometry) -> f32 {
        let Node::Split {
            axis,
            first,
            second,
            ..
        } = self
        else {
            return length;
        };
        let low = first.min_length(*axis, geometry);
        let high = available - second.min_length(*axis, geometry);
        if low <= high {
            length.clamp(low, high)
        } else {
            length.clamp(0.0, available)
        }
    }

    /// Smallest length of the node along `axis` that keeps every pane at its minimum.
    fn min_length(&self, axis: Axis, geometry: Geometry) -> f32 {
        match self {
            Node::Leaf(_) => axis.min_pane(geometry),
            Node::Split {
                axis: own,
                first,
                second,
                ..
            } => {
                let a = first.min_length(axis, geometry);
                let b = second.min_length(axis, geometry);
                if *own == axis {
                    a + geometry.divider + b
                } else {
                    a.max(b)
                }
            }
        }
    }

    /// Pane after `from` in depth-first order, wrapping to the first.
    pub fn next(&self, from: PaneId) -> Option<PaneId> {
        let leaves = self.leaves();
        let index = leaves.iter().position(|&id| id == from)?;
        Some(leaves[(index + 1) % leaves.len()])
    }

    /// Pane before `from` in depth-first order, wrapping to the last.
    pub fn previous(&self, from: PaneId) -> Option<PaneId> {
        let leaves = self.leaves();
        let index = leaves.iter().position(|&id| id == from)?;
        Some(leaves[(index + leaves.len() - 1) % leaves.len()])
    }

    /// Resizes the pane `target` by `step` cells toward `direction`: moves the divider
    /// of its nearest ancestor split on that axis where `target` is on the side facing
    /// `direction`, clamped to the minimum sizes. If that edge is on the outside of the
    /// window, moves the nearest divider on the opposite side instead. `false` when
    /// nothing moved.
    pub fn resize(
        &mut self,
        target: PaneId,
        direction: Direction,
        step: usize,
        geometry: Geometry,
    ) -> bool {
        let Some(path) = self.path_of(target) else {
            return false;
        };
        let axis = Axis::of(direction);
        let (facing, sign) = match direction {
            Direction::Right | Direction::Down => (Branch::First, 1.0),
            Direction::Left | Direction::Up => (Branch::Second, -1.0),
        };
        let ancestor = (0..path.len()).rev().find(|&depth| {
            path[depth] == facing
                && matches!(self.node(&path[..depth]), Some(Node::Split { axis: own, .. }) if *own == axis)
        }).or_else(|| {
            (0..path.len()).rev().find(|&depth| {
                path[depth] != facing
                    && matches!(self.node(&path[..depth]), Some(Node::Split { axis: own, .. }) if *own == axis)
            })
        });
        let Some(depth) = ancestor else {
            return false;
        };
        let split_path = &path[..depth];
        let rect = self.rect_at(split_path, geometry);
        let current = self
            .node(split_path)
            .map_or(0.0, |node| node.first_length(rect, geometry));
        let wanted = current + sign * step as f32 * axis.cell(geometry.cell);
        self.set_first_length(split_path, rect, wanted, geometry)
    }

    /// Moves the divider of the split at `node_path` to the pixel `position` along its
    /// axis, rounded to a whole cell and clamped to the minimum sizes. `false` when
    /// nothing moved.
    pub fn set_divider(&mut self, node_path: &[Branch], position: f32, geometry: Geometry) -> bool {
        let Some(Node::Split { axis, .. }) = self.node(node_path) else {
            return false;
        };
        let axis = *axis;
        let rect = self.rect_at(node_path, geometry);
        let wanted = round_to_cell(position - axis.start(rect), axis.cell(geometry.cell));
        self.set_first_length(node_path, rect, wanted, geometry)
    }

    /// Gives the split at `path`, laid out in `rect`, a first child of `length` pixels
    /// (clamped). `false` when the laid out position does not change.
    fn set_first_length(
        &mut self,
        path: &[Branch],
        rect: Rect,
        length: f32,
        geometry: Geometry,
    ) -> bool {
        let Some(node) = self.node_mut(path) else {
            return false;
        };
        let Node::Split { axis, .. } = &*node else {
            return false;
        };
        let available = axis.length(rect) - geometry.divider;
        if available <= 0.0 {
            return false;
        }
        let before = node.first_length(rect, geometry);
        let clamped = node.clamp_first(length, available, geometry);
        if let Node::Split { ratio, .. } = node {
            *ratio = clamped / available;
        }
        (node.first_length(rect, geometry) - before).abs() > EPSILON
    }

    /// Sets every ratio so panes along the same axis get equal lengths: each child
    /// weighs the number of panes it lines up along its parent's axis.
    pub fn equalise(&mut self) {
        if let Node::Split {
            axis,
            ratio,
            first,
            second,
        } = self
        {
            first.equalise();
            second.equalise();
            let a = first.count_along(*axis) as f32;
            let b = second.count_along(*axis) as f32;
            *ratio = a / (a + b);
        }
    }

    /// Number of panes lined up along `axis`.
    fn count_along(&self, axis: Axis) -> usize {
        match self {
            Node::Leaf(_) => 1,
            Node::Split {
                axis: own,
                first,
                second,
                ..
            } => {
                let a = first.count_along(axis);
                let b = second.count_along(axis);
                if *own == axis { a + b } else { a.max(b) }
            }
        }
    }
}

/// `length` rounded to a whole number of cells of `cell` pixels.
fn round_to_cell(length: f32, cell: f32) -> f32 {
    if cell <= 0.0 {
        return length;
    }
    (length / cell).round() * cell
}

/// The pane next to `from` in `direction`: among the panes whose edge touches
/// `from`'s edge on that side, the one overlapping it the most along the other axis,
/// ties broken by the one containing `from`'s centre line.
pub fn neighbour(from: PaneId, direction: Direction, layout: &Layout) -> Option<PaneId> {
    let origin = layout.rect_of(from)?;
    let axis = Axis::of(direction);
    let cross = axis.cross();
    let forward = matches!(direction, Direction::Right | Direction::Down);
    let centre = cross.start(origin) + cross.length(origin) / 2.0;
    let mut best: Option<(PaneId, f32, bool)> = None;
    for &(id, rect) in &layout.panes {
        if id == from {
            continue;
        }
        let gap = if forward {
            axis.start(rect) - (axis.start(origin) + axis.length(origin))
        } else {
            axis.start(origin) - (axis.start(rect) + axis.length(rect))
        };
        if gap < -EPSILON || gap > layout.divider + EPSILON {
            continue;
        }
        let low = cross.start(rect).max(cross.start(origin));
        let high = (cross.start(rect) + cross.length(rect))
            .min(cross.start(origin) + cross.length(origin));
        let overlap = high - low;
        if overlap <= EPSILON {
            continue;
        }
        let holds_centre =
            centre >= cross.start(rect) && centre < cross.start(rect) + cross.length(rect);
        let better = match best {
            None => true,
            Some((_, best_overlap, best_centre)) => {
                overlap > best_overlap + EPSILON
                    || ((overlap - best_overlap).abs() <= EPSILON && holds_centre && !best_centre)
            }
        };
        if better {
            best = Some((id, overlap, holds_centre));
        }
    }
    best.map(|(id, _, _)| id)
}

#[cfg(test)]
mod tests;
