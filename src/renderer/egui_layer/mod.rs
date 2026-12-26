//! The egui layer of a window: one egui context, its winit state and its wgpu renderer,
//! drawn over the window's frame, redrawn on demand. Every egui view of the window (the
//! settings tab, the help panel) is laid out in one frame of this layer, so egui shares
//! the keyboard, the input method and the clipboard between them.

pub mod fonts;
pub mod search_box;
pub mod text;
pub mod visuals;

use std::sync::Arc;
use std::time::{Duration, Instant};

use cosmic_text::fontdb;
use egui::ViewportId;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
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
}

/// An egui frame ready to be painted.
struct Prepared {
    primitives: Vec<egui::ClippedPrimitive>,
    pixels_per_point: f32,
    /// Textures freed once the frame is painted: it may still use them.
    free: Vec<egui::TextureId>,
}

impl EguiLayer {
    /// Creates the layer of `window`, drawn on `gpu` into textures of `format`, its text
    /// in the sans-serif font of `fonts` and its colors those of `palette`.
    pub fn new(
        event_loop: &ActiveEventLoop,
        gpu: &Gpu,
        format: wgpu::TextureFormat,
        window: Arc<Window>,
        fonts: &fontdb::Database,
        palette: &Palette,
    ) -> Self {
        let renderer =
            egui_wgpu::Renderer::new(&gpu.device, format, egui_wgpu::RendererOptions::default());
        let max_texture_side = gpu.device.limits().max_texture_dimension_2d as usize;
        let egui = egui_winit::State::new(
            egui::Context::default(),
            ViewportId::ROOT,
            event_loop,
            Some(window.scale_factor() as f32),
            None,
            Some(max_texture_side),
        );
        let ctx = egui.egui_ctx();
        ctx.set_fonts(fonts::definitions(fonts::Faces::of(fonts)));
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
        };
        layer.recolor(palette);
        layer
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

    /// Whether egui has the keyboard: one of its widgets has the focus.
    pub fn has_focus(&self) -> bool {
        self.ctx().memory(|memory| memory.focused().is_some())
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

    /// Runs the egui frame laid out in `rect`, in physical pixels, its views drawn by
    /// `show` (once per egui pass: egui may run a frame twice), and uploads its textures
    /// to `gpu`: [`Self::paint`] then draws it. Returns the addresses of the links
    /// clicked in the frame, which the views decide how to open.
    pub fn prepare(
        &mut self,
        gpu: &Gpu,
        rect: Rect,
        show: impl FnMut(&mut egui::Ui),
    ) -> Vec<String> {
        let mut input = self.egui.take_egui_input(&self.window);
        let scale = self.window.scale_factor() as f32;
        input.screen_rect = Some(rect_in_points(rect, scale));
        let ctx = self.ctx().clone();
        let mut output = ctx.run_ui(input, show);
        self.pointer = output.platform_output.cursor_icon;
        let links = take_links(&mut output.platform_output);
        self.egui
            .handle_platform_output(&self.window, output.platform_output);
        let delay = output
            .viewport_output
            .get(&ViewportId::ROOT)
            .map_or(Duration::MAX, |viewport| viewport.repaint_delay);
        self.repaint_at = if delay.is_zero() {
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
        let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
        // A frame left unpainted frees its textures now.
        if let Some(stale) = self.frame.take() {
            self.free(stale.free);
        }
        self.frame = Some(Prepared {
            primitives,
            pixels_per_point: output.pixels_per_point,
            free: textures.free.drain().collect(),
        });
        links
    }

    /// Records the frame [`Self::prepare`] ran into `encoder`, over `view`, a texture of
    /// `size` pixels holding the window's frame.
    pub fn paint(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        size: (u32, u32),
    ) {
        let Some(frame) = self.frame.take() else {
            return;
        };
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [size.0, size.1],
            pixels_per_point: frame.pixels_per_point,
        };
        let callbacks = self.renderer.update_buffers(
            &gpu.device,
            &gpu.queue,
            encoder,
            &frame.primitives,
            &screen,
        );
        // Paint callbacks run before the frame's own commands.
        if !callbacks.is_empty() {
            gpu.queue.submit(callbacks);
        }
        {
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
                .render(&mut pass.forget_lifetime(), &frame.primitives, &screen);
        }
        // Freed once recorded: the textures are only released after the submit.
        self.free(frame.free);
    }

    fn free(&mut self, ids: Vec<egui::TextureId>) {
        for id in ids {
            self.renderer.free_texture(&id);
        }
    }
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
mod tests {
    use super::*;

    #[test]
    fn the_egui_pointer_shapes_become_the_winit_ones() {
        use winit::window::CursorIcon as Winit;
        assert_eq!(
            winit_cursor(egui::CursorIcon::Default),
            Some(Winit::Default)
        );
        assert_eq!(winit_cursor(egui::CursorIcon::Text), Some(Winit::Text));
        assert_eq!(
            winit_cursor(egui::CursorIcon::PointingHand),
            Some(Winit::Pointer)
        );
        assert_eq!(
            winit_cursor(egui::CursorIcon::ResizeHorizontal),
            Some(Winit::EwResize)
        );
        assert_eq!(winit_cursor(egui::CursorIcon::None), None);
    }

    #[test]
    fn opened_links_are_taken_and_the_other_commands_kept() {
        let mut output = egui::PlatformOutput {
            commands: vec![
                egui::OutputCommand::CopyText("text".to_owned()),
                egui::OutputCommand::OpenUrl(egui::OpenUrl::same_tab("themes.md")),
                egui::OutputCommand::OpenUrl(egui::OpenUrl::new_tab("https://toml.io")),
            ],
            ..Default::default()
        };
        assert_eq!(take_links(&mut output), ["themes.md", "https://toml.io"]);
        assert_eq!(
            output.commands,
            [egui::OutputCommand::CopyText("text".to_owned())]
        );
    }

    #[test]
    fn the_frame_is_laid_out_in_its_area_in_points() {
        let area = Rect {
            x: 0.0,
            y: 60.0,
            width: 2000.0,
            height: 1140.0,
        };
        let rect = rect_in_points(area, 2.0);
        assert_eq!(rect.min, egui::pos2(0.0, 30.0));
        assert_eq!(rect.size(), egui::vec2(1000.0, 570.0));
        assert_eq!(rect_in_points(area, 1.0).min, egui::pos2(0.0, 60.0));
    }

    #[test]
    fn recoloring_draws_the_layer_with_the_given_colors() {
        let ctx = egui::Context::default();
        let palette = Palette {
            background: alacritty_terminal::vte::ansi::Rgb {
                r: 250,
                g: 250,
                b: 240,
            },
            ..Palette::default()
        };
        recolor(&ctx, &palette);
        assert_eq!(ctx.theme(), egui::Theme::Light);
        assert_eq!(
            ctx.style_of(egui::Theme::Light).visuals,
            visuals::visuals(&palette)
        );
    }
}
