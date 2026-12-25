//! The tabs of a tmux session in control mode, one per window: tmux decides of their panes
//! and sizes, the workspace only places them.

use crate::terminal::PaneId;
use crate::terminal::layout::Rect;
use crate::terminal::tmux::layout::{Cell, Content};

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
    /// The border columns between the panes side by side.
    borders: Vec<Area>,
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
                if *axis == Axis::Horizontal {
                    self.borders.extend(cells.windows(2).map(|pair| Area {
                        x: pair[0].x.saturating_add(pair[0].width),
                        y: cell.y,
                        width: 1,
                        height: cell.height,
                    }));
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
                .map(|&border| {
                    let column = place(border);
                    let left = column.x + (column.width - geometry.divider) / 2.0;
                    Divider {
                        node_path: Vec::new(),
                        axis: Axis::Horizontal,
                        rect: Rect {
                            x: left.floor(),
                            width: geometry.divider,
                            ..column
                        },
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
    /// Whether the pane `id` is one of tmux: Graphene never moves nor resizes it.
    pub fn is_tmux_pane(&self, id: PaneId) -> bool {
        self.tab_of(id)
            .is_some_and(|index| self.tabs[index].is_tmux())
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
mod tests {
    use super::*;
    use crate::i18n::Direction;
    use crate::terminal::layout::CellSize;
    use crate::workspace::DIVIDER_THICKNESS;
    use crate::workspace::drop::DropTarget;

    const CONTROL: PaneId = PaneId(0);

    fn geometry() -> Geometry {
        Geometry {
            area: Rect {
                x: 5.0,
                y: 30.0,
                width: 805.0,
                height: 510.0,
            },
            cell: CellSize {
                width: 10.0,
                height: 20.0,
            },
            divider: DIVIDER_THICKNESS,
            title_bar: 30.0,
        }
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

    fn split(axis: Axis, cells: Vec<Cell>) -> Cell {
        let last = cells.last().unwrap();
        Cell {
            x: cells[0].x,
            y: cells[0].y,
            width: last.x + last.width - cells[0].x,
            height: last.y + last.height - cells[0].y,
            content: Content::Split { axis, cells },
        }
    }

    /// The pane showing the tmux pane `pane`.
    fn id(pane: u32) -> PaneId {
        PaneId(u64::from(pane) + 100)
    }

    fn window(whole: &Cell, visible: &Cell) -> WindowLayout {
        WindowLayout::new(whole, visible, &|pane| Some(id(pane))).unwrap()
    }

    /// A control pane then a local one, each in a tab, the first shown.
    fn workspace() -> Workspace<&'static str> {
        let mut ws = Workspace::new();
        for name in ["control", "local"] {
            let id = ws.allocate_id();
            ws.new_tab(id, name);
        }
        ws.select(0);
        ws
    }

    /// Opens the tab of a window of one pane, both numbered `number`.
    fn insert(ws: &mut Workspace<&'static str>, number: u32) {
        let cell = pane(number, 0, 0, 80, 24);
        assert!(ws.insert_tmux_tab(
            (CONTROL, number),
            &format!("w{number}"),
            window(&cell, &cell),
            id(number),
            vec![(id(number), "tmux")],
        ));
    }

    fn titles(ws: &Workspace<&'static str>) -> Vec<String> {
        ws.tabs()
            .iter()
            .map(|tab| tab.custom_title.clone().unwrap_or("-".into()))
            .collect()
    }

    fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn the_windows_of_a_session_follow_its_control_pane() {
        let mut ws = workspace();
        ws.select(1);
        insert(&mut ws, 1);
        insert(&mut ws, 2);
        assert_eq!(titles(&ws), ["-", "w1", "w2", "-"]);
        assert_eq!(ws.active_index(), 3, "the shown tab stays shown");
        assert!(ws.tabs()[1].is_tmux() && !ws.tabs()[3].is_tmux());
        assert_eq!(ws.tabs()[2].tmux_window(), Some((CONTROL, 2)));
        // After the last one, wherever it was moved.
        ws.move_tab(2, 3);
        insert(&mut ws, 3);
        assert_eq!(titles(&ws), ["-", "w1", "-", "w2", "w3"]);
        let cell = pane(9, 0, 0, 80, 24);
        assert!(!ws.insert_tmux_tab(
            (PaneId(99), 9),
            "",
            window(&cell, &cell),
            id(9),
            vec![(id(9), "tmux")]
        ));
        assert_eq!(ws.pane(id(9)), None);
    }

    #[test]
    fn a_window_is_placed_on_the_cells_of_tmux_with_one_line_bars() {
        // 80 x 24: a pane on the left, two stacked on the right.
        let whole = split(
            Axis::Horizontal,
            vec![
                pane(1, 0, 0, 40, 24),
                split(
                    Axis::Vertical,
                    vec![pane(2, 41, 0, 39, 11), pane(3, 41, 12, 39, 12)],
                ),
            ],
        );
        let mut ws = workspace();
        ws.insert_tmux_tab((CONTROL, 1), "w", window(&whole, &whole), id(1), vec![]);
        let layout = ws.layout(1, geometry());
        assert_eq!(
            layout.panes,
            [
                (id(1), rect(5.0, 30.0, 400.0, 500.0)),
                (id(2), rect(415.0, 30.0, 390.0, 240.0)),
                // Its bar is the border line, right under the last line of the other.
                (id(3), rect(415.0, 270.0, 390.0, 260.0)),
            ]
        );
        assert_eq!(layout.title_bar, Some(20.0));
        let dividers: Vec<_> = layout.dividers.iter().map(|d| d.rect).collect();
        assert_eq!(dividers, [rect(409.0, 30.0, 1.0, 500.0)]);
        assert!(layout.divider_at(409.5, 100.0).is_none(), "tmux places it");
        assert_eq!(ws.tabs()[1].tmux_size(id(3)), Some((39, 12)));
        assert_eq!(ws.tabs()[1].tmux_size(CONTROL), None);
        // The focus moves between them.
        ws.focus(id(3));
        assert_eq!(ws.neighbour(Direction::Left, geometry()), Some(id(1)));
        assert_eq!(ws.neighbour(Direction::Up, geometry()), Some(id(2)));
    }

    #[test]
    fn a_window_larger_than_the_tab_is_cut() {
        let cell = split(
            Axis::Horizontal,
            vec![
                pane(1, 0, 0, 60, 90),
                pane(2, 61, 0, 60, 90),
                pane(3, 122, 0, 9, 90),
            ],
        );
        let layout = window(&cell, &cell).placement.layout(geometry());
        let area = geometry().area;
        for (_, rect) in layout.panes {
            assert!(rect.width >= 0.0 && rect.x + rect.width <= area.x + area.width);
            assert!(rect.height >= 0.0 && rect.y + rect.height <= area.y + area.height);
        }
    }

    #[test]
    fn a_zoomed_window_shows_its_pane_alone() {
        let whole = split(
            Axis::Horizontal,
            vec![pane(1, 0, 0, 40, 24), pane(2, 41, 0, 39, 24)],
        );
        let zoomed = pane(2, 0, 0, 80, 24);
        let mut ws = workspace();
        ws.insert_tmux_tab(
            (CONTROL, 1),
            "w",
            window(&whole, &whole),
            id(1),
            vec![(id(1), "a"), (id(2), "b")],
        );
        ws.set_tmux_layout(1, window(&whole, &zoomed), Vec::new());
        ws.select(1);
        assert!(ws.tabs()[1].zoomed);
        assert_eq!(ws.active_pane_id(), Some(id(2)));
        assert!(ws.is_visible(id(2)) && !ws.is_visible(id(1)));
        assert_eq!(
            ws.layout(1, geometry()).panes,
            [(id(2), rect(5.0, 30.0, 800.0, 500.0))]
        );
        assert_eq!(ws.panes().count(), 4, "the hidden pane is kept");
        ws.set_tmux_layout(1, window(&whole, &whole), Vec::new());
        assert!(!ws.tabs()[1].zoomed);
    }

    #[test]
    fn a_new_layout_adds_and_closes_panes() {
        let mut ws = workspace();
        insert(&mut ws, 1);
        ws.toggle_broadcast(id(1));
        let both = split(
            Axis::Vertical,
            vec![pane(1, 0, 0, 80, 12), pane(2, 0, 13, 80, 11)],
        );
        ws.set_tmux_layout(1, window(&both, &both), vec![(id(2), "new")]);
        assert_eq!(ws.tabs()[1].tree.leaves(), [id(1), id(2)]);
        assert_eq!(ws.tabs()[1].active, id(1));
        ws.activate_tmux_pane(id(2));
        assert_eq!(ws.tabs()[1].active, id(2));
        assert_eq!(ws.active_index(), 0);
        let one = pane(2, 0, 0, 80, 24);
        ws.set_tmux_layout(1, window(&one, &one), Vec::new());
        assert_eq!(ws.pane(id(1)), None);
        assert!(ws.tabs()[1].broadcast.is_empty());
        // A local tab has no tmux layout.
        ws.set_tmux_layout(2, window(&one, &one), Vec::new());
        assert_eq!(ws.tabs()[2].tree, Node::Leaf(PaneId(1)));
    }

    #[test]
    fn closing_the_shown_window_goes_to_its_neighbour_then_to_the_control_pane() {
        let mut ws = workspace();
        for number in 1..=3 {
            insert(&mut ws, number);
        }
        ws.select(2);
        assert!(ws.remove_tmux_tab(CONTROL, 2));
        assert_eq!(ws.active_pane_id(), Some(id(3)));
        assert!(ws.remove_tmux_tab(CONTROL, 3));
        assert_eq!(ws.active_pane_id(), Some(id(1)));
        assert!(ws.remove_tmux_tab(CONTROL, 1));
        assert_eq!(ws.active_pane_id(), Some(CONTROL));
        assert!(!ws.remove_tmux_tab(CONTROL, 1));
        assert_eq!(ws.panes().count(), 2);
    }

    #[test]
    fn the_end_of_a_session_closes_its_tabs_only() {
        let mut ws = workspace();
        insert(&mut ws, 1);
        insert(&mut ws, 2);
        ws.select(3);
        assert!(ws.remove_tmux_tabs(CONTROL));
        assert_eq!(titles(&ws), ["-", "-"]);
        assert_eq!(ws.active_index(), 1, "the shown tab stays shown");
        assert!(!ws.remove_tmux_tabs(CONTROL));
    }

    #[test]
    fn graphene_does_not_change_the_tabs_of_tmux() {
        let whole = split(
            Axis::Horizontal,
            vec![pane(1, 0, 0, 40, 24), pane(2, 41, 0, 39, 24)],
        );
        let mut ws = workspace();
        ws.insert_tmux_tab(
            (CONTROL, 1),
            "w",
            window(&whole, &whole),
            id(1),
            vec![(id(1), "a"), (id(2), "b")],
        );
        ws.select(1);
        let before = ws.tabs().to_vec();
        let g = geometry();
        let local = PaneId(1);
        assert_eq!(ws.split(Axis::Horizontal, g, |_| panic!("spawned")), None);
        assert!(!ws.can_split(Axis::Horizontal, g));
        assert!(!ws.resize_active(Direction::Right, 2, g));
        assert!(!ws.can_resize_active(Direction::Right, 2, g));
        assert!(!ws.set_divider(&[], 100.0, g));
        assert!(!ws.equalise());
        assert!(!ws.toggle_zoom());
        assert!(!ws.rename_tab(1, "mine"));
        assert!(!ws.detach(id(1)));
        assert!(!ws.move_pane(id(1), local, Direction::Left, g));
        assert!(!ws.move_pane(local, id(1), Direction::Left, g));
        assert!(!ws.move_pane(id(1), id(2), Direction::Right, g));
        assert!(!ws.swap_panes(id(1), id(2)));
        assert!(!ws.swap_panes(local, id(1)));
        assert!(!ws.move_pane_to_tab(local, 1, g));
        assert!(!ws.move_pane_to_tab(id(1), 2, g));
        assert!(!ws.move_pane_to_new_tab(id(1)));
        assert_eq!(ws.tabs(), before);
        assert_eq!(ws.active_index(), 1);
        for target in [
            DropTarget::Center { pane: id(2) },
            DropTarget::NewTab,
            DropTarget::Tab(2),
        ] {
            assert!(!ws.can_drop(id(1), target));
        }
        assert!(!ws.can_drop(local, DropTarget::Tab(1)));
        assert!(!ws.can_drop(local, DropTarget::Center { pane: id(1) }));
        assert!(ws.can_drop(local, DropTarget::Center { pane: CONTROL }));
    }

    #[test]
    fn a_pane_opened_beside_one_of_tmux_gets_its_own_tab() {
        let mut ws = workspace();
        insert(&mut ws, 1);
        let opened = ws
            .open_beside(id(1), geometry(), |_| Some("editor"))
            .unwrap();
        assert_eq!(ws.tabs().len(), 4);
        assert_eq!(ws.active_pane_id(), Some(opened));
        assert!(!ws.active_tab().unwrap().is_tmux());
    }

    #[test]
    fn the_client_size_keeps_a_line_for_the_bars() {
        assert_eq!(client_size(geometry()), Some((80, 24)));
        let area = |width, height| Geometry {
            area: rect(0.0, 0.0, width, height),
            ..geometry()
        };
        assert_eq!(client_size(area(9.0, 500.0)), None);
        assert_eq!(client_size(area(500.0, 39.0)), None);
        assert_eq!(client_size(area(10.0, 40.0)), Some((1, 1)));
    }
}
