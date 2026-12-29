use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, pos2, vec2};
use winit::keyboard::{Key, ModifiersState, NamedKey};

use super::*;
use crate::input::platform::Platform;

fn held(field: &mut LineEdit, key: NamedKey, mods: ModifiersState) {
    field.key(&Key::Named(key), None, mods, Platform::Linux);
}

/// "hello" with "lo" selected from its end.
fn selected() -> LineEdit {
    let mut field = LineEdit::new("hello");
    held(&mut field, NamedKey::ArrowLeft, ModifiersState::SHIFT);
    held(&mut field, NamedKey::ArrowLeft, ModifiersState::SHIFT);
    field
}

struct Drawn {
    field: TextField,
    /// The filled rectangles: the background, the selection, the caret.
    fills: Vec<Rect>,
    texts: Vec<(Pos2, String)>,
    lines: Vec<[Pos2; 2]>,
}

fn frame(
    ctx: &egui::Context,
    field: &LineEdit,
    preedit: Option<&str>,
    events: Vec<Event>,
) -> Drawn {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(200.0, 100.0))),
        events,
        ..RawInput::default()
    };
    let mut drawn = None;
    let mut output = ctx.run_ui(input, |ui| {
        drawn = Some(text_field(ui, field, preedit, "Type here"));
    });
    output.textures_delta.clear();
    let (mut fills, mut texts, mut lines) = (Vec::new(), Vec::new(), Vec::new());
    for clipped in &output.shapes {
        match &clipped.shape {
            Shape::Rect(shape) => fills.push(shape.rect),
            Shape::Text(shape) => texts.push((shape.pos, shape.galley.job.text.clone())),
            Shape::LineSegment { points, .. } => lines.push(*points),
            _ => {}
        }
    }
    Drawn {
        field: drawn.unwrap(),
        fills,
        texts,
        lines,
    }
}

#[test]
fn the_composition_takes_the_place_of_the_selection() {
    let shown = Shown::new(&selected(), Some("ab"));
    assert_eq!(shown.text, "helab");
    assert_eq!(shown.caret, 5);
    assert_eq!(shown.selection, None);
    assert_eq!(shown.composition, Some(3..5));
    let plain = Shown::new(&selected(), Some(""));
    assert_eq!(plain.text, "hello");
    assert_eq!(plain.selection, Some(3..5));
    assert_eq!(plain.composition, None);
}

#[test]
fn the_text_is_drawn_with_its_selection_and_caret() {
    let ctx = egui::Context::default();
    let drawn = frame(&ctx, &selected(), None, Vec::new());
    assert_eq!(drawn.texts.len(), 1);
    assert_eq!(drawn.texts[0].1, "hello");
    let [background, selection, caret] = drawn.fills[..] else {
        panic!("{:?}", drawn.fills);
    };
    assert!(background.contains_rect(selection));
    assert!(selection.width() > 0.0);
    // The caret is at the start of a selection extended to the left.
    assert_eq!(caret.left(), selection.left());
    assert_eq!(drawn.field.ime_area, caret);
    assert!(drawn.lines.is_empty());
    assert_eq!(drawn.field.clicked, None);
}

#[test]
fn the_composition_is_underlined_and_places_the_candidate_window_at_its_start() {
    let ctx = egui::Context::default();
    let field = LineEdit::new("ab");
    let drawn = frame(&ctx, &field, Some("cd"), Vec::new());
    assert_eq!(drawn.texts[0].1, "abcd");
    let [line] = drawn.lines[..] else {
        panic!("{:?}", drawn.lines);
    };
    assert_eq!(drawn.field.ime_area.left(), line[0].x);
    let caret = *drawn.fills.last().unwrap();
    assert_eq!(caret.left(), line[1].x);
    assert!(line[0].x < line[1].x);
}

#[test]
fn a_long_text_scrolls_to_keep_the_caret_in_the_field() {
    let ctx = egui::Context::default();
    let field = LineEdit::new(&"x".repeat(200));
    let drawn = frame(&ctx, &field, None, Vec::new());
    assert!(drawn.texts[0].1.len() < 200);
    assert!(drawn.field.ime_area.left() <= drawn.fills[0].right() - TEXT_PADDING + 0.5);
}

#[test]
fn a_click_gives_the_offset_in_the_text() {
    let ctx = egui::Context::default();
    let field = LineEdit::new("hello");
    let background = frame(&ctx, &field, None, Vec::new()).fills[0];
    let click = |ctx: &egui::Context, at: Pos2, preedit: Option<&str>| {
        let button = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(
            ctx,
            &field,
            preedit,
            vec![Event::PointerMoved(at), button(true)],
        );
        frame(ctx, &field, preedit, vec![button(false)])
            .field
            .clicked
    };
    let left = pos2(background.left() + 1.0, background.center().y);
    let right = pos2(background.right() - 1.0, background.center().y);
    assert_eq!(click(&ctx, left, None), Some(0));
    assert_eq!(click(&ctx, right, None), Some(5));
    // What is shown while composing is not the text.
    assert_eq!(click(&ctx, left, Some("a")), None);
    // Egui does not take the keyboard.
    assert!(ctx.memory(|memory| memory.focused().is_none()));
}

#[test]
fn the_hint_is_shown_dimmed_while_the_field_is_empty() {
    let ctx = egui::Context::default();
    let empty = LineEdit::default();
    assert_eq!(
        frame(&ctx, &empty, None, Vec::new()).texts[0].1,
        "Type here"
    );
    assert_eq!(frame(&ctx, &empty, Some("a"), Vec::new()).texts[0].1, "a");
}
