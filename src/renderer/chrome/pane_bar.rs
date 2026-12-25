//! Pane title bar (pure, no GPU access): the strip at the top of every pane showing its
//! title and a close button, laid out from the pane rectangle the split tree gives.
//!
//! The bar is one interface text line high plus the tab padding, the same vertical
//! rhythm as a horizontal tab. The rest of the pane rectangle, under the bar, is the
//! content the terminal grid is laid out in. Titles are truncated by the interface
//! text.

use super::badge::Pill;
use super::tab_bar::UiMetrics;
use crate::input::mouse::Button;
use crate::terminal::PaneId;
use crate::terminal::layout::Rect;
use crate::terminal::progress::{self, ProgressBar, ProgressColors, ProgressView};
use crate::theme::palette::{Palette, UiColors};
use crate::workspace::tree::Layout;

/// Height of a pane bar, in pixels: a line of interface text and its padding.
pub fn height(metrics: UiMetrics) -> f32 {
    metrics.bar_height()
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
    /// Unseen notifications of the pane.
    pub badge: u32,
    /// The badge counting them, before the close button; `None` at 0.
    pub pill: Option<Pill>,
    /// Progress of the pane, on the bar's bottom edge.
    pub progress: Option<ProgressBar>,
    /// Colors of the profile of the pane, `None` for those of the window.
    pub colors: Option<UiColors>,
}

impl PaneBarLayout {
    /// This bar in the colors of `palette`, its progress in `progress`.
    pub fn with_palette(mut self, palette: &Palette, progress: ProgressColors) -> Self {
        self.colors = Some(palette.ui);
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
            badge: 0,
            pill: None,
            progress: None,
            colors: None,
        }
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
/// toggles the zoom. With `ctrl`, a press on the title toggles the broadcast instead.
pub fn press_action(
    button: Button,
    hit: PaneBarHit,
    clicks: u8,
    ctrl: bool,
) -> Option<PaneBarAction> {
    match (button, hit) {
        (Button::Left, PaneBarHit::Close) => Some(PaneBarAction::Close),
        (Button::Left, PaneBarHit::Title) if ctrl => Some(PaneBarAction::Broadcast),
        (Button::Left, PaneBarHit::Title) => Some(PaneBarAction::Focus { zoom: clicks == 2 }),
        (Button::Right, _) => Some(PaneBarAction::Menu),
        (Button::Middle, _) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_starts_past_the_threshold_only() {
        assert!(!drag_started((10.0, 10.0), (10.0, 10.0), 1.0));
        assert!(!drag_started((10.0, 10.0), (12.0, 13.0), 1.0));
        assert!(drag_started((10.0, 10.0), (14.0, 10.0), 1.0));
        assert!(drag_started((10.0, 10.0), (10.0, 6.0), 1.0));
        // At twice the scale, the threshold is twice as many physical pixels.
        assert!(!drag_started((10.0, 10.0), (17.0, 10.0), 2.0));
        assert!(drag_started((10.0, 10.0), (18.0, 10.0), 2.0));
    }

    const METRICS: UiMetrics = UiMetrics {
        line_height: 18.0,
        scale: 1.0,
    };

    fn pane() -> Rect {
        Rect {
            x: 100.0,
            y: 50.0,
            width: 400.0,
            height: 300.0,
        }
    }

    #[test]
    fn bar_is_as_high_as_a_horizontal_tab() {
        assert_eq!(height(METRICS), METRICS.bar_height());
        assert_eq!(height(METRICS), 30.0);
        let hidpi = UiMetrics {
            line_height: 36.0,
            scale: 2.0,
        };
        assert_eq!(height(hidpi), 60.0);
    }

    #[test]
    fn split_puts_the_bar_on_top_and_the_content_under_it() {
        let (bar, content) = split(pane(), height(METRICS));
        assert_eq!(
            bar,
            Rect {
                x: 100.0,
                y: 50.0,
                width: 400.0,
                height: 30.0
            }
        );
        assert_eq!(
            content,
            Rect {
                x: 100.0,
                y: 80.0,
                width: 400.0,
                height: 270.0
            }
        );
    }

    #[test]
    fn a_pane_lower_than_the_bar_is_all_bar() {
        let low = Rect {
            height: 10.0,
            ..pane()
        };
        let (bar, content) = split(low, height(METRICS));
        assert_eq!(bar, low);
        assert_eq!(content.height, 0.0);
        assert_eq!(content.y, low.y + low.height);
    }

    #[test]
    fn title_and_close_button_sit_in_the_bar() {
        let bar = PaneBarLayout::new(
            PaneId(3),
            pane(),
            "vim".to_owned(),
            true,
            height(METRICS),
            METRICS,
        );
        assert_eq!(bar.pane, PaneId(3));
        assert!(bar.active);
        assert_eq!(bar.rect.height, 30.0);
        // Square button, 18 px, half a padding from the right end, centered vertically.
        assert_eq!(
            bar.close,
            Rect {
                x: 100.0 + 400.0 - 5.0 - 18.0,
                y: 56.0,
                width: 18.0,
                height: 18.0
            }
        );
        assert_eq!(bar.title_x, 110.0);
        assert_eq!(bar.title_y, 56.0);
        // The title stops half a padding before the button.
        assert_eq!(bar.title_width, bar.close.x - 5.0 - 110.0);
    }

    #[test]
    fn a_badge_takes_its_room_from_the_title() {
        let plain = PaneBarLayout::new(
            PaneId(3),
            pane(),
            "vim".to_owned(),
            false,
            height(METRICS),
            METRICS,
        );
        // At 0, the bar is unchanged.
        assert_eq!(plain.clone().with_badge(0, METRICS), plain);
        let bar = plain.clone().with_badge(12, METRICS);
        let pill = bar.pill.as_ref().unwrap();
        assert_eq!(bar.badge, 12);
        assert_eq!(pill.label, "12");
        assert_eq!(bar.title_width, plain.title_width - pill.room(METRICS));
        assert!(bar.title_x + bar.title_width < pill.rect.x);
        assert_eq!(pill.rect.x + pill.rect.width, bar.close.x - 5.0);
        assert_eq!(pill.rect.y, bar.title_y);
        assert_eq!(
            plain.clone().with_badge(100, METRICS).pill.unwrap().label,
            "99+"
        );
        // Counting again replaces the badge: back to 0, back to the plain bar.
        assert_eq!(bar.with_badge(0, METRICS), plain);
        // A narrow bar never leaves a negative width to its title.
        let narrow = Rect {
            width: 40.0,
            ..pane()
        };
        let bar = PaneBarLayout::new(
            PaneId(1),
            narrow,
            "t".to_owned(),
            false,
            height(METRICS),
            METRICS,
        )
        .with_badge(5, METRICS);
        assert_eq!(bar.title_width, 0.0);
    }

    #[test]
    fn narrow_pane_truncates_the_title_to_nothing() {
        let narrow = Rect {
            width: 20.0,
            ..pane()
        };
        let bar = PaneBarLayout::new(
            PaneId(1),
            narrow,
            "title".to_owned(),
            false,
            height(METRICS),
            METRICS,
        );
        assert_eq!(bar.title_width, 0.0);
        assert!(bar.close.width <= narrow.width);
    }

    #[test]
    fn hit_finds_the_close_button_before_the_title() {
        let bar = PaneBarLayout::new(
            PaneId(1),
            pane(),
            "t".to_owned(),
            false,
            height(METRICS),
            METRICS,
        );
        let (cx, cy) = (bar.close.x + 1.0, bar.close.y + 1.0);
        assert_eq!(bar.hit(cx, cy), Some(PaneBarHit::Close));
        assert_eq!(bar.hit(bar.title_x, cy), Some(PaneBarHit::Title));
        // The padding on both sides of the button is still the title.
        assert_eq!(
            bar.hit(bar.rect.x + 1.0, bar.rect.y + 1.0),
            Some(PaneBarHit::Title)
        );
        assert_eq!(
            bar.hit(bar.rect.x + bar.rect.width - 1.0, bar.rect.y + 1.0),
            Some(PaneBarHit::Title)
        );
        // Under the bar is the content, outside of it nothing.
        assert_eq!(bar.hit(cx, bar.rect.y + bar.rect.height + 1.0), None);
        assert_eq!(bar.hit(bar.rect.x - 1.0, cy), None);
    }

    #[test]
    fn hit_at_finds_the_bar_of_the_pane_under_the_pixel() {
        let right = Rect { x: 500.0, ..pane() };
        let panes = Layout {
            panes: vec![(PaneId(1), pane()), (PaneId(2), right)],
            ..Layout::default()
        };
        assert_eq!(
            hit_at(&panes, 120.0, 60.0, METRICS),
            Some((PaneId(1), PaneBarHit::Title))
        );
        let close = PaneBarLayout::new(
            PaneId(2),
            right,
            String::new(),
            false,
            height(METRICS),
            METRICS,
        )
        .close;
        assert_eq!(
            hit_at(&panes, close.x + 1.0, close.y + 1.0, METRICS),
            Some((PaneId(2), PaneBarHit::Close))
        );
        // The content under the bars and the space outside the panes have no bar.
        assert_eq!(hit_at(&panes, 120.0, 200.0, METRICS), None);
        assert_eq!(hit_at(&panes, 50.0, 60.0, METRICS), None);
        assert_eq!(hit_at(&Layout::default(), 120.0, 60.0, METRICS), None);
    }

    #[test]
    fn the_bars_of_a_tmux_window_are_one_line_high() {
        let layout = Layout {
            panes: vec![(PaneId(1), pane())],
            title_bar: Some(17.0),
            ..Layout::default()
        };
        assert_eq!(height_in(&layout, METRICS), 17.0);
        assert_eq!(height_in(&Layout::default(), METRICS), height(METRICS));
        let bar = PaneBarLayout::new(PaneId(1), pane(), "t".into(), true, 17.0, METRICS);
        assert_eq!(bar.rect.height, 17.0);
        // The button shrinks to the bar, centered with the title.
        assert_eq!((bar.close.y, bar.close.height), (50.0, 17.0));
        assert!((bar.title_y + METRICS.line_height / 2.0 - 58.5).abs() <= 1.0);
        assert_eq!(
            hit_at(&layout, 120.0, 66.0, METRICS),
            Some((PaneId(1), PaneBarHit::Title))
        );
        assert_eq!(hit_at(&layout, 120.0, 68.0, METRICS), None);
    }

    #[test]
    fn left_press_closes_on_the_button_and_focuses_on_the_title() {
        assert_eq!(
            press_action(Button::Left, PaneBarHit::Close, 1, false),
            Some(PaneBarAction::Close)
        );
        assert_eq!(
            press_action(Button::Left, PaneBarHit::Title, 1, false),
            Some(PaneBarAction::Focus { zoom: false })
        );
    }

    #[test]
    fn double_click_on_the_title_toggles_the_zoom_only_on_the_second_click() {
        assert_eq!(
            press_action(Button::Left, PaneBarHit::Title, 2, false),
            Some(PaneBarAction::Focus { zoom: true })
        );
        assert_eq!(
            press_action(Button::Left, PaneBarHit::Title, 3, false),
            Some(PaneBarAction::Focus { zoom: false })
        );
    }

    #[test]
    fn right_press_opens_the_menu_and_middle_press_does_nothing() {
        for hit in [PaneBarHit::Title, PaneBarHit::Close] {
            assert_eq!(
                press_action(Button::Right, hit, 1, false),
                Some(PaneBarAction::Menu)
            );
            assert_eq!(press_action(Button::Middle, hit, 1, false), None);
        }
    }

    #[test]
    fn ctrl_press_on_the_title_toggles_the_broadcast_and_on_the_button_still_closes() {
        assert_eq!(
            press_action(Button::Left, PaneBarHit::Title, 1, true),
            Some(PaneBarAction::Broadcast)
        );
        assert_eq!(
            press_action(Button::Left, PaneBarHit::Close, 1, true),
            Some(PaneBarAction::Close)
        );
        // Only the left button: the menu stays reachable.
        assert_eq!(
            press_action(Button::Right, PaneBarHit::Title, 1, true),
            Some(PaneBarAction::Menu)
        );
    }
}
