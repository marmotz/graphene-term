//! Picture of exported blocks: a [`Frame`] built by [`Frame::export`], drawn off screen
//! by layers of its own and encoded as a PNG.

use std::fmt;

use anyhow::Context;

use super::offscreen::OffscreenTarget;
use super::{Glyphs, GridFont, Layers, PaneFrame, UiLayer};
use crate::platform::clipboard::encode_png;
use crate::renderer::frame::Frame;
use crate::renderer::graphics::Pixels;
use crate::terminal::layout::{CellSize, GridLayout, Rect};

/// Why no picture came out.
#[derive(Debug)]
pub enum ExportError {
    /// The picture would be wider or taller than the `max` pixels the GPU draws.
    TooLarge { width: u32, height: u32, max: u32 },
    /// Drawing, reading back or encoding failed.
    Render(anyhow::Error),
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { width, height, max } => write!(
                f,
                "picture of {width}x{height} pixels, over the {max} pixels of the GPU"
            ),
            Self::Render(error) => write!(f, "could not draw the picture: {error:#}"),
        }
    }
}

impl std::error::Error for ExportError {}

/// Layout of the picture of `frame` with cells of `cell` pixels, one cell of margin
/// around the cards. Refused when a side is over `max` pixels.
pub(super) fn layout(frame: &Frame, cell: CellSize, max: u32) -> Result<GridLayout, ExportError> {
    let columns = frame.rows.first().map_or(0, Vec::len);
    let padding = cell.width.round();
    let (width, _) = GridLayout::rect_size(columns, 1, cell, padding);
    // In half-lines: the cards are half a line apart.
    let units = frame.row_tops.last().map_or(0, |top| top + 2);
    let height = (units as f32 * cell.height / 2.0 + 2.0 * padding).ceil() as u32;
    if width > max || height > max {
        return Err(ExportError::TooLarge { width, height, max });
    }
    let mut layout = GridLayout::new(Rect::from_size(width, height), cell, padding);
    // The rows fill the picture: nothing to centre.
    layout.origin = (padding, padding);
    Ok(layout)
}

/// Draws `frame` as `layout` places it, over its opaque background, and encodes it.
pub(super) fn render(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    glyphs: Glyphs,
    frame: &Frame,
    layout: &GridLayout,
    font: GridFont,
) -> Result<Vec<u8>, ExportError> {
    draw(device, queue, glyphs, frame, layout, font)
        .and_then(|pixels| encode_png(&pixels, None).context("PNG encoding failed"))
        .map_err(ExportError::Render)
}

fn draw(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    glyphs: Glyphs,
    frame: &Frame,
    layout: &GridLayout,
    font: GridFont,
) -> anyhow::Result<std::sync::Arc<Pixels>> {
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let (width, height) = (layout.rect.width as u32, layout.rect.height as u32);
    let mut target = OffscreenTarget::new(device, format, width, height)?;
    let mut layers = Layers::new(device, format, glyphs);
    let pane = PaneFrame {
        frame,
        layout,
        font,
    };
    let prepared = layers.prepare(device, queue, (width, height), &[pane], &UiLayer::default());
    let mut encoder =
        device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    layers.draw(&mut encoder, &target.view, &prepared, None);
    target.start_read(queue, encoder)?;
    let row = target.bytes_per_row as usize;
    let rgba = target
        .finish_read(device, true, |source| {
            (0..height as usize)
                .flat_map(|y| &source[y * row..y * row + width as usize * 4])
                .copied()
                .collect()
        })?
        .context("no GPU readback")?;
    Pixels::new(width, height, rgba).context("empty picture")
}

#[cfg(test)]
mod tests;
