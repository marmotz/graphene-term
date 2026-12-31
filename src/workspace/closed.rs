//! Closed tabs and panes, kept so they can be opened again with new shells. The stack
//! belongs to one window and is never written to disk.

use std::collections::VecDeque;

use uuid::Uuid;

use crate::state::history::Fingerprint;
use crate::state::session::{NodeSnapshot, TabSnapshot};
use crate::terminal::PaneId;

use super::groups::TabGroup;
use super::tree::{Geometry, Place};
use super::{FontOffsetSource, ProfileSource, SavedPane, TitleSource, Workspace};

/// Closures kept, the oldest dropped first.
pub const CAPACITY: usize = 10;

/// The blocks each pane sent to the block history, see [`ProfileSource::fingerprints`].
pub type PaneBlocks = Vec<(PaneId, Vec<Fingerprint>)>;

/// What a closure took away.
#[derive(Debug, Clone)]
pub enum Closed {
    Tab {
        snapshot: TabSnapshot,
        /// Its place in the tab bar.
        index: usize,
        /// The group it was in, opened again when it is gone.
        group: Option<TabGroup>,
        /// The ids its panes had, in the order of the leaves of the snapshot.
        panes: Vec<PaneId>,
        /// The blocks of those panes.
        blocks: PaneBlocks,
    },
    Pane {
        /// The id it had.
        id: PaneId,
        /// The tab it was in.
        tab: Uuid,
        /// The custom title of that tab, for a pane that comes back in a tab of its own.
        title: Option<String>,
        /// Where it was in the split tree.
        place: Place,
        pane: SavedPane,
        /// The blocks of the pane.
        blocks: PaneBlocks,
    },
}

/// The last closures of a window, the newest last.
#[derive(Debug, Default)]
pub struct ClosedStack {
    entries: VecDeque<Closed>,
}

impl ClosedStack {
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Records `entry`; `None`, a closure that is not kept, changes nothing.
    pub fn push(&mut self, entry: Option<Closed>) {
        let Some(entry) = entry else {
            return;
        };
        if self.entries.len() == CAPACITY {
            self.entries.pop_front();
        }
        self.entries.push_back(entry);
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Opens the last closure again in `workspace`, laid out in `geometry`, its panes
    /// created by `spawn` under new ids, and shows it. The new id of each pane opened,
    /// with the blocks of the one it stands for; `None` with nothing to open, or when no
    /// pane could be created, the closure then being kept.
    pub fn reopen<P>(
        &mut self,
        workspace: &mut Workspace<P>,
        geometry: Geometry,
        spawn: impl FnMut(PaneId, SavedPane) -> Option<P>,
    ) -> Option<PaneBlocks> {
        let entry = self.entries.pop_back()?;
        let Some(renamed) = workspace.reopen(&entry, geometry, spawn) else {
            self.entries.push_back(entry);
            return None;
        };
        self.rename(&renamed);
        let (Closed::Tab { blocks, .. } | Closed::Pane { blocks, .. }) = entry;
        let blocks_of = |old| {
            let found = blocks.iter().find(|(id, _)| *id == old);
            found.map_or_else(Vec::new, |(_, blocks)| blocks.clone())
        };
        Some(
            renamed
                .into_iter()
                .map(|(old, new)| (new, blocks_of(old)))
                .collect(),
        )
    }

    /// The panes opened again have new ids, which the older closures refer to from now
    /// on: `renamed` holds the old and new one of each.
    fn rename(&mut self, renamed: &[(PaneId, PaneId)]) {
        let new_of = |id: &mut PaneId| {
            if let Some(&(_, new)) = renamed.iter().find(|(old, _)| old == id) {
                *id = new;
            }
        };
        for entry in &mut self.entries {
            match entry {
                Closed::Tab { panes, blocks, .. } => {
                    panes.iter_mut().for_each(new_of);
                    blocks.iter_mut().for_each(|(id, _)| new_of(id));
                }
                Closed::Pane { place, .. } => place.neighbours.iter_mut().for_each(new_of),
            }
        }
    }
}

impl<P: TitleSource + FontOffsetSource + ProfileSource> Workspace<P> {
    /// What to record before the pane `id` closes: its tab when it is the only pane of
    /// it. `None` for an unknown pane and for a tab of tmux, which tmux owns.
    pub fn closed_pane(&self, id: PaneId) -> Option<Closed> {
        let index = self.tab_of(id)?;
        let tab = &self.tabs[index];
        if tab.is_tmux() {
            return None;
        }
        if tab.is_single() {
            return self.closed_tab(index);
        }
        let pane = self.pane(id)?;
        Some(Closed::Pane {
            id,
            tab: tab.id,
            title: tab.custom_title.clone(),
            place: tab.tree.place_of(id)?,
            pane: SavedPane {
                cwd: pane.current_dir(),
                font_offset: pane.font_offset(),
                profile: pane.profile().map(str::to_owned),
                private: pane.private(),
            },
            blocks: vec![(id, pane.fingerprints())],
        })
    }

    /// What to record before the tab holding exactly `panes` closes. `None` when they are
    /// not the whole of a tab.
    pub fn closed_whole_tab(&self, panes: &[PaneId]) -> Option<Closed> {
        let index = self.tab_of(*panes.first()?)?;
        let leaves = self.tabs[index].tree.leaves();
        (leaves.len() == panes.len() && leaves.iter().all(|id| panes.contains(id)))
            .then(|| self.closed_tab(index))
            .flatten()
    }

    fn closed_tab(&self, index: usize) -> Option<Closed> {
        let tab = self.tabs.get(index).filter(|tab| !tab.is_tmux())?;
        let panes = tab.tree.leaves();
        let blocks = panes
            .iter()
            .filter_map(|&id| Some((id, self.pane(id)?.fingerprints())))
            .collect();
        Some(Closed::Tab {
            snapshot: self.tab_snapshot(tab),
            index,
            group: tab.group.and_then(|id| self.group(id)).cloned(),
            panes,
            blocks,
        })
    }
}

impl<P> Workspace<P> {
    /// Those of the panes `closing` together which can be opened again: none when the
    /// window ends with them, and never a pane of tmux.
    pub fn reopenable_panes(&self, closing: &[PaneId]) -> Vec<PaneId> {
        // The tabs of tmux go with the pane which controls them.
        let outlived = self
            .panes()
            .any(|(id, _)| !closing.contains(&id) && !self.is_tmux_pane(id));
        closing
            .iter()
            .copied()
            .filter(|&id| outlived && !self.is_tmux_pane(id))
            .collect()
    }

    /// Opens `closed` again and shows it: a tab at its place in the bar, a pane beside
    /// what is left of its neighbours, else in a new tab. The old and new ids of the
    /// panes opened; `None`, nothing changed, when none could be.
    fn reopen(
        &mut self,
        closed: &Closed,
        geometry: Geometry,
        mut spawn: impl FnMut(PaneId, SavedPane) -> Option<P>,
    ) -> Option<Vec<(PaneId, PaneId)>> {
        match closed {
            Closed::Tab {
                snapshot,
                index,
                group,
                panes,
                ..
            } => {
                let mut old = panes.iter();
                let mut renamed = Vec::new();
                let opened = self.append(std::slice::from_ref(snapshot), &[], 0, |id, saved| {
                    let was = old.next();
                    let pane = spawn(id, saved)?;
                    renamed.extend(was.map(|&was| (was, id)));
                    Some(pane)
                });
                if !opened {
                    return None;
                }
                let last = self.tabs.len() - 1;
                self.rejoin_group(last, *index, group.as_ref());
                Some(renamed)
            }
            Closed::Pane {
                id: was,
                tab,
                title,
                place,
                pane,
                ..
            } => {
                let id = self.allocate_id();
                if let Some((index, tree)) = self.tree_with(*tab, place, id, geometry) {
                    let new = spawn(id, pane.clone())?;
                    self.panes.insert(id, new);
                    let tab = &mut self.tabs[index];
                    tab.tree = tree;
                    tab.active = id;
                    tab.zoomed = false;
                    self.active = index;
                    self.reveal_active();
                } else {
                    let snapshot = TabSnapshot {
                        id: Uuid::now_v7(),
                        title: title.clone(),
                        color: None,
                        icon: None,
                        group: None,
                        tree: NodeSnapshot::Pane {
                            cwd: pane.cwd.clone(),
                            font_offset: pane.font_offset,
                            profile: pane.profile.clone(),
                            private: pane.private,
                        },
                        active: 0,
                        zoomed: false,
                    };
                    let mut opened = None;
                    self.append(std::slice::from_ref(&snapshot), &[], 0, |id, saved| {
                        let new = spawn(id, saved)?;
                        opened = Some(id);
                        Some(new)
                    });
                    return opened.map(|id| vec![(*was, id)]);
                }
                Some(vec![(*was, id)])
            }
        }
    }

    /// The tree of the tab `tab` with the pane `new` put back at `place`, and the index
    /// of the tab. `None` when the tab or all the neighbours are gone, or when the panes
    /// would no longer fit the window.
    fn tree_with(
        &self,
        tab: Uuid,
        place: &Place,
        new: PaneId,
        geometry: Geometry,
    ) -> Option<(usize, super::tree::Node)> {
        let index = self
            .tabs
            .iter()
            .position(|other| other.id == tab && !other.is_tmux())?;
        let mut tree = self.tabs[index].tree.clone();
        (tree.insert_beside(place, new) && tree.fits(geometry)).then_some((index, tree))
    }
}

#[cfg(test)]
mod tests;
