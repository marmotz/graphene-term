//! Tabs and panes: how the window is divided between the shells it runs.
//!
//! The workspace is generic over the pane type so its bookkeeping (which tab holds
//! which pane, which is active, zoom) is tested without spawning shells.

pub mod closed;
pub mod drop;
pub mod groups;
pub mod tmux;
pub mod tree;

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use uuid::Uuid;

use crate::config::TabPosition;
use crate::i18n::Direction;
use crate::renderer::chrome::tab_icon::TabIcon;
use crate::state::history::Fingerprint;
use crate::state::session::{NodeSnapshot, TabSnapshot};
use crate::terminal::PaneId;
use crate::terminal::layout::Rect;
use crate::terminal::progress::Progress;
use crate::theme::tab_color::TabColor;
use drop::DropTarget;
use groups::TabGroup;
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
    /// Color given by the user; `None` for the default look.
    pub color: Option<TabColor>,
    /// Icon given by the user; `None` for the automatic one.
    pub icon: Option<TabIcon>,
    /// The group of the tab, one of [`Workspace::groups`].
    pub group: Option<Uuid>,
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
            color: None,
            icon: None,
            group: None,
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

/// What a pane was opened with or set to, saved with it.
pub trait ProfileSource {
    /// The blocks of the pane sent to the block history, oldest first, kept with it once
    /// it is closed.
    fn fingerprints(&self) -> Vec<Fingerprint> {
        Vec::new()
    }

    fn profile(&self) -> Option<&str> {
        None
    }

    /// Whether nothing of the pane goes to the block history.
    fn private(&self) -> bool {
        false
    }
}

/// A pane of a saved tree, to be created again.
#[derive(Debug, Clone, Default)]
pub struct SavedPane {
    pub cwd: Option<PathBuf>,
    pub font_offset: f32,
    pub profile: Option<String>,
    pub private: bool,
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
    /// The groups of the tabs, see [`groups`].
    groups: Vec<TabGroup>,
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
            groups: Vec::new(),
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
    /// with its axes and ratios, the custom titles, the active panes, the zoom and the
    /// `groups` of the tabs.
    /// `spawn` creates the pane of an id from what was saved of it; a
    /// pane it cannot create is left out (its sibling takes its place), and a tab left
    /// without any pane too. An active pane left out gives the focus to the first pane of its tab,
    /// without zoom. The workspace has no tab when no pane could be created.
    pub fn restore(
        tabs: &[TabSnapshot],
        groups: &[TabGroup],
        active_tab: usize,
        spawn: impl FnMut(PaneId, SavedPane) -> Option<P>,
    ) -> Self {
        let mut workspace = Self::new();
        workspace.append(tabs, groups, active_tab, spawn);
        workspace
    }

    /// Opens `tabs` after the last one, their panes created by `spawn` like those of
    /// [`Workspace::restore`], and shows the tab `active_tab` of them, else their first
    /// one. Their `groups` are opened under new ids, apart from those already there.
    /// Returns `false`, nothing changed, when no pane could be created.
    pub fn append(
        &mut self,
        tabs: &[TabSnapshot],
        groups: &[TabGroup],
        active_tab: usize,
        mut spawn: impl FnMut(PaneId, SavedPane) -> Option<P>,
    ) -> bool {
        let first = self.tabs.len();
        let mut shown = None;
        let mut opened_groups = HashMap::new();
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
            let group = saved
                .group
                .and_then(|id| self.open_group(id, groups, &mut opened_groups));
            self.tabs.push(Tab {
                id: saved.id,
                tree,
                active,
                zoomed,
                broadcast: BTreeSet::new(),
                custom_title: saved.title.clone(),
                color: saved.color,
                icon: saved.icon,
                group,
                origin: TabOrigin::Local,
            });
        }
        let opened = self.tabs.len() > first;
        if opened {
            self.active = shown.unwrap_or(first);
            self.tidy_groups();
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
                private,
            } => {
                let id = self.allocate_id();
                let pane = spawn(
                    id,
                    SavedPane {
                        cwd: cwd.clone(),
                        font_offset: *font_offset,
                        profile: profile.clone(),
                        private: *private,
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
        self.groups.clear();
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
        self.tidy_groups();
    }

    /// Shows tab `index`. `false` when there is no such tab.
    pub fn select(&mut self, index: usize) -> bool {
        if index >= self.tabs.len() {
            return false;
        }
        self.active = index;
        self.reveal_active();
        true
    }

    /// Shows the tab after the shown one, wrapping to the first.
    pub fn next(&mut self) {
        if !self.tabs.is_empty() {
            self.active = (self.active + 1) % self.tabs.len();
            self.reveal_active();
        }
    }

    /// Shows the tab before the shown one, wrapping to the last.
    pub fn previous(&mut self) {
        if !self.tabs.is_empty() {
            self.active = (self.active + self.tabs.len() - 1) % self.tabs.len();
            self.reveal_active();
        }
    }

    /// Gives tab `index` the color `color`, `None` for the default look. `false` when
    /// nothing changes.
    pub fn set_tab_color(&mut self, index: usize, color: Option<TabColor>) -> bool {
        match self.tabs.get_mut(index) {
            Some(tab) if tab.color != color => {
                tab.color = color;
                true
            }
            _ => false,
        }
    }

    /// Gives tab `index` the icon `icon`, `None` for the automatic one. `false` when
    /// nothing changes.
    pub fn set_tab_icon(&mut self, index: usize, icon: Option<TabIcon>) -> bool {
        match self.tabs.get_mut(index) {
            Some(tab) if tab.icon != icon => {
                tab.icon = icon;
                true
            }
            _ => false,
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

    /// Moves tab `from` to index `to`; the shown tab stays shown. The tab joins the
    /// group it lands inside, keeps its own while next to it (or alone in it), and
    /// leaves it otherwise. `false` when either index is out of range.
    pub fn move_tab(&mut self, from: usize, to: usize) -> bool {
        if from >= self.tabs.len() || to >= self.tabs.len() {
            return false;
        }
        let previous = self.tabs[from].group;
        self.shift_tab(from, to);
        self.tabs[to].group = self.group_after_move(to, previous);
        self.tidy_groups();
        true
    }

    /// Moves tab `from` to index `to`, in the group `group` or in none, as a tab dragged
    /// there in the bar. `false` when nothing changes.
    pub fn place_tab(&mut self, from: usize, to: usize, group: Option<Uuid>) -> bool {
        let Some(tab) = self.tabs.get(from) else {
            return false;
        };
        if to >= self.tabs.len() || (from == to && tab.group == group) {
            return false;
        }
        self.shift_tab(from, to);
        self.tabs[to].group = group;
        self.tidy_groups();
        true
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
        let mut tab = Tab::new(id);
        tab.group = self.tabs[index].group;
        self.tabs.insert(index + 1, tab);
        self.active = index + 1;
        self.tidy_groups();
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
        let color = self.tabs[index].color;
        let icon = self.tabs[index].icon;
        let group = self.tabs[index].group;
        self.tabs[index] = Tab {
            id: self.tabs[index].id,
            tree,
            active: id,
            zoomed: false,
            broadcast,
            custom_title,
            color,
            icon,
            group,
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
        self.tidy_groups();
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
        self.reveal_active();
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
            self.tabs[source].group = None;
            self.move_tab(source, last);
            self.active = last;
            self.tidy_groups();
            return true;
        }
        self.take_out(source, id);
        self.tabs.push(Tab::new(id));
        self.active = self.tabs.len() - 1;
        self.tidy_groups();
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

    /// Whether a Ctrl+click on the pane `id` concerns the broadcast: not on the only
    /// pane of its tab, which has no one to broadcast to, unless it is already in the
    /// set and the click takes it out.
    pub fn takes_broadcast_click(&self, id: PaneId) -> bool {
        self.tab_of(id)
            .is_some_and(|index| self.is_broadcast(id) || self.tabs[index].tree.leaves().len() > 1)
    }

    /// Ctrl+click (Cmd+click on macOS) on the pane `id`: like [`Self::toggle_broadcast`], but a pane added to
    /// the set brings the active pane of its tab along, so that the first click starts a
    /// broadcast between two panes instead of selecting a lone one. `false` when the
    /// pane takes no such click (see [`Self::takes_broadcast_click`]).
    pub fn toggle_broadcast_click(&mut self, id: PaneId) -> bool {
        if !self.takes_broadcast_click(id) {
            return false;
        }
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
        self.reveal_active();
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
    /// among the leaves, the zoom, the id and group; the groups; and the index of the
    /// shown tab. The tmux tabs are left out, that of their control pane standing for
    /// them, and so are the groups holding only them.
    pub fn snapshot(&self) -> (Vec<TabSnapshot>, Vec<TabGroup>, usize) {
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
        let tabs: Vec<_> = self
            .tabs
            .iter()
            .filter(|tab| !tab.is_tmux())
            .map(|tab| self.tab_snapshot(tab))
            .collect();
        let groups = self
            .groups
            .iter()
            .filter(|group| tabs.iter().any(|tab| tab.group == Some(group.id)))
            .cloned()
            .collect();
        (tabs, groups, active)
    }

    fn tab_snapshot(&self, tab: &Tab) -> TabSnapshot {
        TabSnapshot {
            id: tab.id,
            title: tab.custom_title.clone(),
            color: tab.color,
            icon: tab.icon,
            group: tab.group,
            tree: self.node_snapshot(&tab.tree),
            active: tab
                .tree
                .leaves()
                .iter()
                .position(|&id| id == tab.active)
                .unwrap_or(0),
            zoomed: tab.zoomed,
        }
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
                private: self.pane(*id).is_some_and(ProfileSource::private),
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
mod tests;
