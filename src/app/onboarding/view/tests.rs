use std::collections::BTreeMap;

use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, pos2, vec2};

use super::*;
use crate::input::keybindings::{Keybindings, ModeTables};
use crate::input::platform::Platform;

const THREE: [Step; 3] = [Step::Shortcuts, Step::Shortcuts, Step::Shortcuts];

fn keybindings() -> Keybindings {
    Keybindings::for_platform(Platform::Linux, &BTreeMap::new(), &ModeTables::new())
}

/// Runs a frame of `window` on a screen of `screen` points: what it asked for and the
/// texts drawn with their visible bounds.
fn frame(
    ctx: &egui::Context,
    window: &Onboarding,
    screen: egui::Vec2,
    events: Vec<Event>,
) -> (Option<Request>, Vec<(String, Rect)>) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, screen)),
        events,
        ..RawInput::default()
    };
    let mut request = None;
    let mut output = ctx.run_ui(input, |ui| {
        request = request.or(window.show(ui, Lang::EnUs));
    });
    output.textures_delta.clear();
    let texts = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Text(text) => {
                let rect = text
                    .galley
                    .rect
                    .translate(text.pos.to_vec2())
                    .intersect(clipped.clip_rect);
                rect.is_positive()
                    .then(|| (text.galley.job.text.clone(), rect))
            }
            _ => None,
        })
        .collect();
    (request, texts)
}

/// Frames until the box is shown: its first pass only measures it.
fn settle(ctx: &egui::Context, window: &Onboarding, screen: egui::Vec2) -> Vec<(String, Rect)> {
    for _ in 0..3 {
        frame(ctx, window, screen, Vec::new());
    }
    frame(ctx, window, screen, Vec::new()).1
}

fn find(texts: &[(String, Rect)], text: &str) -> Rect {
    texts
        .iter()
        .find(|(drawn, _)| drawn == text)
        .unwrap_or_else(|| panic!("{text} not drawn in {texts:?}"))
        .1
}

fn click(
    ctx: &egui::Context,
    window: &Onboarding,
    screen: egui::Vec2,
    at: Pos2,
) -> Option<Request> {
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(
        ctx,
        window,
        screen,
        vec![Event::PointerMoved(at), button(true)],
    );
    frame(ctx, window, screen, vec![button(false)]).0
}

const SCREEN: egui::Vec2 = vec2(900.0, 600.0);

#[test]
fn the_shortcuts_step_lists_each_action_beside_its_keys() {
    let ctx = egui::Context::default();
    let keybindings = keybindings();
    let window = Onboarding::new(&Step::ALL, &keybindings);
    let texts = settle(&ctx, &window, SCREEN);
    let title = find(&texts, "First steps");
    for action in super::super::SHORTCUTS {
        let label = find(&texts, &i18n::text(Lang::EnUs, &Action::label(action)));
        let keys = keybindings.label(action).unwrap_or_default();
        let keys = find(&texts, &keys);
        assert!(title.bottom() < label.top());
        assert!(label.right() < keys.left(), "{action:?}");
        assert!(
            (label.center().y - keys.center().y).abs() < 2.0,
            "{action:?}"
        );
    }
    let link = find(&texts, "Read the welcome page");
    assert!(link.bottom() < find(&texts, "Finish").top());
}

#[test]
fn the_buttons_and_the_link_ask_for_what_they_say() {
    let ctx = egui::Context::default();
    let mut window = Onboarding::new(&THREE, &keybindings());
    window.current = 1;
    let texts = settle(&ctx, &window, SCREEN);
    let skip = find(&texts, "Skip").center();
    let previous = find(&texts, "Previous").center();
    let next = find(&texts, "Next").center();
    assert!(skip.x < previous.x && previous.x < next.x);
    for (at, request) in [
        (skip, Request::Skip),
        (previous, Request::Previous),
        (next, Request::Next),
        (
            find(&texts, "Read the welcome page").center(),
            Request::Welcome,
        ),
    ] {
        assert_eq!(click(&ctx, &window, SCREEN, at), Some(request));
    }
}

#[test]
fn previous_does_nothing_on_the_first_step_and_a_click_beside_the_box_neither() {
    let ctx = egui::Context::default();
    let window = Onboarding::new(&THREE, &keybindings());
    let texts = settle(&ctx, &window, SCREEN);
    let previous = find(&texts, "Previous").center();
    assert_eq!(click(&ctx, &window, SCREEN, previous), None);
    assert_eq!(click(&ctx, &window, SCREEN, pos2(5.0, 5.0)), None);
}

#[test]
fn a_small_window_keeps_the_buttons_on_screen() {
    let ctx = egui::Context::default();
    let window = Onboarding::new(&Step::ALL, &keybindings());
    let screen = vec2(360.0, 260.0);
    let texts = settle(&ctx, &window, screen);
    for button in ["Skip", "Previous", "Finish"] {
        let rect = find(&texts, button);
        assert!(
            Rect::from_min_size(Pos2::ZERO, screen).contains_rect(rect),
            "{button} at {rect:?}"
        );
    }
}
