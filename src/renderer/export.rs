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
mod tests {
    use alacritty_terminal::term::color::Colors;
    use alacritty_terminal::vte::ansi::Rgb;

    use super::*;
    use crate::i18n::Lang;
    use crate::renderer::Headless;
    use crate::renderer::graphics::ImageStore;
    use crate::theme::palette::Palette;
    use crate::timeline::export::testing::document;
    use crate::timeline::testing::Session;

    const CELL: CellSize = CellSize {
        width: 8.0,
        height: 16.0,
    };

    fn capture(session: &mut Session, columns: usize) -> Frame {
        let document = document(session);
        Frame::export(
            &mut session.timeline,
            &document,
            &Palette::default(),
            &Colors::default(),
            columns,
            Lang::EnUs,
            &ImageStore::default(),
        )
    }

    fn texts(frame: &Frame) -> Vec<String> {
        frame
            .rows
            .iter()
            .map(|row| {
                let line: String = row.iter().filter(|c| !c.spacer).map(|c| c.c).collect();
                line.trim_end().to_owned()
            })
            .collect()
    }

    /// Two blocks without duration: their status lines are then fixed.
    fn two_blocks() -> Session {
        let mut session = Session::new(100);
        session.command("echo", &["one", "", "two"], 0);
        session.command("false", &[], 1);
        for id in session
            .timeline
            .blocks()
            .iter()
            .map(|b| b.id)
            .collect::<Vec<_>>()
        {
            if let Some(block) = session.timeline.block_mut(id) {
                block.duration = None;
                block.folded = true;
                block.host = Some("me@host".into());
            }
        }
        session
    }

    #[test]
    fn the_frame_holds_command_output_and_status_of_each_block() {
        let frame = capture(&mut two_blocks(), 30);
        assert_eq!(
            texts(&frame),
            [
                "$ echo",
                "one",
                "",
                "two",
                "Succeeded",
                "$ false",
                "Failed (code 1)"
            ]
        );
        assert!(frame.rows.iter().all(|row| row.len() == 30));
        assert_eq!(frame.row_tops, [0, 2, 4, 6, 8, 11, 13]);
        let cards: Vec<_> = frame.cards.iter().map(|c| c.rows.clone()).collect();
        assert_eq!(cards, [0..5, 5..7]);
        // Nothing of the view: no host, chevron, selection, fold nor cursor.
        assert!(
            frame
                .cards
                .iter()
                .all(|c| c.host.is_none() && c.chevron.is_none() && !c.selected)
        );
        assert_eq!(frame.cursor, None);
        assert_eq!(frame.rows[4][0].fg, frame.block_colors.dim);
    }

    #[test]
    fn the_blocks_are_reflowed_and_long_commands_wrap() {
        let mut session = Session::new(100);
        session.command("print abcdefghij", &["0123456789AB"], 0);
        session
            .timeline
            .block_mut(crate::timeline::BlockId(0))
            .unwrap()
            .duration = None;
        let frame = capture(&mut session, 10);
        assert_eq!(
            texts(&frame),
            ["$ print ab", "cdefghij", "0123456789", "AB", "Succeeded"]
        );
    }

    #[test]
    fn a_picture_over_the_limit_is_refused_by_width_and_by_height() {
        let frame = capture(&mut two_blocks(), 30);
        let size = |max| match layout(&frame, CELL, max) {
            Err(ExportError::TooLarge { width, height, .. }) => (width, height),
            other => panic!("expected a refusal, got {other:?}"),
        };
        let fits = layout(&frame, CELL, 8192).expect("small picture");
        let (width, height) = (fits.rect.width as u32, fits.rect.height as u32);
        // 15 half-lines of 8 pixels and the margins.
        assert_eq!(height, 15 * 8 + 16);
        assert!(width > height);
        assert_eq!(size(width - 1), (width, height));
        assert!(layout(&frame, CELL, width).is_ok());

        let narrow = capture(&mut two_blocks(), 8);
        let tall = layout(&narrow, CELL, 8192).expect("small picture");
        let max = tall.rect.height as u32 - 1;
        assert!(tall.rect.width as u32 <= max);
        assert!(matches!(
            layout(&narrow, CELL, max),
            Err(ExportError::TooLarge { .. })
        ));
    }

    #[test]
    fn the_picture_is_an_opaque_png_of_the_layout_size() {
        let glyphs = Glyphs::new(&Default::default(), 14.0);
        let Some(renderer) = Headless::new(1, 1, glyphs) else {
            eprintln!("no GPU adapter available, skipped");
            return;
        };
        let mut frame = capture(&mut two_blocks(), 30);
        frame.background = Rgb {
            r: 10,
            g: 20,
            b: 30,
        };
        let glyphs = renderer.layers.glyphs.detached();
        let cell = renderer.cell_size();
        let layout = layout(&frame, cell, 8192).expect("small picture");
        let font = glyphs.font_size().into();
        let png = render(
            &renderer.device,
            &renderer.queue,
            glyphs,
            &frame,
            &layout,
            font,
        )
        .expect("picture");
        let mut reader = png::Decoder::new(std::io::Cursor::new(png))
            .read_info()
            .expect("PNG");
        let mut pixels = vec![0; reader.output_buffer_size().expect("size")];
        let info = reader.next_frame(&mut pixels).expect("pixels");
        assert_eq!(info.width, layout.rect.width as u32);
        assert_eq!(info.height, layout.rect.height as u32);
        assert_eq!(&pixels[..4], [10, 20, 30, 255]);
        assert!(
            pixels
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| pixel[3] == 255)
        );
        assert!(
            pixels
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| pixel[..3] != [10, 20, 30])
        );
    }
}
