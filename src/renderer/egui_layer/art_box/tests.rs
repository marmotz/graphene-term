use egui::{Pos2, RawInput, Rect, Shape};

use super::*;
use crate::renderer::egui_layer::fonts::Faces;
use crate::theme::palette::Palette;

/// The lines drawn in a window of `width` × `height` points, with their rects.
fn drawn(width: f32, height: f32) -> Vec<(Rect, String)> {
    let ctx = egui::Context::default();
    ctx.set_fonts(fonts::definitions(Faces::default()));
    let frame = || {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, height))),
            ..RawInput::default()
        };
        ctx.run_ui(input, |ui| {
            assert!(!art_box(ui.ctx(), &Palette::blank().ui));
        })
    };
    frame().textures_delta.clear();
    frame().textures_delta.clear();
    let mut output = frame();
    output.textures_delta.clear();
    output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Text(text) => Some((
                text.galley.rect.translate(text.pos.to_vec2()),
                text.galley.job.text.clone(),
            )),
            _ => None,
        })
        .collect()
}

#[test]
fn every_line_is_drawn_in_the_middle_of_the_window() {
    let lines = drawn(1000.0, 800.0);
    let texts: Vec<_> = lines.iter().map(|(_, text)| text.as_str()).collect();
    assert_eq!(texts, GRAPHENE_ART);
    assert!(
        lines
            .windows(2)
            .all(|pair| pair[0].0.left() == pair[1].0.left())
    );
    let first = lines[0].0;
    assert!((first.center().x - 500.0).abs() < 2.0, "{first:?}");
}

#[test]
fn a_short_window_shows_the_first_lines_only() {
    let lines = drawn(400.0, 150.0);
    assert!(!lines.is_empty());
    assert!(lines.len() < GRAPHENE_ART.len());
    assert!(lines.iter().all(|(rect, _)| rect.bottom() <= 150.0));
}
