use alacritty_terminal::vte::ansi::Rgb;
use egui::{Color32, Context, Shape, pos2};

use super::*;
use crate::i18n::Lang;
use crate::renderer::banner::{Banner, BannerLayout};
use crate::renderer::egui_layer::fonts;
use crate::terminal::layout::CellSize;

const RED: Rgb = Rgb { r: 255, g: 0, b: 0 };
const GREEN: Rgb = Rgb { r: 0, g: 255, b: 0 };

fn run(draw: impl Fn(&Context) -> Vec<ClippedShape>) -> Vec<Shape> {
    let ctx = Context::default();
    ctx.set_fonts(fonts::definitions(fonts::Faces::default()));
    let mut shapes = Vec::new();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        shapes = draw(ui.ctx());
    });
    output.textures_delta.clear();
    shapes.into_iter().map(|clipped| clipped.shape).collect()
}

fn fills(shapes: &[Shape]) -> Vec<(egui::Rect, Color32)> {
    shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Rect(rect) => Some((rect.rect, rect.fill)),
            _ => None,
        })
        .collect()
}

/// (text, left, color) of the texts drawn.
fn texts(shapes: &[Shape]) -> Vec<(String, f32, Color32)> {
    shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Text(text) => Some((
                text.galley.text().to_owned(),
                text.pos.x,
                text.galley.job.sections[0].format.color,
            )),
            _ => None,
        })
        .collect()
}

#[test]
fn stacked_banners_draw_their_strips_messages_and_actions() {
    let version = semver::Version::new(0, 6, 0);
    let banners = [
        Banner::restart(&version, Lang::EnUs),
        Banner::local_programs(Lang::EnUs, None),
    ];
    let cell = CellSize {
        width: 10.0,
        height: 20.0,
    };
    let layouts = BannerLayout::stack(&banners, cell, 900.0, |t| t.chars().count() as f32 * 8.0);
    let painted: Vec<_> = layouts
        .into_iter()
        .zip([(RED, GREEN), (GREEN, RED)])
        .map(|(layout, (background, text))| PaintedBanner {
            layout,
            background,
            text,
        })
        .collect();
    let shapes = run(|ctx| super::banners(ctx, &painted, 18.0, 1.0));
    let strip = |y| egui::Rect::from_min_size(pos2(0.0, y), egui::vec2(900.0, 30.0));
    assert_eq!(
        fills(&shapes),
        [(strip(0.0), color(RED)), (strip(30.0), color(GREEN))]
    );
    let drawn = texts(&shapes);
    let expected: Vec<_> = painted
        .iter()
        .flat_map(|banner| {
            let tone = color(banner.text);
            banner
                .layout
                .texts
                .iter()
                .map(move |text| (text.text.clone(), text.x, tone))
        })
        .collect();
    assert_eq!(drawn, expected);
}

const METRICS: UiMetrics = UiMetrics {
    line_height: 20.0,
    scale: 1.0,
};

fn hint(bar: Rect, lines: &[String], fade: f32, colors: &UiColors) -> Vec<Shape> {
    run(|ctx| hint_help(ctx, bar, lines, fade, METRICS, colors, 1.0))
}

#[test]
fn the_hint_help_covers_a_horizontal_tab_bar_and_the_bottom_of_a_side_one() {
    let colors = UiColors::uniform(RED);
    let top = Rect {
        x: 0.0,
        y: 0.0,
        width: 800.0,
        height: 30.0,
    };
    let drawn = hint(top, &["help".into()], 1.0, &colors);
    assert_eq!(fills(&drawn)[0].0.size(), egui::vec2(800.0, 30.0));
    assert_eq!(texts(&drawn).len(), 1);
    let side = Rect {
        x: 0.0,
        y: 0.0,
        width: 150.0,
        height: 600.0,
    };
    let drawn = hint(side, &["a".into(), "b".into()], 1.0, &colors);
    let strip = fills(&drawn)[0].0;
    assert_eq!(strip.bottom(), 600.0);
    assert!(strip.height() >= 40.0 && strip.height() < 600.0);
    assert_eq!(texts(&drawn).len(), 2);
}

#[test]
fn the_hint_help_flashes_in_the_label_color_before_its_text_appears() {
    let black = Rgb { r: 0, g: 0, b: 0 };
    let mut colors = UiColors::uniform(black);
    colors.hint_label_background = RED;
    colors.palette_text = GREEN;
    let bar = Rect {
        x: 0.0,
        y: 0.0,
        width: 800.0,
        height: 30.0,
    };
    let drawn = |fade| {
        let shapes = hint(bar, &["help".to_owned()], fade, &colors);
        (fills(&shapes)[0].1, texts(&shapes)[0].2)
    };
    assert_eq!(drawn(0.0), (color(black), color(black)));
    assert_eq!(drawn(HINT_FLASH), (color(RED), color(RED)));
    assert_eq!(drawn(1.0), (color(black), color(GREEN)));
}
