//! The egui layer of a window: one egui context, its winit state and its wgpu renderer,
//! drawn in the window's frame. It lives as long as the window: the tab bar is painted
//! in every frame, and every other egui view (the help panel, the
//! modal boxes) is laid out in that same egui frame, so egui shares the keyboard, the
//! input method and the clipboard between them. The frame is painted in three parts: the
//! chrome (tab bar, pane title bars, search bars, tmux cards) under the rest of the
//! interface, the bubbles (banners, tip, toast, key hints) over it, then the views and
//! what stays over them (hint help, tooltip).

pub mod art_box;
pub mod banner;
pub mod bubbles;
mod canvas;
pub mod command_palette;
pub mod context_menu;
pub mod dialog_box;
pub mod fonts;
mod key_symbols;
pub mod modal;
pub mod pane_bar;
pub mod precompile;
pub mod search_bar;
pub mod search_box;
pub mod selection_bar;
pub mod snippet_box;
pub mod system_fonts;
pub mod tab_bar;
pub mod text;
pub mod text_field;
pub mod tmux_card;
pub mod visuals;

use std::sync::Arc;
use std::time::{Duration, Instant};

use cosmic_text::{FontSystem, fontdb};
use egui::ViewportId;
use egui::epaint::ClippedShape;
use winit::event::WindowEvent;
use winit::raw_window_handle::HasDisplayHandle;
use winit::window::Window;

use crate::renderer::Gpu;
use crate::terminal::layout::Rect;
use crate::theme::palette::Palette;

pub struct EguiLayer {
    /// The window the layer is drawn in.
    window: Arc<Window>,
    egui: egui_winit::State,
    renderer: egui_wgpu::Renderer,
    /// When egui asked for the next frame, for a delayed repaint (tooltips, animations).
    repaint_at: Option<Instant>,
    /// The frame [`Self::prepare`] ran last, for [`Self::paint`].
    frame: Option<Prepared>,
    /// The pointer shape egui asked for in that frame: see [`Self::pointer`].
    pointer: egui::CursorIcon,
    /// The window has the input method, not a widget of egui: see
    /// [`Self::leave_ime_to_window`].
    window_ime: bool,
    /// The last frame showed a view besides the chrome: see [`Self::prepare`].
    views: bool,
}

/// The most events of the window kept for the next frame while no view is shown.
const IDLE_EVENTS: usize = 32;

/// The shapes egui only paints in a frame, around the views it lays out.
#[derive(Default)]
pub struct Painted {
    /// Under the rest of the interface.
    pub chrome: Vec<ClippedShape>,
    /// Over the rest of the interface, under the views.
    pub bubbles: Vec<ClippedShape>,
    /// Over the views.
    pub top: Vec<ClippedShape>,
}

/// An egui frame ready to be painted.
struct Prepared {
    /// The chrome, the bubbles, then the views and what is over them.
    primitives: Vec<egui::ClippedPrimitive>,
    /// How many of `primitives` are the chrome.
    chrome: usize,
    /// How many of `primitives` are the chrome and the bubbles.
    bubbles: usize,
    /// Whether the vertices and indices of `primitives` are on the GPU.
    uploaded: bool,
    pixels_per_point: f32,
    /// Textures freed once the frame is painted: it may still use them.
    free: Vec<egui::TextureId>,
}

impl EguiLayer {
    /// Creates the layer of `window`, drawn on `gpu` by `renderer`, its text
    /// in the sans-serif font of `fonts` and its colors those of `palette`. `grid_family`
    /// is the family of the terminal grid, for [`fonts::GRID`]; the characters its
    /// fonts lack are drawn with another font of `fonts`.
    pub fn new(
        display: &dyn HasDisplayHandle,
        gpu: &Gpu,
        renderer: egui_wgpu::Renderer,
        window: Arc<Window>,
        fonts: FontSystem,
        grid_family: Option<&str>,
        palette: &Palette,
    ) -> Self {
        let max_texture_side = gpu.device.limits().max_texture_dimension_2d as usize;
        let egui = egui_winit::State::new(
            egui::Context::default(),
            ViewportId::ROOT,
            display,
            Some(window.scale_factor() as f32),
            None,
            Some(max_texture_side),
        );
        let ctx = egui.egui_ctx();
        install_fonts(ctx, fonts.db(), grid_family);
        // A zoomed egui would no longer draw the tab bar where the window hits it.
        ctx.options_mut(|options| options.zoom_with_keyboard = false);
        let system_fonts = system_fonts::SystemFonts::new(fonts);
        ctx.add_glyph_rasterizer(system_fonts.color_emoji());
        ctx.add_font_provider(Arc::new(system_fonts));
        ctx.all_styles_mut(|style| style.text_styles = fonts::text_styles());
        let mut egui = egui;
        // winit sent the focus of the window long before this layer existed, and egui
        // starts unfocused: with no `Focused` event it draws no text caret.
        egui.egui_input_mut().focused = window.has_focus();
        let layer = Self {
            window,
            egui,
            renderer,
            repaint_at: None,
            frame: None,
            pointer: egui::CursorIcon::Default,
            window_ime: false,
            views: false,
        };
        layer.recolor(palette);
        layer
    }

    /// Writes with the faces of `db`, the terminal grid's being of `grid_family`, from
    /// the next frame on.
    pub fn set_fonts(&self, db: &fontdb::Database, grid_family: Option<&str>) {
        install_fonts(self.ctx(), db, grid_family);
        self.window.request_redraw();
    }

    /// The egui context of the layer.
    pub fn ctx(&self) -> &egui::Context {
        self.egui.egui_ctx()
    }

    /// Draws the layer with the colors of `palette` from the next frame on.
    pub fn recolor(&self, palette: &Palette) {
        recolor(self.ctx(), palette);
        self.window.request_redraw();
    }

    /// Hands `event` to egui, and asks for a frame when egui wants one.
    pub fn on_window_event(&mut self, event: &WindowEvent) {
        if self.egui.on_window_event(&self.window, event).repaint {
            self.window.request_redraw();
        }
    }

    /// Keeps egui's idea of the pointer, the modifiers and the focus up to date with
    /// `event` while no view is shown, without asking for a frame: a view opened later
    /// reacts to the first press.
    pub fn observe(&mut self, event: &WindowEvent) {
        #[expect(
            clippy::let_underscore_must_use,
            reason = "only views want the frame egui asks for"
        )]
        let _ = self.egui.on_window_event(&self.window, event);
        let events = &mut self.egui.egui_input_mut().events;
        let extra = events.len().saturating_sub(IDLE_EVENTS);
        events.drain(..extra);
    }

    /// Whether the last frame showed a view besides the chrome.
    pub fn has_views(&self) -> bool {
        self.views
    }

    /// Forgets what the views closed since the last frame held: the focus of a widget,
    /// and the input method, which the window takes back.
    pub fn release_views(&mut self) {
        self.views = false;
        self.surrender_focus();
        self.egui.set_allow_ime(false);
        self.pointer = egui::CursorIcon::Default;
        self.repaint_at = None;
    }

    /// Whether egui has the keyboard: one of its widgets has the focus.
    pub fn has_focus(&self) -> bool {
        self.ctx().memory(|memory| memory.focused().is_some())
    }

    /// Whether a text field of egui has the focus, unlike a button or a switch.
    pub fn text_edit_focused(&self) -> bool {
        self.ctx().text_edit_focused()
    }

    /// Whether egui handles `Escape` itself: it closes a popup or drops a widget's focus.
    pub fn uses_escape(&self) -> bool {
        let ctx = self.ctx();
        egui::Popup::is_any_open(ctx) || self.has_focus()
    }

    /// Takes the keyboard back from the widget that has it.
    pub fn surrender_focus(&self) {
        self.ctx().memory_mut(|memory| {
            if let Some(id) = memory.focused() {
                memory.surrender_focus(id);
            }
        });
    }

    /// Hands `event`, made by a shortcut of the window, to the next frame.
    pub fn push_event(&mut self, event: egui::Event) {
        self.egui.egui_input_mut().events.push(event);
        self.window.request_redraw();
    }

    /// Whether the window keeps the input method from the next frame on, egui neither
    /// allowing nor forbidding it: a view edits a text without an egui text field.
    pub fn leave_ime_to_window(&mut self, window_ime: bool) {
        self.window_ime = window_ime;
    }

    /// Next time the layer wants a frame, when egui asked for a delayed one.
    pub fn deadline(&self) -> Option<Instant> {
        self.repaint_at
    }

    /// Requests the delayed frame once its time has come.
    pub fn wake(&mut self, now: Instant) {
        if self.repaint_at.is_some_and(|at| at <= now) {
            self.repaint_at = None;
            self.window.request_redraw();
        }
    }

    /// The pointer shape egui asked for in its last frame; none when it hides the
    /// pointer. The session applies it: egui-winit only sets the shape when it changes in
    /// its own eyes, and the session changes it too (tab bar, panes).
    pub fn pointer(&self) -> Option<winit::window::CursorIcon> {
        winit_cursor(self.pointer)
    }

    /// Runs the egui frame of the window: `base` gives the shapes egui only paints,
    /// then, when `views` are shown, `show` lays them out in `rect`, in physical pixels
    /// (both once per egui pass: egui may run a frame twice). Textures are uploaded to
    /// `gpu`: [`Self::paint_chrome`], [`Self::paint_bubbles`] then [`Self::paint`] draw
    /// it. Without views, egui asks for no further frame and leaves the pointer and the
    /// input method to the window.
    /// Returns the addresses of the links clicked in the frame, which the views decide
    /// how to open.
    pub fn prepare(
        &mut self,
        gpu: &Gpu,
        rect: Rect,
        views: bool,
        mut base: impl FnMut(&egui::Context) -> Painted,
        mut show: impl FnMut(&mut egui::Ui),
    ) -> Vec<String> {
        let mut input = self.egui.take_egui_input(&self.window);
        let scale = self.window.scale_factor() as f32;
        input.screen_rect = Some(rect_in_points(rect, scale));
        let ctx = self.ctx().clone();
        let mut painted = Painted::default();
        let mut output = ctx.run_ui(input, |ui| {
            painted = base(ui.ctx());
            show(ui);
        });
        self.views = views;
        let mut links = Vec::new();
        if views {
            self.pointer = output.platform_output.cursor_icon;
            links = take_links(&mut output.platform_output);
            if self.window_ime {
                // egui-winit calls `set_ime_allowed` only when its own flag changes.
                self.egui.set_allow_ime(false);
                output.platform_output.ime = None;
            }
            self.egui
                .handle_platform_output(&self.window, output.platform_output);
        }
        let delay = output
            .viewport_output
            .get(&ViewportId::ROOT)
            .map_or(Duration::MAX, |viewport| viewport.repaint_delay);
        self.repaint_at = if !views {
            None
        } else if delay.is_zero() {
            self.window.request_redraw();
            None
        } else {
            Instant::now().checked_add(delay)
        };

        // Drained, not borrowed: a dropped `TexturesDelta` still holding deltas is a
        // debug assertion failure.
        let mut textures = std::mem::take(&mut output.textures_delta);
        for (id, deltas) in textures.set.drain() {
            for delta in deltas {
                self.renderer
                    .update_texture(&gpu.device, &gpu.queue, id, &delta);
            }
        }
        let mut primitives = ctx.tessellate(painted.chrome, output.pixels_per_point);
        let chrome = primitives.len();
        primitives.extend(ctx.tessellate(painted.bubbles, output.pixels_per_point));
        let bubbles = primitives.len();
        if views {
            primitives.extend(ctx.tessellate(output.shapes, output.pixels_per_point));
        }
        primitives.extend(ctx.tessellate(painted.top, output.pixels_per_point));
        // A frame left unpainted frees its textures now.
        if let Some(stale) = self.frame.take() {
            self.free(stale.free);
        }
        self.frame = Some(Prepared {
            primitives,
            chrome,
            bubbles,
            uploaded: false,
            pixels_per_point: output.pixels_per_point,
            free: textures.free.drain().collect(),
        });
        links
    }

    /// Records the chrome of the frame [`Self::prepare`] ran into `encoder`, over
    /// `view`, a texture of `size` pixels holding the window's frame.
    pub fn paint_chrome(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        size: (u32, u32),
    ) {
        let Some(mut frame) = self.frame.take() else {
            return;
        };
        let range = 0..frame.chrome;
        self.paint_range(gpu, encoder, view, size, &mut frame, range);
        self.frame = Some(frame);
    }

    /// Records the bubbles of the frame into `encoder`, over `view`.
    pub fn paint_bubbles(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        size: (u32, u32),
    ) {
        let Some(mut frame) = self.frame.take() else {
            return;
        };
        let range = frame.chrome..frame.bubbles;
        self.paint_range(gpu, encoder, view, size, &mut frame, range);
        self.frame = Some(frame);
    }

    /// Records the rest of the frame, the views and what is over them, into `encoder`,
    /// over `view`, then lets the frame go.
    pub fn paint(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        size: (u32, u32),
    ) {
        let Some(mut frame) = self.frame.take() else {
            return;
        };
        let range = frame.bubbles..frame.primitives.len();
        self.paint_range(gpu, encoder, view, size, &mut frame, range);
        // Freed once recorded: the textures are only released after the submit.
        self.free(frame.free);
    }

    /// Records the `range` of the primitives of `frame`, the ranges painted in order.
    fn paint_range(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        size: (u32, u32),
        frame: &mut Prepared,
        range: std::ops::Range<usize>,
    ) {
        if range.is_empty() {
            return;
        }
        let screen = frame.screen(size);
        self.upload(gpu, encoder, frame, &screen);
        // Painted already: an empty clip skips them, their buffers still counted.
        for primitive in &mut frame.primitives[..range.start] {
            primitive.clip_rect = egui::Rect::NOTHING;
        }
        self.render(encoder, view, &frame.primitives[..range.end], &screen);
    }

    /// Puts the vertices of `frame` on the GPU, once.
    fn upload(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        frame: &mut Prepared,
        screen: &egui_wgpu::ScreenDescriptor,
    ) {
        if std::mem::replace(&mut frame.uploaded, true) {
            return;
        }
        let callbacks = self.renderer.update_buffers(
            &gpu.device,
            &gpu.queue,
            encoder,
            &frame.primitives,
            screen,
        );
        // Paint callbacks run before the frame's own commands.
        if !callbacks.is_empty() {
            gpu.queue.submit(callbacks);
        }
    }

    /// Records a pass painting `primitives`, the first ones of the uploaded frame.
    fn render(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        primitives: &[egui::ClippedPrimitive],
        screen: &egui_wgpu::ScreenDescriptor,
    ) {
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("egui pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        self.renderer
            .render(&mut pass.forget_lifetime(), primitives, screen);
    }

    fn free(&mut self, ids: Vec<egui::TextureId>) {
        for id in ids {
            self.renderer.free_texture(&id);
        }
    }
}

impl Prepared {
    /// The screen of the frame drawn into a texture of `size` pixels.
    fn screen(&self, size: (u32, u32)) -> egui_wgpu::ScreenDescriptor {
        egui_wgpu::ScreenDescriptor {
            size_in_pixels: [size.0, size.1],
            pixels_per_point: self.pixels_per_point,
        }
    }
}

/// Gives `ctx` the faces of `db` it writes with.
fn install_fonts(ctx: &egui::Context, db: &fontdb::Database, grid_family: Option<&str>) {
    let faces = fonts::Faces::of(db).with_grid(db, grid_family);
    ctx.set_fonts(fonts::definitions(faces));
}

/// The area `rect`, in physical pixels, in the points of a window of `scale`: the
/// rectangle egui lays the frame out in.
pub fn rect_in_points(rect: Rect, scale: f32) -> egui::Rect {
    egui::Rect::from_min_size(
        egui::pos2(rect.x / scale, rect.y / scale),
        egui::vec2(rect.width / scale, rect.height / scale),
    )
}

/// Takes the links opened in `output` out of it: egui-winit would open them in the
/// browser, while a link of the help panel shows a page of the panel.
fn take_links(output: &mut egui::PlatformOutput) -> Vec<String> {
    let mut links = Vec::new();
    output.commands.retain(|command| match command {
        egui::OutputCommand::OpenUrl(open) => {
            links.push(open.url.clone());
            false
        }
        _ => true,
    });
    links
}

/// Draws the layer with the colors of `palette` from the next frame on.
fn recolor(ctx: &egui::Context, palette: &Palette) {
    ctx.set_theme(visuals::theme(palette.background));
    ctx.set_visuals(visuals::visuals(palette));
    visuals::set_match_background(ctx, palette);
}

/// The winit shape of the egui pointer `icon`, as egui-winit maps it; none when egui
/// hides the pointer.
fn winit_cursor(icon: egui::CursorIcon) -> Option<winit::window::CursorIcon> {
    use egui::CursorIcon as Egui;
    use winit::window::CursorIcon as Winit;
    Some(match icon {
        Egui::None => return None,
        Egui::Default => Winit::Default,
        Egui::Help => Winit::Help,
        Egui::ContextMenu => Winit::ContextMenu,
        Egui::PointingHand => Winit::Pointer,
        Egui::Progress => Winit::Progress,
        Egui::Wait => Winit::Wait,
        Egui::Cell => Winit::Cell,
        Egui::Crosshair => Winit::Crosshair,
        Egui::Text => Winit::Text,
        Egui::VerticalText => Winit::VerticalText,
        Egui::Alias => Winit::Alias,
        Egui::Copy => Winit::Copy,
        Egui::Move => Winit::Move,
        Egui::NoDrop => Winit::NoDrop,
        Egui::NotAllowed => Winit::NotAllowed,
        Egui::Grab => Winit::Grab,
        Egui::Grabbing => Winit::Grabbing,
        Egui::AllScroll => Winit::AllScroll,
        Egui::ResizeHorizontal => Winit::EwResize,
        Egui::ResizeNeSw => Winit::NeswResize,
        Egui::ResizeNwSe => Winit::NwseResize,
        Egui::ResizeVertical => Winit::NsResize,
        Egui::ResizeEast => Winit::EResize,
        Egui::ResizeSouthEast => Winit::SeResize,
        Egui::ResizeSouth => Winit::SResize,
        Egui::ResizeSouthWest => Winit::SwResize,
        Egui::ResizeWest => Winit::WResize,
        Egui::ResizeNorthWest => Winit::NwResize,
        Egui::ResizeNorth => Winit::NResize,
        Egui::ResizeNorthEast => Winit::NeResize,
        Egui::ResizeColumn => Winit::ColResize,
        Egui::ResizeRow => Winit::RowResize,
        Egui::ZoomIn => Winit::ZoomIn,
        Egui::ZoomOut => Winit::ZoomOut,
    })
}

#[cfg(test)]
mod tests;
