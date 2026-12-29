use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Shape, pos2, vec2};

use super::*;
use crate::input::{Action, ActionGroup};
use crate::renderer::chrome::command_palette::{Command, Entry, PaletteGroup};
use crate::renderer::egui_layer::fonts::{self, Faces};
use crate::terminal::PaneId;
use crate::theme::palette::Palette;

fn screen() -> Rect {
    Rect::from_min_size(Pos2::ZERO, vec2(900.0, 600.0))
}

/// Runs a frame showing `overlay`: what it gave and the texts drawn.
fn frame(
    ctx: &egui::Context,
    overlay: &mut Overlay,
    preedit: Option<&str>,
    events: Vec<Event>,
) -> (OverlayFrame, Vec<(Rect, String)>) {
    let input = RawInput {
        screen_rect: Some(screen()),
        events,
        ..RawInput::default()
    };
    let mut shown = OverlayFrame::default();
    let mut output = ctx.run_ui(input, |ui| {
        shown = show(ui, overlay, Lang::EnUs, preedit, &Palette::blank());
    });
    output.textures_delta.clear();
    let texts = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Text(text) => Some((
                text.galley.rect.translate(text.pos.to_vec2()),
                text.galley.job.text.clone(),
            )),
            _ => None,
        })
        .collect();
    (shown, texts)
}

fn settle(ctx: &egui::Context, overlay: &mut Overlay) -> Vec<(Rect, String)> {
    frame(ctx, overlay, None, Vec::new());
    frame(ctx, overlay, None, Vec::new());
    frame(ctx, overlay, None, Vec::new()).1
}

fn click(ctx: &egui::Context, overlay: &mut Overlay, at: Pos2) -> Option<OverlayAsked> {
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(
        ctx,
        overlay,
        None,
        vec![Event::PointerMoved(at), button(true)],
    );
    frame(ctx, overlay, None, vec![button(false)]).0.asked
}

fn name_overlay() -> Overlay {
    Overlay::Name(NameBox::new(PaneId(0), "dev"))
}

#[test]
fn the_name_box_shows_its_heading_above_its_field() {
    let ctx = egui::Context::default();
    let mut overlay = name_overlay();
    let texts = settle(&ctx, &mut overlay);
    let [(heading, first), (field, second)] = &texts[..] else {
        panic!("{texts:?}");
    };
    assert_eq!(first, "Rename the tab");
    assert_eq!(second, "dev");
    assert!(heading.bottom() < field.top());
    assert_eq!(heading.left(), field.left());
    let (shown, _) = frame(&ctx, &mut overlay, None, Vec::new());
    assert_eq!(shown.asked, None);
    assert!(
        shown
            .ime_area
            .is_some_and(|area| screen().contains_rect(area))
    );
}

#[test]
fn the_name_box_shows_the_composition() {
    let ctx = egui::Context::default();
    let mut overlay = name_overlay();
    settle(&ctx, &mut overlay);
    let (_, texts) = frame(&ctx, &mut overlay, Some("é"), Vec::new());
    assert_eq!(texts[1].1, "é");
}

#[test]
fn a_click_beside_the_name_box_cancels_it() {
    let ctx = egui::Context::default();
    let mut overlay = name_overlay();
    settle(&ctx, &mut overlay);
    assert_eq!(
        click(&ctx, &mut overlay, pos2(10.0, 550.0)),
        Some(OverlayAsked::Name(NameAsked::Cancel))
    );
}

#[test]
fn a_click_in_the_field_of_the_name_box_places_the_caret() {
    let ctx = egui::Context::default();
    let mut overlay = name_overlay();
    let texts = settle(&ctx, &mut overlay);
    let field = texts[1].0;
    assert_eq!(
        click(&ctx, &mut overlay, pos2(field.left(), field.center().y)),
        Some(OverlayAsked::Name(NameAsked::Caret(0)))
    );
}

#[test]
fn an_overlay_of_the_window_draws_nothing() {
    let ctx = egui::Context::default();
    let mut overlay = Overlay::Art;
    let (shown, texts) = frame(&ctx, &mut overlay, None, Vec::new());
    assert!(texts.is_empty());
    assert_eq!(shown.asked, None);
    assert!(shown.ime_area.is_none());
    assert!(!overlay.in_egui());
    assert!(name_overlay().in_egui());
}

/// An egui context with the fonts of the layer, the palette drawing its icons.
fn context() -> egui::Context {
    let ctx = egui::Context::default();
    ctx.set_fonts(fonts::definitions(Faces::default()));
    ctx
}

fn palette_overlay() -> Overlay {
    let entry = Entry {
        command: Command::Action(Action::Copy),
        group: PaletteGroup::Actions(ActionGroup::Clipboard),
        label: crate::i18n::UiText::user("Copy"),
        shortcut: None,
        keywords: String::new(),
        description: None,
        topic: None,
    };
    Overlay::Palette {
        palette: Box::new(CommandPalette::new(Lang::EnUs, vec![entry], Vec::new())),
        picker: None,
        snippets: Vec::new(),
    }
}

#[test]
fn the_palette_dims_the_window_and_reports_the_clicked_row() {
    let ctx = context();
    let mut overlay = palette_overlay();
    let texts = settle(&ctx, &mut overlay);
    let row = texts
        .iter()
        .find(|(_, text)| text == "Copy")
        .expect("row")
        .0;
    let (shown, _) = frame(&ctx, &mut overlay, None, Vec::new());
    assert_eq!(shown.asked, None);
    assert!(shown.ime_area.is_some());
    assert_eq!(
        click(&ctx, &mut overlay, row.center()),
        Some(OverlayAsked::Palette(PaletteAsked::Click(
            PaletteClick::Row(0)
        )))
    );
    assert!(overlay.in_egui());
}

#[test]
fn a_click_beside_the_palette_closes_it() {
    let ctx = context();
    let mut overlay = palette_overlay();
    settle(&ctx, &mut overlay);
    assert_eq!(
        click(&ctx, &mut overlay, pos2(10.0, 550.0)),
        Some(OverlayAsked::Palette(PaletteAsked::Close))
    );
}

#[test]
fn the_wheel_over_the_window_scrolls_the_palette() {
    let ctx = context();
    let mut overlay = palette_overlay();
    settle(&ctx, &mut overlay);
    let wheel = Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: vec2(0.0, -2.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    };
    let (shown, _) = frame(&ctx, &mut overlay, None, vec![wheel]);
    assert_eq!(
        shown.asked,
        Some(OverlayAsked::Palette(PaletteAsked::Scroll(2)))
    );
}

#[test]
fn the_snippet_box_is_drawn_near_the_top_and_closed_beside_it() {
    let snippet = crate::snippets::Snippet {
        name: "Checkout".into(),
        command: "git checkout {{branch}}".into(),
        description: String::new(),
        tags: Vec::new(),
        author: None,
        url: None,
        mail: None,
        updated: None,
        params: Vec::new(),
        origin: crate::snippets::Origin::Global,
    };
    let mut overlay = Overlay::SnippetPopup(SnippetFill::new(&snippet));
    assert!(overlay.in_egui());
    let ctx = egui::Context::default();
    ctx.set_fonts(fonts::definitions(Faces::default()));
    let texts = settle(&ctx, &mut overlay);
    let (title, _) = texts.iter().find(|t| t.1 == "Checkout").unwrap();
    assert!(title.top() < screen().center().y);
    let (value, _) = texts.iter().find(|t| t.1 == "{{branch}}").unwrap();
    assert!(matches!(
        click(&ctx, &mut overlay, value.center()),
        Some(OverlayAsked::Snippet(SnippetAsked::Value { param: 0, .. }))
    ));
    assert_eq!(
        click(&ctx, &mut overlay, pos2(5.0, 5.0)),
        Some(OverlayAsked::Snippet(SnippetAsked::Cancel))
    );
}
