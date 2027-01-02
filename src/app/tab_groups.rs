//! Groups of tabs in the window: what the bar shows of them, the pointer on their labels,
//! their menu and the commands changing them.

use std::time::Instant;

use uuid::Uuid;

use crate::renderer::chrome::context_menu::{self, TabColors};
use crate::renderer::chrome::name_box::NameBox;
use crate::renderer::chrome::pane_bar::PANE_DRAG_THRESHOLD;
use crate::renderer::chrome::tab_bar::{self, BarGroup, TabBarLayout};
use crate::terminal::PaneId;
use crate::terminal::progress::ProgressState;
use crate::theme::tab_color::TabColor;

use super::{Drag, Overlay, Session};

impl Session {
    /// The groups as the tab bar shows them, `badges` counting the unseen notifications
    /// of each tab.
    pub(super) fn bar_groups(&self, badges: &[u32]) -> Vec<BarGroup> {
        let tabs = self.workspace.tabs();
        let now = Instant::now();
        self.workspace
            .groups()
            .iter()
            .filter_map(|group| {
                let member = |index: &usize| tabs[*index].group == Some(group.id);
                let first = (0..tabs.len()).find(member)?;
                let end = first + (first..tabs.len()).take_while(member).count();
                let badge = badges
                    .get(first..end)
                    .unwrap_or_default()
                    .iter()
                    .fold(0_u32, |sum, &badge| sum.saturating_add(badge));
                let error = (first..end)
                    .filter_map(|index| self.workspace.tab_progress(index))
                    .find(|progress| progress.state == ProgressState::Error)
                    .map(|progress| (self.progress_view(progress, now), self.progress_colors()));
                Some(BarGroup {
                    id: group.id,
                    name: self.masked(&group.name).into_owned(),
                    color: group.color.resolve(&self.palette),
                    collapsed: group.collapsed,
                    tabs: first..end,
                    badge,
                    error,
                })
            })
            .collect()
    }

    /// The group of the active tab.
    pub(super) fn active_group(&self) -> Option<Uuid> {
        self.workspace.active_tab().and_then(|tab| tab.group)
    }

    /// A left press on the label of the group `id`: it is grabbed, or renamed by the
    /// second click of a double click.
    pub(super) fn group_press(&mut self, id: Uuid, bar: &TabBarLayout) {
        if tab_bar::opens_rename(self.group_clicks.click(id, Instant::now())) {
            self.undo_group_toggle(id);
            self.drag = None;
            self.open_rename_group(id);
            return;
        }
        self.group_toggled = None;
        let Some(label) = bar.groups.iter().find(|group| group.id == id) else {
            return;
        };
        let (x, y) = self.mouse_pixel();
        let press = bar.along(x, y);
        self.drag = Some(Drag::Group {
            id,
            grab_offset: press - bar.along(label.rect.x, label.rect.y),
            press,
            started: false,
        });
    }

    /// Starts dragging the pressed group once the pointer moved far enough, and draws
    /// it under the pointer.
    pub(super) fn group_drag_moved(&mut self) {
        let (x, y) = self.mouse_pixel();
        let bar = self.tab_bar();
        let threshold = PANE_DRAG_THRESHOLD * self.window.scale_factor() as f32;
        if let Some(Drag::Group { press, started, .. }) = &mut self.drag {
            *started |= (bar.along(x, y) - *press).abs() > threshold;
            if *started {
                self.window.request_redraw();
            }
        }
    }

    /// Releases the label of a group: a click collapses or expands it, a drag moves it.
    pub(super) fn release_group(&mut self) {
        let Some(Drag::Group {
            id,
            grab_offset,
            started,
            ..
        }) = self.drag.take()
        else {
            return;
        };
        if started {
            let mut bar = self.tab_bar();
            let (x, y) = self.mouse_pixel();
            if let Some(before) = bar.dragged_group(id, bar.along(x, y) - grab_offset) {
                self.workspace.move_group(id, before);
            }
            self.window.request_redraw();
        } else {
            let shown = self.workspace.active_pane_id();
            let collapsed = self.workspace.group(id).map(|group| group.collapsed);
            if let (Some(shown), Some(collapsed)) = (shown, collapsed) {
                self.set_group_collapsed(id, !collapsed);
                self.group_toggled = self
                    .workspace
                    .group(id)
                    .is_some_and(|group| group.collapsed != collapsed)
                    .then_some((id, shown));
            }
        }
        self.update_pointer();
    }

    /// Puts the group `id` back as before the click which started a double click.
    fn undo_group_toggle(&mut self, id: Uuid) {
        let Some((toggled, shown)) = self.group_toggled.take() else {
            return;
        };
        let Some(collapsed) = self.workspace.group(id).map(|group| group.collapsed) else {
            return;
        };
        if toggled == id {
            self.set_group_collapsed(id, !collapsed);
            self.show_tab_of(shown);
        }
    }

    fn show_tab_of(&mut self, pane: PaneId) {
        if let Some(index) = self.workspace.tab_of(pane) {
            self.change_tab(|workspace| workspace.select(index));
        }
    }

    /// Opens the menu of the label of the group `id` at the pointer.
    pub(super) fn open_group_menu(&mut self, id: Uuid) {
        let collapsible = self.workspace.can_collapse(id);
        let Some(group) = self.workspace.group(id) else {
            return;
        };
        let items = context_menu::group_menu(group, collapsible, self.lang);
        let colors = TabColors::new(&self.palette, Some(group.color));
        self.open_menu(items);
        if let Some(Overlay::Menu(menu)) = &mut self.overlay {
            menu.set_tab_colors(colors);
        }
    }

    /// Opens the box naming a new group for the tab `index`.
    pub(super) fn open_new_group(&mut self, index: usize) {
        if let Some(tab) = self.workspace.tabs().get(index) {
            self.open_name_box(NameBox::new_group(tab.active));
        }
    }

    /// Opens the box renaming the group `id`.
    pub(super) fn open_rename_group(&mut self, id: Uuid) {
        if let Some(group) = self.workspace.group(id) {
            self.open_name_box(NameBox::group(id, &group.name));
        }
    }

    /// Opens the box asking for the `#rrggbb` color of the group `id`.
    pub(super) fn open_group_color(&mut self, id: Uuid) {
        if let Some(group) = self.workspace.group(id) {
            self.open_name_box(NameBox::group_color(id, group.color));
        }
    }

    /// Puts the tab holding `pane` in a new group named `name`.
    pub(super) fn create_group(&mut self, pane: PaneId, name: &str) {
        if let Some(index) = self.workspace.tab_of(pane)
            && self.workspace.create_group(index, name).is_some()
        {
            self.window.request_redraw();
        }
    }

    pub(super) fn add_tab_to_group(&mut self, index: usize, id: Uuid) {
        if self.workspace.add_to_group(index, id) {
            self.window.request_redraw();
        }
    }

    pub(super) fn remove_tab_from_group(&mut self, index: usize) {
        if self.workspace.remove_from_group(index) {
            self.window.request_redraw();
        }
    }

    pub(super) fn rename_group(&mut self, id: Uuid, name: &str) {
        if self.workspace.rename_group(id, name) {
            self.window.request_redraw();
        }
    }

    pub(super) fn set_group_color(&mut self, id: Uuid, color: TabColor) {
        if self.workspace.set_group_color(id, color) {
            self.window.request_redraw();
        }
    }

    /// Collapses or expands the group `id`, which may show another tab.
    pub(super) fn set_group_collapsed(&mut self, id: Uuid, collapsed: bool) {
        self.change_tab(|workspace| workspace.set_group_collapsed(id, collapsed));
    }

    pub(super) fn ungroup(&mut self, id: Uuid) {
        if self.workspace.ungroup(id) {
            self.window.request_redraw();
        }
    }
}
