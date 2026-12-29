use alacritty_terminal::vte::ansi::Rgb;
use egui::{Color32, Context, Rect, Shape, pos2, vec2};

use super::*;
use crate::renderer::chrome::tab_bar::UiMetrics;
use crate::renderer::chrome::tmux_card::TmuxCardContent;
use crate::renderer::egui_layer::fonts;
use crate::theme::palette::Palette;

const BOX: Rgb = Rgb { r: 50, g: 0, b: 0 };
const TEXT: Rgb = Rgb { r: 60, g: 0, b: 0 };
const DIM: Rgb = Rgb { r: 4, g: 5, b: 6 };
const ACCENT: Rgb = Rgb {
    r: 200,
    g: 100,
    b: 50,
};

fn colors() -> UiColors {
    UiColors {
        palette_background: BOX,
        palette_text: TEXT,
        tab_inactive_text: DIM,
        palette_match: ACCENT,
        ..Palette::default().ui
    }
}

struct Drawn {
    card: TmuxCardLayout,
    fills: Vec<(Rect, Color32)>,
    texts: Vec<(String, Color32)>,
}

fn draw(detaching: bool, hovered: Option<(PaneId, TmuxButton)>) -> Drawn {
    let content = TmuxCardContent {
        title: "work".to_owned(),
        rows: vec![("Host".to_owned(), "prod".to_owned())],
        hint: "Leaves the programs running.".to_owned(),
        detach: "Detach".to_owned(),
        detaching,
        force_exit: "Force exit".to_owned(),
    };
    let metrics = UiMetrics {
        line_height: 18.0,
        scale: 1.0,
    };
    let area = crate::terminal::layout::Rect {
        x: 0.0,
        y: 0.0,
        width: 800.0,
        height: 600.0,
    };
    let card = TmuxCardLayout::new(PaneId(1), area, &content, metrics, metrics, |_, text| {
        text.chars().count() as f32 * 8.0
    });
    let ctx = Context::default();
    ctx.set_fonts(fonts::definitions(fonts::Faces::default()));
    let mut shapes = Vec::new();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        let lines = CardLines {
            chrome: 18.0,
            title: 18.0,
        };
        shapes = tmux_cards(
            ui.ctx(),
            std::slice::from_ref(&card),
            hovered,
            &colors(),
            lines,
            1.0,
        );
    });
    output.textures_delta.clear();
    let (mut fills, mut texts) = (Vec::new(), Vec::new());
    for clipped in &shapes {
        match &clipped.shape {
            Shape::Rect(rect) => fills.push((rect.rect, rect.fill)),
            Shape::Text(text) => {
                texts.push((text.galley.job.text.clone(), text.fallback_color));
            }
            _ => {}
        }
    }
    Drawn { card, fills, texts }
}

/// The face of the button `index`, the second of its two rectangles.
fn face(drawn: &Drawn, index: usize) -> Color32 {
    drawn.fills[4 + 2 * index].1
}

fn text_color(drawn: &Drawn, text: &str) -> Color32 {
    drawn.texts.iter().find(|t| t.0 == text).expect(text).1
}

#[test]
fn the_card_is_drawn_over_its_faded_pane() {
    let drawn = draw(false, None);
    let card = &drawn.card;
    let rect = |r: crate::terminal::layout::Rect| {
        Rect::from_min_size(pos2(r.x, r.y), vec2(r.width, r.height))
    };
    assert_eq!(drawn.fills[0], (rect(card.backdrop), faded(BOX, BACKDROP)));
    assert_eq!(drawn.fills[1].0, rect(card.rect));
    assert_eq!(drawn.fills[2].1, color(BOX));
    assert_eq!(text_color(&drawn, "work"), color(TEXT));
    assert_eq!(text_color(&drawn, "Host"), color(DIM));
    assert_eq!(text_color(&drawn, "prod"), color(TEXT));
    assert_eq!(face(&drawn, 1), color(ACCENT));
    assert_ne!(face(&drawn, 0), face(&drawn, 1));
}

#[test]
fn the_hovered_button_of_the_card_alone_is_lightened() {
    let plain = draw(false, None);
    let hovered = draw(false, Some((PaneId(1), TmuxButton::ForceExit)));
    assert_ne!(face(&hovered, 0), face(&plain, 0));
    assert_eq!(face(&hovered, 1), face(&plain, 1));
    let other = draw(false, Some((PaneId(2), TmuxButton::ForceExit)));
    assert_eq!(other.fills, plain.fills);
}

#[test]
fn a_waiting_detach_button_is_dimmed() {
    let plain = draw(false, None);
    let waiting = draw(true, Some((PaneId(1), TmuxButton::Detach)));
    assert_eq!(text_color(&waiting, "Detach"), color(DIM));
    assert_eq!(face(&waiting, 1), face(&plain, 0));
}
