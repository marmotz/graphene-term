//! Drawing a session window.

use std::ops::RangeInclusive;
use std::sync::Arc;
use std::time::{Duration, Instant};

use alacritty_terminal::index::Point;
use alacritty_terminal::term::Term;
use winit::dpi::PhysicalSize;

use crate::assistant::panel as assistant_panel;
use crate::help::HelpTopic;
use crate::i18n::{self, Lang, Msg};
use crate::input::ime::Preedit;
use crate::perf;
use crate::renderer::chrome::snippet_popup::PopupColors;
use crate::renderer::egui_layer::rect_in_points;
use crate::renderer::frame::{self, Frame, FrameBanner, INACTIVE_PANE_DIM};
use crate::renderer::scene::{card_rect, gpu_color};
use crate::renderer::{PaneFrame, UiFont, UiLayer, chrome, graphics};
use crate::search::pane_search::SearchState;
use crate::terminal::PaneId;
use crate::terminal::pane::{self, Pane};
use crate::terminal::progress::{self, ProgressView};
use crate::theme::palette::Palette;
use crate::timeline::BlockId;
use crate::timeline::triggers::highlights;
use crate::timeline::view::{RowSource, ViewRow};
use crate::workspace::drop;

use super::effects::EffectCursor;
use super::egui::egui_area;
use super::{Drag, Overlay, Session, keyboard};
use crate::terminal::layout::Rect;

/// What the frame of a pane is captured from, besides its terminal: the frame drawn
/// last is drawn again while the key is the same.
#[derive(PartialEq)]
pub(super) struct FrameKey {
    /// Revision of the pane in the workspace: its terminal, timeline and selection.
    revision: u64,
    rows: Vec<ViewRow>,
    palette: Arc<Palette>,
    focused: bool,
    cursor_visible: bool,
    dimmed: bool,
    lang: Lang,
    banner: Option<FrameBanner>,
    link: Option<(RowSource, RangeInclusive<Point>)>,
    /// Block under the pointer, whose card offers to mark it.
    hovered: Option<BlockId>,
    /// `None` while the assistant is off, else the block whose button is hovered.
    assistant: Option<Option<BlockId>>,
    /// Progress of the pane drawn on the card of its running block, with the bar's
    /// thickness: an indeterminate one changes at each frame of its animation.
    progress: Option<(ProgressView, f32)>,
    /// Revision of the open search bar of the pane, whose matches are highlighted.
    search: Option<u64>,
    /// Composition of the input method drawn at the cursor, and whether it moves the
    /// cells right of it (the prompt editor).
    preedit: Option<(Preedit, bool)>,
    /// Revision of the hint mode of the pane, drawn over its frozen screen.
    hints: Option<u64>,
    /// Generation of the triggers, whose matches are highlighted.
    triggers: u64,
}

/// The matches of `search` whose source shows in `view`, in the lines of its rows, with
/// the index of the current one among them.
pub(super) fn search_highlights<L>(
    search: &SearchState,
    view: &[ViewRow],
    live: &Term<L>,
) -> (Vec<(RowSource, RangeInclusive<Point>)>, Option<usize>) {
    let current = search.current_match();
    let mut index = None;
    let mut matches = Vec::new();
    for m in &search.matches().list {
        if !view.iter().any(|row| row.source == m.source) {
            continue;
        }
        if current.is_some_and(|current| std::ptr::eq(current, m)) {
            index = Some(matches.len());
        }
        let range = match m.source {
            RowSource::Live => m.grid_range(live),
            _ => m.range.clone(),
        };
        matches.push((m.source, range));
    }
    (matches, index)
}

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
    /// then the pane title bars, the dividers, the active pane border and the tab bar, then the banner, then
    /// the open dialog or command palette.
    pub(super) fn redraw(&mut self) {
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
        self.draw();
        self.place_ime_area();
        self.redraw_stats.redraw_done(start);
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
    fn draw(&mut self) {
        self.drop_unused_egui();
        self.sync_hints();
        self.sync_menu_theme();
        // A request that waited behind another overlay.
        self.open_ssh_dialog();
        let dialog = self.dialog_layout();
        let palette = self.palette_layout();
        let rename = self.name_box_layout();
        let popup = self.snippet_popup_layout();
        let menu = self.menu_layout();
        let art = self.art_layout();
        let tooltip = self.tooltip_layout();
        let key_hints = self.key_hints_layout();
        // The bubble steps aside for a box over the window, the settings tab and the hints
        // of the keys.
        let tip = if self.overlay.is_none() && !self.settings_shown() && key_hints.is_none() {
            self.tip_layout()
        } else {
            None
        };
        let layouts = self.banner_layouts(&self.shown_banners());
        let mut banner = (!layouts.is_empty()).then_some(FrameBanner {
            layouts,
            background: self.palette.ui.banner_background,
            text: self.palette.ui.banner_text,
        });
        let layout = self.shown_layout();
        let active = self.workspace.active_pane_id();
        let several = layout.panes.len() > 1;
        let link = self
            .active_link()
            .map(|hovered| (hovered.pane, hovered.source, hovered.link.range.clone()));
        let now = Instant::now();
        let progress_thickness = progress::bar_thickness(self.ui_metrics(UiFont::Chrome).scale);
        let shown: Vec<PaneId> = layout.panes.iter().map(|&(id, _)| id).collect();
        self.frames.retain(|id| shown.contains(&id));
        // A pane that changed through a shared reference, not seen by its revision yet.
        for &id in &shown {
            if self.workspace.pane(id).is_some_and(Pane::redraw_pending) {
                self.workspace.touch(id);
            }
        }
        // The search bars follow their pane: new output, a reflow, a full-screen
        // application.
        for &id in &shown {
            let revision = self.workspace.revision(id);
            if let Some(pane) = self.workspace.pane_mut(id) {
                pane.refresh_search(revision);
            }
        }
        let composing = match self.ime_target() {
            keyboard::ImeTarget::Pane(id) => self.preedit().map(|preedit| (id, preedit.clone())),
            _ => None,
        };
        for &id in &shown {
            let Some(pane) = self.workspace.pane(id) else {
                continue;
            };
            let is_active = Some(id) == active;
            // The screen is frozen: the terminal is left alone.
            if let Some(mode) = &pane.hints {
                let palette = self
                    .appearances
                    .of_layers(&pane.rule_profiles, pane.profile.as_deref())
                    .palette;
                let banner = if is_active { banner.take() } else { None };
                let lang = self.lang;
                let key = FrameKey {
                    revision: 0,
                    rows: mode.rows.clone(),
                    palette: Arc::clone(&palette),
                    focused: true,
                    cursor_visible: false,
                    dimmed: false,
                    lang,
                    banner: banner.clone(),
                    link: None,
                    hovered: None,
                    assistant: None,
                    progress: None,
                    search: None,
                    preedit: None,
                    hints: Some(mode.revision()),
                    triggers: 0,
                };
                self.frames.update(id, Some(key), || {
                    let mut frame = mode.base.clone();
                    frame.with_hints(&mode.rows, &mode.view(), &palette.ui);
                    frame.lang = lang;
                    frame.banner = banner;
                    frame
                });
                continue;
            }
            // Before the terminal is locked: the prompt editor reads it.
            let preedit = composing
                .as_ref()
                .filter(|(owner, _)| is_active && *owner == id)
                .map(|(_, preedit)| (preedit.clone(), pane.rich_mode(self.modifiers)));
            let term = pane.terminal.term.lock();
            let mut timeline = pane::lock(&pane.terminal.timeline);
            timeline.set_filter_label(&i18n::text(self.lang, &Msg::StructuredFilter));
            let rows = pane::shown_rows(&pane.anchor, &term, &mut timeline);
            for (block, text) in timeline.queue_detection(rows.iter().filter_map(|row| row.block)) {
                self.structured.analyze(id, block, text);
            }
            let current = timeline.current().id;
            if rows.iter().any(|row| row.block == Some(current)) {
                if let Some((block, text, known)) = timeline.queue_live(&term, now) {
                    self.structured.analyze_live(id, block, text, known);
                }
                // Output that arrived too soon after the last analysis is read later,
                // even when nothing else asks for a redraw.
                if let Some(due) = timeline.live_due() {
                    self.redraw_at = Some(self.redraw_at.map_or(due, |at| at.min(due)));
                }
            }
            let focused = self.focused && is_active;
            let cursor_visible =
                !is_active || self.cursor_blink.visible() || self.effects.fades(self.focused);
            let dimmed = several && !is_active;
            let banner = if is_active { banner.take() } else { None };
            let link = link
                .as_ref()
                .filter(|(pane, ..)| *pane == id)
                .map(|(_, source, range)| (*source, range.clone()));
            let hovered = self
                .hovered_card
                .filter(|(pane, _)| *pane == id)
                .map(|(_, block)| block);
            let assistant = self.assistant_enabled().then(|| {
                self.hovered_assistant
                    .filter(|(pane, _)| *pane == id)
                    .map(|(_, block)| block)
            });
            let progress = self
                .workspace
                .pane_progress(id)
                .map(|progress| (self.progress_view(progress, now), progress_thickness));
            let pane_palette = self
                .appearances
                .of_layers(&pane.rule_profiles, pane.profile.as_deref())
                .palette;
            // A running fold animation changes the frame at each redraw.
            let animated = pane.fold_animations.borrow().deadline(now).is_some();
            let key = (!animated).then(|| FrameKey {
                revision: self.workspace.revision(id),
                rows: rows.clone(),
                palette: Arc::clone(&pane_palette),
                focused,
                cursor_visible,
                dimmed,
                lang: self.lang,
                banner: banner.clone(),
                link: link.clone(),
                hovered,
                assistant,
                progress,
                search: pane.search.as_ref().map(SearchState::revision),
                preedit: preedit.clone(),
                hints: None,
                triggers: timeline.triggers_generation(),
            });
            let palette = &*pane_palette;
            let lang = self.lang;
            self.frames.update(id, key, || {
                let mut frame = Frame::capture(
                    &*term,
                    &timeline,
                    &rows,
                    palette,
                    focused,
                    cursor_visible,
                    &pane.block_selection,
                );
                frame.attach_images(&graphics::lock(&pane.terminal.images));
                let found = highlights::highlights(&mut timeline, &rows, &term);
                frame.highlight_triggers(&rows, &found, palette);
                if let Some((view, thickness)) = progress {
                    frame.show_progress(view, thickness);
                }
                if let Some(block) = hovered {
                    frame::offer_bookmark(&mut frame.cards, &timeline, &rows, block);
                }
                if let Some(hovered) = assistant {
                    frame::offer_assistant(&mut frame.cards, &timeline, &rows, hovered);
                }
                pane.fold_animations
                    .borrow_mut()
                    .apply(&mut frame.cards, &rows, now);
                if let Some(search) = &pane.search {
                    let (matches, current) = search_highlights(search, &rows, &*term);
                    frame.highlight_matches(&rows, &matches, current, &palette.ui);
                }
                if let Some((source, range)) = &link {
                    frame.underline_link(&rows, *source, range);
                }
                if let Some((preedit, shift)) = &preedit {
                    frame.with_preedit(preedit, *shift);
                }
                frame.lang = lang;
                if dimmed {
                    frame = frame.dimmed(INACTIVE_PANE_DIM);
                }
                frame.banner = banner;
                frame
            });
        }
        // While the input method composes, the scene draws its caret.
        let popup_colors = PopupColors::of(&self.palette);
        let cursor = active
            .filter(|id| composing.as_ref().is_none_or(|(owner, _)| owner != id))
            .and_then(|id| self.effect_cursor(id));
        let effect = self.effects.frame(now, self.focused, cursor);
        self.renderer.set_effect_frame(effect);
        let overlay = match (&dialog, &palette, &rename, &popup, &menu, &art) {
            (Some(dialog), ..) => Some(chrome::scene::Overlay::Dialog(dialog)),
            (_, Some(palette), ..) => Some(chrome::scene::Overlay::Palette(palette)),
            (_, _, Some(rename), ..) => Some(chrome::scene::Overlay::Name(rename)),
            (_, _, _, Some(popup), ..) => {
                Some(chrome::scene::Overlay::SnippetPopup(popup, popup_colors))
            }
            (_, _, _, _, Some(menu), _) => Some(chrome::scene::Overlay::Menu(menu)),
            (.., Some(art)) => Some(chrome::scene::Overlay::Art(art)),
            _ => None,
        };
        let window = self.effects.window_frame(now, self.focused, cursor);
        self.renderer.set_window_frame(window);
        let search_bars = self.search_bars(&layout);
        let tmux_cards = self.tmux_cards(&layout);
        let chrome_metrics = self.ui_metrics(UiFont::Chrome);
        let tab_bar_rect = self.tab_bar().rect;
        let hint_help = self.hint_help(tab_bar_rect);
        // The pane or the provider may have changed since the last frame.
        let assistant_shown = self.side_layout().assistant.is_some();
        if assistant_shown {
            self.probe_provider();
        }
        let providers = self.assistant_providers();
        let selected = self.assistant_choice();
        let (models, default_model) = self.assistant_models(selected.as_ref());
        let (locality, preview_always, additions) = self.assistant_view(selected.as_ref());
        let reads_images = selected
            .as_ref()
            .is_some_and(|choice| self.reads_images(choice));
        // Taken out of its pane for the frame: the panes to draw borrow the workspace.
        let mut chat = assistant_shown
            .then(|| self.workspace.active_pane_id())
            .flatten()
            .and_then(|id| {
                Some((
                    id,
                    std::mem::take(&mut self.workspace.pane_mut(id)?.assistant),
                ))
            });
        let prompt = chat
            .as_ref()
            .and_then(|(id, _)| self.workspace.pane(*id))
            .map(Pane::prompt_state)
            .unwrap_or_default();
        let fonts: Vec<_> = shown
            .iter()
            .filter_map(|&id| Some((id, self.pane_font(id)?)))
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
        // A frame without its panes waits for them, unless it shows the settings tab.
        if panes.is_empty() && !self.settings_shown() {
            drop(panes);
            if let Some((id, chat)) = chat
                && let Some(pane) = self.workspace.pane_mut(id)
            {
                pane.assistant = chat;
            }
            return;
        }
        let mut bar = self.tab_bar();
        if let Some(Drag::Tab { index, grab_offset }) = &self.drag {
            let (x, y) = self.mouse_pixel();
            bar.dragged(*index, bar.along(x, y) - grab_offset);
        }
        let mut pane_bars = self.pane_bars(&layout, active);
        match self.hovered_button {
            Some(chrome::ChromeButton::Settings) => bar.settings_hovered = true,
            Some(chrome::ChromeButton::TabClose(index)) => {
                if let Some(tab) = bar.tabs.get_mut(index) {
                    tab.close_hovered = true;
                }
            }
            Some(chrome::ChromeButton::PaneClose(id)) => {
                if let Some(pane_bar) = pane_bars.iter_mut().find(|b| b.pane == id) {
                    pane_bar.close_hovered = true;
                }
            }
            Some(chrome::ChromeButton::NewTab) => bar.new_tab_hovered = true,
            Some(chrome::ChromeButton::NewTabMenu) => bar.new_tab_menu_hovered = true,
            Some(chrome::ChromeButton::Tmux(..)) | None => {}
        }
        let highlight = match &self.drag {
            Some(Drag::Pane {
                started: true,
                target: Some(target),
                ..
            }) => drop::highlight(*target, &layout, Some(&bar)),
            _ => None,
        };
        let mut ui = chrome::scene::build(
            &layout,
            active,
            &pane_bars,
            Some(&bar),
            overlay,
            &self.palette.ui,
            self.renderer.is_srgb(),
        );
        ui.background = Some(gpu_color(self.palette.background, self.renderer.is_srgb()));
        for card in &tmux_cards {
            let hovered = match self.hovered_button {
                Some(chrome::ChromeButton::Tmux(pane, button)) if pane == card.pane => Some(button),
                _ => None,
            };
            chrome::scene::tmux_card(
                card,
                hovered,
                &self.palette.ui,
                self.renderer.is_srgb(),
                &mut ui,
            );
        }
        let error = self.progress_colors().error;
        for search_bar in &search_bars {
            chrome::scene::search_bar(
                search_bar,
                &self.palette.ui,
                error,
                self.renderer.is_srgb(),
                &mut ui,
            );
        }
        if let Some((lines, fade)) = &hint_help {
            chrome::scene::hint_bar(
                tab_bar_rect,
                lines,
                *fade,
                chrome_metrics,
                &self.palette.ui,
                self.renderer.is_srgb(),
                &mut ui,
            );
        }
        if let Some(honeycomb) = &self.honeycomb {
            let color = gpu_color(self.palette.cursor, self.renderer.is_srgb());
            let scale = self.window.scale_factor() as f32;
            ui.rects.extend(honeycomb.rects(now, scale, color));
        }
        if let Some(highlight) = highlight {
            chrome::scene::drop_highlight(
                highlight,
                &self.palette.ui,
                self.renderer.is_srgb(),
                &mut ui,
            );
        }
        if let Some(hints) = &key_hints {
            chrome::scene::key_hints(hints, &self.palette.ui, self.renderer.is_srgb(), &mut ui);
        }
        if let Some(tip) = &tip {
            let mut card = UiLayer::default();
            chrome::scene::tip(tip, &self.palette.ui, self.renderer.is_srgb(), &mut card);
            // In the hint mode the bubble goes on the top layer, over the labels.
            if hint_help.is_some() {
                ui.overlay_rects.append(&mut card.rects);
                ui.overlay_texts.append(&mut card.texts);
            } else {
                ui.rects.append(&mut card.rects);
                ui.texts.append(&mut card.texts);
            }
        }
        self.tip_drawn = tip;
        self.tmux_cards_drawn = tmux_cards;
        if let Some(tooltip) = &tooltip {
            chrome::scene::tooltip(tooltip, &self.palette.ui, self.renderer.is_srgb(), &mut ui);
        }
        let settings_area = self.settings_shown().then(|| self.settings_area());
        let sides = self.side_layout();
        let help_area = sides.help;
        let assistant_area = sides.assistant;
        let tabs_area = sides.tabs;
        let front = self.assistant.front;
        // The export window is drawn over everything.
        let export_area = self.export_open().then(|| {
            let size = self.window.inner_size();
            Rect::from_size(size.width, size.height)
        });
        let area = export_area
            .unwrap_or_else(|| egui_area(&[settings_area, help_area, assistant_area, tabs_area]));
        let scale = self.window.scale_factor() as f32;
        let lang = self.lang;
        let gpu = self.renderer.gpu().clone();
        if let Some(settings) = self.settings.as_mut()
            && settings.wants_snippet_dirs()
        {
            let dirs = self
                .workspace
                .panes()
                .filter_map(|(_, pane)| pane.terminal.local_dir())
                .collect();
            let active = self
                .workspace
                .active_pane()
                .and_then(|pane| pane.terminal.local_dir());
            settings.set_snippet_dirs(dirs, active);
        }
        let mut links = Vec::new();
        let mut asked = crate::settings::HelpRequest::default();
        let mut capture = None;
        let mut export_request = None;
        let mut picked = None;
        let rendered = match self.egui.as_mut() {
            Some(layer) => {
                let settings = &mut self.settings;
                let help = &mut self.help;
                let assistant = &mut self.assistant.panel;
                let mut export = match &mut self.overlay {
                    Some(Overlay::Export(window)) => Some(window),
                    _ => None,
                };
                let keys = &self.keybindings;
                links = layer.prepare(&gpu, area, |ui| {
                    if let Some(settings) = settings.as_mut()
                        && let Some(rect) = settings_area
                    {
                        let rect = rect_in_points(rect, scale);
                        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                            settings.show(ui);
                        });
                    }
                    if let Some(rect) = tabs_area {
                        let rect = rect_in_points(rect, scale);
                        picked = picked.or(assistant_panel::tabs(ui, rect, lang, front));
                    }
                    if let Some(rect) = assistant_area {
                        let view = assistant_panel::View {
                            chat: chat.as_mut().map(|(_, chat)| chat),
                            providers: &providers,
                            selected: selected.as_ref(),
                            models: &models,
                            default_model: default_model.as_deref(),
                            locality,
                            preview_always,
                            prompt,
                            additions,
                            reads_images,
                        };
                        assistant.show(ui, rect_in_points(rect, scale), lang, view);
                    }
                    if let Some(rect) = help_area {
                        help.show(ui, rect_in_points(rect, scale), lang, keys);
                    }
                    if let Some(window) = export.as_mut() {
                        export_request = export_request.or(window.show(ui, lang));
                    }
                });
                if let Some(settings) = settings.as_mut() {
                    asked = settings.write_shown();
                    capture = settings.take_layout_capture();
                }
                // The size of the drawn texture, not of the window: right after a resize
                // the window is already at its new size while the surface is not yet.
                let mut paint = |encoder: &mut wgpu::CommandEncoder,
                                 view: &wgpu::TextureView,
                                 size: (u32, u32)| {
                    layer.paint(&gpu, encoder, view, size);
                };
                self.renderer.render_with(&panes, &ui, Some(&mut paint))
            }
            None => self.renderer.render(&panes, &ui),
        };
        if let Some((id, chat)) = chat
            && let Some(pane) = self.workspace.pane_mut(id)
        {
            pane.assistant = chat;
        }
        self.open_links(links);
        if let Some(name) = capture {
            self.write_layout(&name);
            if let Some(settings) = self.settings.as_mut() {
                settings.layouts_saved();
            }
        }
        self.after_help_frame();
        self.after_assistant_frame();
        if let Some(side) = picked {
            self.show_side(side);
        }
        if let Some(request) = export_request {
            self.export_request(request);
        }
        if let Some(field) = asked.setting {
            self.show_help_topic(&HelpTopic::Setting(field));
        }
        if let Some((page, anchor)) = asked.section {
            self.show_help_topic(&HelpTopic::Section { page, anchor });
        }
        if asked.changelog {
            self.show_help_topic(&HelpTopic::WhatsNew(None));
        }
        // The egui frame gave the pointer shape it wants.
        if self.settings_shown()
            || self.help.is_open()
            || self.assistant.panel.is_open()
            || self.export_open()
        {
            self.update_pointer();
        }
        match rendered {
            Ok(true) if self.first_frame.frame_drawn() => {
                perf::mark("first frame drawn after PTY output");
            }
            Ok(_) => {}
            Err(error) => log::error!("render failed: {error:#}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CREATED: PhysicalSize<u32> = PhysicalSize::new(960, 600);

    #[test]
    fn maximize_hold_waits_while_the_window_keeps_its_creation_size() {
        let shown = Instant::now();
        let hold = MaximizeHold::new(CREATED, shown);
        assert_eq!(hold.wait(CREATED, shown), Some(shown + MAXIMIZE_WAIT));
    }

    #[test]
    fn maximize_hold_draws_once_the_window_is_maximized() {
        let shown = Instant::now();
        let hold = MaximizeHold::new(CREATED, shown);
        assert_eq!(hold.wait(PhysicalSize::new(2560, 1370), shown), None);
    }

    #[test]
    fn maximize_hold_draws_anyway_after_its_longest_wait() {
        let shown = Instant::now();
        let hold = MaximizeHold::new(CREATED, shown);
        assert_eq!(hold.wait(CREATED, shown + MAXIMIZE_WAIT), None);
    }
}
