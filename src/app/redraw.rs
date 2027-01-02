//! Drawing a session window, step by step: the boxes are collected, the panes captured,
//! the interface built, the egui panels run, then all of it is sent to the GPU.

mod capture;
mod collect;
mod interface;
mod overlay_view;
mod submit;
mod widgets;
pub(super) use widgets::pane_dirs;

use std::time::{Duration, Instant};
use winit::event_loop::ActiveEventLoop;

use winit::dpi::PhysicalSize;

use crate::input::ime::Preedit;
use crate::perf;
use crate::renderer::scene::{card_rect, gpu_color};
use crate::renderer::{PaneFrame, UiFont};
use crate::state::compare::CompareState;
use crate::terminal::PaneId;

pub(super) use self::capture::{FrameKey, search_highlights};
use self::widgets::Widgets;
use super::Session;
use super::effects::EffectCursor;
use super::keyboard::ImeTarget;
use super::presentation;
use crate::renderer::chrome::ChromeButton;
use crate::renderer::chrome::tmux_card::TmuxButton;

/// Longest wait for the window manager to maximize a window shown maximized, before
/// its first frame is drawn anyway.
const MAXIMIZE_WAIT: Duration = Duration::from_millis(150);

/// Holds back the first frame of a window shown maximized while it keeps its creation
/// size: on X11 the window manager maximizes it just after mapping it, and a frame drawn
/// before would fill only a corner of the maximized window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct MaximizeHold {
    created: PhysicalSize<u32>,
    until: Instant,
}

impl MaximizeHold {
    /// Holds a window created with `created` and shown at `shown`.
    pub(super) fn new(created: PhysicalSize<u32>, shown: Instant) -> Self {
        Self {
            created,
            until: shown + MAXIMIZE_WAIT,
        }
    }

    /// When to draw the first frame of a window of `size`, `None` to draw it now.
    pub(super) fn wait(&self, size: PhysicalSize<u32>, now: Instant) -> Option<Instant> {
        (size == self.created && now < self.until).then_some(self.until)
    }
}

impl Session {
    /// Draws every pane of the shown tab, inactive ones dimmed when it shows several,
    /// then the dividers and the active pane border over the pane title bars and the tab bar, then the banner, then
    /// the open dialog or command palette.
    pub(super) fn redraw(&mut self, event_loop: &ActiveEventLoop) {
        #[cfg(target_os = "linux")]
        self.publish_tab_bar();
        let start = Instant::now();
        if let Some(due) = self.renderer.frame_due(start) {
            self.redraw_at = Some(due);
            return;
        }
        if let Some(hold) = self.maximize_hold {
            match hold.wait(self.window.inner_size(), start) {
                Some(until) => {
                    self.redraw_at = Some(until);
                    return;
                }
                None => self.maximize_hold = None,
            }
        }
        self.redraw_at = None;
        let known = self.screen_mask().known();
        self.draw(event_loop);
        self.follow_masking(known);
        self.place_ime_area();
        self.redraw_stats.redraw_done(start);
    }

    /// The button of a tmux card under the pointer, with its pane.
    fn hovered_tmux_button(&self) -> Option<(PaneId, TmuxButton)> {
        match self.hover.button {
            Some(ChromeButton::Tmux(pane, button)) => Some((pane, button)),
            _ => None,
        }
    }

    /// What the input method composes in the focused search bar.
    fn search_preedit(&self) -> Option<String> {
        matches!(self.ime_target(), ImeTarget::Search(_))
            .then(|| self.ime.preedit())
            .flatten()
            .map(|preedit| preedit.text.clone())
    }

    /// The cursor of the pane `id` as drawn by its captured frame, `None` when it is
    /// hidden or scrolled out of view.
    fn effect_cursor(&self, id: PaneId) -> Option<EffectCursor> {
        let frame = self.frames.get(id)?;
        let pane = self.workspace.pane(id)?;
        let layout = &pane.layout;
        // The frozen screen of the hint mode shows no cursor.
        if pane.hints.is_some() {
            return None;
        }
        let anchor = frame.anchor?;
        // The cursor is in the live block.
        let block = frame
            .cards
            .iter()
            .find(|card| card.rows.contains(&anchor.line))
            .map(|card| card_rect(frame, layout, card));
        let color = anchor
            .block
            .map(|block| block.color)
            .or(frame.cursor.map(|cursor| cursor.color))
            .unwrap_or_else(|| {
                self.appearances
                    .of_layers(&pane.rule_profiles, pane.profile.as_deref())
                    .palette
                    .cursor
            });
        Some(EffectCursor {
            zone: layout.rect,
            rect: [
                layout.cell_x(anchor.column),
                layout.row_top(*frame.row_tops.get(anchor.line)?),
                layout.cell.width,
                layout.cell.height,
            ],
            color: gpu_color(color, self.renderer.is_srgb()),
            block,
            shape: anchor.shape,
            visible: self.cursor_blink.visible(),
        })
    }

    /// Requests the redraw put off until the renderer takes a new frame, once due.
    /// Returns when it is due, `None` when no redraw is put off.
    pub(super) fn deferred_redraw(&mut self, now: Instant) -> Option<Instant> {
        let due = self.redraw_at?;
        if due > now {
            return Some(due);
        }
        self.redraw_at = None;
        self.window.request_redraw();
        None
    }

    /// Body of [`Self::redraw`].
    fn draw(&mut self, event_loop: &ActiveEventLoop) {
        let boxes = self.collect_boxes();
        let layout = self.shown_layout();
        let now = Instant::now();
        let composing = self.capture_panes(&layout, now);
        self.set_effects(composing.as_ref(), now);
        let bars = self.frame_bars(&layout);
        let mut assistant = self.assistant_data();
        let fonts: Vec<_> = layout
            .panes
            .iter()
            .filter_map(|&(id, _)| Some((id, self.pane_font(id)?)))
            .collect();
        let panes: Vec<_> = fonts
            .into_iter()
            .filter_map(|(id, font)| {
                let frame = self.frames.get(id)?;
                let pane = self.workspace.pane(id)?;
                Some(PaneFrame {
                    frame,
                    layout: &pane.layout,
                    font,
                })
            })
            .collect();
        // A frame without its panes waits for them, unless a comparison covers them.
        if panes.is_empty() && !self.comparing() {
            drop(panes);
            self.restore_chat(assistant);
            return;
        }
        let tab_bar = self.frame_tab_bar();
        let ui = self.interface_layer(&layout, &tab_bar, now);
        let areas = self.egui_areas();
        let scale = self.window.scale_factor() as f32;
        let lang = self.lang;
        let gpu = self.renderer.gpu().clone();
        let views = self.egui_view_shown();
        let line_height = self.ui_metrics(UiFont::Chrome).line_height;
        let title_line_height = self.ui_metrics(UiFont::Palette).line_height;
        let tmux_hovered = self.hovered_tmux_button();
        let error = self.progress_colors().error;
        let search_preedit = self.search_preedit();
        let modal = self.modal_open();
        let metrics = self.ui_metrics(UiFont::Chrome);
        let mut layer = self.egui.as_mut();
        let comparison_state = CompareState {
            view: self.compares.view(),
            ignore_noise: self.compares.ignores_noise(),
        };
        let asked = layer
            .as_deref_mut()
            .map(|layer| {
                let widgets = Widgets {
                    comparison: self.compares.shown_mut().map(|tab| (tab, comparison_state)),
                    help: &mut self.help,
                    assistant: &mut self.assistant.panel,
                    overlay: &mut self.overlay,
                    keys: &self.keybindings,
                    preedit: self.ime.preedit(),
                    palette: &self.palette,
                    mask: presentation::screen_mask(self.presentation.as_ref()),
                };
                let chrome = widgets::ChromeView {
                    tab_bar: &tab_bar,
                    bars: &bars,
                    tmux_hovered,
                    search_preedit: search_preedit.as_deref(),
                    error,
                    line_height,
                    title_line_height,
                    views,
                    covering: areas.comparison.is_some(),
                    boxes: &boxes,
                    metrics,
                    modal,
                };
                widgets::show_widgets(
                    layer,
                    &gpu,
                    widgets,
                    chrome,
                    &areas,
                    &mut assistant,
                    lang,
                    scale,
                )
            })
            .unwrap_or_default();
        let rendered = submit::submit(&mut self.renderer, layer, &gpu, &panes, &ui);
        // What the mouse is tested against until the next frame.
        self.tip_drawn = boxes.tip;
        self.toasts_painted(boxes.toasts);
        self.tmux.cards_drawn = bars.tmux_cards;
        self.restore_chat(assistant);
        self.apply_asked(asked, event_loop);
        match rendered {
            Ok(true) if self.first_frame.frame_drawn() => {
                perf::mark("first frame drawn after PTY output");
            }
            Ok(_) => {}
            Err(error) => log::error!("render failed: {error:#}"),
        }
    }

    /// Gives the renderer the effects of this frame, at the cursor of the active pane.
    fn set_effects(&mut self, composing: Option<&(PaneId, Preedit)>, now: Instant) {
        // While the input method composes, the scene draws its caret.
        let cursor = self
            .workspace
            .active_pane_id()
            .filter(|id| composing.is_none_or(|(owner, _)| owner != id))
            .and_then(|id| self.effect_cursor(id));
        let effect = self.effects.frame(now, self.focused, cursor);
        self.renderer.set_effect_frame(effect);
        let window = self.effects.window_frame(now, self.focused, cursor);
        self.renderer.set_window_frame(window);
    }
}

#[cfg(test)]
mod tests;
