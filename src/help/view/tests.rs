use super::*;
use crate::help::guide::{self, GuideLang};
use crate::help::theme::{DARK, LIGHT};

#[test]
fn the_columns_of_a_table_fit_its_width() {
    // Narrow, they stretch.
    let widths = fit_columns(&[100.0, 200.0], &[50.0, 50.0], 600.0);
    assert_eq!(widths, vec![200.0, 400.0]);
    // Wide, each gets its longest word, then they share the rest.
    let widths = fit_columns(&[200.0, 900.0], &[120.0, 100.0], 420.0);
    let total: f32 = widths.iter().sum();
    assert!((total - 420.0).abs() < 0.01, "{widths:?}");
    assert!(widths[0] >= 120.0 && widths[1] >= 100.0, "{widths:?}");
    // The long column takes most of the rest: it lacks the most.
    assert!(widths[1] > widths[0], "{widths:?}");
    // Too narrow for their words, they keep them whole.
    let widths = fit_columns(&[400.0, 400.0], &[150.0, 200.0], 300.0);
    assert_eq!(widths, vec![150.0, 200.0]);
    assert_eq!(fit_columns(&[], &[], 100.0), Vec::<f32>::new());
}

#[test]
fn the_check_mark_goes_down_then_up() {
    let points = check_mark(pos2(10.0, 10.0), 5.0);
    assert!(points[1].y > points[0].y && points[2].y < points[1].y);
}

fn doc(markdown: &str) -> Document {
    Document::parse(&guide::with_anchors(markdown))
}

/// Draws `doc` in a `width` points wide column of a 1000×800 screen: the bounds of
/// the shapes drawn, inside their clip, and what the frame gave.
fn draw(
    doc: &Document,
    theme: &Theme,
    width: f32,
    found: &[Range<usize>],
    active: Option<usize>,
) -> (Vec<Rect>, Outcome) {
    let ctx = egui::Context::default();
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 800.0))),
        ..Default::default()
    };
    let mut outcome = None;
    let mut output = ctx.run_ui(input, |ui| {
        let faces = Faces::of(ui.ctx());
        let column = Rect::from_min_size(pos2(100.0, 0.0), vec2(width, 10_000.0));
        ui.scope_builder(UiBuilder::new().max_rect(column), |ui| {
            let view = View {
                doc,
                theme,
                faces: &faces,
                found,
                active,
                hovered: None,
                copy: "Copy",
            };
            outcome = Some(view.show(ui, Id::unique("page")));
        });
    });
    output.textures_delta.clear();
    let shapes = output
        .shapes
        .iter()
        .map(|shape| {
            shape
                .shape
                .visual_bounding_rect()
                .intersect(shape.clip_rect)
        })
        .filter(|bounds| bounds.is_positive())
        .collect();
    (shapes, outcome.unwrap())
}

#[test]
fn every_page_stays_in_its_column() {
    // A thread per page and width: the long pages take seconds to lay out in a debug
    // build. The shade changes the colors only.
    std::thread::scope(|scope| {
        for &(page, markdown) in GuideLang::En.pages() {
            for width in [280.0, 680.0] {
                scope.spawn(move || {
                    let (shapes, _) = draw(&doc(markdown), &LIGHT, width, &[], None);
                    assert!(!shapes.is_empty(), "{page}");
                    for bounds in shapes {
                        assert!(bounds.left() >= 100.0 - 1.5, "{page} {width}: {bounds:?}");
                        assert!(
                            bounds.right() <= 100.0 + width + 1.5,
                            "{page} {width}: {bounds:?}"
                        );
                    }
                });
            }
        }
    });
}

#[test]
fn the_headings_are_noted_in_order_with_their_anchors() {
    let (_, out) = draw(
        &doc("# Title\n\nText.\n\n## First\n\nMore.\n\n## Second\n"),
        &LIGHT,
        400.0,
        &[],
        None,
    );
    let anchors: Vec<&str> = out.headings.iter().map(|(a, _)| a.as_str()).collect();
    assert_eq!(anchors, ["title", "first", "second"]);
    assert!(
        out.headings
            .windows(2)
            .all(|pair| pair[0].1.bottom() < pair[1].1.top())
    );
    // A level 2 heading leaves more room above it than a paragraph.
    let first = out.headings[1].1.top() - out.headings[0].1.bottom();
    assert!(first > BLOCK_GAP, "{first}");
}

#[test]
fn the_language_line_is_not_drawn() {
    let markdown = "[Français](../fr/README.md)\n\n# Title\n";
    let (_, out) = draw(&doc(markdown), &LIGHT, 400.0, &[], None);
    // The title is the first block: at the top of the column.
    assert_eq!(out.headings[0].1.top(), 0.0);
}

#[test]
fn the_match_gone_to_is_placed() {
    let markdown = "# Title\n\nSome text with a needle in it.\n";
    let marked = guide::with_anchors(markdown);
    let start = marked.find("needle").unwrap();
    let needle = start..start + 6;
    let found = std::slice::from_ref(&needle);
    let (_, out) = draw(&doc(markdown), &LIGHT, 400.0, found, Some(0));
    let rect = out.active.expect("the match is placed");
    assert!(rect.top() > out.headings[0].1.bottom());
    let (_, none) = draw(&doc(markdown), &LIGHT, 400.0, found, None);
    assert!(none.active.is_none());
}

#[test]
fn the_text_found_is_split_from_the_rest_of_its_run() {
    let document = doc("A needle here.");
    let Block::Paragraph(inline) = &document.blocks[0] else {
        panic!();
    };
    let span = &inline.spans[0];
    let needle = span.source + 2..span.source + 8;
    let found = std::slice::from_ref(&needle);
    let faces = Faces {
        bold: egui::FontFamily::Proportional,
        italic: egui::FontFamily::Proportional,
    };
    let view = View {
        doc: &document,
        theme: &LIGHT,
        faces: &faces,
        found,
        active: Some(0),
        hovered: None,
        copy: "Copy",
    };
    assert_eq!(
        view.parts(span),
        vec![
            ("A ", Found::No),
            ("needle", Found::Active),
            (" here.", Found::No)
        ]
    );
    let built = view.build(
        inline,
        Look {
            size: BODY,
            color: LIGHT.text,
            bold: false,
            block_code: false,
        },
        300.0,
    );
    assert_eq!(built.active, Some(2));
    assert!(
        built
            .job
            .sections
            .iter()
            .any(|section| section.format.background == LIGHT.highlight_active)
    );
}

#[test]
fn a_link_is_found_under_the_pointer_and_not_beside_it() {
    let document = doc("Go to [the page](page.md) now.");
    let Block::Paragraph(inline) = &document.blocks[0] else {
        panic!();
    };
    let faces = Faces {
        bold: egui::FontFamily::Proportional,
        italic: egui::FontFamily::Proportional,
    };
    let view = View {
        doc: &document,
        theme: &LIGHT,
        faces: &faces,
        found: &[],
        active: None,
        hovered: None,
        copy: "Copy",
    };
    let look = Look {
        size: BODY,
        color: LIGHT.text,
        bold: false,
        block_code: false,
    };
    let built = view.build(inline, look, 1000.0);
    let ctx = egui::Context::default();
    let mut galley = None;
    ctx.run_ui(egui::RawInput::default(), |ui| {
        galley = Some(ui.fonts_mut(|fonts| fonts.layout_job(built.job.clone())));
    })
    .textures_delta
    .clear();
    let galley = galley.unwrap();
    let link_start = built.links[0].0.start;
    let char_of = |byte| char_index(&built.job.text, byte);
    let on_link = galley.pos_from_cursor(CCursor::new(char_of(link_start) + 2));
    assert_eq!(
        link_at(&galley, &built, on_link.center().to_vec2()),
        Some(0)
    );
    let before = galley.pos_from_cursor(CCursor::new(1));
    assert_eq!(link_at(&galley, &built, before.center().to_vec2()), None);
    // Below the text.
    assert_eq!(
        link_at(&galley, &built, vec2(on_link.center().x, 500.0)),
        None
    );
}

#[test]
fn inline_code_has_room_around_its_letters_inside_its_background() {
    let document = doc("Press `Ctrl+F` now");
    let Block::Paragraph(inline) = &document.blocks[0] else {
        panic!();
    };
    let faces = Faces {
        bold: egui::FontFamily::Proportional,
        italic: egui::FontFamily::Proportional,
    };
    let view = View {
        doc: &document,
        theme: &LIGHT,
        faces: &faces,
        found: &[],
        active: None,
        hovered: None,
        copy: "Copy",
    };
    let look = Look {
        size: BODY,
        color: LIGHT.text,
        bold: false,
        block_code: false,
    };
    let built = view.build(inline, look, 1000.0);
    let ctx = egui::Context::default();
    let mut galley = None;
    ctx.run_ui(egui::RawInput::default(), |ui| {
        galley = Some(ui.fonts_mut(|fonts| fonts.layout_job(built.job.clone())));
    })
    .textures_delta
    .clear();
    let galley = galley.unwrap();
    let boxes = code_boxes(&galley, &built.code);
    assert_eq!(boxes.len(), 1, "{boxes:?}");
    let background = boxes[0];
    let row = &galley.rows[0];
    let letters: Vec<Rect> = row
        .row
        .glyphs
        .iter()
        .filter(|glyph| glyph.chr != '\u{a0}')
        .enumerate()
        .filter(|(index, _)| (6..12).contains(index))
        .map(|(_, glyph)| {
            let baseline = row.pos.y + glyph.pos.y;
            Rect::from_min_max(
                pos2(row.pos.x + glyph.pos.x, baseline - glyph.font_height * 0.78),
                pos2(
                    row.pos.x + glyph.pos.x + glyph.advance_width,
                    baseline + glyph.font_height * 0.26,
                ),
            )
        })
        .collect();
    let code = letters
        .iter()
        .fold(letters[0], |all, letter| all.union(*letter));
    // The narrow space and the inset on each side, the inset above and below.
    assert!(
        background.left() <= code.left() - CODE_INSET.x - 0.5,
        "{background:?} {code:?}"
    );
    assert!(
        background.right() >= code.right() + CODE_INSET.x + 0.5,
        "{background:?} {code:?}"
    );
    assert!((code.top() - background.top() - CODE_INSET.y).abs() < 0.01);
    assert!((background.bottom() - code.bottom() - CODE_INSET.y).abs() < 0.01);
}

#[test]
fn a_link_under_the_mouse_is_underlined_in_its_hover_color() {
    let document = doc("[A link](page.md)");
    let Block::Paragraph(inline) = &document.blocks[0] else {
        panic!();
    };
    let faces = Faces {
        bold: egui::FontFamily::Proportional,
        italic: egui::FontFamily::Proportional,
    };
    let mut view = View {
        doc: &document,
        theme: &DARK,
        faces: &faces,
        found: &[],
        active: None,
        hovered: None,
        copy: "Copy",
    };
    let look = Look {
        size: BODY,
        color: DARK.text,
        bold: false,
        block_code: false,
    };
    let format = view.format(&inline.spans[0], look);
    assert_eq!(format.color, DARK.accent);
    assert_eq!(format.underline, Stroke::NONE);
    view.hovered = Some(0);
    let format = view.format(&inline.spans[0], look);
    assert_eq!(format.color, DARK.accent_hover);
    assert_ne!(format.underline, Stroke::NONE);
}
