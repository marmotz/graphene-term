//! Fourth step of a frame: the egui panels and windows, and what the user asked in
//! them.

use crate::assistant::answer::Prompt;
use crate::assistant::chat::{Chat, Choice};
use crate::assistant::panel as assistant_panel;
use crate::assistant::panel::AssistantPanel;
use crate::assistant::panel::layout::Side;
use crate::assistant::provider::{Addition, Locality};
use crate::help::HelpPanel;
use crate::i18n::Lang;
use crate::input::ime::Preedit;
use crate::input::keybindings::Keybindings;
use crate::renderer::Gpu;
use crate::renderer::chrome::command_palette::Outcome;
use crate::renderer::chrome::name_box::NameOutcome;
use crate::renderer::chrome::tab_bar::{TabBarLayout, UiMetrics};
use crate::renderer::chrome::tmux_card::TmuxButton;
use crate::renderer::chrome::watch_box::WatchOutcome;
use crate::renderer::egui_layer::bubbles::Bubble;
use crate::renderer::egui_layer::command_palette::PaletteClick;
use crate::renderer::egui_layer::dialog_box::DialogClick;
use crate::renderer::egui_layer::{
    EguiLayer, Painted, banner, bubbles, modal, pane_bar, rect_in_points, search_bar,
    selection_bar, tab_bar, tmux_card,
};
use crate::renderer::frame::redact::ScreenMask;
use crate::settings::Requests;
use crate::snippets::fill::FillOutcome;
use crate::terminal::PaneId;
use crate::terminal::layout::Rect;
use crate::terminal::pane::Pane;
use crate::theme::palette::{Palette, UiColors};
use crate::workspace::Workspace;
use alacritty_terminal::vte::ansi::Rgb;
use egui::epaint::ClippedShape;
use std::path::PathBuf;
use winit::event_loop::ActiveEventLoop;

use super::super::compare::{self, CompareTab};
use super::super::egui::egui_area;
use super::super::{Overlay, Session};
use super::collect::Boxes;
use super::interface::Bars;
use super::overlay_view::{self, NameAsked, OverlayAsked, PaletteAsked, SnippetAsked, WatchAsked};
use crate::state::compare::CompareState;

/// What the assistant panel shows, read from the session before the panes borrow it.
pub(super) struct AssistantData {
    providers: Vec<String>,
    selected: Option<Choice>,
    models: Vec<Option<String>>,
    default_model: Option<String>,
    locality: Option<Locality>,
    preview_always: bool,
    additions: &'static [Addition],
    reads_images: bool,
    prompt: Prompt,
    /// Taken out of its pane for the frame: the panes to draw borrow the workspace.
    chat: Option<(PaneId, Chat)>,
}

/// Where the egui panels are drawn, in window pixels.
pub(super) struct Areas {
    help: Option<Rect>,
    assistant: Option<Rect>,
    tabs: Option<Rect>,
    /// The comparison covering the panes.
    pub(super) comparison: Option<Rect>,
    front: Side,
    /// The area of the egui texture: that of all of the above.
    area: Rect,
}

/// The state the egui panels change.
pub(super) struct Widgets<'a> {
    /// The comparison covering the panes.
    pub(super) comparison: Option<(&'a mut CompareTab, CompareState)>,
    pub(super) help: &'a mut HelpPanel,
    pub(super) assistant: &'a mut AssistantPanel,
    pub(super) overlay: &'a mut Option<Overlay>,
    pub(super) keys: &'a Keybindings,
    pub(super) preedit: Option<&'a Preedit>,
    pub(super) palette: &'a Palette,
    /// The masking of the secrets of the screen.
    pub(super) mask: ScreenMask<'a>,
}

/// What the user asked in the egui panels during the frame.
#[derive(Default)]
pub(super) struct Asked {
    links: Vec<String>,
    settings: Requests,
    overlay: Option<OverlayAsked>,
    /// A button of the comparison.
    comparison: Option<compare::Ask>,
    /// Where the input method places its candidate window in the field of a box (see
    /// [`overlay_view::OverlayFrame::ime_area`]) or of a search bar.
    ime_area: Option<egui::Rect>,
    picked: Option<Side>,
}

impl Session {
    pub(super) fn assistant_data(&mut self) -> AssistantData {
        // The pane or the provider may have changed since the last frame.
        let shown = self.side_layout().assistant.is_some();
        if shown {
            self.probe_provider();
        }
        let providers = self.assistant.providers();
        let selected = self.assistant_choice();
        let (models, default_model) = self.assistant.models(selected.as_ref());
        let (locality, preview_always, additions) = self.assistant.view(selected.as_ref());
        let reads_images = selected
            .as_ref()
            .is_some_and(|choice| self.assistant.reads_images(choice));
        let chat = shown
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
        AssistantData {
            providers,
            selected,
            models,
            default_model,
            locality,
            preview_always,
            additions,
            reads_images,
            prompt,
            chat,
        }
    }

    /// Gives its chat back to the pane it was taken from.
    pub(super) fn restore_chat(&mut self, data: AssistantData) {
        if let Some((id, chat)) = data.chat
            && let Some(pane) = self.workspace.pane_mut(id)
        {
            pane.assistant = chat;
        }
    }

    pub(super) fn egui_areas(&self) -> Areas {
        let sides = self.side_layout();
        // A modal box is drawn over everything.
        let overlay = self.egui_overlay_open().then(|| {
            let size = self.window.inner_size();
            Rect::from_size(size.width, size.height)
        });
        let comparison = self.comparing().then(|| self.geometry().area);
        let area = overlay
            .unwrap_or_else(|| egui_area(&[sides.help, sides.assistant, sides.tabs, comparison]));
        Areas {
            help: sides.help,
            assistant: sides.assistant,
            tabs: sides.tabs,
            comparison,
            front: self.assistant.front,
            area,
        }
    }

    /// Applies what the user asked in the egui panels, once the frame is drawn.
    pub(super) fn apply_asked(&mut self, asked: Asked, event_loop: &ActiveEventLoop) {
        self.open_links(asked.links);
        self.after_help_frame();
        self.after_assistant_frame();
        if let Some(side) = asked.picked {
            self.show_side(side);
        }
        let scale = self.window.scale_factor() as f32;
        self.field_ime_area = asked.ime_area.map(|area| Rect {
            x: area.left() * scale,
            y: area.top() * scale,
            width: area.width() * scale,
            height: area.height() * scale,
        });
        match asked.overlay {
            Some(OverlayAsked::Export(request)) => self.export_request(request),
            Some(OverlayAsked::Onboarding(request)) => self.onboarding_request(request),
            Some(OverlayAsked::History(ask)) => self.history_ask(ask),
            Some(OverlayAsked::Name(NameAsked::Cancel)) => {
                self.name_box_outcome(NameOutcome::Cancel);
            }
            Some(OverlayAsked::Name(NameAsked::Caret(at))) => {
                if let Some(Overlay::Name(rename)) = &mut self.overlay {
                    rename.edit(|field| {
                        field.click(at);
                        false
                    });
                    self.window.request_redraw();
                }
            }
            Some(OverlayAsked::Watch(WatchAsked::Cancel)) => {
                self.watch_box_outcome(WatchOutcome::Cancel);
            }
            Some(OverlayAsked::Watch(WatchAsked::Caret(field, at))) => {
                if let Some(Overlay::Watch(watch)) = &mut self.overlay {
                    watch.click(field, at);
                    self.window.request_redraw();
                }
            }
            Some(OverlayAsked::Palette(asked)) => self.palette_asked(asked, event_loop),
            Some(OverlayAsked::Snippet(SnippetAsked::Cancel)) => {
                self.snippet_popup_outcome(FillOutcome::Cancel);
            }
            Some(OverlayAsked::Snippet(SnippetAsked::Value { param, offset })) => {
                if let Some(Overlay::SnippetPopup(fill)) = &mut self.overlay
                    && fill.click(param, offset)
                {
                    self.window.request_redraw();
                }
            }
            Some(OverlayAsked::Dialog(DialogClick::Button(answer))) => {
                self.answer_dialog(answer, event_loop);
            }
            Some(OverlayAsked::Dialog(DialogClick::DontAsk)) => self.toggle_dont_ask(),
            Some(OverlayAsked::CloseArt) => self.close_art(),
            None => {}
        }
        // After the box it may come from.
        if let Some(ask) = asked.comparison {
            self.compare_asked(ask);
        }
        self.apply_settings_requests(asked.settings);
        // The egui frame gave the pointer shape it wants.
        if self.help.is_open() || self.assistant.panel.is_open() || self.egui_overlay_open() {
            self.update_pointer();
        }
    }
}

impl Session {
    /// Applies what the mouse asked of the command palette.
    fn palette_asked(&mut self, asked: PaletteAsked, event_loop: &ActiveEventLoop) {
        let Some(Overlay::Palette { palette, .. }) = &mut self.overlay else {
            return;
        };
        let outcome = match asked {
            PaletteAsked::Close => Some(Outcome::Close),
            PaletteAsked::Click(PaletteClick::Row(index)) => palette.choose(index, self.modifiers),
            PaletteAsked::Click(PaletteClick::Help) => Some(palette.help()),
            PaletteAsked::Click(PaletteClick::Caret(at)) => {
                palette.edit(|query| {
                    query.click(at);
                    false
                });
                None
            }
            PaletteAsked::Scroll(rows) => {
                palette.scroll_by(rows);
                None
            }
        };
        match outcome {
            Some(outcome) => self.palette_outcome(outcome, event_loop),
            None => self.window.request_redraw(),
        }
    }
}

/// The folder of each local pane, sorted, and that of the active one.
pub(in crate::app) fn pane_dirs(workspace: &Workspace<Pane>) -> (Vec<PathBuf>, Option<PathBuf>) {
    let mut dirs: Vec<PathBuf> = workspace
        .panes()
        .filter_map(|(_, pane)| pane.terminal.local_dir())
        .collect();
    // The panes come in no particular order.
    dirs.sort();
    dirs.dedup();
    let active = workspace
        .active_pane()
        .and_then(|pane| pane.terminal.local_dir());
    (dirs, active)
}

/// The parts of the window the frame draws whatever views are shown.
pub(super) struct ChromeView<'a> {
    pub(super) tab_bar: &'a TabBarLayout,
    pub(super) bars: &'a Bars,
    /// The button of a tmux card under the pointer.
    pub(super) tmux_hovered: Option<(PaneId, TmuxButton)>,
    /// The search bar the input method composes in.
    pub(super) search_preedit: Option<&'a str>,
    /// The terminal red, for an invalid search.
    pub(super) error: Rgb,
    /// Height of a line of text in the interface font, in pixels.
    pub(super) line_height: f32,
    /// Height of a line of text in the palette font, in pixels.
    pub(super) title_line_height: f32,
    /// Whether another egui view is shown.
    pub(super) views: bool,
    /// Whether a comparison covers the panes.
    pub(super) covering: bool,
    pub(super) boxes: &'a Boxes,
    /// Metrics of the interface font.
    pub(super) metrics: UiMetrics,
    /// Whether a modal box is open, which the bubbles stay readable over.
    pub(super) modal: bool,
}

/// The bubbles of `boxes` under the views, then those over them, both bottom to top. In
/// the hint mode the tip goes over the views with the help of the mode. The toasts go
/// over a comparison `covering` the panes, which would hide them.
fn bubble_order(
    boxes: &Boxes,
    hint_mode: bool,
    covering: bool,
) -> (Vec<Bubble<'_>>, Vec<Bubble<'_>>) {
    let tip = boxes.tip.as_ref().map(Bubble::Tip);
    let (low_tip, high_tip) = if hint_mode { (None, tip) } else { (tip, None) };
    let under = [boxes.key_hints.as_ref().map(Bubble::KeyHints), low_tip];
    let over = [high_tip, boxes.tooltip.as_ref().map(Bubble::Tooltip)];
    let mut under: Vec<_> = under.into_iter().flatten().collect();
    let mut over: Vec<_> = over.into_iter().flatten().collect();
    // The keys are over everything, modal boxes included.
    over.extend(boxes.shown_keys.as_ref().map(Bubble::ShownKeys));
    let toasts = boxes.toasts.iter().map(Bubble::Toast);
    if covering {
        over.splice(0..0, toasts);
    } else {
        under.extend(toasts);
    }
    (under, over)
}

/// The shapes of the bubbles and banners of `chrome`, then those going over the views:
/// the help of the hint mode, its tip and the tooltip.
fn bubble_shapes(
    ctx: &egui::Context,
    chrome: &ChromeView<'_>,
    colors: &UiColors,
    scale: f32,
) -> (Vec<ClippedShape>, Vec<ClippedShape>) {
    let lines = tmux_card::CardLines {
        chrome: chrome.line_height,
        title: chrome.title_line_height,
    };
    let hint_help = chrome.bars.hint_help.as_ref();
    // A modal box is over everything: the toasts stay under it.
    let covering = chrome.covering && !chrome.modal;
    let (under, over) = bubble_order(chrome.boxes, hint_help.is_some(), covering);
    let mut shapes = bubbles::bubbles(ctx, &under, colors, lines, scale);
    shapes.extend(banner::banners(
        ctx,
        &chrome.boxes.banners,
        chrome.line_height,
        scale,
    ));
    let mut top = Vec::new();
    if let Some((text, fade)) = hint_help {
        top = banner::hint_help(
            ctx,
            chrome.bars.tab_bar_rect,
            text,
            *fade,
            chrome.metrics,
            colors,
            scale,
        );
    }
    top.extend(bubbles::bubbles(ctx, &over, colors, lines, scale));
    (shapes, top)
}

/// The shapes of `chrome`: the tab bar, the pane title bars, the tmux cards then the
/// search bars, and where the input method places its candidate window in the focused
/// search bar.
fn chrome_shapes(
    ctx: &egui::Context,
    chrome: &ChromeView<'_>,
    colors: &UiColors,
    scale: f32,
) -> (Vec<ClippedShape>, Option<egui::Rect>) {
    let line = chrome.line_height;
    let mut shapes = tab_bar::tab_bar(ctx, chrome.tab_bar, colors, line, scale);
    shapes.extend(pane_bar::private_marks(
        ctx,
        &chrome.bars.private,
        colors,
        scale,
    ));
    shapes.extend(pane_bar::pane_bars(
        ctx,
        &chrome.bars.panes,
        colors,
        line,
        scale,
    ));
    shapes.extend(tmux_card::tmux_cards(
        ctx,
        &chrome.bars.tmux_cards,
        chrome.tmux_hovered,
        colors,
        tmux_card::CardLines {
            chrome: line,
            title: chrome.title_line_height,
        },
        scale,
    ));
    shapes.extend(selection_bar::selection_bars(
        ctx,
        &chrome.bars.selection,
        colors,
        line,
        scale,
    ));
    let search = search_bar::search_bars(
        ctx,
        &chrome.bars.search,
        chrome.search_preedit,
        colors,
        chrome.error,
        line,
        scale,
    );
    shapes.extend(search.shapes);
    (shapes, search.ime_area)
}

/// Runs the egui frame of the chrome and the views, painted later with the rest of the
/// window.
#[expect(clippy::too_many_arguments, reason = "the parts of one frame")]
pub(super) fn show_widgets(
    layer: &mut EguiLayer,
    gpu: &Gpu,
    widgets: Widgets<'_>,
    chrome: ChromeView<'_>,
    areas: &Areas,
    data: &mut AssistantData,
    lang: Lang,
    scale: f32,
) -> Asked {
    let Widgets {
        mut comparison,
        help,
        assistant,
        overlay,
        keys,
        preedit,
        palette,
        mask,
    } = widgets;
    // The window edits the text of these boxes itself, and of the terminal while no view
    // has a text field.
    let fields = help.is_open()
        || assistant.is_open()
        || overlay.as_ref().is_some_and(Overlay::takes_keyboard);
    layer.leave_ime_to_window(
        !fields
            || matches!(
                overlay,
                Some(
                    Overlay::Name(_)
                        | Overlay::Watch(_)
                        | Overlay::Palette { .. }
                        | Overlay::SnippetPopup(_)
                        | Overlay::History(_)
                )
            ),
    );
    let mut asked = Asked::default();
    let colors = &palette.ui;
    let mut search_ime_area = None;
    let base = |ctx: &egui::Context| {
        let (shapes, ime_area) = chrome_shapes(ctx, &chrome, colors, scale);
        search_ime_area = ime_area;
        let (bubbles, top) = bubble_shapes(ctx, &chrome, colors, scale);
        Painted {
            chrome: shapes,
            // Over a box, they go between its dimming and itself: see below.
            bubbles: if chrome.modal { Vec::new() } else { bubbles },
            top,
        }
    };
    asked.links = layer.prepare(gpu, areas.area, chrome.views, base, |ui| {
        if let Some((rect, (tab, state))) = areas.comparison.zip(comparison.as_mut()) {
            let rect = rect_in_points(rect, scale);
            asked.comparison = asked
                .comparison
                .or(compare::show(ui, rect, tab, *state, lang, palette, mask));
        }
        if let Some(rect) = areas.tabs {
            let rect = rect_in_points(rect, scale);
            asked.picked = asked
                .picked
                .or(assistant_panel::tabs(ui, rect, lang, areas.front));
        }
        if let Some(rect) = areas.assistant {
            let view = assistant_panel::View {
                chat: data.chat.as_mut().map(|(_, chat)| chat),
                providers: &data.providers,
                selected: data.selected.as_ref(),
                models: &data.models,
                default_model: data.default_model.as_deref(),
                locality: data.locality,
                preview_always: data.preview_always,
                prompt: data.prompt,
                additions: data.additions,
                reads_images: data.reads_images,
            };
            assistant.show(ui, rect_in_points(rect, scale), lang, view);
        }
        if let Some(rect) = areas.help {
            help.show(ui, rect_in_points(rect, scale), lang, keys);
        }
        if let Some(overlay) = overlay.as_mut() {
            let preedit = preedit.map(|preedit| preedit.text.as_str());
            let frame = overlay_view::show(ui, overlay, lang, preedit, palette, mask);
            asked.overlay = asked.overlay.take().or(frame.asked);
            asked.ime_area = frame.ime_area;
        }
        if chrome.modal {
            let (bubbles, _) = bubble_shapes(ui.ctx(), &chrome, colors, scale);
            ui.ctx()
                .layer_painter(modal::beneath())
                .extend(bubbles.into_iter().map(|clipped| clipped.shape));
        }
    });
    // A box over the window has the input method.
    asked.ime_area = asked.ime_area.or(search_ime_area);
    if let Some(Overlay::Onboarding(window)) = overlay.as_mut() {
        window.write_shown();
        if let Some(settings) = window.settings_mut() {
            settings.send(&mut asked.settings);
        }
    }
    asked
}

#[cfg(test)]
mod tests;
