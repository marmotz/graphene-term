//! Tabs and panes: how the window is divided between the shells it runs.
//!
//! The workspace is generic over the pane type so its bookkeeping (which tab holds
//! which pane, which is active, zoom) is tested without spawning shells.

pub mod drop;
pub mod tmux;
pub mod tree;

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use uuid::Uuid;

use crate::config::TabPosition;
use crate::i18n::Direction;
use crate::state::session::{NodeSnapshot, TabSnapshot};
use crate::terminal::PaneId;
use crate::terminal::layout::Rect;
use crate::terminal::progress::Progress;
use drop::DropTarget;
use tmux::TabOrigin;
use tree::{Axis, Branch, Geometry, Layout, Node};

/// Thickness of the divider between two panes, in physical pixels.
pub const DIVIDER_THICKNESS: f32 = 1.0;

/// Cells a pane grows by on each resize key press.
pub const RESIZE_STEP_CELLS: usize = 2;

/// Edge of the window the tab bar sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TabBarPosition {
    #[default]
    Top,
    Bottom,
    Left,
    Right,
}

impl From<TabPosition> for TabBarPosition {
    fn from(position: TabPosition) -> Self {
        match position {
            TabPosition::Top => Self::Top,
            TabPosition::Bottom => Self::Bottom,
            TabPosition::Left => Self::Left,
            TabPosition::Right => Self::Right,
        }
    }
}

impl TabBarPosition {
    /// Whether the bar runs along a side of the window, its tabs stacked.
    pub fn is_vertical(self) -> bool {
        matches!(self, TabBarPosition::Left | TabBarPosition::Right)
    }

    /// `window` without a tab bar `thickness` pixels thick on this edge.
    pub fn content_area(self, window: Rect, thickness: f32) -> Rect {
        let across = if self.is_vertical() {
            window.width
        } else {
            window.height
        };
        let thickness = thickness.clamp(0.0, across);
        match self {
            TabBarPosition::Top => Rect {
                y: window.y + thickness,
                height: window.height - thickness,
                ..window
            },
            TabBarPosition::Bottom => Rect {
                height: window.height - thickness,
                ..window
            },
            TabBarPosition::Left => Rect {
                x: window.x + thickness,
                width: window.width - thickness,
                ..window
            },
            TabBarPosition::Right => Rect {
                width: window.width - thickness,
                ..window
            },
        }
    }
}

/// A tab: its split tree, the pane with the keyboard focus, and whether that pane is
/// zoomed to the whole tab.
#[derive(Debug, Clone, PartialEq)]
pub struct Tab {
    /// The id shown to the user, kept as long as the tab lives and given back by its
    /// snapshot.
    pub id: Uuid,
    pub tree: Node,
    pub active: PaneId,
    pub zoomed: bool,
    /// Panes of this tab that typed input is sent to together; empty when broadcast
    /// is off. Only ever holds panes of this tab.
    pub broadcast: BTreeSet<PaneId>,
    /// Title given by the user, shown instead of the automatic one; `None` for the
    /// automatic title. For a tmux tab, the name of its window.
    pub custom_title: Option<String>,
    pub origin: TabOrigin,
}

impl Tab {
    fn new(pane: PaneId) -> Self {
        Self {
            id: Uuid::now_v7(),
            tree: Node::Leaf(pane),
            active: pane,
            zoomed: false,
            broadcast: BTreeSet::new(),
            custom_title: None,
            origin: TabOrigin::Local,
        }
    }

    /// Rectangles of the panes shown in `geometry.area`: only the active pane, over the
    /// whole area and without dividers, while zoomed. Those of a tmux tab are where tmux
    /// puts them.
    pub fn layout(&self, geometry: Geometry) -> Layout {
        if let Some(layout) = self.tmux_layout(geometry) {
            layout
        } else if self.zoomed {
            Layout {
                panes: vec![(self.active, geometry.area)],
                dividers: Vec::new(),
                divider: geometry.divider,
                title_bar: None,
            }
        } else {
            self.tree.layout(geometry)
        }
    }

    /// Whether the pane `id` is shown when this tab is the active one.
    pub fn shows(&self, id: PaneId) -> bool {
        if let Some(shown) = self.tmux_shows(id) {
            shown
        } else if self.zoomed {
            id == self.active
        } else {
            self.tree.contains(id)
        }
    }

    /// Whether the tab holds a single pane.
    pub fn is_single(&self) -> bool {
        matches!(self.tree, Node::Leaf(_))
    }
}

/// The last pane of the last tab was closed: the window has nothing left to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkspaceEmpty;

/// What a tab title falls back on, read from its active pane.
pub trait TitleSource {
    /// Last title set by the shell or a program (OSC 0/2).
    fn osc_title(&self) -> Option<&str>;
    /// Current directory of the shell.
    fn current_dir(&self) -> Option<PathBuf>;
    /// Name of the shell program.
    fn shell_name(&self) -> Option<String>;
    /// The title of the remote shell the pane is in (see [`remote_title`]).
    fn remote_title(&self) -> Option<String> {
        None
    }
}

/// The profile a pane was opened with, saved with it.
pub trait ProfileSource {
    fn profile(&self) -> Option<&str> {
        None
    }
}

/// A pane of a saved tree, to be created again.
#[derive(Debug, Clone, Default)]
pub struct SavedPane {
    pub cwd: Option<PathBuf>,
    pub font_offset: f32,
    pub profile: Option<String>,
}

/// What the session saves of a pane besides its directory.
pub trait FontOffsetSource {
    /// Points added by the user to the configured font size in the pane.
    fn font_offset(&self) -> f32;
}

/// What a progress indicator reads from a pane.
pub trait ProgressSource {
    /// The progress reported by the pane's programs, `None` without one.
    fn progress(&self) -> Option<Progress>;
}

/// The tabs of the window and the panes they hold.
pub struct Workspace<P> {
    tabs: Vec<Tab>,
    /// Index of the shown tab in `tabs`.
    active: usize,
    panes: HashMap<PaneId, P>,
    /// Revision of each pane changed at least once: see [`Workspace::revision`].
    revisions: HashMap<PaneId, u64>,
    /// Last revision handed out.
    last_revision: u64,
    /// Next pane id to hand out.
    next_id: u64,
    /// Whether the progress of the panes is shown (`window.progress`).
    progress_shown: bool,
}

impl<P> Default for Workspace<P> {
    fn default() -> Self {
        Self {
            tabs: Vec::new(),
            active: 0,
            panes: HashMap::new(),
            revisions: HashMap::new(),
            last_revision: 0,
            next_id: 0,
            progress_shown: true,
        }
    }
}

impl<P> Workspace<P> {
    /// A workspace without tabs; [`Workspace::new_tab`] opens the first one.
    pub fn new() -> Self {
        Self::default()
    }

    /// A pane id never handed out before, for a pane about to be created.
    pub fn allocate_id(&mut self) -> PaneId {
        let id = PaneId(self.next_id);
        self.next_id += 1;
        id
    }

    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    /// Index of the shown tab.
    pub fn active_index(&self) -> usize {
        self.active
    }

    /// The shown tab, `None` only before the first tab is opened.
    pub fn active_tab(&self) -> Option<&Tab> {
        self.tabs.get(self.active)
    }

    /// The pane with the keyboard focus in the shown tab.
    pub fn active_pane_id(&self) -> Option<PaneId> {
        self.active_tab().map(|tab| tab.active)
    }

    pub fn active_pane(&self) -> Option<&P> {
        self.pane(self.active_pane_id()?)
    }

    pub fn active_pane_mut(&mut self) -> Option<&mut P> {
        let id = self.active_pane_id()?;
        self.pane_mut(id)
    }

    pub fn pane(&self, id: PaneId) -> Option<&P> {
        self.panes.get(&id)
    }

    /// The pane `id`, to change it: its revision changes.
    pub fn pane_mut(&mut self, id: PaneId) -> Option<&mut P> {
        if self.panes.contains_key(&id) {
            self.touch(id);
        }
        self.panes.get_mut(&id)
    }

    /// Every pane, in no particular order.
    pub fn panes(&self) -> impl Iterator<Item = (PaneId, &P)> {
        self.panes.iter().map(|(id, pane)| (*id, pane))
    }

    /// Every pane, in no particular order, to change them: their revisions change.
    pub fn panes_mut(&mut self) -> impl Iterator<Item = (PaneId, &mut P)> {
        let ids: Vec<_> = self.panes.keys().copied().collect();
        for id in ids {
            self.touch(id);
        }
        self.panes.iter_mut().map(|(id, pane)| (*id, pane))
    }

    /// Changes the revision of the pane `id`: what it shows changed in a way the
    /// workspace cannot see (behind a lock or a cell).
    pub fn touch(&mut self, id: PaneId) {
        self.last_revision += 1;
        self.revisions.insert(id, self.last_revision);
    }

    /// Revision of the pane `id`: it changes whenever the pane may have changed, so a
    /// frame captured at a revision is still the pane's while the revision is the same.
    pub fn revision(&self, id: PaneId) -> u64 {
        self.revisions.get(&id).copied().unwrap_or(0)
    }

    /// Index of the tab holding the pane `id`.
    pub fn tab_of(&self, id: PaneId) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.tree.contains(id))
    }

    /// Shows or hides the progress of every pane (`window.progress`): hidden, every
    /// progress read returns `None`, while the panes keep following theirs.
    pub fn set_progress_shown(&mut self, shown: bool) {
        self.progress_shown = shown;
    }

    /// Whether a progress of the pane `id` is drawn: on the pane when it is on screen,
    /// on its tab, in the tab bar always shown, when the pane is the active one of its
    /// tab.
    pub fn progress_on_screen(&self, id: PaneId) -> bool {
        self.progress_shown && (self.is_visible(id) || self.tabs.iter().any(|tab| tab.active == id))
    }

    /// Whether the pane `id` is on screen: in the shown tab, and not hidden by a zoom.
    pub fn is_visible(&self, id: PaneId) -> bool {
        self.active_tab().is_some_and(|tab| tab.shows(id))
    }

    /// Rectangles of the panes of tab `index` shown in `geometry.area`.
    pub fn layout(&self, index: usize, geometry: Geometry) -> Layout {
        self.tabs
            .get(index)
            .map(|tab| tab.layout(geometry))
            .unwrap_or_default()
    }

    /// Rebuilds the saved `tabs`, showing the one of index `active_tab`: each split tree
    /// with its axes and ratios, the custom titles, the active panes and the zoom.
    /// `spawn` creates the pane of an id from what was saved of it; a
    /// pane it cannot create is left out (its sibling takes its place), and a tab left
    /// without any pane too. An active pane left out gives the focus to the first pane of its tab,
    /// without zoom. The workspace has no tab when no pane could be created.
    pub fn restore(
        tabs: &[TabSnapshot],
        active_tab: usize,
        spawn: impl FnMut(PaneId, SavedPane) -> Option<P>,
    ) -> Self {
        let mut workspace = Self::new();
        workspace.append(tabs, active_tab, spawn);
        workspace
    }

    /// Opens `tabs` after the last one, their panes created by `spawn` like those of
    /// [`Workspace::restore`], and shows the tab `active_tab` of them, else their first
    /// one. Returns `false`, nothing changed, when no pane could be created.
    pub fn append(
        &mut self,
        tabs: &[TabSnapshot],
        active_tab: usize,
        mut spawn: impl FnMut(PaneId, SavedPane) -> Option<P>,
    ) -> bool {
        let first = self.tabs.len();
        let mut shown = None;
        for (index, saved) in tabs.iter().enumerate() {
            // Ids of the panes created, by rank among the saved leaves.
            let mut ranks = Vec::new();
            let Some(tree) = self.restore_node(&saved.tree, &mut spawn, &mut ranks) else {
                continue;
            };
            let active = ranks.get(saved.active).copied().flatten();
            let (active, zoomed) = match active {
                Some(id) => (id, saved.zoomed),
                None => (tree.leaves()[0], false),
            };
            if index == active_tab {
                shown = Some(self.tabs.len());
            }
            self.tabs.push(Tab {
                id: saved.id,
                tree,
                active,
                zoomed,
                broadcast: BTreeSet::new(),
                custom_title: saved.title.clone(),
                origin: TabOrigin::Local,
            });
        }
        let opened = self.tabs.len() > first;
        if opened {
            self.active = shown.unwrap_or(first);
        }
        opened
    }

    /// The tree of `saved`, its panes created by `spawn`; `None` when none could be.
    /// Pushes to `ranks` the id of each saved leaf, in depth-first order, `None` for
    /// a pane not created.
    fn restore_node(
        &mut self,
        saved: &NodeSnapshot,
        spawn: &mut impl FnMut(PaneId, SavedPane) -> Option<P>,
        ranks: &mut Vec<Option<PaneId>>,
    ) -> Option<Node> {
        match saved {
            NodeSnapshot::Pane {
                cwd,
                font_offset,
                profile,
            } => {
                let id = self.allocate_id();
                let pane = spawn(
                    id,
                    SavedPane {
                        cwd: cwd.clone(),
                        font_offset: *font_offset,
                        profile: profile.clone(),
                    },
                );
                ranks.push(pane.is_some().then_some(id));
                self.panes.insert(id, pane?);
                Some(Node::Leaf(id))
            }
            NodeSnapshot::Split {
                axis,
                ratio,
                first,
                second,
            } => {
                let first = self.restore_node(first, spawn, ranks);
                let second = self.restore_node(second, spawn, ranks);
                match (first, second) {
                    (Some(first), Some(second)) => Some(Node::Split {
                        axis: *axis,
                        ratio: *ratio,
                        first: Box::new(first),
                        second: Box::new(second),
                    }),
                    (one, other) => one.or(other),
                }
            }
        }
    }

    /// Opens a tab holding the pane `pane`, with the id `id` from
    /// [`Workspace::allocate_id`], after the last one, and shows it.
    pub fn new_tab(&mut self, id: PaneId, pane: P) {
        self.panes.insert(id, pane);
        self.tabs.push(Tab::new(id));
        self.active = self.tabs.len() - 1;
    }

    /// Closes the pane `id`: its sibling takes its place in the tree and the focus
    /// moves to the previous pane when it had it. The last pane of a tab closes the
    /// tab; the last tab gives [`WorkspaceEmpty`]. Unknown ids are ignored.
    pub fn close_pane(&mut self, id: PaneId) -> Result<(), WorkspaceEmpty> {
        let Some(index) = self.tab_of(id) else {
            return Ok(());
        };
        self.panes.remove(&id);
        self.revisions.remove(&id);
        let tab = &mut self.tabs[index];
        tab.broadcast.remove(&id);
        if tab.is_single() {
            self.remove_tab(index);
            return if self.tabs.is_empty() {
                Err(WorkspaceEmpty)
            } else {
                Ok(())
            };
        }
        tab.zoomed = false;
        if tab.active == id
            && let Some(previous) = tab.tree.previous(id)
        {
            tab.active = previous;
        }
        tab.tree.remove(id);
        Ok(())
    }

    /// Closes every pane and tab, as the window would be left by closing them all.
    /// The ids already handed out are never handed out again: events of a closed pane
    /// still on their way cannot reach a new one.
    pub fn clear(&mut self) {
        self.tabs.clear();
        self.active = 0;
        self.panes.clear();
        self.revisions.clear();
    }

    /// Removes tab `index`; the shown tab stays shown, or the next one (the previous
    /// one for the last tab) replaces it.
    fn remove_tab(&mut self, index: usize) {
        self.tabs.remove(index);
        if index < self.active {
            self.active -= 1;
        }
        self.active = self.active.min(self.tabs.len().saturating_sub(1));
    }

    /// Shows tab `index`. `false` when there is no such tab.
    pub fn select(&mut self, index: usize) -> bool {
        if index >= self.tabs.len() {
            return false;
        }
        self.active = index;
        true
    }

    /// Shows the tab after the shown one, wrapping to the first.
    pub fn next(&mut self) {
        if !self.tabs.is_empty() {
            self.active = (self.active + 1) % self.tabs.len();
        }
    }

    /// Shows the tab before the shown one, wrapping to the last.
    pub fn previous(&mut self) {
        if !self.tabs.is_empty() {
            self.active = (self.active + self.tabs.len() - 1) % self.tabs.len();
        }
    }

    /// Gives tab `index` the title `title`, trimmed; an empty one goes back to the
    /// automatic title. `false` when the index is out of range.
    pub fn rename_tab(&mut self, index: usize, title: &str) -> bool {
        let Some(tab) = self.tabs.get_mut(index).filter(|tab| !tab.is_tmux()) else {
            return false;
        };
        let title = title.trim();
        tab.custom_title = (!title.is_empty()).then(|| title.to_owned());
        true
    }

    /// Moves tab `from` to index `to`; the shown tab stays shown. `false` when either
    /// index is out of range.
    pub fn move_tab(&mut self, from: usize, to: usize) -> bool {
        if from >= self.tabs.len() || to >= self.tabs.len() {
            return false;
        }
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        if self.active == from {
            self.active = to;
        } else if from < self.active && self.active <= to {
            self.active -= 1;
        } else if to <= self.active && self.active < from {
            self.active += 1;
        }
        true
    }

    /// Moves the active tab one place toward `step` (-1 left, 1 right). `false` at the
    /// edge, or without a tab.
    pub fn move_active_tab(&mut self, step: isize) -> bool {
        match self.active.checked_add_signed(step) {
            Some(to) => self.move_tab(self.active, to),
            None => false,
        }
    }

    /// Moves the pane `id` out of its tree into a new tab right after its tab, and
    /// shows it. `false` when it is the only pane of its tab, or unknown.
    pub fn detach(&mut self, id: PaneId) -> bool {
        let Some(index) = self.tab_of(id) else {
            return false;
        };
        if self.tabs[index].is_single() || self.tabs[index].is_tmux() {
            return false;
        }
        self.take_out(index, id);
        self.tabs.insert(index + 1, Tab::new(id));
        self.active = index + 1;
        true
    }

    /// Moves the pane `id` next to the pane `target`, on its `side` (see
    /// [`Node::insert`]). The moved pane becomes the active pane of the target tab,
    /// which is shown; both tabs are unzoomed, and a source tab left empty is closed.
    /// `false`, with nothing changed, when either pane is unknown, they are the same
    /// pane, or the target is too small to split.
    pub fn move_pane(
        &mut self,
        id: PaneId,
        target: PaneId,
        side: Direction,
        geometry: Geometry,
    ) -> bool {
        let Some((source, mut index, tree)) = self.moved_tree(id, target, side, geometry) else {
            return false;
        };
        let broadcast = std::mem::take(&mut self.tabs[index].broadcast);
        let custom_title = self.tabs[index].custom_title.take();
        self.tabs[index] = Tab {
            id: self.tabs[index].id,
            tree,
            active: id,
            zoomed: false,
            broadcast,
            custom_title,
            origin: TabOrigin::Local,
        };
        if source != index {
            if self.tabs[source].is_single() {
                self.remove_tab(source);
                if source < index {
                    index -= 1;
                }
            } else {
                self.take_out(source, id);
            }
        }
        self.active = index;
        true
    }

    /// Whether [`Self::move_pane`] would accept moving `id` next to `target` on `side`, or
    /// tmux for one of its panes, without changing anything.
    pub fn can_move_pane(
        &self,
        id: PaneId,
        target: PaneId,
        side: Direction,
        geometry: Geometry,
    ) -> bool {
        let edge = DropTarget::Edge { pane: target, side };
        match self.tmux_can_drop(id, edge) {
            Some(can) => can,
            None => self.moved_tree(id, target, side, geometry).is_some(),
        }
    }

    /// The tree of the tab of `target` once `id` is inserted next to it on `side` (and
    /// removed from it, when both share that tab), with the indices of the source and
    /// target tabs. `None` when the move is refused.
    fn moved_tree(
        &self,
        id: PaneId,
        target: PaneId,
        side: Direction,
        geometry: Geometry,
    ) -> Option<(usize, usize, Node)> {
        if id == target {
            return None;
        }
        let (source, index) = (self.tab_of(id)?, self.tab_of(target)?);
        if self.tabs[source].is_tmux() || self.tabs[index].is_tmux() {
            return None;
        }
        let mut tree = self.tabs[index].tree.clone();
        if source == index && !tree.remove(id) {
            return None;
        }
        tree.insert(target, side, id, geometry)
            .then_some((source, index, tree))
    }

    /// Whether the pane `id` can be dropped on `target`, on the edge of a pane only when
    /// it fits (see [`Self::can_move_pane`]): a pane of tmux stays in its session, and no
    /// other one gets there.
    pub fn can_drop(&self, id: PaneId, target: DropTarget) -> bool {
        if let Some(can) = self.tmux_can_drop(id, target) {
            return can;
        }
        match target {
            DropTarget::Edge { pane, .. } | DropTarget::Center { pane } => !self.is_tmux_pane(pane),
            DropTarget::Tab(index) => self.tabs.get(index).is_some_and(|tab| !tab.is_tmux()),
            DropTarget::NewTab => true,
        }
    }

    /// Exchanges the places of the panes `a` (the one moved) and `b`, in one tab or
    /// across two. `a` gets the focus in the tab of `b`, which is shown; in the tab of
    /// `a`, `b` stays active when `a` was. `false` when either pane is unknown or they
    /// are the same pane.
    pub fn swap_panes(&mut self, a: PaneId, b: PaneId) -> bool {
        if a == b || self.is_tmux_pane(a) || self.is_tmux_pane(b) {
            return false;
        }
        let (Some(source), Some(index)) = (self.tab_of(a), self.tab_of(b)) else {
            return false;
        };
        if source == index {
            let tab = &mut self.tabs[index];
            tab.tree.swap(a, b);
        } else {
            let tab = &mut self.tabs[source];
            tab.tree.replace(a, b);
            if tab.active == a {
                tab.active = b;
            }
            tab.broadcast.remove(&a);
            tab.broadcast.remove(&b);
            let target = &mut self.tabs[index];
            target.tree.replace(b, a);
            target.broadcast.remove(&a);
            target.broadcast.remove(&b);
        }
        self.tabs[index].active = a;
        self.active = index;
        true
    }

    /// Moves the pane `id` into tab `index`, next to its active pane on its longer
    /// side: `Right` when wider than tall, else `Down` (see [`Self::move_pane`]).
    /// `false`, with nothing changed, for the pane's own tab, an unknown pane or tab,
    /// or a refused move.
    pub fn move_pane_to_tab(&mut self, id: PaneId, index: usize, geometry: Geometry) -> bool {
        let Some(tab) = self.tabs.get(index) else {
            return false;
        };
        if self.tab_of(id).is_none_or(|source| source == index) {
            return false;
        }
        let target = tab.active;
        let Some(rect) = tab.tree.layout(geometry).rect_of(target) else {
            return false;
        };
        let side = if rect.width > rect.height {
            Direction::Right
        } else {
            Direction::Down
        };
        self.move_pane(id, target, side, geometry)
    }

    /// Moves the pane `id` into a new last tab, and shows it. For the only pane of its
    /// tab, the tab itself moves last. `false` when the pane is unknown, or for one of the
    /// panes of a tmux tab, which tmux moves.
    pub fn move_pane_to_new_tab(&mut self, id: PaneId) -> bool {
        let Some(source) = self
            .tab_of(id)
            .map(|index| (index, &self.tabs[index]))
            .filter(|(_, tab)| tab.is_single() || !tab.is_tmux())
            .map(|(index, _)| index)
        else {
            return false;
        };
        let last = self.tabs.len() - 1;
        if self.tabs[source].is_single() {
            self.tabs[source].broadcast.clear();
            self.move_tab(source, last);
            self.active = last;
            return true;
        }
        self.take_out(source, id);
        self.tabs.push(Tab::new(id));
        self.active = self.tabs.len() - 1;
        true
    }

    /// Removes the pane `id` from the tree of tab `index`, which holds other panes,
    /// and unzooms it; the focus moves to the previous pane when `id` had it.
    fn take_out(&mut self, index: usize, id: PaneId) {
        let tab = &mut self.tabs[index];
        tab.zoomed = false;
        tab.broadcast.remove(&id);
        if tab.active == id
            && let Some(previous) = tab.tree.previous(id)
        {
            tab.active = previous;
        }
        tab.tree.remove(id);
    }

    /// Adds the pane `id` to the broadcast set of its tab, or removes it. `false` for
    /// an unknown pane.
    pub fn toggle_broadcast(&mut self, id: PaneId) -> bool {
        let Some(index) = self.tab_of(id) else {
            return false;
        };
        let set = &mut self.tabs[index].broadcast;
        if !set.remove(&id) {
            set.insert(id);
        }
        true
    }

    /// Ctrl+click on the pane `id`: like [`Self::toggle_broadcast`], but a pane added to
    /// the set brings the active pane of its tab along, so that the first click starts a
    /// broadcast between two panes instead of selecting a lone one. `false` for an
    /// unknown pane.
    pub fn toggle_broadcast_click(&mut self, id: PaneId) -> bool {
        let Some(index) = self.tab_of(id) else {
            return false;
        };
        let tab = &mut self.tabs[index];
        if !tab.broadcast.contains(&id) && tab.active != id {
            tab.broadcast.insert(tab.active);
        }
        self.toggle_broadcast(id)
    }

    /// On the shown tab: an empty broadcast set becomes every pane, a non-empty one is
    /// emptied. `false` without a shown tab.
    pub fn toggle_broadcast_all(&mut self) -> bool {
        let Some(tab) = self.tabs.get_mut(self.active) else {
            return false;
        };
        if tab.broadcast.is_empty() {
            tab.broadcast = tab.tree.leaves().into_iter().collect();
        } else {
            tab.broadcast.clear();
        }
        true
    }

    /// Whether the pane `id` is in the broadcast set of its tab.
    pub fn is_broadcast(&self, id: PaneId) -> bool {
        self.tab_of(id)
            .is_some_and(|index| self.tabs[index].broadcast.contains(&id))
    }

    /// Number of panes in the broadcast set of tab `index`.
    pub fn broadcast_count(&self, index: usize) -> usize {
        self.tabs.get(index).map_or(0, |tab| tab.broadcast.len())
    }

    /// The panes typed input goes to: the active pane alone when it is not in the
    /// broadcast set of the shown tab, else the whole set with the active pane first.
    /// A zoom does not change it.
    pub fn input_targets(&self) -> Vec<PaneId> {
        let Some(tab) = self.active_tab() else {
            return Vec::new();
        };
        if !tab.broadcast.contains(&tab.active) {
            return vec![tab.active];
        }
        let mut targets = vec![tab.active];
        targets.extend(tab.broadcast.iter().copied().filter(|&id| id != tab.active));
        targets
    }

    /// Gives the keyboard focus to the pane `id`, showing its tab. A focus change
    /// inside a zoomed tab unzooms it first. `false` when the pane is unknown.
    pub fn focus(&mut self, id: PaneId) -> bool {
        let Some(index) = self.tab_of(id) else {
            return false;
        };
        self.active = index;
        let tab = &mut self.tabs[index];
        if tab.active != id {
            tab.zoomed = false;
            tab.active = id;
        }
        true
    }

    /// Splits the active pane of the shown tab along `axis` (see [`Node::split`]):
    /// the new pane, built by `spawn` from its id, comes second and takes the focus;
    /// the tab is unzoomed. `None`, with nothing changed, when the split is refused or
    /// `spawn` fails.
    pub fn split(
        &mut self,
        axis: Axis,
        geometry: Geometry,
        spawn: impl FnOnce(PaneId) -> Option<P>,
    ) -> Option<PaneId> {
        self.split_at(axis, 0.5, geometry, spawn)
    }

    /// [`Workspace::split`], the new pane taking the `share` of the active one, between
    /// 0 and 1.
    pub fn split_at(
        &mut self,
        axis: Axis,
        share: f32,
        geometry: Geometry,
        spawn: impl FnOnce(PaneId) -> Option<P>,
    ) -> Option<PaneId> {
        let target = self.active_pane_id()?;
        let id = self.allocate_id();
        let tab = self
            .tabs
            .get_mut(self.active)
            .filter(|tab| !tab.is_tmux())?;
        if !tab.tree.split_at(target, axis, id, share, geometry) {
            return None;
        }
        let Some(pane) = spawn(id) else {
            tab.tree.remove(id);
            return None;
        };
        tab.zoomed = false;
        tab.active = id;
        self.panes.insert(id, pane);
        Some(id)
    }

    /// Opens a pane built by `spawn` next to the pane `target`, showing its tab and
    /// focusing the new pane: to the right when `target` is wider than tall, else
    /// below. A split too small along that axis is tried along the other one, then the
    /// pane gets a new tab. `None` when `target` is unknown or `spawn` fails, which
    /// does not try another place.
    pub fn open_beside(
        &mut self,
        target: PaneId,
        geometry: Geometry,
        spawn: impl FnOnce(PaneId) -> Option<P>,
    ) -> Option<PaneId> {
        if !self.focus(target) {
            return None;
        }
        let layout = self.active_tab()?.tree.layout(geometry);
        let (_, rect) = layout.panes.iter().find(|(id, _)| *id == target)?;
        let axes = if rect.width > rect.height {
            [Axis::Horizontal, Axis::Vertical]
        } else {
            [Axis::Vertical, Axis::Horizontal]
        };
        // Only tmux opens panes in its tabs.
        if let Some(axis) = axes
            .into_iter()
            .find(|&axis| !self.is_tmux_pane(target) && self.can_split(axis, geometry))
        {
            return self.split(axis, geometry, spawn);
        }
        let id = self.allocate_id();
        let pane = spawn(id)?;
        self.new_tab(id, pane);
        Some(id)
    }

    /// The pane next to the active one of the shown tab in `direction`, as the panes
    /// are laid out without zoom.
    pub fn neighbour(&self, direction: Direction, geometry: Geometry) -> Option<PaneId> {
        let tab = self.active_tab()?;
        tree::neighbour(tab.active, direction, &tab.tree.layout(geometry))
    }

    /// The pane after the active one of the shown tab, wrapping; `None` with a single
    /// pane.
    pub fn next_pane(&self) -> Option<PaneId> {
        let tab = self.active_tab()?;
        tab.tree.next(tab.active).filter(|&id| id != tab.active)
    }

    /// The pane before the active one of the shown tab, wrapping; `None` with a single
    /// pane.
    pub fn previous_pane(&self) -> Option<PaneId> {
        let tab = self.active_tab()?;
        tab.tree.previous(tab.active).filter(|&id| id != tab.active)
    }

    /// Grows the active pane of the shown tab by `step` cells toward `direction` (see
    /// [`Node::resize`]). `false` when nothing moved, or while zoomed.
    pub fn resize_active(&mut self, direction: Direction, step: usize, geometry: Geometry) -> bool {
        match self.tabs.get_mut(self.active) {
            Some(tab) if !tab.zoomed && !tab.is_tmux() => {
                tab.tree.resize(tab.active, direction, step, geometry)
            }
            _ => false,
        }
    }

    /// Whether [`Self::split`] along `axis` would fit the active pane of the shown tab, or
    /// tmux could split it when it is one of its own.
    pub fn can_split(&self, axis: Axis, geometry: Geometry) -> bool {
        self.can_split_at(axis, 0.5, geometry)
    }

    /// Whether [`Self::split_at`] along `axis` would fit the active pane of the shown tab.
    pub fn can_split_at(&self, axis: Axis, share: f32, geometry: Geometry) -> bool {
        let Some(tab) = self.active_tab() else {
            return false;
        };
        if let Some(can) = tab.tmux_splits(tab.active, axis) {
            return can;
        }
        let mut tree = tab.tree.clone();
        let probe = PaneId(self.next_id);
        tree.split_at(tab.active, axis, probe, share, geometry)
    }

    /// Whether [`Self::resize_active`] toward `direction` would move a divider, or tmux one
    /// of its borders.
    pub fn can_resize_active(&self, direction: Direction, step: usize, geometry: Geometry) -> bool {
        match self.active_tab() {
            Some(tab) if tab.is_tmux() => self.tmux_resize(direction, step).is_some(),
            Some(tab) if !tab.zoomed => tab
                .tree
                .clone()
                .resize(tab.active, direction, step, geometry),
            _ => false,
        }
    }

    /// Moves the divider of the split at `node_path` in the shown tab to the pixel
    /// `position` along its axis (see [`Node::set_divider`]). `false` when nothing
    /// moved.
    pub fn set_divider(&mut self, node_path: &[Branch], position: f32, geometry: Geometry) -> bool {
        self.tabs.get_mut(self.active).is_some_and(|tab| {
            !tab.is_tmux() && tab.tree.set_divider(node_path, position, geometry)
        })
    }

    /// Gives the panes of the shown tab equal shares (see [`Node::equalise`]) and
    /// unzooms it. `false` with a single pane.
    pub fn equalise(&mut self) -> bool {
        match self.tabs.get_mut(self.active) {
            Some(tab) if !tab.is_single() && !tab.is_tmux() => {
                tab.tree.equalise();
                tab.zoomed = false;
                true
            }
            _ => false,
        }
    }

    /// Zooms the active pane of the shown tab to the whole tab, or back. `false` when
    /// the tab has a single pane, which has nothing to zoom over.
    pub fn toggle_zoom(&mut self) -> bool {
        match self.tabs.get_mut(self.active) {
            Some(tab) if !tab.is_single() && !tab.is_tmux() => {
                tab.zoomed = !tab.zoomed;
                true
            }
            _ => false,
        }
    }
}

impl<P: ProgressSource> Workspace<P> {
    /// Progress of the pane `id`, `None` without one or when progress is hidden.
    pub fn pane_progress(&self, id: PaneId) -> Option<Progress> {
        self.progress_shown
            .then(|| self.pane(id)?.progress())
            .flatten()
    }

    /// Progress shown on the tab `index`: the one of its active pane.
    pub fn tab_progress(&self, index: usize) -> Option<Progress> {
        self.pane_progress(self.tabs.get(index)?.active)
    }
}

impl<P: TitleSource> Workspace<P> {
    /// Title of tab `index`: the one given by the user, else the one of its active
    /// pane (see [`title_for`]).
    pub fn tab_title(&self, index: usize) -> Option<String> {
        let tab = self.tabs.get(index)?;
        match &tab.custom_title {
            Some(title) => Some(title.clone()),
            None => self.pane_title(tab.active),
        }
    }

    /// Title of the pane `id` (see [`title_for`]).
    pub fn pane_title(&self, id: PaneId) -> Option<String> {
        let pane = self.pane(id)?;
        // The directory and the shell of the pane are the local ones: in a remote shell,
        // only the title set by a program comes before the remote directory.
        if pane.osc_title().is_none_or(str::is_empty)
            && let Some(title) = pane.remote_title()
        {
            return Some(title);
        }
        let home = std::env::var_os("HOME").map(PathBuf::from);
        title_for(
            pane.osc_title(),
            pane.current_dir().as_deref(),
            home.as_deref(),
            pane.shell_name().as_deref(),
        )
    }
}

impl<P: TitleSource + FontOffsetSource + ProfileSource> Workspace<P> {
    /// What the session saves of the tabs: each split tree with its ratios and the
    /// current directory and font offset of each pane, the custom title, the active pane by its rank
    /// among the leaves, the zoom, the id; and the index of the shown tab. The tmux tabs
    /// are left out, that of their control pane standing for them.
    pub fn snapshot(&self) -> (Vec<TabSnapshot>, usize) {
        let shown = self
            .active_tab()
            .and_then(Tab::tmux_control)
            .and_then(|control| self.tab_of(control))
            .unwrap_or(self.active);
        let active = self
            .tabs
            .iter()
            .take(shown)
            .filter(|tab| !tab.is_tmux())
            .count();
        let tabs = self
            .tabs
            .iter()
            .filter(|tab| !tab.is_tmux())
            .map(|tab| TabSnapshot {
                id: tab.id,
                title: tab.custom_title.clone(),
                tree: self.node_snapshot(&tab.tree),
                active: tab
                    .tree
                    .leaves()
                    .iter()
                    .position(|&id| id == tab.active)
                    .unwrap_or(0),
                zoomed: tab.zoomed,
            })
            .collect();
        (tabs, active)
    }

    fn node_snapshot(&self, node: &Node) -> NodeSnapshot {
        match node {
            Node::Leaf(id) => NodeSnapshot::Pane {
                cwd: self.pane(*id).and_then(TitleSource::current_dir),
                font_offset: self.pane(*id).map_or(0.0, FontOffsetSource::font_offset),
                profile: self
                    .pane(*id)
                    .and_then(ProfileSource::profile)
                    .map(str::to_owned),
            },
            Node::Split {
                axis,
                ratio,
                first,
                second,
            } => NodeSnapshot::Split {
                axis: *axis,
                ratio: *ratio,
                first: Box::new(self.node_snapshot(first)),
                second: Box::new(self.node_snapshot(second)),
            },
        }
    }
}

/// Directory a new pane's shell starts in: the one of the active pane's shell, else
/// `home`.
pub fn start_dir(active: Option<PathBuf>, home: Option<PathBuf>) -> Option<PathBuf> {
    active.or(home)
}

/// The title of a pane in a remote shell: `user@host:<directory>`, the home directory
/// of the host shown as `~`, or `user@host` alone while the directory is not known.
pub fn remote_title(host: &str, cwd: &str, home: &str) -> String {
    if cwd.is_empty() {
        return host.to_owned();
    }
    let dir = display_dir(Path::new(cwd), Some(Path::new(home)));
    format!("{host}:{dir}")
}

/// A tab title: the title set by the shell or a program, else the current directory
/// with `home` shown as `~`, else the shell name.
pub fn title_for(
    osc: Option<&str>,
    cwd: Option<&Path>,
    home: Option<&Path>,
    shell: Option<&str>,
) -> Option<String> {
    if let Some(title) = osc.filter(|title| !title.is_empty()) {
        return Some(title.to_owned());
    }
    if let Some(cwd) = cwd {
        return Some(display_dir(cwd, home));
    }
    shell.filter(|name| !name.is_empty()).map(str::to_owned)
}

/// `dir` with the `home` prefix replaced by `~`.
fn display_dir(dir: &Path, home: Option<&Path>) -> String {
    let relative = home
        .filter(|home| !home.as_os_str().is_empty())
        .and_then(|home| dir.strip_prefix(home).ok());
    match relative {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => dir.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terminal::layout::CellSize;

    #[test]
    fn a_remote_title_names_the_host_and_its_directory() {
        let title = |cwd| remote_title("me@prod", cwd, "/home/me");
        assert_eq!(title("/home/me"), "me@prod:~");
        assert_eq!(title("/home/me/src"), "me@prod:~/src");
        assert_eq!(title("/etc"), "me@prod:/etc");
        assert_eq!(title(""), "me@prod");
    }

    /// Opens a pane beside the active one of a single pane workspace in an area of
    /// `width` by `height`, giving the workspace and the new pane.
    fn open_in(width: u32, height: u32) -> (Workspace<Fake>, PaneId) {
        let geometry = Geometry {
            area: Rect::from_size(width, height),
            ..geometry()
        };
        let mut ws = workspace(&[1]);
        let target = ws.active_pane_id().unwrap();
        let id = ws
            .open_beside(target, geometry, |_| Some(Fake::default()))
            .unwrap();
        (ws, id)
    }

    fn split_axis(ws: &Workspace<Fake>) -> Option<Axis> {
        match ws.tabs()[0].tree {
            Node::Split { axis, .. } => Some(axis),
            Node::Leaf(_) => None,
        }
    }

    #[test]
    fn a_pane_opens_on_the_longer_side_of_its_neighbour() {
        let (wide, id) = open_in(800, 600);
        assert_eq!(split_axis(&wide), Some(Axis::Horizontal));
        assert_eq!(wide.active_pane_id(), Some(id));
        let (tall, _) = open_in(600, 800);
        assert_eq!(split_axis(&tall), Some(Axis::Vertical));
    }

    #[test]
    fn a_refused_split_tries_the_other_axis_then_a_tab() {
        // Wider than tall, but too narrow for two columns of panes.
        let (stacked, _) = open_in(150, 140);
        assert_eq!(split_axis(&stacked), Some(Axis::Vertical));
        assert_eq!(stacked.tabs().len(), 1);
        // Taller than wide, but too low for two rows of panes.
        let (side, _) = open_in(300, 100);
        assert_eq!(split_axis(&side), Some(Axis::Horizontal));
        let (tabbed, id) = open_in(150, 70);
        assert_eq!(tabbed.tabs().len(), 2);
        assert_eq!(tabbed.active_pane_id(), Some(id));
    }

    #[test]
    fn a_failed_spawn_opens_nothing_anywhere_else() {
        let mut ws = workspace(&[1]);
        let target = ws.active_pane_id().unwrap();
        let mut calls = 0;
        let opened = ws.open_beside(target, geometry(), |_| {
            calls += 1;
            None
        });
        assert_eq!((opened, calls), (None, 1));
        assert_eq!(ws.tabs().len(), 1);
        assert_eq!(split_axis(&ws), None);
        assert_eq!(
            ws.open_beside(PaneId(99), geometry(), |_| Some(Fake::default())),
            None
        );
    }

    #[test]
    fn mutable_access_changes_the_pane_revision() {
        let mut workspace = Workspace::new();
        let first = workspace.allocate_id();
        workspace.new_tab(first, ());
        let second = workspace.allocate_id();
        workspace.new_tab(second, ());
        let (a, b) = (workspace.revision(first), workspace.revision(second));

        workspace.pane(first);
        workspace.panes().count();
        assert_eq!(
            (workspace.revision(first), workspace.revision(second)),
            (a, b)
        );

        workspace.pane_mut(first);
        let a2 = workspace.revision(first);
        assert_ne!(a2, a);
        assert_eq!(workspace.revision(second), b);

        workspace.touch(second);
        let b2 = workspace.revision(second);
        assert_ne!(b2, b);

        workspace.panes_mut().count();
        assert_ne!(workspace.revision(first), a2);
        assert_ne!(workspace.revision(second), b2);
        // Unknown panes are not given a revision.
        workspace.pane_mut(PaneId(99));
        assert_eq!(workspace.revision(PaneId(99)), 0);
    }

    #[derive(Debug, Default)]
    struct Fake {
        title: Option<String>,
        cwd: Option<PathBuf>,
        shell: Option<String>,
        progress: Option<Progress>,
        font_offset: f32,
    }

    impl ProgressSource for Fake {
        fn progress(&self) -> Option<Progress> {
            self.progress
        }
    }

    impl ProfileSource for Fake {}

    impl FontOffsetSource for Fake {
        fn font_offset(&self) -> f32 {
            self.font_offset
        }
    }

    impl TitleSource for Fake {
        fn osc_title(&self) -> Option<&str> {
            self.title.as_deref()
        }
        fn current_dir(&self) -> Option<PathBuf> {
            self.cwd.clone()
        }
        fn shell_name(&self) -> Option<String> {
            self.shell.clone()
        }
    }

    fn geometry() -> Geometry {
        Geometry {
            area: Rect::from_size(800, 600),
            cell: CellSize {
                width: 10.0,
                height: 20.0,
            },
            divider: DIVIDER_THICKNESS,
            title_bar: 0.0,
        }
    }

    /// A workspace with one tab per entry, each holding that many panes split side by
    /// side; the first tab is shown.
    fn workspace(panes_per_tab: &[usize]) -> Workspace<Fake> {
        let mut ws = Workspace::new();
        for &count in panes_per_tab {
            let id = ws.allocate_id();
            ws.new_tab(id, Fake::default());
            for _ in 1..count {
                ws.split(Axis::Horizontal, geometry(), |_| Some(Fake::default()))
                    .expect("split fits");
            }
        }
        ws.select(0);
        ws
    }

    #[test]
    fn a_snapshot_leaves_the_tmux_tabs_out() {
        use crate::terminal::tmux::layout::{Cell, Content};
        let mut ws = workspace(&[1, 2, 1]);
        let control = ws.tabs()[1].tree.leaves()[0];
        let cell = Cell {
            x: 0,
            y: 0,
            width: 80,
            height: 24,
            content: Content::Pane(1),
        };
        for window in 1..=2 {
            let id = ws.allocate_id();
            let layout = tmux::WindowLayout::new(&cell, &cell, &|_| Some(id)).unwrap();
            let panes = vec![(id, Fake::default())];
            assert!(ws.insert_tmux_tab((control, window), "w", layout, id, panes));
        }
        let ids = |ws: &Workspace<Fake>| ws.tabs().iter().map(|tab| tab.id).collect::<Vec<_>>();
        let all = ids(&ws);
        for (shown, saved) in [(0, 0), (1, 1), (2, 1), (3, 1), (4, 2)] {
            ws.select(shown);
            let (tabs, active) = ws.snapshot();
            let kept: Vec<_> = tabs.iter().map(|tab| tab.id).collect();
            assert_eq!(kept, [all[0], all[1], all[4]]);
            assert_eq!(active, saved, "tab {shown} shown");
        }
    }

    #[test]
    fn neighbour_follows_the_layout_of_the_shown_tab() {
        let ws = workspace(&[3]);
        let panes = ws.tabs()[0].tree.leaves();
        // The last pane split off is active, on the right.
        assert_eq!(ws.active_pane_id(), Some(panes[2]));
        assert_eq!(ws.neighbour(Direction::Left, geometry()), Some(panes[1]));
        assert_eq!(ws.neighbour(Direction::Right, geometry()), None);
        assert_eq!(ws.neighbour(Direction::Up, geometry()), None);
    }

    #[test]
    fn neighbour_ignores_the_zoom() {
        let mut ws = workspace(&[2]);
        let panes = ws.tabs()[0].tree.leaves();
        assert!(ws.toggle_zoom());
        assert_eq!(ws.neighbour(Direction::Left, geometry()), Some(panes[0]));
        // Focusing it unzooms the tab.
        assert!(ws.focus(panes[0]));
        assert!(!ws.tabs()[0].zoomed);
    }

    #[test]
    fn next_and_previous_pane_wrap_and_skip_a_single_pane() {
        let mut ws = workspace(&[3, 1]);
        let panes = ws.tabs()[0].tree.leaves();
        assert_eq!(ws.next_pane(), Some(panes[0]));
        assert_eq!(ws.previous_pane(), Some(panes[1]));
        ws.select(1);
        assert_eq!(ws.next_pane(), None);
        assert_eq!(ws.previous_pane(), None);
    }

    #[test]
    fn resize_active_moves_the_divider_but_not_while_zoomed() {
        let mut ws = workspace(&[2]);
        let before = ws.layout(0, geometry());
        assert!(ws.resize_active(Direction::Left, 2, geometry()));
        let after = ws.layout(0, geometry());
        let active = ws.active_pane_id().unwrap();
        let width = |layout: &Layout| layout.rect_of(active).unwrap().width;
        assert_eq!(width(&after), width(&before) + 20.0);
        // The right edge is outside the window, so the opposite divider moves right.
        assert!(ws.resize_active(Direction::Right, 2, geometry()));
        let after = ws.layout(0, geometry());
        assert_eq!(width(&after), width(&before));
        assert!(ws.toggle_zoom());
        assert!(!ws.resize_active(Direction::Left, 2, geometry()));
    }

    #[test]
    fn resize_active_moves_vertical_dividers_at_the_window_edges() {
        let mut ws = Workspace::<Fake>::new();
        let first = ws.allocate_id();
        ws.new_tab(first, Fake::default());
        let second = ws
            .split(Axis::Vertical, geometry(), |_| Some(Fake::default()))
            .expect("vertical split fits");
        let before = ws.layout(0, geometry());
        let height = |layout: &Layout, id| layout.rect_of(id).unwrap().height;

        // The active pane is at the bottom; its lower edge is the window edge.
        assert!(ws.resize_active(Direction::Down, 2, geometry()));
        let after_down = ws.layout(0, geometry());
        assert_eq!(height(&after_down, second), height(&before, second) - 40.0);

        // The top pane has no upper divider either, so the same divider moves up.
        assert!(ws.focus(first));
        assert!(ws.resize_active(Direction::Up, 2, geometry()));
        let after_up = ws.layout(0, geometry());
        assert_eq!(height(&after_up, first), height(&after_down, first) - 40.0);
    }

    #[test]
    fn can_resize_active_answers_like_resize_active_without_moving_anything() {
        let mut ws = workspace(&[2]);
        let before = ws.layout(0, geometry());
        assert!(ws.can_resize_active(Direction::Left, 2, geometry()));
        assert!(ws.can_resize_active(Direction::Right, 2, geometry()));
        assert!(!ws.can_resize_active(Direction::Up, 2, geometry()));
        assert_eq!(ws.layout(0, geometry()), before);
        assert!(ws.toggle_zoom());
        assert!(!ws.can_resize_active(Direction::Left, 2, geometry()));
    }

    #[test]
    fn can_split_is_refused_once_the_pane_is_too_small() {
        let mut ws = workspace(&[1]);
        let tiny = Geometry {
            area: Rect::from_size(40, 600),
            ..geometry()
        };
        assert!(!ws.can_split(Axis::Horizontal, tiny));
        assert!(ws.can_split(Axis::Vertical, tiny));
        assert!(ws.can_split(Axis::Horizontal, geometry()));
        // Probing allocates no id and leaves the tree alone.
        assert!(ws.tabs()[0].is_single());
        assert_eq!(ws.allocate_id(), PaneId(1));
        assert!(!Workspace::<Fake>::new().can_split(Axis::Horizontal, geometry()));
    }

    #[test]
    fn set_divider_moves_the_split_of_the_shown_tab() {
        let mut ws = workspace(&[2]);
        let path = ws.layout(0, geometry()).dividers[0].node_path.clone();
        assert!(ws.set_divider(&path, 200.0, geometry()));
        let first = ws.tabs()[0].tree.leaves()[0];
        assert_eq!(
            ws.layout(0, geometry()).rect_of(first).unwrap().width,
            200.0
        );
    }

    #[test]
    fn equalise_unzooms_and_refuses_a_single_pane() {
        let mut ws = workspace(&[2, 1]);
        let path = ws.layout(0, geometry()).dividers[0].node_path.clone();
        ws.set_divider(&path, 200.0, geometry());
        ws.toggle_zoom();
        assert!(ws.equalise());
        assert!(!ws.tabs()[0].zoomed);
        let layout = ws.layout(0, geometry());
        // Equal up to the rounding to whole cells.
        let (a, b) = (layout.panes[0].1.width, layout.panes[1].1.width);
        assert!((a - b).abs() < geometry().cell.width, "{a} vs {b}");
        ws.select(1);
        assert!(!ws.equalise());
    }

    #[test]
    fn start_dir_prefers_the_active_pane_then_home() {
        let cwd = PathBuf::from("/srv/project");
        let home = PathBuf::from("/home/user");
        assert_eq!(start_dir(Some(cwd.clone()), Some(home.clone())), Some(cwd));
        assert_eq!(start_dir(None, Some(home.clone())), Some(home));
        assert_eq!(start_dir(None, None), None);
    }

    #[test]
    fn allocated_ids_are_unique() {
        let mut ws = Workspace::<Fake>::new();
        let a = ws.allocate_id();
        let b = ws.allocate_id();
        assert_ne!(a, b);
    }

    #[test]
    fn clear_closes_everything_and_keeps_the_ids_unique() {
        let mut ws = workspace(&[2, 1]);
        let used: Vec<PaneId> = ws.panes().map(|(id, _)| id).collect();
        ws.clear();
        assert!(ws.tabs().is_empty());
        assert_eq!(ws.panes().count(), 0);
        assert_eq!(ws.active_pane_id(), None);
        let id = ws.allocate_id();
        assert!(!used.contains(&id));
        ws.new_tab(id, Fake::default());
        assert_eq!(ws.active_pane_id(), Some(id));
        assert_eq!(ws.tabs().len(), 1);
    }

    #[test]
    fn new_tab_goes_last_and_is_shown() {
        let mut ws = workspace(&[1, 1]);
        let id = ws.allocate_id();
        ws.new_tab(id, Fake::default());
        assert_eq!(ws.tabs().len(), 3);
        assert_eq!(ws.active_index(), 2);
        assert_eq!(ws.active_pane_id(), Some(id));
    }

    #[test]
    fn closing_a_pane_keeps_the_tab_and_moves_the_focus() {
        let mut ws = workspace(&[2]);
        let panes = ws.tabs()[0].tree.leaves();
        assert_eq!(ws.active_pane_id(), Some(panes[1]));
        assert_eq!(ws.close_pane(panes[1]), Ok(()));
        assert_eq!(ws.tabs().len(), 1);
        assert_eq!(ws.tabs()[0].tree, Node::Leaf(panes[0]));
        assert_eq!(ws.active_pane_id(), Some(panes[0]));
        assert!(ws.pane(panes[1]).is_none());
    }

    #[test]
    fn closing_the_last_pane_closes_the_tab() {
        let mut ws = workspace(&[1, 1, 1]);
        ws.select(1);
        let middle = ws.active_pane_id().unwrap();
        assert_eq!(ws.close_pane(middle), Ok(()));
        assert_eq!(ws.tabs().len(), 2);
        // The next tab takes the closed tab's place.
        assert_eq!(ws.active_index(), 1);
    }

    #[test]
    fn closing_the_last_tab_keeps_a_valid_active_index() {
        let mut ws = workspace(&[1, 1]);
        ws.select(1);
        let last = ws.active_pane_id().unwrap();
        assert_eq!(ws.close_pane(last), Ok(()));
        assert_eq!(ws.active_index(), 0);
    }

    #[test]
    fn closing_a_tab_before_the_shown_one_keeps_it_shown() {
        let mut ws = workspace(&[1, 1, 1]);
        ws.select(2);
        let shown = ws.active_pane_id();
        let first = ws.tabs()[0].active;
        assert_eq!(ws.close_pane(first), Ok(()));
        assert_eq!(ws.active_pane_id(), shown);
        assert_eq!(ws.active_index(), 1);
    }

    #[test]
    fn closing_the_last_pane_of_the_last_tab_empties_the_workspace() {
        let mut ws = workspace(&[1]);
        let only = ws.active_pane_id().unwrap();
        assert_eq!(ws.close_pane(only), Err(WorkspaceEmpty));
        assert!(ws.tabs().is_empty());
    }

    #[test]
    fn closing_an_unknown_pane_does_nothing() {
        let mut ws = workspace(&[1]);
        assert_eq!(ws.close_pane(PaneId(99)), Ok(()));
        assert_eq!(ws.tabs().len(), 1);
    }

    #[test]
    fn select_next_and_previous_wrap() {
        let mut ws = workspace(&[1, 1, 1]);
        assert!(!ws.select(3));
        ws.previous();
        assert_eq!(ws.active_index(), 2);
        ws.next();
        assert_eq!(ws.active_index(), 0);
        ws.next();
        assert_eq!(ws.active_index(), 1);
    }

    #[test]
    fn move_tab_keeps_the_active_tab_active() {
        let mut ws = workspace(&[1, 1, 1, 1]);
        ws.select(1);
        let shown = ws.active_pane_id();
        // The shown tab itself moves.
        assert!(ws.move_tab(1, 3));
        assert_eq!(ws.active_index(), 3);
        assert_eq!(ws.active_pane_id(), shown);
        // A tab moves from before to after the shown one.
        assert!(ws.move_tab(0, 3));
        assert_eq!(ws.active_pane_id(), shown);
        // A tab moves from after to before the shown one.
        assert!(ws.move_tab(3, 0));
        assert_eq!(ws.active_pane_id(), shown);
        assert!(!ws.move_tab(0, 4));
    }

    #[test]
    fn move_active_tab_stops_at_the_edges() {
        let mut ws = workspace(&[1, 1, 1]);
        ws.select(0);
        let shown = ws.active_pane_id();
        assert!(!ws.move_active_tab(-1));
        assert!(ws.move_active_tab(1));
        assert_eq!(ws.active_index(), 1);
        assert!(ws.move_active_tab(1));
        assert!(!ws.move_active_tab(1));
        assert_eq!(ws.active_index(), 2);
        assert!(ws.move_active_tab(-1));
        assert_eq!(ws.active_index(), 1);
        assert_eq!(ws.active_pane_id(), shown);
    }

    #[test]
    fn detach_of_the_only_pane_is_refused() {
        let mut ws = workspace(&[1]);
        let only = ws.active_pane_id().unwrap();
        assert!(!ws.detach(only));
        assert_eq!(ws.tabs().len(), 1);
    }

    #[test]
    fn detach_opens_a_tab_after_its_own() {
        let mut ws = workspace(&[2, 1]);
        let panes = ws.tabs()[0].tree.leaves();
        assert!(ws.detach(panes[1]));
        assert_eq!(ws.tabs().len(), 3);
        assert_eq!(ws.tabs()[0].tree, Node::Leaf(panes[0]));
        assert_eq!(ws.tabs()[0].active, panes[0]);
        assert_eq!(ws.tabs()[1].tree, Node::Leaf(panes[1]));
        assert_eq!(ws.active_index(), 1);
    }

    fn ids(tab: &Tab) -> Vec<u64> {
        tab.tree.leaves().into_iter().map(|id| id.0).collect()
    }

    fn snapshot(ws: &Workspace<Fake>) -> (Vec<Tab>, usize) {
        (ws.tabs().to_vec(), ws.active_index())
    }

    #[test]
    fn move_pane_within_a_tab_reorders_and_focuses_it() {
        let mut ws = workspace(&[3]);
        ws.toggle_zoom();
        assert!(ws.move_pane(PaneId(2), PaneId(0), Direction::Left, geometry()));
        let tab = &ws.tabs()[0];
        assert_eq!(ids(tab), vec![2, 0, 1]);
        assert_eq!(tab.active, PaneId(2));
        assert!(!tab.zoomed);
    }

    #[test]
    fn move_pane_across_tabs_shows_the_target_tab() {
        let mut ws = workspace(&[2, 2]);
        ws.select(1);
        ws.toggle_zoom();
        ws.select(0);
        ws.toggle_zoom();
        assert!(ws.move_pane(PaneId(1), PaneId(2), Direction::Down, geometry()));
        assert_eq!(ws.active_index(), 1);
        let (source, target) = (&ws.tabs()[0], &ws.tabs()[1]);
        assert_eq!(ids(source), vec![0]);
        assert_eq!(source.active, PaneId(0));
        assert!(!source.zoomed);
        assert_eq!(ids(target), vec![2, 1, 3]);
        assert_eq!(target.active, PaneId(1));
        assert!(!target.zoomed);
    }

    #[test]
    fn move_of_the_last_pane_of_a_tab_closes_it() {
        // Tabs: [0, 1], [2], [3]; the last tab is shown.
        let mut ws = workspace(&[2, 1, 1]);
        ws.select(2);
        assert!(ws.move_pane(PaneId(2), PaneId(3), Direction::Right, geometry()));
        assert_eq!(ws.tabs().len(), 2);
        assert_eq!(ws.active_index(), 1);
        assert_eq!(ids(&ws.tabs()[1]), vec![3, 2]);
        assert_eq!(ws.active_pane_id(), Some(PaneId(2)));
    }

    #[test]
    fn move_of_the_last_pane_to_an_earlier_tab_keeps_its_index() {
        let mut ws = workspace(&[1, 1, 1]);
        assert!(ws.move_pane(PaneId(2), PaneId(0), Direction::Up, geometry()));
        assert_eq!(ws.tabs().len(), 2);
        assert_eq!(ws.active_index(), 0);
        assert_eq!(ids(&ws.tabs()[0]), vec![2, 0]);
        assert_eq!(ids(&ws.tabs()[1]), vec![1]);
    }

    #[test]
    fn refused_moves_change_nothing() {
        let mut ws = workspace(&[2, 1]);
        let before = snapshot(&ws);
        let too_small = Geometry {
            area: Rect::from_size(150, 600),
            ..geometry()
        };
        assert!(!ws.move_pane(PaneId(1), PaneId(2), Direction::Left, too_small));
        assert!(!ws.move_pane(PaneId(0), PaneId(1), Direction::Left, too_small));
        assert!(!ws.move_pane(PaneId(1), PaneId(1), Direction::Left, geometry()));
        assert!(!ws.move_pane(PaneId(9), PaneId(1), Direction::Left, geometry()));
        assert!(!ws.move_pane(PaneId(1), PaneId(9), Direction::Left, geometry()));
        assert_eq!(snapshot(&ws), before);
    }

    #[test]
    fn can_move_pane_matches_move_pane_without_changing_anything() {
        let ws = workspace(&[2, 1]);
        let before = snapshot(&ws);
        let too_small = Geometry {
            area: Rect::from_size(150, 600),
            ..geometry()
        };
        assert!(ws.can_move_pane(PaneId(1), PaneId(0), Direction::Left, geometry()));
        assert!(ws.can_move_pane(PaneId(1), PaneId(2), Direction::Down, geometry()));
        assert!(!ws.can_move_pane(PaneId(1), PaneId(2), Direction::Left, too_small));
        assert!(!ws.can_move_pane(PaneId(1), PaneId(1), Direction::Left, geometry()));
        assert!(!ws.can_move_pane(PaneId(9), PaneId(1), Direction::Left, geometry()));
        assert_eq!(snapshot(&ws), before);
    }

    #[test]
    fn swap_within_a_tab_focuses_the_moved_pane() {
        let mut ws = workspace(&[3]);
        assert!(ws.swap_panes(PaneId(0), PaneId(2)));
        let tab = &ws.tabs()[0];
        assert_eq!(ids(tab), vec![2, 1, 0]);
        assert_eq!(tab.active, PaneId(0));
    }

    #[test]
    fn swap_across_tabs_fixes_both_active_panes() {
        // Tab 0 active pane is 1, tab 1 holds 2 and 3, 3 active.
        let mut ws = workspace(&[2, 2]);
        assert!(ws.swap_panes(PaneId(1), PaneId(2)));
        assert_eq!(ws.active_index(), 1);
        assert_eq!(ids(&ws.tabs()[0]), vec![0, 2]);
        assert_eq!(ws.tabs()[0].active, PaneId(2));
        assert_eq!(ids(&ws.tabs()[1]), vec![1, 3]);
        assert_eq!(ws.tabs()[1].active, PaneId(1));
    }

    #[test]
    fn swap_keeps_the_source_focus_on_another_pane() {
        let mut ws = workspace(&[2, 1]);
        assert!(ws.swap_panes(PaneId(0), PaneId(2)));
        assert_eq!(ids(&ws.tabs()[0]), vec![2, 1]);
        assert_eq!(ws.tabs()[0].active, PaneId(1));
        assert_eq!(ws.tabs()[1].active, PaneId(0));
    }

    #[test]
    fn refused_swaps_change_nothing() {
        let mut ws = workspace(&[2, 1]);
        let before = snapshot(&ws);
        assert!(!ws.swap_panes(PaneId(1), PaneId(1)));
        assert!(!ws.swap_panes(PaneId(1), PaneId(9)));
        assert!(!ws.swap_panes(PaneId(9), PaneId(1)));
        assert_eq!(snapshot(&ws), before);
    }

    #[test]
    fn move_to_tab_splits_its_active_pane_on_the_longer_side() {
        // 800x600: a single pane is wider than tall.
        let mut ws = workspace(&[2, 1]);
        assert!(ws.move_pane_to_tab(PaneId(0), 1, geometry()));
        let tab = &ws.tabs()[1];
        assert!(matches!(
            tab.tree,
            Node::Split {
                axis: Axis::Horizontal,
                ..
            }
        ));
        assert_eq!(ids(tab), vec![2, 0]);
        assert_eq!(ws.active_index(), 1);

        // The target tab now has two 400-wide panes, taller than wide.
        assert!(ws.move_pane_to_tab(PaneId(1), 1, geometry()));
        assert_eq!(ws.tabs().len(), 1);
        let tab = &ws.tabs()[0];
        assert_eq!(ids(tab), vec![2, 0, 1]);
        match &tab.tree {
            Node::Split { second, .. } => assert!(matches!(
                **second,
                Node::Split {
                    axis: Axis::Vertical,
                    ..
                }
            )),
            Node::Leaf(_) => panic!("split expected"),
        }
    }

    #[test]
    fn move_to_its_own_or_a_missing_tab_is_refused() {
        let mut ws = workspace(&[2, 1]);
        let before = snapshot(&ws);
        assert!(!ws.move_pane_to_tab(PaneId(0), 0, geometry()));
        assert!(!ws.move_pane_to_tab(PaneId(0), 5, geometry()));
        assert!(!ws.move_pane_to_tab(PaneId(9), 1, geometry()));
        assert_eq!(snapshot(&ws), before);
    }

    #[test]
    fn move_to_new_tab_opens_a_last_tab() {
        let mut ws = workspace(&[2, 1, 1]);
        ws.toggle_zoom();
        assert!(ws.move_pane_to_new_tab(PaneId(1)));
        assert_eq!(ws.tabs().len(), 4);
        assert_eq!(ws.active_index(), 3);
        assert_eq!(ids(&ws.tabs()[3]), vec![1]);
        assert_eq!(ids(&ws.tabs()[0]), vec![0]);
        assert_eq!(ws.tabs()[0].active, PaneId(0));
        assert!(!ws.tabs()[0].zoomed);
    }

    #[test]
    fn move_of_a_single_pane_to_new_tab_moves_its_tab_last() {
        let mut ws = workspace(&[1, 1, 1]);
        assert!(ws.move_pane_to_new_tab(PaneId(0)));
        assert_eq!(ws.tabs().len(), 3);
        assert_eq!(ws.active_index(), 2);
        let order: Vec<_> = ws.tabs().iter().map(ids).collect();
        assert_eq!(order, vec![vec![1], vec![2], vec![0]]);
        assert!(!ws.move_pane_to_new_tab(PaneId(9)));
    }

    #[test]
    fn zoom_needs_several_panes() {
        let mut ws = workspace(&[1]);
        assert!(!ws.toggle_zoom());
        assert!(!ws.active_tab().unwrap().zoomed);
    }

    #[test]
    fn zoomed_layout_shows_only_the_active_pane() {
        let mut ws = workspace(&[2]);
        let active = ws.active_pane_id().unwrap();
        let other = ws.tabs()[0].tree.leaves()[0];
        assert!(ws.toggle_zoom());
        let layout = ws.layout(0, geometry());
        assert_eq!(layout.panes, vec![(active, geometry().area)]);
        assert!(layout.dividers.is_empty());
        assert!(ws.is_visible(active));
        assert!(!ws.is_visible(other));
    }

    #[test]
    fn focus_change_clears_the_zoom() {
        let mut ws = workspace(&[2]);
        let panes = ws.tabs()[0].tree.leaves();
        assert!(ws.toggle_zoom());
        // Focusing the zoomed pane again keeps the zoom.
        assert!(ws.focus(panes[1]));
        assert!(ws.active_tab().unwrap().zoomed);
        assert!(ws.focus(panes[0]));
        assert!(!ws.active_tab().unwrap().zoomed);
        assert_eq!(ws.active_pane_id(), Some(panes[0]));
    }

    #[test]
    fn focus_shows_the_tab_of_the_pane() {
        let mut ws = workspace(&[1, 2]);
        let target = ws.tabs()[1].tree.leaves()[0];
        assert!(ws.focus(target));
        assert_eq!(ws.active_index(), 1);
        assert_eq!(ws.active_pane_id(), Some(target));
        assert!(!ws.focus(PaneId(99)));
    }

    #[test]
    fn split_clears_the_zoom_and_focuses_the_new_pane() {
        let mut ws = workspace(&[2]);
        assert!(ws.toggle_zoom());
        let new = ws
            .split(Axis::Vertical, geometry(), |_| Some(Fake::default()))
            .unwrap();
        let tab = ws.active_tab().unwrap();
        assert!(!tab.zoomed);
        assert_eq!(tab.active, new);
        assert!(ws.pane(new).is_some());
    }

    #[test]
    fn failed_spawn_leaves_the_tree_unchanged() {
        let mut ws = workspace(&[1]);
        let before = ws.active_tab().unwrap().clone();
        assert_eq!(ws.split(Axis::Horizontal, geometry(), |_| None), None);
        assert_eq!(ws.active_tab().unwrap(), &before);
    }

    #[test]
    fn refused_split_does_not_spawn() {
        let mut ws = workspace(&[1]);
        let small = Geometry {
            area: Rect::from_size(150, 600),
            ..geometry()
        };
        let mut spawned = false;
        let result = ws.split(Axis::Horizontal, small, |_| {
            spawned = true;
            Some(Fake::default())
        });
        assert_eq!(result, None);
        assert!(!spawned);
    }

    #[test]
    fn closing_a_pane_clears_the_zoom() {
        let mut ws = workspace(&[3]);
        assert!(ws.toggle_zoom());
        let first = ws.tabs()[0].tree.leaves()[0];
        assert_eq!(ws.close_pane(first), Ok(()));
        assert!(!ws.active_tab().unwrap().zoomed);
    }

    #[test]
    fn title_prefers_the_osc_title() {
        let home = Path::new("/home/me");
        let title = title_for(
            Some("vim"),
            Some(Path::new("/home/me/dev")),
            Some(home),
            Some("zsh"),
        );
        assert_eq!(title.as_deref(), Some("vim"));
    }

    #[test]
    fn title_falls_back_on_the_directory_with_home_as_tilde() {
        let home = Some(Path::new("/home/me"));
        let at = |dir: &str| title_for(None, Some(Path::new(dir)), home, Some("zsh"));
        assert_eq!(at("/home/me/dev/x").as_deref(), Some("~/dev/x"));
        assert_eq!(at("/home/me").as_deref(), Some("~"));
        assert_eq!(at("/home/meow").as_deref(), Some("/home/meow"));
        assert_eq!(at("/tmp").as_deref(), Some("/tmp"));
        // An empty OSC title counts as none.
        let title = title_for(Some(""), Some(Path::new("/tmp")), home, None);
        assert_eq!(title.as_deref(), Some("/tmp"));
    }

    #[test]
    fn title_falls_back_on_the_shell_name_last() {
        assert_eq!(
            title_for(None, None, None, Some("fish")).as_deref(),
            Some("fish")
        );
        assert_eq!(title_for(None, None, None, None), None);
    }

    #[test]
    fn tab_title_reads_the_active_pane() {
        let mut ws = workspace(&[2]);
        let active = ws.active_pane_id().unwrap();
        ws.pane_mut(active).unwrap().title = Some("htop".to_owned());
        assert_eq!(ws.tab_title(0).as_deref(), Some("htop"));
        assert_eq!(ws.tab_title(5), None);
    }

    #[test]
    fn snapshot_keeps_trees_titles_focus_and_directories() {
        let mut ws = workspace(&[3, 1]);
        let first = ws.tabs()[0].tree.leaves();
        for (index, id) in first.iter().enumerate() {
            ws.pane_mut(*id).unwrap().cwd = Some(PathBuf::from(format!("/p{index}")));
        }
        assert!(ws.focus(first[1]));
        assert!(ws.toggle_zoom());
        assert!(ws.rename_tab(0, "build"));
        ws.select(1);

        let (tabs, active_tab) = ws.snapshot();
        assert_eq!(active_tab, 1);
        assert_eq!(tabs.len(), 2);
        assert_eq!(tabs[0].title.as_deref(), Some("build"));
        assert_eq!((tabs[0].active, tabs[0].zoomed), (1, true));
        let pane = |dir: &str| NodeSnapshot::Pane {
            cwd: Some(PathBuf::from(dir)),
            font_offset: 0.0,
            profile: None,
        };
        let Node::Split {
            ratio: outer,
            second: inner,
            ..
        } = &ws.tabs()[0].tree
        else {
            panic!("split tab");
        };
        let Node::Split { ratio: inner, .. } = **inner else {
            panic!("nested split");
        };
        assert_eq!(
            tabs[0].tree,
            NodeSnapshot::Split {
                axis: Axis::Horizontal,
                ratio: *outer,
                first: Box::new(pane("/p0")),
                second: Box::new(NodeSnapshot::Split {
                    axis: Axis::Horizontal,
                    ratio: inner,
                    first: Box::new(pane("/p1")),
                    second: Box::new(pane("/p2")),
                }),
            }
        );
        assert_eq!(
            tabs[1],
            TabSnapshot {
                id: ws.tabs()[1].id,
                title: None,
                tree: NodeSnapshot::Pane {
                    cwd: None,
                    font_offset: 0.0,
                    profile: None,
                },
                active: 0,
                zoomed: false,
            }
        );
    }

    /// A workspace restored from `tabs`, its fake panes starting in the saved directory,
    /// except the ones of the leaves of rank (in creation order) listed in `failing`.
    fn restore_fakes(
        tabs: &[TabSnapshot],
        active_tab: usize,
        failing: &[usize],
    ) -> Workspace<Fake> {
        let mut rank = 0;
        Workspace::restore(tabs, active_tab, |_, saved| {
            rank += 1;
            (!failing.contains(&(rank - 1))).then(|| Fake {
                cwd: saved.cwd,
                font_offset: saved.font_offset,
                ..Fake::default()
            })
        })
    }

    #[test]
    fn tabs_keep_their_id_and_a_pane_moved_to_a_new_tab_gets_another() {
        let mut ws = workspace(&[3, 1]);
        let (first, second) = (ws.tabs()[0].id, ws.tabs()[1].id);
        assert_ne!(first, second);
        assert_eq!(first.get_version_num(), 7);
        assert!(ws.move_tab(0, 1));
        assert_eq!([ws.tabs()[0].id, ws.tabs()[1].id], [second, first]);

        let leaves = ws.tabs()[1].tree.leaves();
        assert!(ws.detach(leaves[0]));
        assert!(ws.move_pane_to_new_tab(leaves[1]));
        let ids: BTreeSet<_> = ws.tabs().iter().map(|tab| tab.id).collect();
        assert_eq!(ids.len(), 4);
        assert!(ids.contains(&first) && ids.contains(&second));

        // The tab a pane is moved into stays the same tab.
        let target = ws.tabs()[0].tree.leaves()[0];
        assert!(ws.move_pane(leaves[0], target, Direction::Right, geometry()));
        assert_eq!(ws.active_tab().map(|tab| tab.id), Some(second));
    }

    #[test]
    fn restore_rebuilds_what_snapshot_saved() {
        let mut ws = workspace(&[3, 2, 1]);
        for (index, (_, pane)) in ws.panes_mut().enumerate() {
            pane.cwd = Some(PathBuf::from(format!("/p{index}")));
        }
        let leaves = ws.tabs()[0].tree.leaves();
        ws.pane_mut(leaves[1]).unwrap().font_offset = 4.0;
        assert!(ws.focus(leaves[2]));
        assert!(ws.toggle_zoom());
        assert!(ws.rename_tab(0, "build"));
        assert!(ws.set_divider(&[], 500.0, geometry()));
        ws.select(1);
        let (tabs, active_tab) = ws.snapshot();

        let restored = restore_fakes(&tabs, active_tab, &[]);
        assert_eq!(restored.snapshot(), (tabs, 1));
        assert_eq!(restored.tabs().len(), 3);
        let tab = &restored.tabs()[0];
        assert_eq!(tab.custom_title.as_deref(), Some("build"));
        assert!(tab.zoomed);
        assert_eq!(tab.active, tab.tree.leaves()[2]);
        assert_eq!(restored.panes().count(), 6);
        let offsets: Vec<f32> = tab
            .tree
            .leaves()
            .iter()
            .map(|&id| restored.pane(id).unwrap().font_offset)
            .collect();
        assert_eq!(offsets, [0.0, 4.0, 0.0]);
    }

    #[test]
    fn snapshot_saves_the_font_offset_of_each_pane() {
        let mut ws = workspace(&[1]);
        let id = ws.tabs()[0].active;
        ws.pane_mut(id).unwrap().font_offset = -3.0;
        let (tabs, _) = ws.snapshot();
        assert_eq!(
            tabs[0].tree,
            NodeSnapshot::Pane {
                cwd: None,
                font_offset: -3.0,
                profile: None,
            }
        );
    }

    #[test]
    fn a_pane_that_fails_to_start_leaves_its_place_to_its_sibling() {
        let mut ws = workspace(&[3]);
        let leaves = ws.tabs()[0].tree.leaves();
        assert!(ws.focus(leaves[2]));
        assert!(ws.toggle_zoom());
        let (tabs, _) = ws.snapshot();

        let restored = restore_fakes(&tabs, 0, &[1]);
        let tab = &restored.tabs()[0];
        assert_eq!(tab.tree.leaves().len(), 2);
        assert_eq!(tab.active, tab.tree.leaves()[1]);
        assert!(tab.zoomed);

        // The active pane fails: the focus goes to the first pane, without zoom.
        let restored = restore_fakes(&tabs, 0, &[2]);
        let tab = &restored.tabs()[0];
        assert_eq!(tab.active, tab.tree.leaves()[0]);
        assert!(!tab.zoomed);
    }

    #[test]
    fn append_adds_the_tabs_after_the_open_ones() {
        let (tabs, _) = workspace(&[2, 1]).snapshot();
        let mut ws = workspace(&[1, 1]);
        let before = ws.tabs()[..]
            .iter()
            .map(|tab| tab.active)
            .collect::<Vec<_>>();
        assert!(ws.append(&tabs, 1, |_, _| Some(Fake::default())));
        assert_eq!(ws.tabs().len(), 4);
        assert_eq!(ws.active_index(), 3);
        assert_eq!(ws.panes().count(), 5);
        assert_eq!([ws.tabs()[0].active, ws.tabs()[1].active], before[..]);

        // The asked tab cannot open: the first appended one is shown.
        let mut rank = 0;
        ws.select(0);
        assert!(ws.append(&tabs, 1, |_, _| {
            rank += 1;
            (rank < 3).then(Fake::default)
        }));
        assert_eq!((ws.tabs().len(), ws.active_index()), (5, 4));

        // Nothing opens: nothing changes.
        ws.select(1);
        assert!(!ws.append(&tabs, 0, |_, _| None));
        assert_eq!((ws.tabs().len(), ws.active_index()), (5, 1));
    }

    #[test]
    fn a_tab_without_any_pane_is_left_out() {
        let ws = workspace(&[1, 2, 1]);
        let (tabs, _) = ws.snapshot();

        // The shown tab is left out: the first one is shown.
        let restored = restore_fakes(&tabs, 1, &[1, 2]);
        assert_eq!(restored.tabs().len(), 2);
        assert_eq!(restored.active_index(), 0);

        // Its index moves when a tab before it is left out.
        let restored = restore_fakes(&tabs, 2, &[0]);
        assert_eq!(restored.tabs().len(), 2);
        assert_eq!(restored.active_index(), 1);

        let restored = restore_fakes(&tabs, 0, &[0, 1, 2, 3]);
        assert!(restored.tabs().is_empty());
        assert_eq!(restored.panes().count(), 0);
        // A rank out of bounds is the first tab.
        assert_eq!(restore_fakes(&tabs, 9, &[]).active_index(), 0);
    }

    #[test]
    fn snapshot_of_an_empty_workspace_has_no_tab() {
        let ws: Workspace<Fake> = Workspace::new();
        assert_eq!(ws.snapshot(), (Vec::new(), 0));
    }

    #[test]
    fn a_custom_title_wins_over_the_pane_title() {
        let mut ws = workspace(&[2]);
        let active = ws.active_pane_id().unwrap();
        ws.pane_mut(active).unwrap().title = Some("htop".to_owned());
        assert!(ws.rename_tab(0, "  build  "));
        assert_eq!(ws.tabs()[0].custom_title.as_deref(), Some("build"));
        assert_eq!(ws.tab_title(0).as_deref(), Some("build"));
        // The pane keeps its own title.
        assert_eq!(ws.pane_title(active).as_deref(), Some("htop"));
        assert!(!ws.rename_tab(3, "x"));
    }

    #[test]
    fn an_empty_title_goes_back_to_the_automatic_one() {
        let mut ws = workspace(&[1]);
        let active = ws.active_pane_id().unwrap();
        ws.pane_mut(active).unwrap().title = Some("htop".to_owned());
        ws.rename_tab(0, "build");
        assert!(ws.rename_tab(0, "   "));
        assert_eq!(ws.tabs()[0].custom_title, None);
        assert_eq!(ws.tab_title(0).as_deref(), Some("htop"));
    }

    #[test]
    fn a_custom_title_follows_its_tab() {
        let mut ws = workspace(&[2, 1, 1]);
        ws.rename_tab(0, "build");
        assert!(ws.move_tab(0, 2));
        assert_eq!(ws.tabs()[2].custom_title.as_deref(), Some("build"));
        assert_eq!(ws.tabs()[0].custom_title, None);
        // A pane detached from it opens a tab with the automatic title.
        let panes = ws.tabs()[2].tree.leaves();
        assert!(ws.detach(panes[1]));
        assert_eq!(ws.tabs()[2].custom_title.as_deref(), Some("build"));
        assert_eq!(ws.tabs()[3].custom_title, None);
        // A pane moved into it keeps the target tab's title.
        let moved = ws.tabs()[0].tree.leaves()[0];
        assert!(ws.move_pane(moved, panes[0], Direction::Right, geometry()));
        assert!(
            ws.tabs()
                .iter()
                .any(|tab| tab.custom_title.as_deref() == Some("build") && tab.tree.contains(moved))
        );
    }

    fn progress(value: u8) -> Progress {
        Progress {
            state: crate::terminal::progress::ProgressState::Normal,
            value,
            updated: std::time::Instant::now(),
        }
    }

    #[test]
    fn tab_progress_follows_the_active_pane() {
        let mut ws = workspace(&[2, 1]);
        let panes = ws.tabs()[0].tree.leaves();
        let reported = progress(10);
        ws.pane_mut(panes[0]).unwrap().progress = Some(reported);
        // The active pane, the last one split off, has none.
        assert_eq!(ws.tab_progress(0), None);
        assert_eq!(ws.pane_progress(panes[0]), Some(reported));
        assert!(ws.focus(panes[0]));
        assert_eq!(ws.tab_progress(0), Some(reported));
        assert_eq!(ws.tab_progress(1), None);
        assert_eq!(ws.tab_progress(5), None);
    }

    #[test]
    fn hidden_progress_reads_none() {
        let mut ws = workspace(&[1]);
        let id = ws.active_pane_id().unwrap();
        ws.pane_mut(id).unwrap().progress = Some(progress(30));
        ws.set_progress_shown(false);
        assert_eq!(ws.tab_progress(0), None);
        assert_eq!(ws.pane_progress(id), None);
        assert!(!ws.progress_on_screen(id));
        // Shown again, the pane's current progress is back.
        ws.set_progress_shown(true);
        assert_eq!(ws.tab_progress(0).map(|p| p.value), Some(30));
    }

    #[test]
    fn progress_is_on_screen_on_the_pane_or_its_tab() {
        let mut ws = workspace(&[2, 2]);
        let first = ws.tabs()[0].tree.leaves();
        let second = ws.tabs()[1].tree.leaves();
        // Both panes of the shown tab are on screen.
        assert!(ws.progress_on_screen(first[0]));
        assert!(ws.progress_on_screen(first[1]));
        // In a hidden tab, only the active pane shows, on its tab.
        assert!(ws.progress_on_screen(second[1]));
        assert!(!ws.progress_on_screen(second[0]));
        // A pane hidden by a zoom still shows on its tab when active.
        assert!(ws.focus(first[0]));
        assert!(ws.toggle_zoom());
        assert!(!ws.progress_on_screen(first[1]));
    }

    #[test]
    fn tab_bar_area_is_taken_from_its_edge() {
        let window = Rect::from_size(800, 600);
        let area = |position: TabBarPosition| position.content_area(window, 30.0);
        let rect = |x, y, width, height| Rect {
            x,
            y,
            width,
            height,
        };
        assert_eq!(area(TabBarPosition::Top), rect(0.0, 30.0, 800.0, 570.0));
        assert_eq!(area(TabBarPosition::Bottom), rect(0.0, 0.0, 800.0, 570.0));
        assert_eq!(area(TabBarPosition::Left), rect(30.0, 0.0, 770.0, 600.0));
        assert_eq!(area(TabBarPosition::Right), rect(0.0, 0.0, 770.0, 600.0));
        for position in [
            TabBarPosition::Top,
            TabBarPosition::Bottom,
            TabBarPosition::Left,
            TabBarPosition::Right,
        ] {
            assert_eq!(position.content_area(window, 0.0), window);
        }
        // A bar thicker than the window leaves an empty area, never a negative one.
        let narrow = Rect::from_size(20, 600);
        assert_eq!(TabBarPosition::Left.content_area(narrow, 30.0).width, 0.0);
    }

    #[test]
    fn tab_bar_area_keeps_a_window_below_the_banner() {
        // The window below a 40 px banner strip.
        let window = Rect {
            x: 0.0,
            y: 40.0,
            width: 800.0,
            height: 560.0,
        };
        let area = |position: TabBarPosition| position.content_area(window, 30.0);
        let rect = |x, y, width, height| Rect {
            x,
            y,
            width,
            height,
        };
        assert_eq!(area(TabBarPosition::Top), rect(0.0, 70.0, 800.0, 530.0));
        assert_eq!(area(TabBarPosition::Bottom), rect(0.0, 40.0, 800.0, 530.0));
        assert_eq!(area(TabBarPosition::Left), rect(30.0, 40.0, 770.0, 560.0));
        assert_eq!(area(TabBarPosition::Right), rect(0.0, 40.0, 770.0, 560.0));
    }

    #[test]
    fn configured_position_maps_to_the_bar_edge() {
        assert_eq!(TabBarPosition::from(TabPosition::Top), TabBarPosition::Top);
        assert_eq!(
            TabBarPosition::from(TabPosition::Bottom),
            TabBarPosition::Bottom
        );
        assert_eq!(
            TabBarPosition::from(TabPosition::Left),
            TabBarPosition::Left
        );
        assert_eq!(
            TabBarPosition::from(TabPosition::Right),
            TabBarPosition::Right
        );
        assert!(TabBarPosition::Left.is_vertical() && TabBarPosition::Right.is_vertical());
        assert!(!TabBarPosition::Top.is_vertical() && !TabBarPosition::Bottom.is_vertical());
    }

    fn broadcast_ids(ws: &Workspace<Fake>, index: usize) -> Vec<u64> {
        ws.tabs()[index].broadcast.iter().map(|id| id.0).collect()
    }

    #[test]
    fn ctrl_click_on_another_pane_broadcasts_to_it_and_the_active_pane() {
        let mut ws = workspace(&[3]);
        let active = ws.active_pane_id().unwrap();
        let other = PaneId((active.0 + 1) % 3);
        assert!(ws.toggle_broadcast_click(other));
        assert!(ws.is_broadcast(active) && ws.is_broadcast(other));
        assert_eq!(ws.broadcast_count(0), 2);
        // Clicking it again removes only that pane.
        assert!(ws.toggle_broadcast_click(other));
        assert!(ws.is_broadcast(active) && !ws.is_broadcast(other));
    }

    #[test]
    fn ctrl_click_on_the_active_pane_does_not_add_anything_else() {
        let mut ws = workspace(&[3]);
        let active = ws.active_pane_id().unwrap();
        assert!(ws.toggle_broadcast_click(active));
        assert_eq!(ws.broadcast_count(0), 1);
        assert!(ws.is_broadcast(active));
    }

    #[test]
    fn ctrl_click_removing_a_pane_does_not_bring_the_active_one() {
        let mut ws = workspace(&[3]);
        let active = ws.active_pane_id().unwrap();
        let other = PaneId((active.0 + 1) % 3);
        ws.toggle_broadcast(other);
        assert!(ws.toggle_broadcast_click(other));
        assert_eq!(ws.broadcast_count(0), 0);
        assert!(!ws.toggle_broadcast_click(PaneId(99)));
    }

    #[test]
    fn a_new_tab_and_a_split_start_without_broadcast() {
        let mut ws = workspace(&[2]);
        assert_eq!(ws.broadcast_count(0), 0);
        ws.toggle_broadcast_all();
        let id = ws.split(Axis::Vertical, geometry(), |_| Some(Fake::default()));
        assert!(!ws.is_broadcast(id.unwrap()));
        assert_eq!(ws.broadcast_count(0), 2);
    }

    #[test]
    fn toggle_broadcast_adds_then_removes_a_pane() {
        let mut ws = workspace(&[2, 1]);
        assert!(ws.toggle_broadcast(PaneId(1)));
        assert!(ws.is_broadcast(PaneId(1)));
        assert!(!ws.is_broadcast(PaneId(0)));
        assert_eq!(ws.broadcast_count(0), 1);
        assert_eq!(ws.broadcast_count(1), 0);
        assert!(ws.toggle_broadcast(PaneId(1)));
        assert!(!ws.is_broadcast(PaneId(1)));
        assert!(!ws.toggle_broadcast(PaneId(99)));
        assert!(!ws.is_broadcast(PaneId(99)));
    }

    #[test]
    fn toggle_broadcast_all_fills_the_shown_tab_then_empties_it() {
        let mut ws = workspace(&[3, 2]);
        assert!(ws.toggle_broadcast_all());
        assert_eq!(broadcast_ids(&ws, 0), vec![0, 1, 2]);
        assert_eq!(ws.broadcast_count(1), 0);
        // A partial set is emptied, not completed.
        assert!(ws.toggle_broadcast_all());
        assert_eq!(ws.broadcast_count(0), 0);
        ws.toggle_broadcast(PaneId(0));
        assert!(ws.toggle_broadcast_all());
        assert_eq!(ws.broadcast_count(0), 0);
        assert!(!Workspace::<Fake>::new().toggle_broadcast_all());
    }

    #[test]
    fn input_targets_is_the_active_pane_alone_without_broadcast() {
        let ws = workspace(&[3]);
        assert_eq!(ws.input_targets(), vec![PaneId(2)]);
        assert!(Workspace::<Fake>::new().input_targets().is_empty());
    }

    #[test]
    fn input_targets_ignores_a_set_the_active_pane_is_not_in() {
        let mut ws = workspace(&[3]);
        ws.toggle_broadcast(PaneId(0));
        ws.toggle_broadcast(PaneId(1));
        assert_eq!(ws.input_targets(), vec![PaneId(2)]);
    }

    #[test]
    fn input_targets_puts_the_active_pane_first() {
        let mut ws = workspace(&[3]);
        ws.toggle_broadcast_all();
        assert_eq!(ws.input_targets(), vec![PaneId(2), PaneId(0), PaneId(1)]);
        ws.focus(PaneId(1));
        assert_eq!(ws.input_targets(), vec![PaneId(1), PaneId(0), PaneId(2)]);
    }

    #[test]
    fn input_targets_only_look_at_the_shown_tab_and_survive_a_zoom() {
        let mut ws = workspace(&[2, 2]);
        ws.toggle_broadcast_all();
        ws.toggle_zoom();
        assert_eq!(ws.input_targets().len(), 2);
        ws.select(1);
        assert_eq!(ws.input_targets(), vec![PaneId(3)]);
    }

    #[test]
    fn closing_a_pane_removes_it_from_the_set() {
        let mut ws = workspace(&[3]);
        ws.toggle_broadcast_all();
        assert_eq!(ws.close_pane(PaneId(1)), Ok(()));
        assert_eq!(broadcast_ids(&ws, 0), vec![0, 2]);
    }

    #[test]
    fn detaching_a_pane_removes_it_from_the_set() {
        let mut ws = workspace(&[3]);
        ws.toggle_broadcast_all();
        assert!(ws.detach(PaneId(1)));
        assert_eq!(broadcast_ids(&ws, 0), vec![0, 2]);
        assert_eq!(ws.broadcast_count(1), 0);
    }

    #[test]
    fn moving_a_pane_across_tabs_leaves_the_source_set_and_joins_without_broadcast() {
        let mut ws = workspace(&[2, 2]);
        ws.toggle_broadcast_all();
        ws.select(1);
        ws.toggle_broadcast(PaneId(2));
        assert!(ws.move_pane(PaneId(0), PaneId(2), Direction::Right, geometry()));
        assert_eq!(broadcast_ids(&ws, 0), vec![1]);
        assert_eq!(broadcast_ids(&ws, 1), vec![2]);
        assert!(!ws.is_broadcast(PaneId(0)));
    }

    #[test]
    fn moving_a_pane_within_its_tab_keeps_the_set() {
        let mut ws = workspace(&[3]);
        ws.toggle_broadcast(PaneId(0));
        ws.toggle_broadcast(PaneId(2));
        assert!(ws.move_pane(PaneId(2), PaneId(0), Direction::Left, geometry()));
        assert_eq!(broadcast_ids(&ws, 0), vec![0, 2]);
    }

    #[test]
    fn moving_the_last_pane_of_a_tab_does_not_carry_its_set_over() {
        let mut ws = workspace(&[2, 1]);
        ws.select(1);
        ws.toggle_broadcast(PaneId(2));
        assert!(ws.move_pane(PaneId(2), PaneId(0), Direction::Right, geometry()));
        assert_eq!(ws.tabs().len(), 1);
        assert_eq!(ws.broadcast_count(0), 0);
    }

    #[test]
    fn swapping_across_tabs_removes_both_panes_from_both_sets() {
        let mut ws = workspace(&[3, 3]);
        // Tabs: [0, 1, 2] and [3, 4, 5].
        ws.toggle_broadcast_all();
        ws.select(1);
        ws.toggle_broadcast_all();
        assert!(ws.swap_panes(PaneId(0), PaneId(3)));
        assert_eq!(broadcast_ids(&ws, 0), vec![1, 2]);
        assert_eq!(broadcast_ids(&ws, 1), vec![4, 5]);
    }

    #[test]
    fn swapping_within_a_tab_keeps_the_set() {
        let mut ws = workspace(&[3]);
        ws.toggle_broadcast_all();
        assert!(ws.swap_panes(PaneId(0), PaneId(1)));
        assert_eq!(broadcast_ids(&ws, 0), vec![0, 1, 2]);
    }

    #[test]
    fn moving_a_pane_to_a_new_tab_leaves_the_set_behind() {
        let mut ws = workspace(&[3]);
        ws.toggle_broadcast_all();
        assert!(ws.move_pane_to_new_tab(PaneId(1)));
        assert_eq!(broadcast_ids(&ws, 0), vec![0, 2]);
        assert_eq!(ws.broadcast_count(1), 0);
    }

    #[test]
    fn moving_a_single_pane_tab_clears_its_set() {
        let mut ws = workspace(&[1, 1]);
        ws.toggle_broadcast(PaneId(0));
        assert!(ws.move_pane_to_new_tab(PaneId(0)));
        assert_eq!(ws.broadcast_count(0), 0);
        assert_eq!(ws.broadcast_count(1), 0);
        assert!(!ws.is_broadcast(PaneId(0)));
    }
}
