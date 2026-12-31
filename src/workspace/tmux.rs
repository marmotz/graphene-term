//! The tabs of a tmux session in control mode, one per window: tmux decides of their panes
//! and sizes, the workspace only places them.

use crate::i18n::Direction;
use crate::terminal::PaneId;
use crate::terminal::layout::Rect;
use crate::terminal::tmux::layout::{Cell, Content};

use super::drop::DropTarget;
use super::tree::{Axis, Divider, Geometry, Layout, Node};
use super::{Tab, Workspace};

/// Where a tab comes from.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum TabOrigin {
    /// Graphene.
    #[default]
    Local,
    /// The window `window` of the tmux session that the pane `control` controls.
    Tmux {
        control: PaneId,
        window: u32,
        placement: Placement,
    },
}

/// Fewest cells of a pane that tmux splits, along the axis: one each side of the border.
const MIN_SPLIT: u32 = 3;

/// A rectangle of a tmux window, in character cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Area {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

/// Where tmux shows the panes of a window.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Placement {
    panes: Vec<(PaneId, Area)>,
    /// The borders between them, those of a split before those inside it.
    borders: Vec<Border>,
    /// The size in cells of every pane without the zoom, the hidden ones included.
    whole: Vec<(PaneId, (u32, u32))>,
}

/// The border between two neighbours of a tmux window: a column, or the line under the title
/// bar of the lower panes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Border {
    /// The axis it moves along.
    pub axis: Axis,
    area: Area,
    /// Where the neighbour before it starts and the one after it ends.
    start: u32,
    end: u32,
    /// The panes of each neighbour.
    before: Vec<PaneId>,
    after: Vec<PaneId>,
    /// The pane tmux resizes to move the border, and whether it is after it. `None` when no
    /// pane does: each one is in a split of the same axis inside its neighbour.
    handle: Option<(PaneId, bool)>,
}

/// The size to give to a pane, in cells, for a border to move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaneSize {
    pub pane: PaneId,
    pub axis: Axis,
    pub cells: u32,
}

impl Border {
    /// Its column or line in the window.
    fn position(&self) -> u32 {
        match self.axis {
            Axis::Horizontal => self.area.x,
            Axis::Vertical => self.area.y,
        }
    }

    /// The size that moves it to the column or line `position`, a cell being left on each
    /// side; `None` when it cannot move.
    fn moved_to(&self, position: i64) -> Option<PaneSize> {
        let (pane, after) = self.handle?;
        let (first, last) = (self.start.checked_add(1)?, self.end.checked_sub(2)?);
        if first > last {
            return None;
        }
        let position = position.clamp(i64::from(first), i64::from(last));
        let position = u32::try_from(position).ok()?;
        Some(PaneSize {
            pane,
            axis: self.axis,
            cells: if after {
                self.end - position - 1
            } else {
                position - self.start
            },
        })
    }

    /// The size that moves it under the pixel (`x`, `y`) of the tab laid out in `geometry`.
    pub fn dragged(&self, x: f32, y: f32, geometry: Geometry) -> Option<PaneSize> {
        let Geometry { area, cell, .. } = geometry;
        let position = match self.axis {
            Axis::Horizontal => ((x - area.x) / cell.width).floor(),
            // The panes are shown one line lower, under their title bars.
            Axis::Vertical => ((y - area.y) / cell.height).round() - 1.0,
        };
        self.moved_to(position as i64)
    }
}

/// A pane of `cell` that tmux resizes along `axis` with the whole cell: no split of that axis
/// holds it there.
fn handle(cell: &Cell, axis: Axis) -> Option<u32> {
    match &cell.content {
        Content::Pane(pane) => Some(*pane),
        Content::Split { axis: own, .. } if *own == axis => None,
        Content::Split { cells, .. } => cells.iter().find_map(|cell| handle(cell, axis)),
    }
}

/// The layout of a tmux window, for the workspace.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowLayout {
    tree: Node,
    placement: Placement,
    zoomed: bool,
}

impl WindowLayout {
    /// `whole` holds every pane of the window, `visible` the ones shown: a single one while
    /// it is zoomed. `pane_id` gives the pane that shows a tmux pane; `None` when one has
    /// none.
    pub fn new(
        whole: &Cell,
        visible: &Cell,
        pane_id: &impl Fn(u32) -> Option<PaneId>,
    ) -> Option<Self> {
        let mut placement = Placement::default();
        placement.add(visible, pane_id)?;
        for (pane, cell) in whole.panes() {
            placement
                .whole
                .push((pane_id(pane)?, (cell.width, cell.height)));
        }
        Some(Self {
            tree: whole.to_node(pane_id)?,
            zoomed: placement.panes.len() < whole.panes().len(),
            placement,
        })
    }
}

impl Placement {
    fn add(&mut self, cell: &Cell, pane_id: &impl Fn(u32) -> Option<PaneId>) -> Option<()> {
        match &cell.content {
            Content::Pane(pane) => {
                let area = Area {
                    x: cell.x,
                    y: cell.y,
                    width: cell.width,
                    height: cell.height,
                };
                self.panes.push((pane_id(*pane)?, area));
            }
            Content::Split { axis, cells } => {
                for (index, pair) in cells.windows(2).enumerate() {
                    let (before, after) = (&pair[0], &pair[1]);
                    // tmux moves the border after a part of the split, or the one before
                    // its last part.
                    let last = index + 2 == cells.len();
                    let handle = handle(before, *axis)
                        .map(|pane| (pane, false))
                        .or_else(|| Some((handle(after, *axis).filter(|_| last)?, true)));
                    let panes = |cell: &Cell| -> Option<Vec<PaneId>> {
                        let panes = cell.panes();
                        panes.iter().map(|(pane, _)| pane_id(*pane)).collect()
                    };
                    let (area, start, end) = match axis {
                        Axis::Horizontal => (
                            Area {
                                x: before.x.saturating_add(before.width),
                                y: cell.y,
                                width: 1,
                                height: cell.height,
                            },
                            before.x,
                            after.x.saturating_add(after.width),
                        ),
                        Axis::Vertical => (
                            Area {
                                x: cell.x,
                                y: before.y.saturating_add(before.height),
                                width: cell.width,
                                height: 1,
                            },
                            before.y,
                            after.y.saturating_add(after.height),
                        ),
                    };
                    self.borders.push(Border {
                        axis: *axis,
                        area,
                        start,
                        end,
                        before: panes(before)?,
                        after: panes(after)?,
                        handle: match handle {
                            Some((pane, after)) => Some((pane_id(pane)?, after)),
                            None => None,
                        },
                    });
                }
                for cell in cells {
                    self.add(cell, pane_id)?;
                }
            }
        }
        Some(())
    }

    /// The first pane shown.
    fn first(&self) -> Option<PaneId> {
        self.panes.first().map(|(id, _)| *id)
    }

    fn contains(&self, id: PaneId) -> bool {
        self.panes.iter().any(|(pane, _)| *pane == id)
    }

    /// The panes in `geometry.area`, each with its title bar on the line above it: the
    /// border of tmux, or the line kept free at the top of the area.
    fn layout(&self, geometry: Geometry) -> Layout {
        let Geometry { area, cell, .. } = geometry;
        let place = |part: Area| {
            // What does not fit is cut: another client may impose a larger window.
            let left = (area.x + part.x as f32 * cell.width).min(area.x + area.width);
            let top = (area.y + part.y as f32 * cell.height).min(area.y + area.height);
            Rect {
                x: left,
                y: top,
                width: (part.width as f32 * cell.width).min(area.x + area.width - left),
                height: ((part.height as f32 + 1.0) * cell.height).min(area.y + area.height - top),
            }
        };
        Layout {
            panes: self
                .panes
                .iter()
                .map(|&(id, part)| (id, place(part)))
                .collect(),
            dividers: self
                .borders
                .iter()
                .map(|border| {
                    let rect = place(border.area);
                    let rect = match border.axis {
                        Axis::Horizontal => {
                            let left = rect.x + (rect.width - geometry.divider) / 2.0;
                            Rect {
                                x: left.floor(),
                                width: geometry.divider,
                                ..rect
                            }
                        }
                        // The top edge of the title bars that take its line.
                        Axis::Vertical => {
                            let bottom = area.y + area.height;
                            let top = (rect.y + cell.height).min(bottom);
                            Rect {
                                y: top,
                                height: geometry.divider.min(bottom - top),
                                ..rect
                            }
                        }
                    };
                    Divider {
                        node_path: Vec::new(),
                        axis: border.axis,
                        rect,
                    }
                })
                .collect(),
            divider: cell.width,
            title_bar: Some(cell.height),
        }
    }

    /// The size tmux gave to the pane `id`, in cells.
    fn size_of(&self, id: PaneId) -> Option<(usize, usize)> {
        let (_, area) = self.panes.iter().find(|(pane, _)| *pane == id)?;
        Some((area.width as usize, area.height as usize))
    }

    /// The size of the pane `id` once the window is no longer zoomed, in cells.
    fn whole_size(&self, id: PaneId) -> Option<(u32, u32)> {
        self.whole
            .iter()
            .find(|(pane, _)| *pane == id)
            .map(|(_, size)| *size)
    }

    /// Whether tmux has room for another pane next to the pane `id`, along `axis`.
    fn splits(&self, id: PaneId, axis: Axis) -> bool {
        self.whole_size(id).is_some_and(|(columns, lines)| {
            let cells = match axis {
                Axis::Horizontal => columns,
                Axis::Vertical => lines,
            };
            cells >= MIN_SPLIT
        })
    }
}

/// Columns and lines of the tmux windows that fill `geometry.area`, a line being kept for
/// the title bars at the top; `None` when not even one cell fits.
pub fn client_size(geometry: Geometry) -> Option<(usize, usize)> {
    let columns = (geometry.area.width / geometry.cell.width).floor().max(0.0) as usize;
    let lines = (geometry.area.height / geometry.cell.height)
        .floor()
        .max(0.0) as usize;
    (columns > 0 && lines > 1).then(|| (columns, lines - 1))
}

impl Tab {
    /// Whether the tab shows a tmux window.
    pub fn is_tmux(&self) -> bool {
        self.origin != TabOrigin::Local
    }

    /// The pane controlling the tmux session of the tab, `None` for a local one.
    pub fn tmux_control(&self) -> Option<PaneId> {
        match self.origin {
            TabOrigin::Local => None,
            TabOrigin::Tmux { control, .. } => Some(control),
        }
    }

    /// The pane controlling the tmux session of the tab and its window, `None` for a local
    /// one.
    pub fn tmux_window(&self) -> Option<(PaneId, u32)> {
        match self.origin {
            TabOrigin::Local => None,
            TabOrigin::Tmux {
                control, window, ..
            } => Some((control, window)),
        }
    }

    fn placement(&self) -> Option<&Placement> {
        match &self.origin {
            TabOrigin::Local => None,
            TabOrigin::Tmux { placement, .. } => Some(placement),
        }
    }

    /// Whether tmux has room to split the pane `id` along `axis`, `None` for a local tab.
    pub(super) fn tmux_splits(&self, id: PaneId, axis: Axis) -> Option<bool> {
        Some(self.placement()?.splits(id, axis))
    }

    pub(super) fn tmux_layout(&self, geometry: Geometry) -> Option<Layout> {
        match &self.origin {
            TabOrigin::Local => None,
            TabOrigin::Tmux { placement, .. } => Some(placement.layout(geometry)),
        }
    }

    pub(super) fn tmux_shows(&self, id: PaneId) -> Option<bool> {
        match &self.origin {
            TabOrigin::Local => None,
            TabOrigin::Tmux { placement, .. } => Some(placement.contains(id)),
        }
    }

    /// The size tmux gave to the pane `id`, in cells, `None` for a local pane or one hidden
    /// by a zoom.
    pub fn tmux_size(&self, id: PaneId) -> Option<(usize, usize)> {
        match &self.origin {
            TabOrigin::Local => None,
            TabOrigin::Tmux { placement, .. } => placement.size_of(id),
        }
    }
}

impl<P> Workspace<P> {
    /// Whether the pane `id` is one of tmux: Graphene never moves nor resizes it, it asks
    /// tmux to.
    pub fn is_tmux_pane(&self, id: PaneId) -> bool {
        self.tab_of(id)
            .is_some_and(|index| self.tabs[index].is_tmux())
    }

    /// The pane controlling the tmux session of the pane `id`, `None` for a local one.
    pub fn tmux_control_of(&self, id: PaneId) -> Option<PaneId> {
        self.tabs[self.tab_of(id)?].tmux_control()
    }

    /// The border of the shown tmux tab that the pixel (`x`, `y`) grabs.
    pub fn tmux_border_at(&self, x: f32, y: f32, geometry: Geometry) -> Option<&Border> {
        let placement = self.active_tab()?.placement()?;
        let layout = placement.layout(geometry);
        let index = layout.dividers.iter().position(|line| line.hit(x, y))?;
        placement.borders.get(index)
    }

    /// The size that grows the active pane of the shown tmux tab by `step` cells toward
    /// `direction`, as [`Node::resize`] does in a local tab: it moves the border on that
    /// side, else the one on the opposite side. `None` when nothing would move.
    pub fn tmux_resize(&self, direction: Direction, step: usize) -> Option<PaneSize> {
        let tab = self.active_tab()?;
        let axis = Axis::of(direction);
        let forward = matches!(direction, Direction::Right | Direction::Down);
        let step = i64::try_from(step).ok()?;
        // The innermost ones come last.
        let find = |before: bool| {
            tab.placement()?.borders.iter().rev().find(|border| {
                let side = if before {
                    &border.before
                } else {
                    &border.after
                };
                border.axis == axis && side.contains(&tab.active)
            })
        };
        let border = find(forward).or_else(|| find(!forward))?;
        let position = i64::from(border.position());
        let size = border.moved_to(position + if forward { step } else { -step })?;
        (border.moved_to(position) != Some(size)).then_some(size)
    }

    /// Where a pane dropped on the tab `index` of tmux goes: beside its active pane, on its
    /// longer side when tmux has room there, else on the other one.
    pub fn tmux_place_in(&self, index: usize, geometry: Geometry) -> Option<(PaneId, Direction)> {
        let tab = self.tabs.get(index)?;
        let placement = tab.placement()?;
        let (columns, lines) = placement.whole_size(tab.active)?;
        let wide = columns as f32 * geometry.cell.width > lines as f32 * geometry.cell.height;
        let sides = if wide {
            [Direction::Right, Direction::Down]
        } else {
            [Direction::Down, Direction::Right]
        };
        let side = sides
            .into_iter()
            .find(|&side| placement.splits(tab.active, Axis::of(side)))?;
        Some((tab.active, side))
    }

    /// Whether tmux can move its pane `id` onto `target`: only inside its session. `None`
    /// for a local pane.
    pub(super) fn tmux_can_drop(&self, id: PaneId, target: DropTarget) -> Option<bool> {
        let control = self.tmux_control_of(id)?;
        let same = |pane| pane != id && self.tmux_control_of(pane) == Some(control);
        Some(match target {
            DropTarget::Edge { pane, side } => {
                same(pane)
                    && self
                        .tab_of(pane)
                        .and_then(|index| self.tabs[index].tmux_splits(pane, Axis::of(side)))
                        .unwrap_or(false)
            }
            DropTarget::Center { pane } => same(pane),
            DropTarget::Tab(index) => self
                .tabs
                .get(index)
                .is_some_and(|tab| tab.tmux_control() == Some(control)),
            DropTarget::NewTab => true,
        })
    }

    /// Index of the tab of the window `window` of the session `control` controls.
    pub fn tmux_tab(&self, control: PaneId, window: u32) -> Option<usize> {
        self.tabs
            .iter()
            .position(|tab| tab.tmux_window() == Some((control, window)))
    }

    /// The tmux windows with a tab, of the session `control` controls.
    pub fn tmux_windows(&self, control: PaneId) -> Vec<u32> {
        self.tabs
            .iter()
            .filter_map(Tab::tmux_window)
            .filter(|(pane, _)| *pane == control)
            .map(|(_, window)| window)
            .collect()
    }

    /// Opens the tab of a tmux window, after the last one of its session, else after the
    /// one of the pane `control`. The shown tab stays shown. `panes` holds the panes of
    /// `layout`, `active` being the one with the focus. `false`, with nothing changed,
    /// without a pane `control`.
    pub fn insert_tmux_tab(
        &mut self,
        (control, window): (PaneId, u32),
        name: &str,
        layout: WindowLayout,
        active: PaneId,
        panes: Vec<(PaneId, P)>,
    ) -> bool {
        let last = self
            .tabs
            .iter()
            .rposition(|tab| tab.tmux_control() == Some(control));
        let Some(before) = last.or_else(|| self.tab_of(control)) else {
            return false;
        };
        let index = before + 1;
        self.panes.extend(panes);
        let mut tab = Tab::new(active);
        tab.custom_title = Some(name.to_owned());
        tab.origin = TabOrigin::Tmux {
            control,
            window,
            placement: Placement::default(),
        };
        let group_at = |index: usize| self.tabs.get(index).and_then(|tab| tab.group);
        // Between two tabs of a group, the new one joins it.
        tab.group = group_at(before).filter(|&group| group_at(index) == Some(group));
        self.tabs.insert(index, tab);
        if index <= self.active {
            self.active += 1;
        }
        self.set_tmux_layout(index, layout, Vec::new());
        true
    }

    /// Gives the tmux tab `index` its new `layout`, with the `added` panes; those that are
    /// no longer in it are closed.
    pub fn set_tmux_layout(&mut self, index: usize, layout: WindowLayout, added: Vec<(PaneId, P)>) {
        let Some(tab) = self.tabs.get_mut(index) else {
            return;
        };
        let TabOrigin::Tmux { placement, .. } = &mut tab.origin else {
            return;
        };
        if !layout.placement.contains(tab.active)
            && let Some(first) = layout.placement.first()
        {
            tab.active = first;
        }
        *placement = layout.placement;
        tab.zoomed = layout.zoomed;
        let old = std::mem::replace(&mut tab.tree, layout.tree);
        let kept = tab.tree.leaves();
        tab.broadcast.retain(|id| kept.contains(id));
        self.panes.extend(added);
        for id in old.leaves() {
            if !kept.contains(&id) {
                self.panes.remove(&id);
                self.revisions.remove(&id);
            }
        }
    }

    /// tmux gave the focus of a window to the pane `id`, which does not show its tab.
    pub fn activate_tmux_pane(&mut self, id: PaneId) {
        if let Some(index) = self.tab_of(id)
            && self.tabs[index].is_tmux()
        {
            self.tabs[index].active = id;
        }
    }

    /// The name of a tmux window, the title of its tab.
    pub fn set_tmux_name(&mut self, index: usize, name: &str) {
        if let Some(tab) = self.tabs.get_mut(index).filter(|tab| tab.is_tmux()) {
            tab.custom_title = Some(name.to_owned());
        }
    }

    /// Closes the tab of a tmux window with its panes, which go on in tmux. When it is the
    /// shown one, a tab next to it of the same session takes its place, else the one of the
    /// control pane. `false` without such a tab.
    pub fn remove_tmux_tab(&mut self, control: PaneId, window: u32) -> bool {
        let Some(index) = self.tmux_tab(control, window) else {
            return false;
        };
        let shown = index == self.active;
        for id in self.tabs[index].tree.leaves() {
            self.panes.remove(&id);
            self.revisions.remove(&id);
        }
        self.remove_tab(index);
        if shown {
            let same = |index: usize| {
                self.tabs
                    .get(index)
                    .is_some_and(|tab| tab.tmux_control() == Some(control))
            };
            let beside = [Some(index), index.checked_sub(1)]
                .into_iter()
                .flatten()
                .find(|&index| same(index));
            if let Some(next) = beside.or_else(|| self.tab_of(control)) {
                self.active = next;
                self.reveal_active();
            }
        }
        true
    }

    /// Closes every tab of the session `control` controls, whose programs go on in tmux; the
    /// tab of the control pane is shown when one of them was. Whether there was any.
    pub fn remove_tmux_tabs(&mut self, control: PaneId) -> bool {
        let windows = self.tmux_windows(control);
        for &window in &windows {
            self.remove_tmux_tab(control, window);
        }
        !windows.is_empty()
    }
}

#[cfg(test)]
mod tests;
