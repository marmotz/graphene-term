//! Named groups of tabs. After every change of the tabs, those of a group are next to
//! each other, no group is empty, names are unique and the shown tab is not in a
//! collapsed group.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::theme::tab_color::{NamedTabColor, TabColor};

use super::Workspace;

/// A group of tabs of the window; its tabs are those whose `group` is its id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabGroup {
    pub id: Uuid,
    pub name: String,
    pub color: TabColor,
    /// Whether its tabs are hidden behind its label.
    #[serde(default)]
    pub collapsed: bool,
}

impl<P> Workspace<P> {
    /// The groups, each with at least one tab, in no particular order: their place in
    /// the bar is that of their tabs.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "read by the tab bar and menus (#710)")
    )]
    pub fn groups(&self) -> &[TabGroup] {
        &self.groups
    }

    /// The group `id`.
    pub fn group(&self, id: Uuid) -> Option<&TabGroup> {
        self.groups.iter().find(|group| group.id == id)
    }

    /// Puts tab `index` in a new group named `name`, trimmed, with a number after it
    /// when another group has that name, and the color the fewest groups have. A tab
    /// inside another group goes after it. `None`, nothing changed, for an empty name
    /// or an unknown tab.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "called by the tab menu and the palette (#710)")
    )]
    pub fn create_group(&mut self, index: usize, name: &str) -> Option<Uuid> {
        let name = name.trim();
        if name.is_empty() {
            return None;
        }
        let pane = self.tabs.get(index)?.active;
        self.remove_from_group(index);
        let index = self.tab_of(pane)?;
        let group = TabGroup {
            id: Uuid::now_v7(),
            name: self.unique_name(name, None),
            color: self.next_group_color(),
            collapsed: false,
        };
        let id = group.id;
        self.groups.push(group);
        self.tabs[index].group = Some(id);
        self.tidy_groups();
        Some(id)
    }

    /// Moves tab `index` into the group `id`: first of it from before, last from after.
    /// `false` when it is already in it, or for an unknown tab or group.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "called by the tab bar and menus (#710)")
    )]
    pub fn add_to_group(&mut self, index: usize, id: Uuid) -> bool {
        let Some(tab) = self.tabs.get(index) else {
            return false;
        };
        if tab.group == Some(id) {
            return false;
        }
        let Some((first, last)) = self.group_range(id) else {
            return false;
        };
        let to = if index < first { first - 1 } else { last + 1 };
        self.tabs[index].group = Some(id);
        self.shift_tab(index, to);
        self.tidy_groups();
        true
    }

    /// Takes tab `index` out of its group; one inside the group goes after it. `false`
    /// when it has none.
    pub fn remove_from_group(&mut self, index: usize) -> bool {
        let Some(id) = self.tabs.get(index).and_then(|tab| tab.group) else {
            return false;
        };
        if let Some((first, last)) = self.group_range(id)
            && index != first
            && index != last
        {
            self.shift_tab(index, last);
            self.tabs[last].group = None;
        } else {
            self.tabs[index].group = None;
        }
        self.tidy_groups();
        true
    }

    /// Moves the tabs of the group `id` before the tab now at `before`, or after the
    /// last one when `before` is the number of tabs. Inside another group, they go past
    /// it in the direction of the move. `false` when nothing moves.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "called when a group label is dragged (#710)")
    )]
    pub fn move_group(&mut self, id: Uuid, before: usize) -> bool {
        let Some((first, last)) = self.group_range(id) else {
            return false;
        };
        if before > self.tabs.len() || (first..=last + 1).contains(&before) {
            return false;
        }
        let mut before = before;
        let group_at = |index: usize| self.tabs.get(index).and_then(|tab| tab.group);
        if let Some(other) = group_at(before)
            && before.checked_sub(1).and_then(group_at) == Some(other)
            && let Some((start, end)) = self.group_range(other)
        {
            before = if before > last { end + 1 } else { start };
        }
        let shown = self.shown_pane();
        let moved: Vec<_> = self.tabs.drain(first..=last).collect();
        let to = if before > last {
            before - moved.len()
        } else {
            before
        };
        self.tabs.splice(to..to, moved);
        self.show_again(shown);
        self.tidy_groups();
        true
    }

    /// Names the group `id` `name`, trimmed and made unique as by
    /// [`Self::create_group`]. `false` for an empty name or an unknown group.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "called when a group label is renamed (#710)")
    )]
    pub fn rename_group(&mut self, id: Uuid, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() || self.group(id).is_none() {
            return false;
        }
        let name = self.unique_name(name, Some(id));
        self.group_mut(id).is_some_and(|group| {
            group.name = name;
            true
        })
    }

    /// Gives the group `id` the color `color`. `false` when nothing changes.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "called by the group label menu (#710)")
    )]
    pub fn set_group_color(&mut self, id: Uuid, color: TabColor) -> bool {
        match self.group_mut(id) {
            Some(group) if group.color != color => {
                group.color = color;
                true
            }
            _ => false,
        }
    }

    /// Collapses the group `id`, or expands it. Collapsing the group of the shown tab
    /// shows the nearest tab not hidden, the one after on a tie; it is refused when
    /// every tab would be hidden. `false` when nothing changes.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "called when a group label is clicked (#710)")
    )]
    pub fn set_group_collapsed(&mut self, id: Uuid, collapsed: bool) -> bool {
        if self
            .group(id)
            .is_none_or(|group| group.collapsed == collapsed)
        {
            return false;
        }
        if collapsed && self.active_tab().is_some_and(|tab| tab.group == Some(id)) {
            let active = self.active;
            let nearest = (0..self.tabs.len())
                .filter(|&index| self.tabs[index].group != Some(id) && !self.is_tab_hidden(index))
                .min_by_key(|&index| (index.abs_diff(active), index < active));
            let Some(nearest) = nearest else {
                return false;
            };
            self.active = nearest;
        }
        if let Some(group) = self.group_mut(id) {
            group.collapsed = collapsed;
        }
        true
    }

    /// Dissolves the group `id`; its tabs stay where they are. `false` when unknown.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "called by the group label menu (#710)")
    )]
    pub fn ungroup(&mut self, id: Uuid) -> bool {
        if self.group(id).is_none() {
            return false;
        }
        for tab in self.tabs.iter_mut().filter(|tab| tab.group == Some(id)) {
            tab.group = None;
        }
        self.tidy_groups();
        true
    }

    /// Whether tab `index` is in a collapsed group.
    pub fn is_tab_hidden(&self, index: usize) -> bool {
        self.tabs
            .get(index)
            .and_then(|tab| self.group(tab.group?))
            .is_some_and(|group| group.collapsed)
    }

    /// Moves the active tab one place toward `step` (-1 left, 1 right). At the edge of
    /// its group, it first leaves it without moving; next to another group, it joins it
    /// without moving, or jumps over it when it is collapsed. `false` when nothing
    /// changes: without a tab, or out of any group at the edge of the bar.
    pub fn move_active_tab(&mut self, step: isize) -> bool {
        let from = self.active;
        let Some(group) = self.tabs.get(from).map(|tab| tab.group) else {
            return false;
        };
        let to = from
            .checked_add_signed(step)
            .filter(|&to| to < self.tabs.len());
        let beside = to.and_then(|to| self.tabs[to].group);
        if group.is_some() {
            match to {
                Some(to) if beside == group => self.shift_tab(from, to),
                _ => self.tabs[from].group = None,
            }
        } else {
            let Some(to) = to else {
                return false;
            };
            match beside {
                Some(other) if !self.is_tab_hidden(to) => self.tabs[from].group = Some(other),
                Some(other) => {
                    let Some((first, last)) = self.group_range(other) else {
                        return false;
                    };
                    self.shift_tab(from, if step > 0 { last } else { first });
                }
                None => self.shift_tab(from, to),
            }
        }
        self.tidy_groups();
        true
    }

    /// The group of the tab moved to `index`, which had `previous`: the one of both its
    /// neighbours, else `previous` while it stays next to it or has no other tab.
    pub(super) fn group_after_move(&self, index: usize, previous: Option<Uuid>) -> Option<Uuid> {
        let group_at = |index: usize| self.tabs.get(index).and_then(|tab| tab.group);
        let before = index.checked_sub(1).and_then(group_at);
        let after = group_at(index + 1);
        if before.is_some() && before == after {
            return before;
        }
        previous.filter(|&own| {
            let alone = self
                .tabs
                .iter()
                .enumerate()
                .all(|(other, tab)| other == index || tab.group != Some(own));
            alone || before == Some(own) || after == Some(own)
        })
    }

    /// Restores the invariants of the groups after a change of the tabs.
    pub(super) fn tidy_groups(&mut self) {
        self.groups
            .retain(|group| self.tabs.iter().any(|tab| tab.group == Some(group.id)));
        for tab in &mut self.tabs {
            if tab
                .group
                .is_some_and(|id| self.groups.iter().all(|group| group.id != id))
            {
                tab.group = None;
            }
        }
        self.gather_groups();
        self.reveal_active();
    }

    /// Expands the group of the shown tab.
    pub(super) fn reveal_active(&mut self) {
        if let Some(id) = self.active_tab().and_then(|tab| tab.group)
            && let Some(group) = self.group_mut(id)
        {
            group.collapsed = false;
        }
    }

    /// Opens again the group `closed` of the tab `index`, just reopened after the last
    /// tab, and moves it to `place`, or as close to it as its group allows.
    pub(super) fn rejoin_group(&mut self, index: usize, place: usize, closed: Option<&TabGroup>) {
        let range = closed.and_then(|group| self.group_range(group.id));
        let place = match range {
            Some((first, last)) => place.clamp(first, last + 1),
            None => place,
        };
        let to = place.min(index);
        self.shift_tab(index, to);
        if let Some(closed) = closed {
            if self.group(closed.id).is_none() {
                let mut group = closed.clone();
                group.name = self.unique_name(&group.name, None);
                self.groups.push(group);
            }
            self.tabs[to].group = Some(closed.id);
        }
        self.tidy_groups();
    }

    /// The id given in this window to the saved group `saved`, one of `groups`, opened
    /// when `opened` does not hold it yet. `None` for a group not saved.
    pub(super) fn open_group(
        &mut self,
        saved: Uuid,
        groups: &[TabGroup],
        opened: &mut HashMap<Uuid, Uuid>,
    ) -> Option<Uuid> {
        if let Some(&id) = opened.get(&saved) {
            return Some(id);
        }
        let mut group = groups.iter().find(|group| group.id == saved)?.clone();
        group.id = Uuid::now_v7();
        group.name = self.unique_name(&group.name, None);
        let id = group.id;
        self.groups.push(group);
        opened.insert(saved, id);
        Some(id)
    }

    fn group_mut(&mut self, id: Uuid) -> Option<&mut TabGroup> {
        self.groups.iter_mut().find(|group| group.id == id)
    }

    /// Indices of the first and last tab of the group `id`.
    fn group_range(&self, id: Uuid) -> Option<(usize, usize)> {
        let member = |tab: &super::Tab| tab.group == Some(id);
        Some((
            self.tabs.iter().position(member)?,
            self.tabs.iter().rposition(member)?,
        ))
    }

    /// `name`, else the first of `name 2`, `name 3`... that no group but `own` has.
    fn unique_name(&self, name: &str, own: Option<Uuid>) -> String {
        let taken = |name: &str| {
            self.groups
                .iter()
                .any(|group| Some(group.id) != own && group.name == name)
        };
        let mut unique = name.to_owned();
        let mut number = 1;
        while taken(&unique) {
            number += 1;
            unique = format!("{name} {number}");
        }
        unique
    }

    /// The first of the named colors that the fewest groups have.
    fn next_group_color(&self) -> TabColor {
        let used = |color: &NamedTabColor| {
            self.groups
                .iter()
                .filter(|group| group.color == TabColor::Named(*color))
                .count()
        };
        TabColor::Named(
            NamedTabColor::ALL
                .into_iter()
                .min_by_key(used)
                .unwrap_or(NamedTabColor::Blue),
        )
    }

    /// The active pane of the shown tab, which tells that tab apart while the tabs move.
    fn shown_pane(&self) -> Option<crate::terminal::PaneId> {
        self.active_tab().map(|tab| tab.active)
    }

    /// Shows the tab of the pane `shown` again, once the tabs moved.
    fn show_again(&mut self, shown: Option<crate::terminal::PaneId>) {
        if let Some(index) = shown.and_then(|pane| self.tab_of(pane)) {
            self.active = index;
        }
    }

    /// Moves tab `from` to index `to`, groups left as they are; the shown tab stays
    /// shown.
    pub(super) fn shift_tab(&mut self, from: usize, to: usize) {
        let shown = self.shown_pane();
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        self.show_again(shown);
    }

    /// Brings the tabs of each group next to its first one.
    fn gather_groups(&mut self) {
        let shown = self.shown_pane();
        let mut rest = std::mem::take(&mut self.tabs);
        while !rest.is_empty() {
            let first = rest.remove(0);
            let group = first.group;
            self.tabs.push(first);
            if group.is_some() {
                let (same, other): (Vec<_>, Vec<_>) =
                    rest.into_iter().partition(|tab| tab.group == group);
                self.tabs.extend(same);
                rest = other;
            }
        }
        self.show_again(shown);
    }
}

#[cfg(test)]
mod tests;
