use egui::{Color32, Context, Rect, Shape, pos2, vec2};
use winit::keyboard::{Key, ModifiersState, NamedKey};

use super::*;
use crate::i18n::UiText;
use crate::input::line_edit::LineEdit;
use crate::input::platform::Platform;
use crate::renderer::chrome::search_bar::{SearchBarHit, SearchBarView};
use crate::renderer::chrome::tab_bar::UiMetrics;
use crate::renderer::egui_layer::fonts;
use crate::terminal::PaneId;
use crate::terminal::layout::Rect as LayoutRect;
use crate::theme::palette::Palette;

const BOX: Rgb = Rgb { r: 50, g: 0, b: 0 };
const TEXT: Rgb = Rgb { r: 60, g: 0, b: 0 };
const DIM: Rgb = Rgb { r: 40, g: 0, b: 0 };
const ACCENT: Rgb = Rgb {
    r: 200,
    g: 100,
    b: 50,
};
const BORDER: Rgb = Rgb { r: 1, g: 2, b: 3 };
const ERROR: Rgb = Rgb { r: 90, g: 0, b: 0 };
const SELECTION: Rgb = Rgb { r: 0, g: 80, b: 0 };
const LINE: f32 = 18.0;

fn colors() -> UiColors {
    UiColors {
        palette_background: BOX,
        palette_text: TEXT,
        tab_inactive_text: DIM,
        palette_match: ACCENT,
        pane_border: BORDER,
        palette_selection_background: SELECTION,
        ..Palette::default().ui
    }
}

fn view() -> SearchBarView {
    SearchBarView {
        field: LineEdit::new("foo("),
        focused: true,
        placeholder: UiText::user("Search"),
        counter: UiText::user("1/2"),
        invalid: false,
        case_sensitive: false,
        regex: true,
        whole_word: false,
        zone: UiText::user("All"),
        status: UiText::user("Any"),
        filters: false,
        zone_active: false,
        status_active: false,
    }
}

fn layout(view: &SearchBarView) -> SearchBarLayout {
    let content = LayoutRect {
        x: 0.0,
        y: 30.0,
        width: 1000.0,
        height: 400.0,
    };
    let metrics = UiMetrics {
        line_height: LINE,
        scale: 1.0,
    };
    SearchBarLayout::new(PaneId(1), content, view, metrics, |text| {
        text.chars().count() as f32 * 8.0
    })
}

struct Drawn {
    fills: Vec<(Rect, Color32)>,
    texts: Vec<(String, Color32)>,
    lines: usize,
    ime_area: Option<Rect>,
}

fn draw(bar: &SearchBarLayout, preedit: Option<&str>) -> Drawn {
    let ctx = Context::default();
    ctx.set_fonts(fonts::definitions(fonts::Faces::default()));
    let mut drawn = None;
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        drawn = Some(search_bars(
            ui.ctx(),
            std::slice::from_ref(bar),
            preedit,
            &colors(),
            ERROR,
            LINE,
            1.0,
        ));
    });
    output.textures_delta.clear();
    let drawn = drawn.unwrap();
    let (mut fills, mut texts, mut lines) = (Vec::new(), Vec::new(), 0);
    for clipped in &drawn.shapes {
        match &clipped.shape {
            Shape::Rect(rect) => fills.push((rect.rect, rect.fill)),
            Shape::Text(text) => {
                texts.push((text.galley.job.text.clone(), text.fallback_color));
            }
            Shape::LineSegment { .. } => lines += 1,
            _ => {}
        }
    }
    Drawn {
        fills,
        texts,
        lines,
        ime_area: drawn.ime_area,
    }
}

fn egui_rect(rect: LayoutRect) -> Rect {
    Rect::from_min_size(pos2(rect.x, rect.y), vec2(rect.width, rect.height))
}

fn text_color(drawn: &Drawn, text: &str) -> Color32 {
    drawn.texts.iter().find(|t| t.0 == text).expect(text).1
}

#[test]
fn the_bar_draws_its_box_field_controls_and_accent_border() {
    let bar = layout(&view());
    let drawn = draw(&bar, None);
    assert_eq!(drawn.fills[0], (egui_rect(bar.rect), color(BOX)));
    assert_eq!(drawn.fills[1].0, egui_rect(bar.field));
    let regex = bar
        .buttons
        .iter()
        .find(|button| button.hit == SearchBarHit::Regex)
        .expect("regex toggle");
    assert!(
        drawn
            .fills
            .contains(&(egui_rect(regex.rect), color(ACCENT)))
    );
    // The border is the last four rectangles, in the accent color.
    assert!(
        drawn.fills[drawn.fills.len() - 4..]
            .iter()
            .all(|fill| fill.1 == color(ACCENT))
    );
    assert_eq!(text_color(&drawn, "foo("), color(TEXT));
    assert_eq!(text_color(&drawn, "1/2"), color(DIM));
    // Greyed out selectors without blocks.
    assert_eq!(text_color(&drawn, "All"), color(DIM));
    let area = drawn.ime_area.expect("the field has the keyboard");
    assert!(egui_rect(bar.field).contains(area.min));
}

#[test]
fn an_invalid_query_takes_the_error_color() {
    let view = SearchBarView {
        invalid: true,
        counter: UiText::user("Invalid regex"),
        ..view()
    };
    let drawn = draw(&layout(&view), None);
    assert_eq!(text_color(&drawn, "Invalid regex"), color(ERROR));
    assert!(
        drawn.fills[drawn.fills.len() - 4..]
            .iter()
            .all(|fill| fill.1 == color(ERROR))
    );
}

#[test]
fn a_bar_without_the_keyboard_has_no_caret_nor_composition() {
    let view = SearchBarView {
        focused: false,
        ..view()
    };
    let bar = layout(&view);
    let drawn = draw(&bar, Some("ab"));
    assert_eq!(drawn.ime_area, None);
    assert_eq!(drawn.lines, 0);
    assert_eq!(text_color(&drawn, "foo("), color(TEXT));
    let focused = draw(&layout(&self::view()), None);
    assert_eq!(drawn.fills.len() + 1, focused.fills.len(), "the caret");
    assert_eq!(drawn.fills[drawn.fills.len() - 1].1, color(BORDER));
}

#[test]
fn an_empty_field_shows_the_placeholder_dimmed() {
    let view = SearchBarView {
        field: LineEdit::default(),
        ..view()
    };
    let drawn = draw(&layout(&view), None);
    assert_eq!(text_color(&drawn, "Search"), color(DIM));
}

#[test]
fn the_composition_is_shown_and_underlined_in_the_field() {
    let bar = layout(&view());
    let plain = draw(&bar, None);
    let composing = draw(&bar, Some("ab"));
    assert_eq!(text_color(&composing, "foo(ab"), color(TEXT));
    assert_eq!(composing.lines, 1);
    // The candidate window stays at the start of the composition.
    let area = |drawn: &Drawn| drawn.ime_area.expect("ime area").left();
    assert!((area(&composing) - area(&plain)).abs() < 0.5);
}

#[test]
fn a_selection_is_highlighted() {
    let mut field = LineEdit::new("error");
    field.key(
        &Key::Named(NamedKey::ArrowLeft),
        None,
        ModifiersState::SHIFT,
        Platform::Linux,
    );
    let view = SearchBarView { field, ..view() };
    let drawn = draw(&layout(&view), None);
    assert!(drawn.fills.iter().any(|fill| fill.1 == color(SELECTION)));
}
