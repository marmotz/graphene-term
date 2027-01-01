//! Tab bar (pure, no GPU access): where the settings button, each tab, its close button
//! and the new tab button sit, which one the mouse is over, and where a dragged tab
//! lands.
//!
//! The bar is always shown: its first slot, a settings icon, opens the settings window. It
//! sits on the edge the configuration picks. Along the top or bottom edge, tabs share its width equally,
//! up to a maximum width; along the left or right edge, they are stacked, one text line
//! high each, in a bar as wide as that maximum. Titles are truncated by the interface
//! text. The tabs of a group follow its label (see [`groups`]).

mod groups;

use alacritty_terminal::vte::ansi::Rgb;
use uuid::Uuid;

pub use self::groups::{BarGroup, GroupSlot, TabDrop};

use super::badge::{Pill, lock_before};
use super::tab_icon::TabIcon;
use crate::terminal::layout::Rect;
use crate::terminal::progress::{self, ProgressBar, ProgressColors, ProgressView};
use crate::workspace::TabBarPosition;

/// Widest a tab gets, in logical pixels: also the width of a side bar.
const TAB_MAX_WIDTH: f32 = 220.0;
/// Space above and below the tab titles, in logical pixels.
const VERTICAL_PADDING: f32 = 6.0;
/// Space before the title and around the close button, in logical pixels.
const HORIZONTAL_PADDING: f32 = 10.0;
/// Largest share of the window width a side bar takes.
const SIDE_BAR_MAX_SHARE: f32 = 1.0 / 3.0;

/// Sizes of the interface the bar is laid out with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UiMetrics {
    /// Line height of the interface font, in physical pixels.
    pub line_height: f32,
    /// Scale factor of the window.
    pub scale: f32,
}

impl UiMetrics {
    /// Height of the bar: a line of interface text and its padding.
    pub fn bar_height(self) -> f32 {
        (self.line_height + 2.0 * VERTICAL_PADDING * self.scale).round()
    }

    /// Space before a title and around a close button, in pixels.
    pub fn padding(self) -> f32 {
        HORIZONTAL_PADDING * self.scale
    }
}

/// Side of the icons before a title, the tmux one and the tab icon, as a share of a
/// line.
const ICON_SHARE: f32 = 0.6;

/// Size of the chevron along the bar, as a share of a line.
const CHEVRON_SHARE: f32 = 0.7;

/// Whether a left click on a tab, `clicks` being its rank in its series (see
/// [`crate::search::selection::ClickTracker`]), opens the tab's rename box rather than grabbing
/// the tab: the second click of a double click.
pub fn opens_rename(clicks: u8) -> bool {
    clicks == 2
}

/// Size of the bar across its edge, in pixels: its height along the top or bottom edge,
/// its width along a side of a window `window_width` pixels wide.
pub fn thickness(position: TabBarPosition, window_width: f32, metrics: UiMetrics) -> f32 {
    if position.is_vertical() {
        (TAB_MAX_WIDTH * metrics.scale)
            .min(window_width * SIDE_BAR_MAX_SHARE)
            .max(0.0)
            .floor()
    } else {
        metrics.bar_height()
    }
}

/// What the mouse is over in the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabBarHit {
    /// The settings button, first in the bar.
    Settings,
    /// The tab of this index in the workspace.
    Tab(usize),
    Close(usize),
    /// The comparison tab of this index, after those of the workspace.
    Comparison(usize),
    CloseComparison(usize),
    /// The label of a group of tabs.
    Group(Uuid),
    NewTab,
    /// The chevron next to the `+` button.
    NewTabMenu,
}

/// One tab of the bar.
#[derive(Debug, Clone, PartialEq)]
pub struct TabSlot {
    /// Its index among the tabs of the workspace.
    pub index: usize,
    /// The group of the tab.
    pub group: Option<Uuid>,
    /// The mark of its group, along the outer edge of the tab, and its color.
    pub line: Option<(Rect, Rgb)>,
    pub rect: Rect,
    pub title: String,
    /// Left edge of the title, in pixels.
    pub title_x: f32,
    /// Top of the title line, in pixels.
    pub title_y: f32,
    /// Width the title is truncated to.
    pub title_width: f32,
    /// Square close button, at the right end of the tab.
    pub close: Rect,
    pub active: bool,
    /// Whether the mouse is over the close button.
    pub close_hovered: bool,
    /// Unseen notifications of the panes of the tab.
    pub badge: u32,
    /// The badge counting them, before the close button; `None` at 0.
    pub pill: Option<Pill>,
    /// Progress of the tab's active pane, on the tab's bottom edge.
    pub progress: Option<ProgressBar>,
    /// The icon of a tmux tab, before its title; `None` for a local tab.
    pub tmux_icon: Option<Rect>,
    /// The icon of the tab, before its title, after the tmux one.
    pub icon: Option<(TabIcon, Rect)>,
    /// The lock before the title of a tab holding a private pane.
    pub private: Option<Rect>,
    /// The color of the tab, tinting its background.
    pub color: Option<Rgb>,
}

impl TabSlot {
    /// Puts the lock of a private tab before the title.
    fn add_lock(&mut self, metrics: UiMetrics) {
        let middle = self.rect.y + self.rect.height / 2.0;
        let (lock, room) = lock_before(self.title_x, self.title_width, middle, metrics);
        self.private = Some(lock);
        self.title_x += room;
        self.title_width -= room;
    }

    /// Puts the tmux icon before the title.
    fn add_tmux_icon(&mut self, metrics: UiMetrics) {
        self.tmux_icon = Some(self.icon_room(metrics));
    }

    /// Puts the icon of the tab before the title.
    fn add_icon(&mut self, icon: TabIcon, metrics: UiMetrics) {
        self.icon = Some((icon, self.icon_room(metrics)));
    }

    /// The square of an icon before the title, which gives it its room. A tab too narrow
    /// for both has an empty one: no icon is drawn over its button.
    fn icon_room(&mut self, metrics: UiMetrics) -> Rect {
        let side = (metrics.line_height * ICON_SHARE).round();
        let room = side + (metrics.padding() / 2.0).round();
        let shown = if room <= self.title_width { side } else { 0.0 };
        let rect = Rect {
            x: self.title_x.round(),
            y: self.rect.y + ((self.rect.height - side) / 2.0).round(),
            width: shown,
            height: shown,
        };
        if shown > 0.0 {
            self.title_x += room;
            self.title_width -= room;
        }
        rect
    }
}

/// The bar on its edge of the window, in pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct TabBarLayout {
    pub rect: Rect,
    /// The settings button: a square icon before the tabs, as big as the `+` button.
    pub settings: Rect,
    /// Whether the mouse is over the settings button.
    pub settings_hovered: bool,
    /// The tabs shown, in order, without those of the collapsed groups; while one is
    /// dragged, see [`TabBarLayout::dragged`].
    pub tabs: Vec<TabSlot>,
    /// The labels of the groups, see [`TabBarLayout::set_groups`].
    pub groups: Vec<GroupSlot>,
    /// `+` button after the last tab.
    pub new_tab: Rect,
    /// Whether the mouse is over the `+` button.
    pub new_tab_hovered: bool,
    /// Chevron after the `+` button, under it in a side bar: the menu of the profiles
    /// and the layouts.
    pub new_tab_menu: Rect,
    /// Whether the mouse is over the chevron.
    pub new_tab_menu_hovered: bool,
    /// Whether the last tab of `tabs` is dragged, drawn over the others.
    pub lifted: bool,
    /// The group dragged by its label, drawn over the others.
    pub lifted_group: Option<Uuid>,
    /// Width of every tab.
    pub tab_width: f32,
    /// Height of every tab.
    pub tab_height: f32,
    position: TabBarPosition,
    /// Number of tabs of the workspace, hidden ones included: the slots after them are
    /// comparisons, which are not moved.
    count: usize,
    metrics: UiMetrics,
}

impl TabBarLayout {
    /// Lays out the tabs titled `titles`, tab `active` shown, on the `position` edge of
    /// `window`: side by side with equal widths up to the maximum, or stacked one line
    /// high each, shrunk to fit the window, then the `+` button.
    pub fn new(
        window: Rect,
        position: TabBarPosition,
        titles: &[String],
        active: usize,
        metrics: UiMetrics,
    ) -> Self {
        let thickness = thickness(position, window.width, metrics);
        let line = metrics.bar_height();
        let count = titles.len().max(1) as f32;
        // The settings button and the `+` button take a line each, the chevron less.
        let chevron = (line * CHEVRON_SHARE).floor();
        let buttons = 2.0 * line + chevron;
        let rect = match position {
            TabBarPosition::Top => Rect {
                height: thickness,
                ..window
            },
            TabBarPosition::Bottom => Rect {
                y: window.y + window.height - thickness,
                height: thickness,
                ..window
            },
            TabBarPosition::Left => Rect {
                width: thickness,
                ..window
            },
            TabBarPosition::Right => Rect {
                x: window.x + window.width - thickness,
                width: thickness,
                ..window
            },
        };
        let vertical = position.is_vertical();
        let (tab_width, tab_height, new_tab_size) = if vertical {
            let tab_height = ((rect.height - buttons) / count).min(line).max(0.0).floor();
            (rect.width, tab_height, (rect.width, line))
        } else {
            let tab_width = ((rect.width - buttons) / count)
                .min(TAB_MAX_WIDTH * metrics.scale)
                .max(0.0)
                .floor();
            (tab_width, rect.height, (line, rect.height))
        };
        let mut layout = Self {
            rect,
            settings: Rect {
                width: new_tab_size.0,
                height: new_tab_size.1,
                ..rect
            },
            settings_hovered: false,
            tabs: Vec::with_capacity(titles.len()),
            groups: Vec::new(),
            new_tab: rect,
            new_tab_hovered: false,
            new_tab_menu: rect,
            new_tab_menu_hovered: false,
            lifted: false,
            lifted_group: None,
            tab_width,
            tab_height,
            position,
            count: titles.len(),
            metrics,
        };
        layout.place_buttons(layout.slot_start(titles.len()), new_tab_size, chevron);
        for (index, title) in titles.iter().enumerate() {
            let slot = layout.slot(layout.slot_start(index), title.clone(), index == active, 0);
            layout.tabs.push(TabSlot { index, ..slot });
        }
        layout
    }

    /// Makes the last `comparisons` slots comparison tabs. To call right after
    /// [`TabBarLayout::new`].
    pub fn set_comparisons(&mut self, comparisons: usize) {
        self.count = self.count.saturating_sub(comparisons);
    }

    /// Puts the `+` button of `size` at `start` along the bar, then the chevron,
    /// `chevron` long.
    fn place_buttons(&mut self, start: f32, size: (f32, f32), chevron: f32) {
        let (x, y) = self.at(start);
        self.new_tab = Rect {
            x,
            y,
            width: size.0,
            height: size.1,
        };
        self.new_tab_menu = if self.vertical() {
            Rect {
                y: y + size.1,
                height: chevron,
                ..self.new_tab
            }
        } else {
            Rect {
                x: x + size.0,
                width: chevron,
                ..self.new_tab
            }
        };
    }

    fn vertical(&self) -> bool {
        self.position.is_vertical()
    }

    /// The tab of index `index` in the workspace, `None` when it is hidden.
    pub fn tab(&self, index: usize) -> Option<&TabSlot> {
        self.tabs.iter().find(|tab| tab.index == index)
    }

    /// The slot of the comparison tab `index`.
    pub fn comparison(&self, index: usize) -> Option<&TabSlot> {
        self.tab(self.count + index)
    }

    /// [`Self::tab`], to change it.
    pub fn tab_mut(&mut self, index: usize) -> Option<&mut TabSlot> {
        self.tabs.iter_mut().find(|tab| tab.index == index)
    }

    /// Coordinate of the pixel `(x, y)` along the bar: `x` side by side, `y` stacked.
    pub fn along(&self, x: f32, y: f32) -> f32 {
        if self.vertical() { y } else { x }
    }

    /// Size of a tab along the bar.
    fn step(&self) -> f32 {
        if self.vertical() {
            self.tab_height
        } else {
            self.tab_width
        }
    }

    /// Start of the tabs along the bar, after the settings button.
    fn start(&self) -> f32 {
        self.along(self.rect.x, self.rect.y) + self.along(self.settings.width, self.settings.height)
    }

    /// Start of slot `index` along the bar.
    fn slot_start(&self, index: usize) -> f32 {
        self.start() + index as f32 * self.step()
    }

    /// Top-left corner of a tab starting at `start` along the bar.
    fn at(&self, start: f32) -> (f32, f32) {
        if self.vertical() {
            (self.rect.x, start)
        } else {
            (start, self.rect.y)
        }
    }

    /// Counts the unseen notifications of each tab, in the order of the workspace, in
    /// its badge: the title gives the pill its room. A missing count is 0.
    pub fn set_badges(&mut self, badges: &[u32]) {
        let tabs = std::mem::take(&mut self.tabs);
        self.tabs = tabs
            .into_iter()
            .map(|tab| {
                let badge = badges.get(tab.index).copied().unwrap_or(0);
                let start = self.along(tab.rect.x, tab.rect.y);
                self.moved(start, TabSlot { badge, ..tab })
            })
            .collect();
    }

    /// Marks the tabs of tmux, those `true` in the order of the workspace, with an icon:
    /// the title gives it its room.
    pub fn set_tmux(&mut self, tmux: &[bool]) {
        for tab in &mut self.tabs {
            if tmux.get(tab.index) == Some(&true) {
                tab.add_tmux_icon(self.metrics);
            }
        }
    }

    /// Shows the icon of each tab, in the order of the workspace, before its title
    /// (`None`: none). To call after [`TabBarLayout::set_tmux`].
    pub fn set_icons(&mut self, icons: &[Option<TabIcon>]) {
        for tab in &mut self.tabs {
            if let Some(Some(icon)) = icons.get(tab.index) {
                tab.add_icon(*icon, self.metrics);
            }
        }
    }

    /// Marks the tabs holding a private pane, those `true` in the order of the
    /// workspace, with a lock: the title gives it its room. To call after
    /// [`TabBarLayout::set_icons`].
    pub fn set_private(&mut self, private: &[bool]) {
        for tab in &mut self.tabs {
            if private.get(tab.index) == Some(&true) {
                tab.add_lock(self.metrics);
            }
        }
    }

    /// Gives each tab, in the order of the workspace, its color from `colors` (`None`:
    /// the default look).
    pub fn set_colors(&mut self, colors: &[Option<Rgb>]) {
        for tab in &mut self.tabs {
            tab.color = colors.get(tab.index).copied().flatten();
        }
    }

    /// Shows on each tab, in the order of the workspace, its progress from `progress` (`None`: no bar), on
    /// its bottom edge, along a horizontal bar as along a side one. Along a horizontal one,
    /// it is above the mark of a group.
    pub fn set_progress(&mut self, progress: &[Option<ProgressView>], colors: ProgressColors) {
        let thickness = progress::bar_thickness(self.metrics.scale);
        let areas: Vec<_> = self
            .tabs
            .iter()
            .map(|tab| self.progress_area(tab.rect, tab.line.is_some()))
            .collect();
        for (tab, area) in self.tabs.iter_mut().zip(areas) {
            let view = progress.get(tab.index).copied().flatten();
            tab.progress =
                view.map(|view| ProgressBar::along_bottom(area, thickness, view, colors));
        }
    }

    /// `tab` laid out again starting at `start` along the bar, with its progress.
    fn moved(&self, start: f32, tab: TabSlot) -> TabSlot {
        let slot = self.slot(start, tab.title, tab.active, tab.badge);
        let area = self.progress_area(slot.rect, tab.line.is_some());
        let progress = tab
            .progress
            .map(|bar| ProgressBar::along_bottom(area, bar.rect.height, bar.view, bar.colors));
        let mut slot = TabSlot {
            progress,
            color: tab.color,
            index: tab.index,
            group: tab.group,
            line: tab
                .line
                .map(|(_, color)| (self.line_along(slot.rect), color)),
            ..slot
        };
        if tab.tmux_icon.is_some() {
            slot.add_tmux_icon(self.metrics);
        }
        if let Some((icon, _)) = tab.icon {
            slot.add_icon(icon, self.metrics);
        }
        if tab.private.is_some() {
            slot.add_lock(self.metrics);
        }
        slot
    }

    /// The tab of `title` starting at `start` along the bar, with `badge` unseen
    /// notifications.
    fn slot(&self, start: f32, title: String, active: bool, badge: u32) -> TabSlot {
        let (x, y) = self.at(start);
        let (width, height) = (self.tab_width, self.tab_height);
        let padding = self.metrics.padding();
        let side = self.metrics.line_height.min(width).min(height);
        let close = Rect {
            x: x + width - padding / 2.0 - side,
            y: y + ((height - side) / 2.0).round(),
            width: side,
            height: side,
        };
        let title_x = x + padding;
        let title_y = y + ((height - self.metrics.line_height) / 2.0).round();
        let pill = Pill::new(badge, close.x, title_y, self.metrics);
        let room = pill.as_ref().map_or(0.0, |pill| pill.room(self.metrics));
        TabSlot {
            index: 0,
            group: None,
            line: None,
            rect: Rect {
                x,
                y,
                width,
                height,
            },
            title,
            title_x,
            title_y,
            title_width: (close.x - padding / 2.0 - room - title_x).max(0.0),
            close,
            active,
            close_hovered: false,
            badge,
            pill,
            progress: None,
            tmux_icon: None,
            icon: None,
            private: None,
            color: None,
        }
    }

    /// What is under the pixel `(x, y)`: a tab's close button before the tab itself.
    pub fn hit(&self, x: f32, y: f32) -> Option<TabBarHit> {
        if !self.rect.contains(x, y) {
            return None;
        }
        if self.settings.contains(x, y) {
            return Some(TabBarHit::Settings);
        }
        if self.new_tab.contains(x, y) {
            return Some(TabBarHit::NewTab);
        }
        if self.new_tab_menu.contains(x, y) {
            return Some(TabBarHit::NewTabMenu);
        }
        if let Some(group) = self.groups.iter().find(|group| group.rect.contains(x, y)) {
            return Some(TabBarHit::Group(group.id));
        }
        self.tabs.iter().find_map(|tab| {
            let comparison = tab.index.checked_sub(self.count);
            if tab.close.contains(x, y) {
                Some(comparison.map_or(TabBarHit::Close(tab.index), TabBarHit::CloseComparison))
            } else if tab.rect.contains(x, y) {
                Some(comparison.map_or(TabBarHit::Tab(tab.index), TabBarHit::Comparison))
            } else {
                None
            }
        })
    }
}

#[cfg(test)]
mod tests;
