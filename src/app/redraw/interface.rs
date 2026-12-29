//! Third step of a frame: the interface drawn around and over the panes.

use std::time::Instant;

use crate::renderer::chrome::pane_bar::PaneBarLayout;
use crate::renderer::chrome::search_bar::SearchBarLayout;
use crate::renderer::chrome::tab_bar::TabBarLayout;
use crate::renderer::chrome::tmux_card::TmuxCardLayout;
use crate::renderer::scene::gpu_color;
use crate::renderer::{UiFont, UiLayer, chrome};
use crate::terminal::PaneId;
use crate::terminal::layout::Rect;
use crate::workspace::drop;
use crate::workspace::tree::Layout;

use super::super::{Drag, Session};
use super::collect::Boxes;

/// What the panes and the hint mode add to the interface.
pub(super) struct Bars {
    pub(super) search: Vec<SearchBarLayout>,
    pub(super) tmux_cards: Vec<TmuxCardLayout>,
    tab_bar_rect: Rect,
    hint_help: Option<(Vec<String>, f32)>,
}

impl Session {
    /// Lays out the bars of the panes of `layout` and the help of the hint mode.
    pub(super) fn frame_bars(&mut self, layout: &Layout) -> Bars {
        let search = self.search_bars(layout);
        let tmux_cards = self.tmux_cards(layout);
        let tab_bar_rect = self.tab_bar().rect;
        let hint_help = self.hint_help(tab_bar_rect);
        Bars {
            search,
            tmux_cards,
            tab_bar_rect,
            hint_help,
        }
    }

    /// The tab bar as this frame shows it: a dragged tab follows the mouse.
    pub(super) fn frame_tab_bar(&self) -> TabBarLayout {
        let mut bar = self.tab_bar();
        if let Some(Drag::Tab { index, grab_offset }) = &self.drag {
            let (x, y) = self.mouse_pixel();
            bar.dragged(*index, bar.along(x, y) - grab_offset);
        }
        hover_tab_button(self.hover.button, &mut bar);
        bar
    }

    /// The interface layer of the frame, under the tab bar `bar` drawn by egui.
    pub(super) fn interface_layer(
        &self,
        layout: &Layout,
        boxes: &Boxes,
        bars: &Bars,
        bar: &TabBarLayout,
        now: Instant,
    ) -> UiLayer {
        let active = self.workspace.active_pane_id();
        let mut pane_bars = self.pane_bars(layout, active);
        hover_pane_button(self.hover.button, &mut pane_bars);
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
        chrome::scene::panes(layout, active, &pane_bars, colors, srgb, &mut ui);
        ui.background = Some(gpu_color(self.palette.background, srgb));
        self.draw_pane_extras(bars, &mut ui);
        if let Some(honeycomb) = &self.honeycomb {
            let color = gpu_color(self.palette.cursor, srgb);
            let scale = self.window.scale_factor() as f32;
            ui.rects.extend(honeycomb.rects(now, scale, color));
        }
        if let Some(highlight) = highlight {
            chrome::scene::drop_highlight(highlight, colors, srgb, &mut ui);
        }
        self.draw_bubbles(boxes, bars.hint_help.is_some(), &mut ui);
        ui
    }

    /// The tmux cards, the search bars and the help of the hint mode.
    fn draw_pane_extras(&self, bars: &Bars, ui: &mut UiLayer) {
        let colors = &self.palette.ui;
        let srgb = self.renderer.is_srgb();
        for card in &bars.tmux_cards {
            let hovered = match self.hover.button {
                Some(chrome::ChromeButton::Tmux(pane, button)) if pane == card.pane => Some(button),
                _ => None,
            };
            chrome::scene::tmux_card(card, hovered, colors, srgb, ui);
        }
        let error = self.progress_colors().error;
        for search_bar in &bars.search {
            chrome::scene::search_bar(search_bar, colors, error, srgb, ui);
        }
        if let Some((lines, fade)) = &bars.hint_help {
            chrome::scene::hint_bar(
                bars.tab_bar_rect,
                lines,
                *fade,
                self.ui_metrics(UiFont::Chrome),
                colors,
                srgb,
                ui,
            );
        }
    }

    /// The hints of the keys, the tip, the toast and the tooltip, over the rest.
    fn draw_bubbles(&self, boxes: &Boxes, hint_mode: bool, ui: &mut UiLayer) {
        let colors = &self.palette.ui;
        let srgb = self.renderer.is_srgb();
        if let Some(hints) = &boxes.key_hints {
            chrome::scene::key_hints(hints, colors, srgb, ui);
        }
        if let Some(tip) = &boxes.tip {
            let mut card = UiLayer::default();
            chrome::scene::tip(tip, colors, srgb, &mut card);
            // In the hint mode the bubble goes on the top layer, over the labels.
            add_card(ui, card, hint_mode);
        }
        if let Some(toast) = &boxes.toast {
            chrome::scene::toast(toast, colors, srgb, ui);
        }
        if let Some(tooltip) = &boxes.tooltip {
            chrome::scene::tooltip(tooltip, colors, srgb, ui);
        }
    }
}

/// Marks the button of the tab bar under the pointer.
fn hover_tab_button(button: Option<chrome::ChromeButton>, bar: &mut TabBarLayout) {
    match button {
        Some(chrome::ChromeButton::Settings) => bar.settings_hovered = true,
        Some(chrome::ChromeButton::TabClose(index)) => {
            if let Some(tab) = bar.tabs.get_mut(index) {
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

/// Adds the shapes of `card` to the interface, on its top layer when `on_top`.
fn add_card(ui: &mut UiLayer, mut card: UiLayer, on_top: bool) {
    let (rects, texts) = if on_top {
        (&mut ui.overlay_rects, &mut ui.overlay_texts)
    } else {
        (&mut ui.rects, &mut ui.texts)
    };
    rects.append(&mut card.rects);
    texts.append(&mut card.texts);
}

#[cfg(test)]
mod tests;
