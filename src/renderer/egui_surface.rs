//! The GPU surface of a window drawn by egui alone (the settings window): no terminal
//! grid, one [`EguiLayer`] painted over a cleared frame.

use std::sync::Arc;

use anyhow::Context as _;
use winit::window::Window;

use crate::renderer::Gpu;
use crate::renderer::egui_layer::{EguiLayer, precompile};

pub struct EguiSurface {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    gpu: Arc<Gpu>,
    // Dropped last: the surface must not outlive the window.
    window: Arc<Window>,
}

impl EguiSurface {
    /// Creates the GPU context and the surface of `window`, with the renderer its egui
    /// layer draws with.
    pub fn new(
        window: Arc<Window>,
        display: winit::event_loop::OwnedDisplayHandle,
    ) -> anyhow::Result<(Self, egui_wgpu::Renderer)> {
        let (gpu, surface) = pollster::block_on(Gpu::new(window.clone(), display))?;
        let caps = surface.get_capabilities(&gpu.adapter);
        // Not an sRGB one: egui blends in gamma space.
        let format = egui_wgpu::preferred_framebuffer_format(&caps.formats)
            .context("surface has no supported format")?;
        let alpha_mode = if caps.alpha_modes.contains(&wgpu::CompositeAlphaMode::Opaque) {
            wgpu::CompositeAlphaMode::Opaque
        } else {
            caps.alpha_modes
                .first()
                .copied()
                .unwrap_or(wgpu::CompositeAlphaMode::Auto)
        };
        let size = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&gpu.device, &config);
        let renderer = precompile::build(&gpu.device, format);
        let surface = Self {
            surface,
            config,
            gpu,
            window,
        };
        Ok((surface, renderer))
    }

    /// The GPU context the layer of the window is prepared on.
    pub fn gpu(&self) -> &Arc<Gpu> {
        &self.gpu
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        (self.config.width, self.config.height) = (width.max(1), height.max(1));
        self.configure();
    }

    fn configure(&self) {
        self.surface.configure(&self.gpu.device, &self.config);
    }

    /// Paints the frame `layer` prepared last. A surface not ready leaves it for the
    /// next one, asked for when needed.
    pub fn draw(&mut self, layer: &mut EguiLayer) -> anyhow::Result<()> {
        let output = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture) => texture,
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Suboptimal(_) => {
                self.configure();
                self.window.request_redraw();
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                self.surface = self.gpu.create_surface(self.window.clone())?;
                self.configure();
                self.window.request_redraw();
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Validation => anyhow::bail!("surface validation error"),
        };
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        clear(&mut encoder, &view);
        let size = (self.config.width, self.config.height);
        layer.paint_chrome(&self.gpu, &mut encoder, &view, size);
        layer.paint_bubbles(&self.gpu, &mut encoder, &view, size);
        layer.paint(&self.gpu, &mut encoder, &view, size);
        self.gpu.queue.submit(Some(encoder.finish()));
        self.window.pre_present_notify();
        self.gpu.queue.present(output);
        Ok(())
    }
}

/// Empties `view`: the layer paints over what it holds.
fn clear(encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView) {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("egui window clear"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
}
