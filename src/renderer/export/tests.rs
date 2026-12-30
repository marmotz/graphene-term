use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::Rgb;

use super::*;
use crate::i18n::Lang;
use crate::renderer::Headless;
use crate::renderer::graphics::ImageStore;
use crate::theme::palette::Palette;
use crate::timeline::export::testing::document;
use crate::timeline::export::{Document, ExportBlock};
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

#[test]
fn a_block_of_the_history_is_drawn_from_its_replayed_output() {
    let output = "first\n\x1b[31msecond\x1b[0m";
    let document = Document {
        blocks: vec![ExportBlock::recorded(
            "make",
            Some(0),
            None,
            crate::state::history::replay::lines(output),
        )],
    };

    let frame = Frame::export(
        &mut crate::state::history::replay::screen(output, 20),
        &document,
        &Palette::default(),
        &Colors::default(),
        20,
        Lang::EnUs,
        &ImageStore::default(),
    );

    let rows: Vec<String> = frame
        .rows
        .iter()
        .map(|row| row.iter().map(|cell| cell.c).collect::<String>())
        .map(|row| row.trim_end().to_owned())
        .collect();
    assert_eq!(rows[..3], ["$ make", "first", "second"]);
    assert_eq!(rows.len(), 4, "{rows:?}");
}
