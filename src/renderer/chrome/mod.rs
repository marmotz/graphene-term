//! Interface drawn around and between the panes, laid out without GPU access.

pub mod badge;
pub mod command_palette;
pub mod context_menu;
pub mod dialog;
pub mod key_hints;
pub mod name_box;
pub mod pane_bar;
pub mod scene;
pub mod search_bar;
pub mod selection_bar;
pub mod shown_keys;
pub mod tab_bar;
pub mod tab_icon;
pub mod tip;
pub mod tmux_card;
pub mod toast;
pub mod tooltip;
pub mod watch_box;

use crate::terminal::PaneId;
use crate::workspace::tree::Layout;
use tab_bar::{TabBarHit, TabBarLayout, UiMetrics};
use tmux_card::TmuxButton;

/// A button of the chrome drawn hovered under the mouse: the settings button, the close
/// button of a tab, by index, or of a pane bar, or the `+` button of the tab bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChromeButton {
    Settings,
    TabClose(usize),
    PaneClose(PaneId),
    NewTab,
    NewTabMenu,
    /// A button of the card of a tmux control pane.
    Tmux(PaneId, TmuxButton),
}

/// The button under the pixel `(x, y)`: in the tab bar `tab_bar`, then in the bars of
/// the panes of `layout`.
pub fn button_at(
    tab_bar: Option<&TabBarLayout>,
    layout: &Layout,
    x: f32,
    y: f32,
    metrics: UiMetrics,
) -> Option<ChromeButton> {
    match tab_bar.and_then(|bar| bar.hit(x, y)) {
        Some(TabBarHit::Close(index)) => return Some(ChromeButton::TabClose(index)),
        Some(TabBarHit::CloseComparison(index)) => {
            return tab_bar
                .and_then(|bar| bar.comparison(index))
                .map(|tab| ChromeButton::TabClose(tab.index));
        }
        Some(TabBarHit::NewTab) => return Some(ChromeButton::NewTab),
        Some(TabBarHit::NewTabMenu) => return Some(ChromeButton::NewTabMenu),
        Some(TabBarHit::Settings) => return Some(ChromeButton::Settings),
        _ => {}
    }
    match pane_bar::hit_at(layout, x, y, metrics) {
        Some((pane, pane_bar::PaneBarHit::Close)) => Some(ChromeButton::PaneClose(pane)),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
