//! Last step of a frame: its panes, interface and egui panels sent to the GPU.

use crate::renderer::egui_layer::EguiLayer;
use crate::renderer::{ContentStage, Gpu, PaneFrame, Renderer, UiLayer};

/// Draws the frame, the chrome and the egui views of `layer` painted in it.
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
    let mut paint = |stage: ContentStage,
                     encoder: &mut wgpu::CommandEncoder,
                     view: &wgpu::TextureView,
                     size: (u32, u32)| match stage {
        ContentStage::Chrome => layer.paint_chrome(gpu, encoder, view, size),
        ContentStage::Bubbles => layer.paint_bubbles(gpu, encoder, view, size),
        ContentStage::Views => layer.paint(gpu, encoder, view, size),
    };
    renderer.render_with(panes, ui, Some(&mut paint))
}
