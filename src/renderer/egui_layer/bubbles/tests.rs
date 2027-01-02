use alacritty_terminal::vte::ansi::Rgb;
use egui::{Color32, Context, FontFamily, FontId, Shape, pos2};

use super::*;
use crate::input::shown_keys::{KeyGroup, Legend, Symbol};
use crate::renderer::chrome::shown_keys::ShownKeysLayout;
use crate::renderer::chrome::tab_bar::UiMetrics;
use crate::renderer::chrome::tip::{CLOSE_GLYPH, TipContent, TipRow};
use crate::renderer::chrome::toast::ToastEntry;
use crate::renderer::egui_layer::fonts;
use crate::theme::palette::Palette;

const BOX: Rgb = Rgb { r: 50, g: 0, b: 0 };
const TEXT: Rgb = Rgb { r: 60, g: 0, b: 0 };
const DIM: Rgb = Rgb { r: 4, g: 5, b: 6 };
const BORDER: Rgb = Rgb { r: 1, g: 2, b: 3 };
const ACCENT: Rgb = Rgb {
    r: 200,
    g: 100,
    b: 50,
};
const ERROR_BOX: Rgb = Rgb { r: 70, g: 0, b: 0 };
const ERROR_TEXT: Rgb = Rgb { r: 80, g: 0, b: 0 };
const METRICS: UiMetrics = UiMetrics {
    line_height: 18.0,
    scale: 1.0,
};

fn colors() -> UiColors {
    UiColors {
        palette_background: BOX,
        palette_text: TEXT,
        tab_inactive_text: DIM,
        pane_border: BORDER,
        palette_match: ACCENT,
        banner_background: ERROR_BOX,
        banner_text: ERROR_TEXT,
        ..Palette::default().ui
    }
}

fn area() -> Rect {
    Rect {
        x: 0.0,
        y: 0.0,
        width: 1000.0,
        height: 600.0,
    }
}

fn measure(text: &str) -> f32 {
    text.chars().count() as f32 * 8.0
}

struct Drawn {
    shapes: Vec<Shape>,
}

impl Drawn {
    fn fills(&self) -> Vec<(egui::Rect, Color32)> {
        self.shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Rect(rect) => Some((rect.rect, rect.fill)),
                _ => None,
            })
            .collect()
    }

    fn texts(&self) -> Vec<String> {
        self.shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect()
    }

    fn text_color(&self, wanted: &str) -> Color32 {
        self.shapes
            .iter()
            .find_map(|shape| match shape {
                Shape::Text(text) if text.galley.text() == wanted => {
                    Some(text.galley.job.sections[0].format.color)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("no text {wanted}"))
    }
}

fn draw(bubble: Bubble<'_>) -> Drawn {
    let ctx = Context::default();
    ctx.set_fonts(fonts::definitions(fonts::Faces::default()));
    let mut shapes = Vec::new();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        let lines = CardLines {
            chrome: 18.0,
            title: 20.0,
        };
        shapes = bubbles(ui.ctx(), &[bubble], &colors(), lines, 1.0);
    });
    output.textures_delta.clear();
    Drawn {
        shapes: shapes.into_iter().map(|clipped| clipped.shape).collect(),
    }
}

fn rect_of(r: Rect) -> egui::Rect {
    egui::Rect::from_min_size(pos2(r.x, r.y), egui::vec2(r.width, r.height))
}

fn tip_layout() -> TipLayout {
    let content = TipContent {
        badge: "Tip".to_owned(),
        title: "Split the pane".to_owned(),
        text: "Run two programs side by side.".to_owned(),
        rows: vec![TipRow {
            label: "Split right".to_owned(),
            note: None,
            keys: vec!["Ctrl".to_owned(), "E".to_owned()],
        }],
        learn_more: "Learn more".to_owned(),
    };
    TipLayout::new(&content, area(), METRICS, METRICS, |_, t| measure(t)).unwrap()
}

#[test]
fn a_tooltip_is_its_box_its_border_then_its_text() {
    let layout = TooltipLayout::new("https://example.com", (10.0, 10.0), area(), METRICS, |_| {
        160.0
    })
    .unwrap();
    let drawn = draw(Bubble::Tooltip(&layout));
    let fills = drawn.fills();
    assert_eq!(fills.len(), 5);
    assert_eq!(fills[0], (rect_of(layout.rect), color(BOX)));
    assert!(fills[1..].iter().all(|&(_, fill)| fill == color(BORDER)));
    assert_eq!(drawn.texts(), ["https://example.com"]);
    assert_eq!(drawn.text_color("https://example.com"), color(TEXT));
}

#[test]
fn a_tip_is_a_card_over_a_shadow_with_its_texts_and_key_caps() {
    let layout = tip_layout();
    let drawn = draw(Bubble::Tip(&layout));
    let fills = drawn.fills();
    // The shadow, then the border and the face of the card.
    assert!(fills[0].0.bottom() > layout.rect.y + layout.rect.height);
    assert_eq!(fills[1], (rect_of(layout.rect), color(BORDER)));
    assert_eq!(fills[2].1, color(BOX));
    assert_eq!(drawn.text_color("Tip"), color(ACCENT));
    assert_eq!(drawn.text_color("Learn more"), color(ACCENT));
    assert_eq!(drawn.text_color("Split the pane"), color(TEXT));
    assert_eq!(drawn.text_color(CLOSE_GLYPH), color(DIM));
    for cap in &layout.rows[0].caps {
        assert!(fills.contains(&(rect_of(cap.rect), color(BORDER))));
        assert_eq!(drawn.text_color(&cap.text.text), color(TEXT));
    }
}

#[test]
fn a_hovered_tip_control_is_highlighted() {
    let mut layout = tip_layout();
    let plain = draw(Bubble::Tip(&layout)).fills().len();

    layout.hovered = Some(TipHit::LearnMore);
    let link = draw(Bubble::Tip(&layout)).fills();
    assert_eq!(link.len(), plain + 1);
    let underline = link.last().unwrap();
    assert_eq!(underline.1, color(ACCENT));
    assert_eq!(underline.0.left(), layout.link_text.x);

    layout.hovered = Some(TipHit::Close);
    let close = draw(Bubble::Tip(&layout));
    assert_eq!(close.fills().len(), plain + 1);
    assert_eq!(close.text_color(CLOSE_GLYPH), color(TEXT));
}

fn toast_layout(level: ToastLevel) -> ToastLayout {
    let entry = ToastEntry {
        id: 0,
        level,
        message: "Characters removed",
    };
    ToastLayout::new(entry, area(), METRICS, measure).unwrap()
}

#[test]
fn a_toast_is_a_card_with_the_icon_and_colors_of_its_level() {
    for (level, icon, face, icon_color, text_color, hovered) in [
        (ToastLevel::Info, "\u{e2ce}", BOX, ACCENT, TEXT, ACCENT),
        (
            ToastLevel::Error,
            "\u{e4e2}",
            ERROR_BOX,
            ERROR_TEXT,
            ERROR_TEXT,
            ERROR_TEXT,
        ),
    ] {
        let mut layout = toast_layout(level);
        let drawn = draw(Bubble::Toast(&layout));
        let fills = drawn.fills();
        assert_eq!(fills[1], (rect_of(layout.rect), color(BORDER)), "{level:?}");
        assert_eq!(fills[2].1, color(face), "{level:?}");
        assert_eq!(drawn.texts(), [icon, "Characters removed"]);
        assert_eq!(drawn.text_color(icon), color(icon_color), "{level:?}");
        assert_eq!(drawn.text_color("Characters removed"), color(text_color));

        // Its border takes another color while hovered.
        layout.hovered = true;
        let border = draw(Bubble::Toast(&layout)).fills()[1].1;
        assert_eq!(border, color(hovered), "{level:?}");
    }
}

#[test]
fn the_icon_font_has_the_glyphs_of_the_toasts() {
    let ctx = Context::default();
    ctx.set_fonts(fonts::definitions(fonts::Faces::default()));
    let font = FontId::new(14.0, FontFamily::Name(fonts::ICONS.into()));
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        for level in [ToastLevel::Info, ToastLevel::Error] {
            let glyph = toast_icon(level);
            assert!(ui.fonts_mut(|fonts| fonts.has_glyph(&font, glyph)));
        }
    });
    output.textures_delta.clear();
}

#[test]
fn key_hints_draw_the_badge_and_the_list_of_keys() {
    let entries = [("h".to_owned(), "Left".to_owned())];
    let layout = KeyHintsLayout::new("Resize", &entries, area(), METRICS, measure).unwrap();
    let drawn = draw(Bubble::KeyHints(&layout));
    assert_eq!(drawn.texts(), ["Resize", "h", "Left"]);
    assert_eq!(drawn.text_color("h"), color(ACCENT));
    let help = layout.help.as_ref().unwrap();
    let boxes: Vec<_> = drawn.fills().into_iter().map(|(rect, _)| rect).collect();
    assert!(boxes.contains(&rect_of(layout.badge.rect)));
    assert!(boxes.contains(&rect_of(help.rect)));
}

#[test]
fn the_shown_keys_are_a_card_of_keyboard_keys() {
    let groups = [KeyGroup {
        legends: vec![Legend::Text("Ctrl".to_owned()), Legend::Symbol(Symbol::Up)],
        count: 3,
    }];
    let layout = ShownKeysLayout::new(&groups, area(), METRICS, measure).unwrap();
    let drawn = draw(Bubble::ShownKeys(&layout));
    let fills = drawn.fills();

    // The shadow, then the border and the face of the card.
    assert_eq!(fills[1], (rect_of(layout.rect), color(BORDER)));
    assert_eq!(fills[2].1, color(BOX));
    for cap in &layout.caps {
        assert!(fills.contains(&(rect_of(cap.rect), KEY_SIDE)));
    }
    assert_eq!(drawn.text_color("Ctrl"), KEY_INK);
    assert_eq!(drawn.texts(), ["Ctrl", "×3"]);
    // The arrow is drawn, not written.
    let lines = drawn
        .shapes
        .iter()
        .filter(|shape| matches!(shape, Shape::Path(_)))
        .count();
    assert_eq!(lines, 2);
}
