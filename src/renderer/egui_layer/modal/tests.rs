use egui::{
    Color32, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Sense, Shape, pos2, vec2,
};

use super::*;

const SCREEN: egui::Vec2 = vec2(1000.0, 600.0);

fn input(events: Vec<Event>) -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)),
        events,
        ..RawInput::default()
    }
}

/// Runs a frame of a box 400 points wide: its content rect, whether it is closed and the
/// filled rectangles drawn.
fn frame(
    ctx: &egui::Context,
    placement: Placement,
    events: Vec<Event>,
) -> (Rect, bool, Vec<Rect>, std::time::Duration) {
    let mut outcome = None;
    let mut output = ctx.run_ui(input(events), |ui| {
        let shown = ModalBox {
            id: "test",
            width: 400.0,
            padding: 10,
            placement,
        }
        .show(ui.ctx(), |ui| {
            ui.allocate_exact_size(vec2(ui.available_width(), 50.0), Sense::hover())
                .0
        });
        outcome = Some((shown.inner, shown.closed));
    });
    output.textures_delta.clear();
    let fills = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Rect(shape) if shape.fill.a() > 0 => Some(shape.rect),
            _ => None,
        })
        .collect();
    let delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
    let (content, closed) = outcome.unwrap();
    (content, closed, fills, delay)
}

/// Frames until the box knows its size.
fn settle(ctx: &egui::Context, placement: Placement) -> (Rect, Vec<Rect>, std::time::Duration) {
    frame(ctx, placement, Vec::new());
    frame(ctx, placement, Vec::new());
    let (content, closed, fills, delay) = frame(ctx, placement, Vec::new());
    assert!(!closed);
    (content, fills, delay)
}

fn click(ctx: &egui::Context, at: Pos2) -> bool {
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(
        ctx,
        Placement::Top,
        vec![Event::PointerMoved(at), button(true)],
    );
    frame(ctx, Placement::Top, vec![button(false)]).1
}

#[test]
fn a_top_box_dims_the_window_and_sits_under_its_top() {
    let ctx = egui::Context::default();
    let (content, fills, delay) = settle(&ctx, Placement::Top);
    assert_eq!(content.width(), 380.0);
    assert!(
        (content.center().x - 500.0).abs() <= 1.0,
        "{content:?} is not centered"
    );
    // The frame and its padding above the content, at 15 % of the height.
    assert!((content.top() - (90.0 + 10.0)).abs() <= 2.0, "{content:?}");
    let window = Rect::from_min_size(Pos2::ZERO, SCREEN);
    assert!(fills.contains(&window), "{fills:?}");
    // Nothing keeps asking for frames.
    assert_eq!(delay, std::time::Duration::MAX);
}

#[test]
fn a_centered_box_sits_in_the_middle() {
    let ctx = egui::Context::default();
    let (content, ..) = settle(&ctx, Placement::Center);
    assert!((content.center().y - 300.0).abs() <= 1.0, "{content:?}");
}

#[test]
fn a_click_beside_the_box_is_reported_and_one_inside_is_not() {
    let ctx = egui::Context::default();
    let (content, ..) = settle(&ctx, Placement::Top);
    assert!(!click(&ctx, content.center()));
    assert!(click(&ctx, pos2(20.0, 500.0)));
}

#[test]
fn what_goes_beneath_a_box_is_painted_over_its_dimming_and_under_it() {
    let ctx = egui::Context::default();
    let marker = Color32::from_rgb(1, 2, 3);
    let mut shapes = Vec::new();
    for _ in 0..3 {
        let mut output = ctx.run_ui(input(Vec::new()), |ui| {
            ModalBox {
                id: "test",
                width: 400.0,
                padding: 10,
                placement: Placement::Center,
            }
            .show(ui.ctx(), |ui| {
                ui.allocate_exact_size(vec2(ui.available_width(), 50.0), Sense::hover());
            });
            let square = Rect::from_min_size(Pos2::ZERO, vec2(5.0, 5.0));
            ui.ctx()
                .layer_painter(beneath())
                .rect_filled(square, 0.0, marker);
        });
        output.textures_delta.clear();
        shapes = output
            .shapes
            .into_iter()
            .map(|clipped| clipped.shape)
            .collect();
    }
    let filled = |color| {
        shapes
            .iter()
            .position(|shape| matches!(shape, Shape::Rect(rect) if rect.fill == color))
            .unwrap()
    };
    // The frame of the box and its shadow are one group of shapes.
    let frame = shapes
        .iter()
        .position(|shape| matches!(shape, Shape::Vec(_)))
        .unwrap();
    assert!(filled(Color32::from_black_alpha(DIM_ALPHA)) < filled(marker));
    assert!(filled(marker) < frame, "{shapes:?}");
}
