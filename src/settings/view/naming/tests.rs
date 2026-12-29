use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, Shape, Vec2};

use super::*;
use crate::renderer::egui_layer::fonts;
use crate::theme::NameError;

fn context() -> egui::Context {
    let ctx = egui::Context::default();
    ctx.set_fonts(fonts::definitions(fonts::Faces::default()));
    ctx
}

/// Runs one frame of `draw`, and returns the texts it drew with their places.
fn frame(
    ctx: &egui::Context,
    events: Vec<Event>,
    mut draw: impl FnMut(&mut Ui),
) -> Vec<(String, Rect)> {
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))),
        events,
        ..egui::RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| draw(ui));
    output.textures_delta.clear();
    output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Text(text) => Some((
                text.galley.text().to_owned(),
                text.galley.rect.translate(text.pos.to_vec2()),
            )),
            _ => None,
        })
        .collect()
}

fn centre(texts: &[(String, Rect)], wanted: &str) -> Pos2 {
    texts
        .iter()
        .find(|(text, _)| text == wanted)
        .unwrap_or_else(|| panic!("no {wanted:?} text in {texts:?}"))
        .1
        .center()
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

fn enter() -> Event {
    Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

struct Row {
    ctx: egui::Context,
    name: String,
    error: Option<NameError>,
    texts: Vec<(String, Rect)>,
}

impl Row {
    fn open(error: Option<NameError>) -> Self {
        let mut row = Self {
            ctx: context(),
            name: "work".to_owned(),
            error,
            texts: Vec::new(),
        };
        row.frame(Vec::new());
        row.frame(Vec::new());
        row
    }

    fn frame(&mut self, events: Vec<Event>) -> Option<Choice> {
        let (name, error) = (&mut self.name, self.error);
        let mut choice = None;
        self.texts = frame(&self.ctx, events, |ui| {
            let error = error.map(|error| Msg::Settings(SettingsMsg::ProfileNameError(error)));
            choice = choice.or(naming_row(ui, Lang::EnUs, name, 160.0, error));
        });
        choice
    }

    fn click(&mut self, text: &str) -> Option<Choice> {
        let pos = centre(&self.texts, text);
        let pressed = self.frame(vec![Event::PointerMoved(pos), button(pos, true)]);
        pressed.or(self.frame(vec![button(pos, false)]))
    }
}

#[test]
fn the_naming_row_is_confirmed_or_cancelled_by_its_buttons() {
    let mut row = Row::open(None);
    assert_eq!(row.frame(Vec::new()), None);
    assert_eq!(row.click("Confirm"), Some(Choice::Confirm));
    assert_eq!(row.click("Cancel"), Some(Choice::Cancel));
}

#[test]
fn enter_confirms_the_name_typed() {
    let mut row = Row::open(None);
    row.click("work");
    row.frame(vec![Event::Text("-2".to_owned())]);
    assert_eq!(row.frame(vec![enter()]), Some(Choice::Confirm));
    assert!(row.name.contains("-2"), "{}", row.name);
}

#[test]
fn a_refused_name_shows_its_error_under_the_row() {
    let error = i18n::text(
        Lang::EnUs,
        &Msg::Settings(SettingsMsg::ProfileNameError(NameError::Taken)),
    )
    .into_string();
    let row = Row::open(Some(NameError::Taken));
    assert!(centre(&row.texts, &error).y > centre(&row.texts, "Confirm").y);
    assert!(Row::open(None).texts.iter().all(|(text, _)| *text != error));
}

#[test]
fn a_remembered_field_gives_what_was_typed_once_left() {
    let ctx = context();
    let mut texts = BTreeMap::new();
    let run = |events, texts: &mut BTreeMap<String, String>| {
        let mut typed = None;
        let drawn = frame(&ctx, events, |ui| {
            let example = UiText::default();
            typed = typed.take().or(remembered_field(
                ui, texts, "key", "salt", "zsh", example, 160.0,
            ));
        });
        (typed, drawn)
    };

    run(Vec::new(), &mut texts);
    let (_, drawn) = run(Vec::new(), &mut texts);
    let pos = centre(&drawn, "zsh");
    run(
        vec![Event::PointerMoved(pos), button(pos, true)],
        &mut texts,
    );
    run(vec![button(pos, false)], &mut texts);
    let (typed, _) = run(vec![Event::Text("-l".to_owned())], &mut texts);
    assert_eq!(typed, None);
    let kept = texts["key"].clone();
    assert!(kept.contains("-l"), "{kept}");

    let (typed, _) = run(vec![enter()], &mut texts);
    assert_eq!(typed, Some(kept));
}
