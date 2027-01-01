//! The groups of tabs in the bar: their labels, the mark along their tabs, and where a
//! dragged tab or group lands. The bar is a row of elements, the labels and the shown
//! tabs, of different sizes along it.

use std::ops::Range;

use alacritty_terminal::vte::ansi::Rgb;
use uuid::Uuid;

use super::{CHEVRON_SHARE, TAB_MAX_WIDTH, TabBarLayout, TabSlot};
use crate::renderer::chrome::badge::Pill;
use crate::terminal::layout::Rect;
use crate::terminal::progress::{self, ProgressBar, ProgressColors, ProgressView};
use crate::workspace::TabBarPosition;

/// Width of a character of a label, relative to its line height. The font is
/// proportional: an estimate generous enough not to cut most names.
const CHAR_WIDTH: f32 = 0.55;
/// Thickness of the mark of a group along its tabs, in logical pixels.
const LINE_THICKNESS: f32 = 3.0;
/// Largest share of the room of the tabs the labels of a horizontal bar take.
const LABELS_MAX_SHARE: f32 = 0.5;

/// What the bar shows of a group of tabs.
#[derive(Debug, Clone, PartialEq)]
pub struct BarGroup {
    pub id: Uuid,
    pub name: String,
    pub color: Rgb,
    pub collapsed: bool,
    /// Indices of its tabs in the workspace.
    pub tabs: Range<usize>,
    /// Unseen notifications of its tabs, shown while collapsed.
    pub badge: u32,
    /// The progress in error of one of its tabs, shown while collapsed.
    pub error: Option<(ProgressView, ProgressColors)>,
}

/// The label of a group in the bar.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupSlot {
    pub id: Uuid,
    pub name: String,
    pub color: Rgb,
    pub collapsed: bool,
    pub tabs: Range<usize>,
    pub rect: Rect,
    /// Left edge of the name, and the width it is truncated to.
    pub name_x: f32,
    pub name_width: f32,
    /// Top of the line of the label.
    pub title_y: f32,
    /// The number of tabs of a collapsed group, its left edge and width.
    pub count: Option<(String, f32, f32)>,
    /// Unseen notifications of the tabs of a collapsed group.
    pub pill: Option<Pill>,
    /// Progress in error of a tab of a collapsed group, on the bottom edge.
    pub progress: Option<ProgressBar>,
    /// The mark of the group, along the outer edge of its label.
    pub line: Rect,
    /// Whether the dragged tab joins the group when released.
    pub target: bool,
    /// Size along the bar.
    length: f32,
    badge: u32,
    error: Option<(ProgressView, ProgressColors)>,
}

/// Where a dragged tab goes once released.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabDrop {
    /// To index `to` of the workspace, in the group `group` or in none.
    Place { to: usize, group: Option<Uuid> },
    /// Into a collapsed group, released on its label.
    Join(Uuid),
}

/// One thing along the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Element {
    /// The label of the group at this place of `groups`.
    Label(usize),
    /// The tab at this place of `tabs`.
    Tab(usize),
}

/// The labels of `groups` and the `tabs`, in the order of the bar.
fn elements(tabs: &[TabSlot], groups: &[GroupSlot]) -> Vec<Element> {
    let mut elements: Vec<_> = groups
        .iter()
        .enumerate()
        .map(|(place, group)| ((group.tabs.start, 0), Element::Label(place)))
        .chain(
            tabs.iter()
                .enumerate()
                .map(|(place, tab)| ((tab.index, 1), Element::Tab(place))),
        )
        .collect();
    elements.sort_by_key(|&(key, _)| key);
    elements.into_iter().map(|(_, element)| element).collect()
}

/// The place of the value of `candidates` nearest to `at`, the first one on a tie.
fn nearest<T: Copy>(candidates: &[(f32, T)], at: f32) -> Option<T> {
    candidates
        .iter()
        .min_by(|(a, _), (b, _)| (a - at).abs().total_cmp(&(b - at).abs()))
        .map(|&(_, value)| value)
}

/// Width of `text` in a line `line` pixels high.
fn text_width(text: &str, line: f32) -> f32 {
    (text.chars().count() as f32 * line * CHAR_WIDTH).round()
}

impl TabBarLayout {
    /// Adds the labels of `groups`, hides the tabs of the collapsed ones and lays the
    /// bar out again. To call right after [`TabBarLayout::new`], before what is added to
    /// the tabs.
    pub fn set_groups(&mut self, groups: Vec<BarGroup>) {
        if groups.is_empty() {
            return;
        }
        self.tabs.retain(|tab| {
            !groups
                .iter()
                .any(|group| group.collapsed && group.tabs.contains(&tab.index))
        });
        self.groups = groups.into_iter().map(|group| self.label(group)).collect();
        self.groups.sort_by_key(|group| group.tabs.start);
        let line = self.metrics.bar_height();
        let chevron = (line * CHEVRON_SHARE).floor();
        let buttons = 2.0 * line + chevron;
        let shown = self.tabs.len();
        if self.vertical() {
            let rows = (shown + self.groups.len()).max(1) as f32;
            self.tab_height = ((self.rect.height - buttons) / rows)
                .min(line)
                .max(0.0)
                .floor();
            for group in &mut self.groups {
                group.length = self.tab_height;
            }
        } else {
            let room = (self.rect.width - buttons).max(0.0);
            let wanted: f32 = self.groups.iter().map(|group| group.length).sum();
            let most = if shown == 0 {
                room
            } else {
                room * LABELS_MAX_SHARE
            };
            if wanted > most {
                for group in &mut self.groups {
                    group.length = (group.length * most / wanted).floor();
                }
            }
            let labels: f32 = self.groups.iter().map(|group| group.length).sum();
            self.tab_width = ((room - labels) / shown.max(1) as f32)
                .min(TAB_MAX_WIDTH * self.metrics.scale)
                .max(0.0)
                .floor();
        }

        let mut start = self.start();
        for element in elements(&self.tabs, &self.groups) {
            match element {
                Element::Label(place) => {
                    self.place_label(place, start);
                    start += self.groups[place].length;
                }
                Element::Tab(place) => {
                    let tab = &self.tabs[place];
                    let index = tab.index;
                    let group = self.groups.iter().find(|group| group.tabs.contains(&index));
                    let slot = self.slot(start, tab.title.clone(), tab.active, tab.badge);
                    let line = group.map(|group| (self.line_along(slot.rect), group.color));
                    let group = group.map(|group| group.id);
                    self.tabs[place] = TabSlot {
                        index,
                        group,
                        line,
                        ..slot
                    };
                    start += self.step();
                }
            }
        }
        let size = (self.new_tab.width, self.new_tab.height);
        self.place_buttons(start, size, chevron);
    }

    /// The label of `group`, not placed yet, with the size it asks along the bar.
    fn label(&self, group: BarGroup) -> GroupSlot {
        let line = self.metrics.line_height;
        let padding = self.metrics.padding();
        let mut length = 2.0 * padding + text_width(&group.name, line);
        if group.collapsed {
            length += padding / 2.0 + text_width(&group.tabs.len().to_string(), line);
            if let Some(pill) = Pill::new(group.badge, 0.0, 0.0, self.metrics) {
                length += pill.room(self.metrics);
            }
        }
        GroupSlot {
            id: group.id,
            name: group.name,
            color: group.color,
            collapsed: group.collapsed,
            tabs: group.tabs,
            rect: self.rect,
            name_x: 0.0,
            name_width: 0.0,
            title_y: 0.0,
            count: None,
            pill: None,
            progress: None,
            line: self.rect,
            target: false,
            length: length.min(TAB_MAX_WIDTH * self.metrics.scale).round(),
            badge: group.badge,
            error: group.error,
        }
    }

    /// Lays the label `place` out at `start` along the bar.
    fn place_label(&mut self, place: usize, start: f32) {
        let (x, y) = self.at(start);
        let line = self.metrics.line_height;
        let padding = self.metrics.padding();
        let group = &self.groups[place];
        let (width, height) = if self.vertical() {
            (self.tab_width, group.length)
        } else {
            (group.length, self.tab_height)
        };
        let rect = Rect {
            x,
            y,
            width,
            height,
        };
        let title_y = y + ((height - line) / 2.0).round();
        let right = x + width - padding / 2.0;
        let pill = group
            .collapsed
            .then(|| Pill::new(group.badge, right, title_y, self.metrics))
            .flatten();
        let end = pill
            .as_ref()
            .map_or(x + width - padding, |pill| pill.rect.x - padding / 2.0);
        let count = group.collapsed.then(|| group.tabs.len().to_string());
        let count_room = count
            .as_ref()
            .map_or(0.0, |count| text_width(count, line) + padding / 2.0);
        let name_x = x + padding;
        let name_width = text_width(&group.name, line)
            .min(end - name_x - count_room)
            .max(0.0);
        let count = count.and_then(|count| {
            let count_x = name_x + name_width + padding / 2.0;
            let count_width = (end - count_x).min(text_width(&count, line));
            (count_width > 0.0).then_some((count, count_x, count_width))
        });
        let thickness = progress::bar_thickness(self.metrics.scale);
        let progress = group
            .error
            .filter(|_| group.collapsed)
            .map(|(view, colors)| {
                ProgressBar::along_bottom(self.progress_area(rect, true), thickness, view, colors)
            });
        let line = self.line_along(rect);
        let group = &mut self.groups[place];
        group.rect = rect;
        group.title_y = title_y;
        group.name_x = name_x;
        group.name_width = name_width;
        group.count = count;
        group.pill = pill;
        group.progress = progress;
        group.line = line;
    }

    /// The mark of a group along the edge of `rect`: the bottom one along a horizontal
    /// bar, where the title bar of the desktop cannot hide it, else the outer one of the
    /// window.
    pub(super) fn line_along(&self, rect: Rect) -> Rect {
        let thickness = self.line_thickness();
        match self.position {
            TabBarPosition::Top | TabBarPosition::Bottom => Rect {
                y: rect.y + rect.height - thickness,
                height: thickness,
                ..rect
            },
            TabBarPosition::Left => Rect {
                width: thickness,
                ..rect
            },
            TabBarPosition::Right => Rect {
                x: rect.x + rect.width - thickness,
                width: thickness,
                ..rect
            },
        }
    }

    fn line_thickness(&self) -> f32 {
        (LINE_THICKNESS * self.metrics.scale).round()
    }

    /// The part of `rect` whose bottom edge shows a progress: the mark of a group along
    /// that edge, if `marked`, stays under it.
    pub(super) fn progress_area(&self, rect: Rect, marked: bool) -> Rect {
        if marked && !self.vertical() {
            Rect {
                height: rect.height - self.line_thickness(),
                ..rect
            }
        } else {
            rect
        }
    }

    /// [`elements`] without the comparisons, which are last and stay where they are.
    fn movable_elements(&self) -> Vec<Element> {
        let mut elements = elements(&self.tabs, &self.groups);
        elements.retain(
            |&element| !matches!(element, Element::Tab(place) if self.tabs[place].index >= self.count),
        );
        elements
    }

    /// Size of `element` along the bar.
    fn length(&self, element: Element) -> f32 {
        match element {
            Element::Label(place) => self.groups[place].length,
            Element::Tab(_) => self.step(),
        }
    }

    /// Where each of `elements` starts along the bar, then where the last one ends.
    fn starts(&self, elements: &[Element]) -> Vec<f32> {
        let mut start = self.start();
        let mut starts = vec![start];
        for &element in elements {
            start += self.length(element);
            starts.push(start);
        }
        starts
    }

    /// Places `elements` one after the other, leaving `room` pixels before the one of
    /// rank `gap`.
    fn flow(&mut self, elements: &[Element], gap: Option<usize>, room: f32) {
        let mut start = self.start();
        for (rank, &element) in elements.iter().enumerate() {
            if gap == Some(rank) {
                start += room;
            }
            self.place(element, start);
            start += self.length(element);
        }
    }

    /// Moves `element` to `start` along the bar.
    fn place(&mut self, element: Element, start: f32) {
        match element {
            Element::Label(place) => self.place_label(place, start),
            Element::Tab(place) => {
                let slot = self.moved(start, self.tabs[place].clone());
                self.tabs[place] = slot;
            }
        }
    }

    /// The tab of workspace index `from` dragged with its start along the bar at
    /// `start`: it follows the mouse while the others move to the places they take once
    /// it is dropped. Returns where it goes; it is last in `tabs`, so it is drawn over
    /// the others.
    pub fn dragged(&mut self, from: usize, start: f32) -> TabDrop {
        let Some(place) = self.tabs.iter().position(|tab| tab.index == from) else {
            return TabDrop::Place {
                to: from,
                group: None,
            };
        };
        let moving = self.tabs.remove(place);
        let own = moving.group;
        let alone = self
            .groups
            .iter()
            .any(|group| Some(group.id) == own && group.tabs.len() == 1);
        // The label of a group goes with its only tab.
        if alone {
            self.groups.retain(|group| Some(group.id) != own);
        }
        let others = self.movable_elements();
        let starts = self.starts(&others);
        let start = start.clamp(self.start(), starts.last().copied().unwrap_or(0.0));
        let mut candidates: Vec<(f32, (usize, Option<Uuid>))> = starts
            .iter()
            .enumerate()
            .map(|(gap, &at)| (at, (gap, None)))
            .collect();
        for (rank, &element) in others.iter().enumerate() {
            if let Element::Label(label) = element {
                let group = &self.groups[label];
                if group.collapsed {
                    let at = starts[rank] + group.length / 2.0;
                    candidates.push((at, (rank, Some(group.id))));
                }
            }
        }
        let (gap, join) = nearest(&candidates, start).unwrap_or((0, None));
        let drop = match join {
            Some(id) => TabDrop::Join(id),
            None => self.drop_at(&others, gap, from, own, alone),
        };

        let step = self.step();
        match drop {
            TabDrop::Join(id) => {
                self.flow(&others, None, 0.0);
                for group in &mut self.groups {
                    group.target = group.id == id;
                }
            }
            TabDrop::Place { .. } => self.flow(&others, Some(gap), step),
        }
        let color = match drop {
            TabDrop::Join(id)
            | TabDrop::Place {
                group: Some(id), ..
            } => self
                .groups
                .iter()
                .find(|group| group.id == id)
                .map(|group| group.color)
                // The group which goes with its tab has no label left.
                .or(moving.line.map(|(_, color)| color)),
            TabDrop::Place { group: None, .. } => None,
        };
        let mut moved = self.moved(start, moving);
        moved.line = color.map(|color| (self.line_along(moved.rect), color));
        // The mark it takes or loses moves its progress.
        let area = self.progress_area(moved.rect, moved.line.is_some());
        moved.progress = moved
            .progress
            .map(|bar| ProgressBar::along_bottom(area, bar.rect.height, bar.view, bar.colors));
        self.tabs.push(moved);
        self.lifted = true;
        drop
    }

    /// Where the tab of index `from`, of the group `own` which holds no other tab when
    /// `alone`, goes when dropped before the element of rank `gap` of `others`.
    fn drop_at(
        &self,
        others: &[Element],
        gap: usize,
        from: usize,
        own: Option<Uuid>,
        alone: bool,
    ) -> TabDrop {
        let before = gap.checked_sub(1).map(|rank| others[rank]);
        // Number of tabs before the gap, the dragged one aside.
        let count = |end: usize| end - usize::from(from < end);
        let to = match before {
            None => 0,
            Some(Element::Tab(place)) => count(self.tabs[place].index + 1),
            Some(Element::Label(place)) => {
                let group = &self.groups[place];
                count(if group.collapsed {
                    group.tabs.end
                } else {
                    group.tabs.start
                })
            }
        };
        let tab_group = |element: Option<Element>| match element {
            Some(Element::Tab(place)) => self.tabs[place].group,
            _ => None,
        };
        let previous = tab_group(before);
        let next = tab_group(others.get(gap).copied());
        let opened = match before {
            Some(Element::Label(place)) if !self.groups[place].collapsed => {
                Some(self.groups[place].id)
            }
            _ => None,
        };
        let group = opened
            .or_else(|| previous.filter(|_| previous == next))
            .or_else(|| own.filter(|_| alone || previous == own || next == own));
        TabDrop::Place { to, group }
    }

    /// The group `id` dragged by its label, whose start along the bar is at `start`: it
    /// follows the mouse with its tabs while the others make room. Returns the index of
    /// the tab it goes before, the number of tabs for the end.
    pub fn dragged_group(&mut self, id: Uuid, start: f32) -> Option<usize> {
        let range = self
            .groups
            .iter()
            .find(|group| group.id == id)?
            .tabs
            .clone();
        let (block, others): (Vec<_>, Vec<_>) =
            self.movable_elements()
                .into_iter()
                .partition(|&element| match element {
                    Element::Label(place) => self.groups[place].id == id,
                    Element::Tab(place) => range.contains(&self.tabs[place].index),
                });
        let starts = self.starts(&others);
        let length: f32 = block.iter().map(|&element| self.length(element)).sum();
        let start = start.clamp(self.start(), starts.last().copied().unwrap_or(0.0));
        // A group goes between groups and tabs of none, never inside a group.
        let mut candidates: Vec<(f32, (usize, usize))> = others
            .iter()
            .enumerate()
            .filter_map(|(rank, &element)| {
                let index = match element {
                    Element::Label(place) => self.groups[place].tabs.start,
                    Element::Tab(place) if self.tabs[place].group.is_none() => {
                        self.tabs[place].index
                    }
                    Element::Tab(_) => return None,
                };
                Some((starts[rank], (rank, index)))
            })
            .collect();
        candidates.push((
            starts.last().copied().unwrap_or(0.0),
            (others.len(), self.count),
        ));
        let (gap, before) = nearest(&candidates, start)?;
        self.flow(&others, Some(gap), length);
        let mut at = start;
        for &element in &block {
            self.place(element, at);
            at += self.length(element);
        }
        self.lifted_group = Some(id);
        Some(before)
    }

    /// Where a tab coming from another window can go: the places along the bar, each
    /// with the index of the workspace it stands for.
    // Used where a tab can be dropped on another window: X11.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn gaps(&self) -> Vec<(f32, usize)> {
        let elements = self.movable_elements();
        let starts = self.starts(&elements);
        let mut gaps: Vec<_> = elements
            .iter()
            .zip(&starts)
            .filter_map(|(&element, &at)| match element {
                Element::Label(place) => Some((at, self.groups[place].tabs.start)),
                // Before the first tab of a group is inside it: its label stands for
                // the place before the group.
                Element::Tab(place) => {
                    let index = self.tabs[place].index;
                    let first = self.groups.iter().any(|group| group.tabs.start == index);
                    (!first).then_some((at, index))
                }
            })
            .collect();
        gaps.push((starts.last().copied().unwrap_or(0.0), self.count));
        gaps
    }

    /// Index a tab dropped at `along` the bar takes: the one of the nearest of
    /// [`Self::gaps`].
    // Used where a tab can be dropped on another window: X11.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn insertion_index(&self, along: f32) -> usize {
        nearest(&self.gaps(), along).unwrap_or(self.count)
    }
}

#[cfg(test)]
mod tests;
