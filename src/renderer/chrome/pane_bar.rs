//! Pane title bar (pure, no GPU access): the strip at the top of every pane showing its
//! title and a close button, laid out from the pane rectangle the split tree gives.
//!
//! The bar is one interface text line high plus a thin padding, lower than a horizontal
//! tab. The rest of the pane rectangle, under the bar, is the
//! content the terminal grid is laid out in. Titles are truncated by the interface
//! text.

use alacritty_terminal::vte::ansi::Rgb;

use super::badge::{Pill, lock_before};
use super::tab_bar::UiMetrics;
use crate::input::mouse::Button;
use crate::terminal::PaneId;
use crate::terminal::layout::Rect;
use crate::terminal::progress::{self, ProgressBar, ProgressColors, ProgressView};
use crate::theme::palette::{Palette, UiColors};
use crate::workspace::tree::Layout;

/// Padding above and below the title of a pane bar, in logical pixels.
const VERTICAL_PADDING: f32 = 3.0;

/// Height of a pane bar, in pixels: a line of interface text and its padding.
pub fn height(metrics: UiMetrics) -> f32 {
    (metrics.line_height + 2.0 * VERTICAL_PADDING * metrics.scale).round()
}

/// Height of the pane bars of `layout`, in pixels: that of its lines for a tmux window,
/// whose bars take the place of the borders.
pub fn height_in(layout: &Layout, metrics: UiMetrics) -> f32 {
    layout.title_bar.unwrap_or_else(|| height(metrics))
}

/// `pane` cut into its title bar, at the top and `height` pixels high, and the content
/// under it. A pane lower than the bar is all bar.
pub fn split(pane: Rect, height: f32) -> (Rect, Rect) {
    let bar_height = height.min(pane.height).max(0.0);
    let bar = Rect {
        height: bar_height,
        ..pane
    };
    let content = Rect {
        y: pane.y + bar_height,
        height: pane.height - bar_height,
        ..pane
    };
    (bar, content)
}

/// Distance the pointer travels from a press on a title before the pane is dragged,
/// in logical pixels: a plain click never starts a drag.
pub const PANE_DRAG_THRESHOLD: f32 = 4.0;

/// Whether the pointer at `position` has moved far enough from the `press` on a title
/// to drag the pane, both in physical pixels at `scale` physical pixels per logical one.
pub fn drag_started(press: (f32, f32), position: (f32, f32), scale: f32) -> bool {
    let (dx, dy) = (position.0 - press.0, position.1 - press.1);
    dx.hypot(dy) >= PANE_DRAG_THRESHOLD * scale
}

/// What the mouse is over in a pane bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneBarHit {
    Title,
    Close,
}

/// The title bar of one pane, in pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct PaneBarLayout {
    pub pane: PaneId,
    pub rect: Rect,
    pub title: String,
    /// Left edge of the title, in pixels.
    pub title_x: f32,
    /// Top of the title line, in pixels.
    pub title_y: f32,
    /// Width the title is truncated to.
    pub title_width: f32,
    /// Square close button, at the right end of the bar.
    pub close: Rect,
    /// Whether the pane is the active pane of its tab.
    pub active: bool,
    /// Whether the mouse is over the close button.
    pub close_hovered: bool,
    /// Size of the broadcast set when the pane is part of it.
    pub broadcast: Option<usize>,
    /// The lock before the title of a private pane, see [`PaneBarLayout::with_private`].
    pub private: Option<Rect>,
    /// Unseen notifications of the pane.
    pub badge: u32,
    /// The badge counting them, before the close button; `None` at 0.
    pub pill: Option<Pill>,
    /// Progress of the pane, on the bar's bottom edge.
    pub progress: Option<ProgressBar>,
    /// Colors of the profile of the pane, `None` for those of the window.
    pub colors: Option<UiColors>,
    /// Terminal background of the pane, which shows through the bar.
    pub background: Rgb,
}

impl PaneBarLayout {
    /// This bar in the colors of `palette`, its progress in `progress`.
    pub fn with_palette(mut self, palette: &Palette, progress: ProgressColors) -> Self {
        self.colors = Some(palette.ui);
        self.background = palette.background;
        if let Some(bar) = &mut self.progress {
            bar.colors = progress;
        }
        self
    }

    /// The bar of the pane `pane` laid out in `rect`, titled `title` and `height` pixels
    /// high.
    pub fn new(
        pane: PaneId,
        rect: Rect,
        title: String,
        active: bool,
        height: f32,
        metrics: UiMetrics,
    ) -> Self {
        let (bar, _) = split(rect, height);
        let padding = metrics.padding();
        let side = metrics.line_height.min(bar.width).min(bar.height).max(0.0);
        let close = Rect {
            x: bar.x + bar.width - padding / 2.0 - side,
            y: bar.y + ((bar.height - side) / 2.0).round(),
            width: side,
            height: side,
        };
        let title_x = bar.x + padding;
        Self {
            pane,
            rect: bar,
            title,
            title_x,
            title_y: bar.y + ((bar.height - metrics.line_height) / 2.0).round(),
            title_width: title_width(close, title_x, 0.0, metrics),
            close,
            active,
            close_hovered: false,
            broadcast: None,
            private: None,
            badge: 0,
            pill: None,
            progress: None,
            colors: None,
            background: Rgb { r: 0, g: 0, b: 0 },
        }
    }

    /// The same bar over a pane whose terminal background is `background`.
    pub fn with_background(mut self, background: Rgb) -> Self {
        self.background = background;
        self
    }

    /// The same bar showing `view` on its bottom edge, in `colors`.
    pub fn with_progress(
        mut self,
        view: Option<ProgressView>,
        colors: ProgressColors,
        metrics: UiMetrics,
    ) -> Self {
        let thickness = progress::bar_thickness(metrics.scale);
        self.progress =
            view.map(|view| ProgressBar::along_bottom(self.rect, thickness, view, colors));
        self
    }

    /// The same bar counting `badge` unseen notifications: the pill takes its room
    /// from the title.
    pub fn with_badge(mut self, badge: u32, metrics: UiMetrics) -> Self {
        self.pill = Pill::new(badge, self.close.x, self.title_y, metrics);
        let room = self.pill.as_ref().map_or(0.0, |pill| pill.room(metrics));
        self.title_width = title_width(self.close, self.title_x, room, metrics);
        self.badge = badge;
        self
    }

    /// The same bar with a lock before the title when the pane is `private`: it takes
    /// its room from the title. To call after [`PaneBarLayout::with_badge`].
    pub fn with_private(mut self, private: bool, metrics: UiMetrics) -> Self {
        if private {
            let middle = self.rect.y + self.rect.height / 2.0;
            let (lock, room) = lock_before(self.title_x, self.title_width, middle, metrics);
            self.private = Some(lock);
            self.title_x += room;
            self.title_width -= room;
        }
        self
    }

    /// What is under the pixel `(x, y)`: the close button before the title.
    pub fn hit(&self, x: f32, y: f32) -> Option<PaneBarHit> {
        if !self.rect.contains(x, y) {
            None
        } else if self.close.contains(x, y) {
            Some(PaneBarHit::Close)
        } else {
            Some(PaneBarHit::Title)
        }
    }
}

/// Width left to a title starting at `title_x`, before the `close` button and the
/// `room` a badge takes.
fn title_width(close: Rect, title_x: f32, room: f32, metrics: UiMetrics) -> f32 {
    (close.x - metrics.padding() / 2.0 - room - title_x).max(0.0)
}

/// The bar under the pixel `(x, y)` among the panes of `layout`: its pane and what the
/// pixel is over.
pub fn hit_at(layout: &Layout, x: f32, y: f32, metrics: UiMetrics) -> Option<(PaneId, PaneBarHit)> {
    let height = height_in(layout, metrics);
    layout.panes.iter().find_map(|&(pane, rect)| {
        PaneBarLayout::new(pane, rect, String::new(), false, height, metrics)
            .hit(x, y)
            .map(|hit| (pane, hit))
    })
}

/// What a press on a pane bar does. The bar is Graphene's: a press on it is never
/// reported to the application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneBarAction {
    /// Close the pane, with confirmation while a program runs in it.
    Close,
    /// Open the pane menu, without block actions.
    Menu,
    /// Focus the pane, then toggle the zoom of its tab when `zoom`.
    Focus { zoom: bool },
    /// Add the pane to the broadcast set of its tab, or remove it, without focusing it.
    Broadcast,
}

/// What a press of `button` on `hit` does, the press being click `clicks` of its series
/// on the bar (see [`crate::search::selection::ClickTracker`]): a double click on the title
/// toggles the zoom. With `command` (the modifier of the mouse commands), a press on the title toggles the broadcast instead.
pub fn press_action(
    button: Button,
    hit: PaneBarHit,
    clicks: u8,
    command: bool,
) -> Option<PaneBarAction> {
    match (button, hit) {
        (Button::Left, PaneBarHit::Close) => Some(PaneBarAction::Close),
        (Button::Left, PaneBarHit::Title) if command => Some(PaneBarAction::Broadcast),
        (Button::Left, PaneBarHit::Title) => Some(PaneBarAction::Focus { zoom: clicks == 2 }),
        (Button::Right, _) => Some(PaneBarAction::Menu),
        (Button::Middle, _) => None,
    }
}

#[cfg(test)]
mod tests;
