//! Third step of a frame: the interface drawn around and over the panes.

use std::time::Instant;

use crate::renderer::chrome::pane_bar::{self, PaneBarLayout};
use crate::renderer::chrome::search_bar::SearchBarLayout;
use crate::renderer::chrome::selection_bar::SelectionBarLayout;
use crate::renderer::chrome::tab_bar::TabBarLayout;
use crate::renderer::chrome::tmux_card::TmuxCardLayout;
use crate::renderer::scene::gpu_color;
use crate::renderer::{UiFont, UiLayer, chrome};
use crate::terminal::PaneId;
use crate::terminal::layout::Rect;
use crate::terminal::pane::Pane;
use crate::workspace::drop;
use crate::workspace::tree::Layout;

use super::super::{Drag, Session};

/// What the panes and the hint mode add to the interface.
pub(super) struct Bars {
    pub(super) panes: Vec<PaneBarLayout>,
    pub(super) search: Vec<SearchBarLayout>,
    pub(super) selection: Vec<SelectionBarLayout>,
    pub(super) tmux_cards: Vec<TmuxCardLayout>,
    /// Contents of the private panes, marked with a padlock behind their text.
    pub(super) private: Vec<Rect>,
    pub(super) tab_bar_rect: Rect,
    pub(super) hint_help: Option<(Vec<String>, f32)>,
}

impl Session {
    /// Lays out the bars of the panes of `layout` and the help of the hint mode.
    pub(super) fn frame_bars(&mut self, layout: &Layout) -> Bars {
        let active = self.workspace.active_pane_id();
        let mut panes = self.pane_bars(layout, active);
        hover_pane_button(self.hover.button, &mut panes);
        let search = self.search_bars(layout);
        let selection = self.selection_bars(layout);
        let tmux_cards = self.tmux_cards(layout);
        let height = pane_bar::height_in(layout, self.ui_metrics(UiFont::Chrome));
        let private = layout
            .panes
            .iter()
            .filter(|&&(id, _)| self.workspace.pane(id).is_some_and(Pane::private))
            .map(|&(_, rect)| pane_bar::split(rect, height).1)
            .collect();
        let tab_bar_rect = self.tab_bar().rect;
        let hint_help = self.hint_help(tab_bar_rect);
        Bars {
            panes,
            search,
            selection,
            tmux_cards,
            private,
            tab_bar_rect,
            hint_help,
        }
    }

    /// The tab bar as this frame shows it: a dragged tab follows the mouse.
    pub(super) fn frame_tab_bar(&self) -> TabBarLayout {
        let mut bar = self.tab_bar();
        let (x, y) = self.mouse_pixel();
        match &self.drag {
            Some(Drag::Tab { index, grab_offset }) => {
                bar.dragged(*index, bar.along(x, y) - grab_offset);
            }
            Some(Drag::Group {
                id,
                grab_offset,
                started: true,
                ..
            }) => {
                bar.dragged_group(*id, bar.along(x, y) - grab_offset);
            }
            _ => {}
        }
        hover_tab_button(self.hover.button, &mut bar);
        bar
    }

    /// The interface layer of the frame, over the chrome egui draws, `bar` being its tab
    /// bar.
    pub(super) fn interface_layer(
        &self,
        layout: &Layout,
        bar: &TabBarLayout,
        now: Instant,
    ) -> UiLayer {
        let active = self.workspace.active_pane_id();
        let highlight = match &self.drag {
            Some(Drag::Pane {
                started: true,
                target: Some(target),
                ..
            }) => drop::highlight(*target, layout, Some(bar)),
            _ => None,
        };
        let colors = &self.palette.ui;
        let srgb = self.renderer.is_srgb();
        let mut ui = UiLayer::default();
        chrome::scene::panes(layout, active, colors, srgb, &mut ui);
        ui.background = Some(gpu_color(self.palette.background, srgb));
        if let Some(honeycomb) = &self.honeycomb {
            let color = gpu_color(self.palette.cursor, srgb);
            let scale = self.window.scale_factor() as f32;
            ui.rects.extend(honeycomb.rects(now, scale, color));
        }
        if let Some(highlight) = highlight {
            chrome::scene::drop_highlight(highlight, colors, srgb, &mut ui);
        }
        ui
    }
}

/// Marks the button of the tab bar under the pointer.
fn hover_tab_button(button: Option<chrome::ChromeButton>, bar: &mut TabBarLayout) {
    match button {
        Some(chrome::ChromeButton::Settings) => bar.settings_hovered = true,
        Some(chrome::ChromeButton::TabClose(index)) => {
            if let Some(tab) = bar.tab_mut(index) {
                tab.close_hovered = true;
            }
        }
        Some(chrome::ChromeButton::NewTab) => bar.new_tab_hovered = true,
        Some(chrome::ChromeButton::NewTabMenu) => bar.new_tab_menu_hovered = true,
        Some(chrome::ChromeButton::PaneClose(_) | chrome::ChromeButton::Tmux(..)) | None => {}
    }
}

/// Marks the close button of the pane bar under the pointer.
fn hover_pane_button(button: Option<chrome::ChromeButton>, pane_bars: &mut [PaneBarLayout]) {
    if let Some(chrome::ChromeButton::PaneClose(id)) = button {
        close_hovered(pane_bars, id);
    }
}

fn close_hovered(pane_bars: &mut [PaneBarLayout], id: PaneId) {
    if let Some(pane_bar) = pane_bars.iter_mut().find(|bar| bar.pane == id) {
        pane_bar.close_hovered = true;
    }
}

#[cfg(test)]
mod tests;
