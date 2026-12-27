//! Last step of a frame: its panes, interface and egui panels sent to the GPU.

use crate::renderer::egui_layer::EguiLayer;
use crate::renderer::{Gpu, PaneFrame, Renderer, UiLayer};

/// Draws the frame, the egui panels painted over the interface when `layer` has some.
pub(super) fn submit(
    renderer: &mut Renderer,
    layer: Option<&mut EguiLayer>,
    gpu: &Gpu,
    panes: &[PaneFrame<'_>],
    ui: &UiLayer,
) -> anyhow::Result<bool> {
    let Some(layer) = layer else {
        return renderer.render(panes, ui);
    };
    // The size of the drawn texture, not of the window: right after a resize
    // the window is already at its new size while the surface is not yet.
    let mut paint =
        |encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, size: (u32, u32)| {
            layer.paint(gpu, encoder, view, size);
        };
    renderer.render_with(panes, ui, Some(&mut paint))
}
