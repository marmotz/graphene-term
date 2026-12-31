use alacritty_terminal::vte::ansi::Rgb;
use egui::{Color32, Context, Shape};

use super::*;
use crate::renderer::chrome::selection_bar::{SelectionBarHit, SelectionBarView};
use crate::renderer::chrome::tab_bar::UiMetrics;
use crate::renderer::egui_layer::fonts;
use crate::terminal::PaneId;
use crate::terminal::layout::Rect as LayoutRect;
use crate::theme::palette::Palette;

const BOX: Rgb = Rgb { r: 50, g: 0, b: 0 };
const TEXT: Rgb = Rgb { r: 60, g: 0, b: 0 };
const DIM: Rgb = Rgb { r: 40, g: 0, b: 0 };
const BUTTON: Rgb = Rgb { r: 0, g: 40, b: 0 };
const HOVER: Rgb = Rgb { r: 0, g: 80, b: 0 };

fn draw(exportable: bool, hovered: Option<SelectionBarHit>) -> (Vec<Color32>, Vec<String>) {
    let view = SelectionBarView {
        count: 2,
        label: "2 blocks selected".to_owned(),
        copy: "Copy".to_owned(),
        export: "Export".to_owned(),
        cancel: "Cancel".to_owned(),
        exportable,
    };
    let content = LayoutRect {
        x: 0.0,
        y: 0.0,
        width: 600.0,
        height: 300.0,
    };
    let metrics = UiMetrics {
        line_height: 18.0,
        scale: 1.0,
    };
    let mut bar = SelectionBarLayout::new(PaneId(1), content, &view, metrics, |text| {
        text.chars().count() as f32 * 8.0
    })
    .unwrap();
    bar.hovered = hovered;
    let colors = UiColors {
        palette_background: BOX,
        palette_text: TEXT,
        tab_inactive_text: DIM,
        tab_bar_background: BUTTON,
        palette_selection_background: HOVER,
        ..Palette::default().ui
    };
    let ctx = Context::default();
    ctx.set_fonts(fonts::definitions(fonts::Faces::default()));
    let mut shapes = Vec::new();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        shapes = selection_bars(ui.ctx(), std::slice::from_ref(&bar), &colors, 18.0, 1.0);
    });
    output.textures_delta.clear();
    let mut fills = Vec::new();
    let mut texts = Vec::new();
    for clipped in shapes {
        match clipped.shape {
            Shape::Rect(rect) => fills.push(rect.fill),
            Shape::Text(text) => texts.push(text.galley.job.text.clone()),
            _ => {}
        }
    }
    (fills, texts)
}

fn filled(fills: &[Color32], rgb: Rgb) -> usize {
    fills.iter().filter(|fill| **fill == color(rgb)).count()
}

#[test]
fn the_count_and_the_buttons_are_drawn_on_the_card() {
    let (fills, texts) = draw(true, None);
    assert_eq!(texts, ["2 blocks selected", "Copy", "Export", "Cancel"]);
    assert_eq!(filled(&fills, BOX), 1);
    assert_eq!(filled(&fills, BUTTON), 3);
    assert_eq!(filled(&fills, HOVER), 0);
}

#[test]
fn the_hovered_button_is_highlighted_and_a_greyed_out_one_has_no_fill() {
    let (fills, _) = draw(false, Some(SelectionBarHit::Copy));
    assert_eq!(filled(&fills, HOVER), 1);
    assert_eq!(filled(&fills, BUTTON), 1);
}
