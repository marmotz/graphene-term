use std::collections::BTreeMap;

use egui::{Color32, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, pos2, vec2};

use super::*;
use crate::i18n::{AiText, SettingsMsg};
use crate::input::keybindings::{Keybindings, ModeTables};
use crate::input::platform::Platform;
use crate::renderer::egui_layer::fonts::Faces;
use crate::settings::testing::Fields;
use crate::theme;

const THREE: [Step; 3] = [Step::Shortcuts, Step::Shortcuts, Step::Shortcuts];
const SHORTCUTS_ONLY: [Step; 1] = [Step::Shortcuts];

fn keybindings() -> Keybindings {
    Keybindings::for_platform(Platform::Linux, &BTreeMap::new(), &ModeTables::new())
}

/// A context with the fonts of the window.
fn context() -> egui::Context {
    let ctx = egui::Context::default();
    ctx.set_fonts(fonts::definitions(Faces::default()));
    ctx
}

type Form<'a> = dyn FnMut(&mut Ui, SettingsSection, &'static [SettingsField]) + 'a;

/// Runs a frame of `window` on a screen of `screen` points, its settings drawn by
/// `form`: what it asked for and the shapes drawn.
fn run(
    ctx: &egui::Context,
    window: &Onboarding,
    screen: egui::Vec2,
    events: Vec<Event>,
    form: &mut Form<'_>,
) -> (Option<Request>, Vec<egui::epaint::ClippedShape>) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, screen)),
        events,
        ..RawInput::default()
    };
    let mut request = None;
    let palette = theme::default_palette();
    let sample = Sample {
        palette,
        font_size: 14.0,
    };
    let mut output = ctx.run_ui(input, |ui| {
        request = request.or(window.show_with(ui, Lang::EnUs, sample, form));
    });
    output.textures_delta.clear();
    (request, output.shapes)
}

fn texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<(String, Rect)> {
    shapes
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
        .collect()
}

/// A frame of `window` with no settings drawn.
fn frame(
    ctx: &egui::Context,
    window: &Onboarding,
    screen: egui::Vec2,
    events: Vec<Event>,
) -> (Option<Request>, Vec<(String, Rect)>) {
    let (request, shapes) = run(ctx, window, screen, events, &mut |_, _, _| {});
    (request, texts(&shapes))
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
    let ctx = context();
    let keybindings = keybindings();
    let window = Onboarding::new(&SHORTCUTS_ONLY, &keybindings);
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
    let link = find(&texts, "Open the help");
    assert!(link.bottom() < find(&texts, "Finish").top());
}

#[test]
fn the_buttons_and_the_link_ask_for_what_they_say() {
    let ctx = context();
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
        (find(&texts, "Open the help").center(), Request::Welcome),
    ] {
        assert_eq!(click(&ctx, &window, SCREEN, at), Some(request));
    }
}

#[test]
fn previous_does_nothing_on_the_first_step_and_a_click_beside_the_box_neither() {
    let ctx = context();
    let window = Onboarding::new(&THREE, &keybindings());
    let texts = settle(&ctx, &window, SCREEN);
    let previous = find(&texts, "Previous").center();
    assert_eq!(click(&ctx, &window, SCREEN, previous), None);
    assert_eq!(click(&ctx, &window, SCREEN, pos2(5.0, 5.0)), None);
}

#[test]
fn a_small_window_keeps_the_buttons_on_screen() {
    let ctx = context();
    let window = Onboarding::new(&SHORTCUTS_ONLY, &keybindings());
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

/// The frames of `window` with its settings drawn by `fields`, until the box is shown.
fn settle_with(
    ctx: &egui::Context,
    window: &Onboarding,
    fields: &mut Fields,
) -> Vec<egui::epaint::ClippedShape> {
    for _ in 0..3 {
        frame_with(ctx, window, fields, Vec::new());
    }
    frame_with(ctx, window, fields, Vec::new()).1
}

fn frame_with(
    ctx: &egui::Context,
    window: &Onboarding,
    fields: &mut Fields,
    events: Vec<Event>,
) -> (Option<Request>, Vec<egui::epaint::ClippedShape>) {
    run(ctx, window, SCREEN, events, &mut |ui, section, shown| {
        if section == SettingsSection::Assistant {
            fields.show_providers(ui);
        } else {
            fields.show(ui, section, shown);
        }
    })
}

fn click_with(ctx: &egui::Context, window: &Onboarding, fields: &mut Fields, at: Pos2) {
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let events = vec![Event::PointerMoved(at), button(true)];
    frame_with(ctx, window, fields, events);
    frame_with(ctx, window, fields, vec![button(false)]);
}

/// The smallest filled rectangle drawn around `inner`.
fn filled_around(shapes: &[egui::epaint::ClippedShape], fill: Color32, inner: Rect) -> Rect {
    shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Rect(rect) if rect.fill == fill && rect.rect.contains_rect(inner) => {
                Some(rect.rect)
            }
            _ => None,
        })
        .min_by(|a, b| a.area().total_cmp(&b.area()))
        .unwrap_or_else(|| panic!("nothing filled around {inner:?}"))
}

fn assert_inside_the_box(texts: &[(String, Rect)], window_width: f32) {
    let title = find(texts, "First steps");
    let right = title.left() + window_width - 2.0 * f32::from(PADDING);
    for (text, rect) in texts {
        assert!(
            rect.left() >= title.left() - 1.0 && rect.right() <= right + 1.0,
            "{text} at {rect:?} leaves the box"
        );
    }
}

#[test]
fn the_theme_step_shows_its_fields_above_a_sample_in_the_colors_of_the_theme() {
    let ctx = context();
    let window = Onboarding::new(&Step::ALL, &keybindings());
    let mut fields = Fields::new("");
    let shapes = settle_with(&ctx, &window, &mut fields);
    let texts = texts(&shapes);
    // The heading of the step, then the label of the theme.
    let heading = find(&texts, "Theme");
    let follow = find(&texts, "Follow the system appearance");
    let name = find(&texts, "graphene-night");
    let sample = find(&texts, "docs  src  build.sh  README.md");
    assert!(heading.bottom() < follow.top());
    assert!(follow.bottom() < name.top());
    assert!(name.bottom() < sample.top());
    assert!(sample.bottom() < find(&texts, "Next").top());
    let background = color32(theme::default_palette().background);
    let around = filled_around(&shapes, background, sample);
    assert!(
        around.top() > name.bottom(),
        "the sample has a box of its own"
    );
    // The link to the help panel, hidden under this window, is left out.
    assert!(texts.iter().all(|(text, _)| text != "Learn more"));
    assert_inside_the_box(&texts, WIDTH);
}

#[test]
fn the_theme_step_shows_the_light_and_dark_themes_when_following_the_system() {
    let ctx = context();
    let window = Onboarding::new(&Step::ALL, &keybindings());
    let mut fields =
        Fields::new("[theme]\nlight = \"catppuccin-latte\"\ndark = \"gruvbox-dark\"\n");
    let texts = texts(&settle_with(&ctx, &window, &mut fields));
    find(&texts, "Light theme");
    find(&texts, "Dark theme");
    assert!(texts.iter().all(|(text, _)| text != "graphene-night"));
}

#[test]
fn checking_follow_system_appearance_asks_to_write_it() {
    let ctx = context();
    let window = Onboarding::new(&Step::ALL, &keybindings());
    let mut fields = Fields::new("");
    let texts = texts(&settle_with(&ctx, &window, &mut fields));
    let label = find(&texts, "Follow the system appearance");
    // The checkbox starts the control column, which the hint under it starts too.
    let column = find(
        &texts,
        "Switches between a light and a dark theme with the system. Default: off.",
    )
    .left();
    assert!(label.right() < column);
    click_with(
        &ctx,
        &window,
        &mut fields,
        pos2(column + 4.0, label.center().y),
    );
    assert!(!fields.shown.changes.is_empty());
}

#[test]
fn the_font_step_shows_the_family_and_the_size_above_a_sample_in_that_size() {
    let ctx = context();
    let mut window = Onboarding::new(&Step::ALL, &keybindings());
    window.current = 1;
    let mut fields = Fields::new("");
    let texts = texts(&settle_with(&ctx, &window, &mut fields));
    let family = find(&texts, "Family");
    let size = find(&texts, "Size");
    let sample = find(&texts, "0O 1lI |  {} [] ()  => != ->");
    assert!(family.bottom() < size.top());
    assert!(size.bottom() < sample.top());
    assert!(texts.iter().all(|(text, _)| text != "Ligatures"));
    assert_inside_the_box(&texts, WIDTH);
}

#[test]
fn a_size_typed_then_left_for_the_next_button_is_written() {
    let ctx = context();
    let mut window = Onboarding::new(&Step::ALL, &keybindings());
    window.current = 1;
    let mut fields = Fields::new("");
    let drawn = texts(&settle_with(&ctx, &window, &mut fields));
    let field = find(&drawn, "14");
    click_with(&ctx, &window, &mut fields, field.center());
    let select_all = Event::Key {
        key: egui::Key::A,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    };
    frame_with(&ctx, &window, &mut fields, vec![select_all]);
    frame_with(
        &ctx,
        &window,
        &mut fields,
        vec![Event::Text("20".to_owned())],
    );
    assert!(fields.shown.is_empty(), "written while typed");
    click_with(&ctx, &window, &mut fields, find(&drawn, "Next").center());
    assert!(!fields.shown.changes.is_empty());
}

#[test]
fn a_theme_picked_in_the_list_opened_over_the_box_is_asked_to_be_written() {
    let ctx = context();
    let window = Onboarding::new(&Step::ALL, &keybindings());
    let mut fields = Fields::new("");
    let drawn = texts(&settle_with(&ctx, &window, &mut fields));
    let combo = find(&drawn, "graphene-night").center();
    click_with(&ctx, &window, &mut fields, combo);
    assert!(egui::Popup::is_any_open(&ctx));
    let drawn = texts(&settle_with(&ctx, &window, &mut fields));
    let choice = find(&drawn, "gruvbox-dark").center();
    click_with(&ctx, &window, &mut fields, choice);
    assert!(!fields.shown.changes.is_empty());
}

#[test]
fn a_config_file_with_a_syntax_error_is_reported_and_not_edited() {
    let ctx = context();
    let window = Onboarding::new(&Step::ALL, &keybindings());
    let mut fields = Fields::new("[theme\n");
    let drawn = texts(&settle_with(&ctx, &window, &mut fields));
    let fix = i18n::text(Lang::EnUs, &Msg::Settings(SettingsMsg::FixFileByHand));
    find(&drawn, &fix);
    let combo = find(&drawn, "graphene-night").center();
    click_with(&ctx, &window, &mut fields, combo);
    assert!(!egui::Popup::is_any_open(&ctx));
    assert!(fields.shown.is_empty());
}

/// The help step, the third one.
fn assistant_window() -> Onboarding {
    let mut window = Onboarding::new(&Step::ALL, &keybindings());
    window.current = 2;
    window
}

fn settings_text(msg: SettingsMsg) -> String {
    i18n::text(Lang::EnUs, &Msg::Settings(msg)).into_string()
}

fn ai(text: AiText) -> String {
    settings_text(SettingsMsg::AiSettings(text))
}

#[test]
fn the_help_step_shows_the_tips_switch_above_the_assistant_providers() {
    let ctx = context();
    let window = assistant_window();
    let mut fields = Fields::new("");
    let texts = texts(&settle_with(&ctx, &window, &mut fields));
    let heading = find(&texts, "Tips and assistant");
    let tips = find(
        &texts,
        &settings_text(SettingsMsg::Field(SettingsField::HelpTips)),
    );
    let none = find(&texts, &ai(AiText::NoProviders));
    let add = find(&texts, &ai(AiText::NewProvider));
    assert!(heading.bottom() < tips.top());
    assert!(tips.bottom() < none.top());
    assert!(none.bottom() < add.top());
    assert!(add.bottom() < find(&texts, "Next").top());
    // Saving a provider turns the assistant on: no switch of its own.
    let enable = settings_text(SettingsMsg::Field(SettingsField::AiEnabled));
    assert!(texts.iter().all(|(text, _)| *text != enable));
    // No link to the help panel, hidden under this window.
    assert!(texts.iter().all(|(text, _)| text != "Learn more"));
    assert_inside_the_box(&texts, WIDTH);
}

#[test]
fn a_provider_with_headers_and_offered_models_stays_inside_the_box() {
    let ctx = context();
    let window = assistant_window();
    let mut fields = Fields::new(
        "[ai.providers.local]\ntype = \"openai\"\nmodel = \"llama3\"\n\
         base_url = \"http://localhost:11434/v1\"\nheaders = { x-team = \"a\" }\n\
         models = [{ name = \"llama3\" }]\n",
    );
    assert_inside_the_box(&texts(&settle_with(&ctx, &window, &mut fields)), WIDTH);
    // A screen high enough to show the whole form, so that no row is scrolled away.
    let ctx = context();
    let tall = vec2(SCREEN.x, 2000.0);
    let mut draw = || {
        run(&ctx, &window, tall, Vec::new(), &mut |ui, _, _| {
            fields.show_providers(ui);
        })
        .1
    };
    for _ in 0..3 {
        draw();
    }
    let drawn = texts(&draw());
    assert_inside_the_box(&drawn, WIDTH);
    for label in [AiText::Key, AiText::Headers, AiText::Offered, AiText::Test] {
        find(&drawn, &ai(label));
    }
}

#[test]
fn a_new_provider_is_asked_to_be_saved_from_the_step() {
    let ctx = context();
    let window = assistant_window();
    let mut fields = Fields::new("");
    let click_text = |fields: &mut Fields, text: &str| {
        let drawn = texts(&settle_with(&ctx, &window, fields));
        click_with(&ctx, &window, fields, find(&drawn, text).center());
    };
    click_text(&mut fields, &ai(AiText::NewProvider));
    // The name field starts the control column, on the row of its title.
    let drawn = texts(&settle_with(&ctx, &window, &mut fields));
    let name = find(&drawn, &ai(AiText::Name));
    let column = find(&drawn, &ai(AiText::NameHint)).left();
    click_with(
        &ctx,
        &window,
        &mut fields,
        pos2(column + 20.0, name.center().y),
    );
    frame_with(
        &ctx,
        &window,
        &mut fields,
        vec![Event::Text("claude".to_owned())],
    );
    // The form is longer than the window: its buttons are at the end of the scroll.
    let scroll = Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, -2000.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    };
    let inside = pos2(SCREEN.x / 2.0, SCREEN.y / 2.0);
    frame_with(
        &ctx,
        &window,
        &mut fields,
        vec![Event::PointerMoved(inside), scroll],
    );
    for _ in 0..60 {
        frame_with(&ctx, &window, &mut fields, Vec::new());
    }
    click_text(&mut fields, &ai(AiText::Save));
    assert_eq!(fields.saved_providers(), ["claude"], "{:?}", fields.shown);
}
