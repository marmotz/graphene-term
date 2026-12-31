//! Tab bar (pure, no GPU access): where the settings button, each tab, its close button
//! and the new tab button sit, which one the mouse is over, and where a dragged tab
//! lands.
//!
//! The bar is always shown: its first slot, a settings icon, opens the settings window. It
//! sits on the edge the configuration picks. Along the top or bottom edge, tabs share its width equally,
//! up to a maximum width; along the left or right edge, they are stacked, one text line
//! high each, in a bar as wide as that maximum. Titles are truncated by the interface
//! text.

use alacritty_terminal::vte::ansi::Rgb;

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
    Tab(usize),
    Close(usize),
    NewTab,
    /// The chevron next to the `+` button.
    NewTabMenu,
}

/// One tab of the bar.
#[derive(Debug, Clone, PartialEq)]
pub struct TabSlot {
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
    /// Tabs in order; while one is dragged, see [`TabBarLayout::dragged`].
    pub tabs: Vec<TabSlot>,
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
    /// Width of every tab.
    pub tab_width: f32,
    /// Height of every tab.
    pub tab_height: f32,
    /// Whether the tabs are stacked (left or right edge) rather than side by side.
    vertical: bool,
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
            new_tab: rect,
            new_tab_hovered: false,
            new_tab_menu: rect,
            new_tab_menu_hovered: false,
            lifted: false,
            tab_width,
            tab_height,
            vertical,
            metrics,
        };
        let (x, y) = layout.at(layout.slot_start(titles.len()));
        layout.new_tab = Rect {
            x,
            y,
            width: new_tab_size.0,
            height: new_tab_size.1,
        };
        layout.new_tab_menu = if vertical {
            Rect {
                y: y + new_tab_size.1,
                height: chevron,
                ..layout.new_tab
            }
        } else {
            Rect {
                x: x + new_tab_size.0,
                width: chevron,
                ..layout.new_tab
            }
        };
        for (index, title) in titles.iter().enumerate() {
            let slot = layout.slot(layout.slot_start(index), title.clone(), index == active, 0);
            layout.tabs.push(slot);
        }
        layout
    }

    /// Coordinate of the pixel `(x, y)` along the bar: `x` side by side, `y` stacked.
    pub fn along(&self, x: f32, y: f32) -> f32 {
        if self.vertical { y } else { x }
    }

    /// Size of a tab along the bar.
    fn step(&self) -> f32 {
        if self.vertical {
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
        if self.vertical {
            (self.rect.x, start)
        } else {
            (start, self.rect.y)
        }
    }

    /// Counts the unseen notifications of each tab, in order, in its badge: the title
    /// gives the pill its room. A missing count is 0.
    pub fn set_badges(&mut self, badges: &[u32]) {
        let tabs = std::mem::take(&mut self.tabs);
        self.tabs = tabs
            .into_iter()
            .enumerate()
            .map(|(index, tab)| {
                let badge = badges.get(index).copied().unwrap_or(0);
                self.moved(self.slot_start(index), TabSlot { badge, ..tab })
            })
            .collect();
    }

    /// Marks the tabs of tmux, those `true` in order, with an icon: the title gives it its
    /// room.
    pub fn set_tmux(&mut self, tmux: &[bool]) {
        for (tab, _) in self.tabs.iter_mut().zip(tmux).filter(|(_, tmux)| **tmux) {
            tab.add_tmux_icon(self.metrics);
        }
    }

    /// Shows the icon of each tab, in order, before its title (`None`: none). To call
    /// after [`TabBarLayout::set_tmux`].
    pub fn set_icons(&mut self, icons: &[Option<TabIcon>]) {
        for (tab, icon) in self.tabs.iter_mut().zip(icons) {
            if let Some(icon) = icon {
                tab.add_icon(*icon, self.metrics);
            }
        }
    }

    /// Marks the tabs holding a private pane, those `true` in order, with a lock: the
    /// title gives it its room. To call after [`TabBarLayout::set_icons`].
    pub fn set_private(&mut self, private: &[bool]) {
        for (tab, _) in self
            .tabs
            .iter_mut()
            .zip(private)
            .filter(|(_, private)| **private)
        {
            tab.add_lock(self.metrics);
        }
    }

    /// Gives each tab, in order, its color from `colors` (`None`: the default look).
    pub fn set_colors(&mut self, colors: &[Option<Rgb>]) {
        for (tab, color) in self.tabs.iter_mut().zip(colors) {
            tab.color = *color;
        }
    }

    /// Shows on each tab, in order, its progress from `progress` (`None`: no bar), on
    /// its bottom edge, along a horizontal bar as along a side one.
    pub fn set_progress(&mut self, progress: &[Option<ProgressView>], colors: ProgressColors) {
        let thickness = progress::bar_thickness(self.metrics.scale);
        for (tab, view) in self.tabs.iter_mut().zip(progress) {
            tab.progress =
                view.map(|view| ProgressBar::along_bottom(tab.rect, thickness, view, colors));
        }
    }

    /// `tab` laid out again starting at `start` along the bar, with its progress.
    fn moved(&self, start: f32, tab: TabSlot) -> TabSlot {
        let slot = self.slot(start, tab.title, tab.active, tab.badge);
        let progress = tab
            .progress
            .map(|bar| ProgressBar::along_bottom(slot.rect, bar.rect.height, bar.view, bar.colors));
        let mut slot = TabSlot {
            progress,
            color: tab.color,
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
        self.tabs.iter().enumerate().find_map(|(index, tab)| {
            if tab.close.contains(x, y) {
                Some(TabBarHit::Close(index))
            } else if tab.rect.contains(x, y) {
                Some(TabBarHit::Tab(index))
            } else {
                None
            }
        })
    }

    /// Slot a dragged tab whose center is at `center` along the bar lands in.
    pub fn drop_index(&self, center: f32) -> usize {
        let last = self.tabs.len().saturating_sub(1);
        if self.step() <= 0.0 {
            return 0;
        }
        (((center - self.start()) / self.step()).floor().max(0.0) as usize).min(last)
    }

    /// Rank a tab dropped at `along` the bar takes, see [`insertion_rank`].
    // Used where a tab can be dropped on another window: X11.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn insertion_index(&self, along: f32) -> usize {
        insertion_rank(along, self.start(), self.step(), self.tabs.len())
    }

    /// Where the first tab starts along the bar, the size of a tab there, and whether
    /// the bar is vertical.
    // Used where a tab can be dropped on another window: X11.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn slots(&self) -> (f32, f32, bool) {
        (self.start(), self.step(), self.vertical)
    }

    /// Start a dragged tab follows the mouse with, kept inside the tabs.
    fn drag_start(&self, start: f32) -> f32 {
        let max = self.slot_start(self.tabs.len().saturating_sub(1));
        start.clamp(self.start(), max)
    }

    /// Tab `from` dragged with its start along the bar at `start`: it follows the mouse
    /// while the others move to the slots they take once it is dropped. Returns the slot
    /// it lands in; the dragged tab is last in `tabs`, so it is drawn over the others.
    pub fn dragged(&mut self, from: usize, start: f32) -> usize {
        if from >= self.tabs.len() {
            return from;
        }
        let start = self.drag_start(start);
        let to = self.drop_index(start + self.step() / 2.0);
        let mut order: Vec<TabSlot> = self.tabs.clone();
        let moving = order.remove(from);
        order.insert(to, moving);
        let mut tabs = Vec::with_capacity(order.len());
        let mut dragged = None;
        for (index, tab) in order.into_iter().enumerate() {
            if index == to {
                dragged = Some(self.moved(start, tab));
            } else {
                tabs.push(self.moved(self.slot_start(index), tab));
            }
        }
        self.lifted = dragged.is_some();
        tabs.extend(dragged);
        self.tabs = tabs;
        to
    }
}

/// Rank a tab dropped at `along` takes among `count` tabs of size `step` from `start`:
/// between the two tabs it falls between, the half of a tab deciding the side.
// Used where a tab can be dropped on another window: X11.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn insertion_rank(along: f32, start: f32, step: f32, count: usize) -> usize {
    if step <= 0.0 {
        return count;
    }
    let rank = ((along - start) / step).round().max(0.0);
    (rank as usize).min(count)
}

#[cfg(test)]
mod tests;
