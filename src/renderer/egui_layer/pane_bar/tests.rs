use alacritty_terminal::vte::ansi::Rgb;
use egui::{Color32, Context, Rect, Shape, pos2, vec2};

use super::*;
use crate::renderer::chrome::pane_bar::height;
use crate::renderer::chrome::scene::{BAR_TEXT_CONTRAST, blend};
use crate::renderer::chrome::tab_bar::UiMetrics;
use crate::renderer::egui_layer::fonts;
use crate::terminal::PaneId;
use crate::terminal::layout::Rect as LayoutRect;
use crate::terminal::progress::{ProgressColors, ProgressState, ProgressView};
use crate::theme::contrast::readable_on;
use crate::theme::palette::Palette;

/// Terminal background of the panes.
const PANE: Rgb = Rgb { r: 0, g: 10, b: 0 };
const BAR: Rgb = Rgb { r: 10, g: 0, b: 0 };
const ACTIVE_TEXT: Rgb = Rgb { r: 30, g: 0, b: 0 };
const INACTIVE_TEXT: Rgb = Rgb { r: 40, g: 0, b: 0 };
const ACCENT: Rgb = Rgb {
    r: 200,
    g: 100,
    b: 50,
};
const WARM: Rgb = Rgb {
    r: 200,
    g: 100,
    b: 0,
};
const LINE: f32 = 18.0;

fn colors() -> UiColors {
    UiColors {
        tab_bar_background: BAR,
        tab_active_text: ACTIVE_TEXT,
        tab_inactive_text: INACTIVE_TEXT,
        palette_match: ACCENT,
        pane_broadcast: WARM,
        ..Palette::default().ui
    }
}

/// The bar of the pane `id`, in a 200 pixels wide column from `x`, at `scale`.
fn bar(id: u64, x: f32, active: bool, scale: f32) -> PaneBarLayout {
    let metrics = UiMetrics {
        line_height: LINE * scale,
        scale,
    };
    let rect = LayoutRect {
        x: x * scale,
        y: 0.0,
        width: 200.0 * scale,
        height: 100.0 * scale,
    };
    PaneBarLayout::new(
        PaneId(id),
        rect,
        format!("pane {id}"),
        active,
        height(metrics),
        metrics,
    )
    .with_background(PANE)
}

fn bars() -> [PaneBarLayout; 2] {
    [bar(1, 0.0, false, 1.0), bar(2, 201.0, true, 1.0)]
}

/// The shapes of `bars` drawn with the fonts of the layer.
fn draw(bars: &[PaneBarLayout], scale: f32) -> Vec<Shape> {
    let ctx = Context::default();
    ctx.set_fonts(fonts::definitions(fonts::Faces::default()));
    let mut shapes = Vec::new();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        shapes = pane_bars(ui.ctx(), bars, &colors(), LINE * scale, scale);
    });
    output.textures_delta.clear();
    shapes.into_iter().map(|clipped| clipped.shape).collect()
}

fn rects(shapes: &[Shape]) -> Vec<(Rect, Color32)> {
    shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Rect(rect) => Some((rect.rect, rect.fill)),
            _ => None,
        })
        .collect()
}

fn texts(shapes: &[Shape]) -> Vec<(String, Rect, Color32)> {
    shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Text(text) => Some((
                text.galley.rows.iter().map(|row| row.text()).collect(),
                text.galley.rect.translate(text.pos.to_vec2()),
                text.fallback_color,
            )),
            _ => None,
        })
        .collect()
}

fn egui_rect(rect: LayoutRect) -> Rect {
    Rect::from_min_size(pos2(rect.x, rect.y), vec2(rect.width, rect.height))
}

/// The background of a neutral pane bar.
fn neutral() -> Rgb {
    blend(PANE, ACTIVE_TEXT, 0.1)
}

#[test]
fn each_bar_has_its_background_its_title_and_its_close_button() {
    let bars = bars();
    let shapes = draw(&bars, 1.0);
    assert_eq!(
        rects(&shapes),
        [
            (egui_rect(bars[0].rect), color(neutral())),
            (egui_rect(bars[1].rect), color(neutral())),
        ]
    );
    let texts = texts(&shapes);
    let labels: Vec<&str> = texts.iter().map(|text| text.0.as_str()).collect();
    assert_eq!(labels, ["pane 1", CLOSE, "pane 2", CLOSE]);
    assert_eq!(texts[0].1.left(), bars[0].title_x);
    assert!((texts[1].1.center().x - egui_rect(bars[0].close).center().x).abs() < 1.0);
    // The title alone tells the active pane.
    assert_eq!(
        texts[2].2,
        color(readable_on(ACTIVE_TEXT, neutral(), BAR_TEXT_CONTRAST))
    );
    assert_eq!(
        texts[0].2,
        color(readable_on(INACTIVE_TEXT, neutral(), BAR_TEXT_CONTRAST))
    );
}

#[test]
fn a_bar_of_a_profile_takes_its_own_colors() {
    let mut bars = bars();
    let mut palette = Palette::blank();
    palette.ui = UiColors {
        tab_active_text: WARM,
        ..colors()
    };
    bars[1] = bars[1].clone().with_palette(
        &palette,
        ProgressColors::resolve(&palette, &Default::default()),
    );
    let fills = rects(&draw(&bars, 1.0));
    assert_eq!(fills[0].1, color(neutral()));
    assert_eq!(fills[1].1, color(blend(palette.background, WARM, 0.1)));
}

#[test]
fn a_broadcast_bar_shows_the_set_size_before_the_title() {
    let mut bars = bars();
    bars[0].broadcast = Some(2);
    bars[1].broadcast = Some(2);
    let shapes = draw(&bars, 1.0);
    assert_eq!(texts(&shapes)[0].0, "\u{bb}2 pane 1");
    assert_eq!(
        rects(&shapes)[1].1,
        color(WARM),
        "the active bar of the set"
    );
}

#[test]
fn a_long_title_is_cut_before_the_close_button() {
    let mut bars = bars();
    bars[0].title = "a very long title ".repeat(10);
    let texts = texts(&draw(&bars, 1.0));
    assert!(texts[0].1.width() <= bars[0].title_width);
    assert!(texts[0].1.right() <= bars[0].close.x);
}

#[test]
fn a_hovered_close_button_gets_a_translucent_text_background() {
    let mut bars = bars();
    let plain = rects(&draw(&bars, 1.0)).len();
    bars[1].close_hovered = true;
    let fills = rects(&draw(&bars, 1.0));
    assert_eq!(fills.len(), plain + 1);
    let text = readable_on(ACTIVE_TEXT, neutral(), BAR_TEXT_CONTRAST);
    assert_eq!(
        fills[2],
        (egui_rect(bars[1].close), faded(text, BUTTON_HOVER))
    );
}

#[test]
fn a_badge_is_an_accent_pill_with_its_count() {
    let metrics = UiMetrics {
        line_height: LINE,
        scale: 1.0,
    };
    let bars = bars().map(|bar| bar.with_badge(3, metrics));
    let shapes = draw(&bars, 1.0);
    let pill = bars[0].pill.as_ref().unwrap();
    assert!(rects(&shapes).contains(&(egui_rect(pill.rect), color(ACCENT))));
    assert_eq!(texts(&shapes).iter().filter(|t| t.0 == "3").count(), 2);
}

#[test]
fn a_progress_runs_along_the_bottom_of_its_bar() {
    let metrics = UiMetrics {
        line_height: LINE,
        scale: 1.0,
    };
    let view = ProgressView {
        state: ProgressState::Normal,
        value: 30,
        offset: 0.0,
    };
    let progress = ProgressColors {
        normal: ACCENT,
        error: WARM,
        paused: WARM,
        track: INACTIVE_TEXT,
    };
    let bars = bars().map(|bar| bar.with_progress(Some(view), progress, metrics));
    let track = bars[0].progress.unwrap().rect;
    assert_eq!(track.y + track.height, bars[0].rect.y + bars[0].rect.height);
    let fills = rects(&draw(&bars, 1.0));
    let filled = fills
        .iter()
        .find(|(rect, fill)| *fill == color(ACCENT) && rect.top() == track.y)
        .expect("the filled part");
    assert!((filled.0.width() - 0.3 * track.width).abs() < 1.0);
}

#[test]
fn a_failed_progress_is_dashed_on_its_bar() {
    let metrics = UiMetrics {
        line_height: LINE,
        scale: 1.0,
    };
    let view = ProgressView {
        state: ProgressState::Error,
        value: 100,
        offset: 0.0,
    };
    let progress = ProgressColors {
        normal: ACCENT,
        error: WARM,
        paused: WARM,
        track: INACTIVE_TEXT,
    };
    let bars = bars().map(|bar| bar.with_progress(Some(view), progress, metrics));
    let track = bars[0].progress.unwrap().rect;
    let dashes: Vec<_> = rects(&draw(&bars, 1.0))
        .into_iter()
        .filter(|(rect, fill)| {
            *fill == color(WARM) && rect.top() == track.y && rect.left() < track.x + track.width
        })
        .collect();
    assert!(dashes.len() > 1);
    assert!(dashes[0].0.right() < dashes[1].0.left());
}

#[test]
fn an_error_keeps_its_color_on_a_bar_filled_with_the_accent() {
    let progress = ProgressColors {
        normal: ACCENT,
        error: WARM,
        paused: WARM,
        track: INACTIVE_TEXT,
    };
    let colors = pane_progress_colors(progress, ACCENT, BAR);
    assert_eq!(colors.bar(ProgressState::Error), WARM);
    assert_eq!(colors.bar(ProgressState::Normal), BAR);
    assert_eq!(colors.bar(ProgressState::Indeterminate), BAR);
    assert_eq!(pane_progress_colors(progress, BAR, ACCENT), progress);
}

#[test]
fn a_scaled_window_draws_in_points() {
    let bars = [bar(1, 0.0, true, 2.0)];
    let fills = rects(&draw(&bars, 2.0));
    assert_eq!(fills[0].0.width(), 200.0);
}

#[test]
fn a_private_pane_draws_its_lock_on_the_accent() {
    let metrics = UiMetrics {
        line_height: LINE,
        scale: 1.0,
    };
    let bars = bars().map(|bar| bar.with_private(true, metrics));
    let shapes = draw(&bars, 1.0);
    let rects = rects(&shapes);
    for bar in &bars {
        let lock = bar.private.unwrap();
        let badge = Rect::from_min_size(pos2(lock.x, lock.y), vec2(lock.width, lock.height));
        assert!(rects.contains(&(badge, color(ACCENT))));
        // The body of the padlock, inside the badge.
        assert!(
            rects
                .iter()
                .any(|(rect, _)| *rect != badge && badge.contains_rect(*rect))
        );
    }
}

#[test]
fn a_private_pane_has_a_faint_padlock_in_its_middle() {
    let pane = LayoutRect {
        x: 100.0,
        y: 50.0,
        width: 400.0,
        height: 300.0,
    };
    let ctx = Context::default();
    let mut colors = colors();
    colors.tab_active_text = neutral();
    let mut marks = Vec::new();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        marks = private_marks(ui.ctx(), &[pane], &colors, 1.0);
    });
    output.textures_delta.clear();
    let bounds = marks.iter().fold(Rect::NOTHING, |all, shape| {
        all.union(shape.shape.visual_bounding_rect())
    });

    assert_eq!(marks.len(), 2, "the shackle and the body");
    assert!(egui_rect(pane).contains_rect(bounds), "{bounds:?}");
    assert!((bounds.center().x - 300.0).abs() < 1.0, "{bounds:?}");
    assert!(bounds.height() > 100.0, "large: {bounds:?}");
}

#[test]
fn a_pane_that_is_not_private_has_no_padlock() {
    let ctx = Context::default();
    let mut marks = Vec::new();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        marks = private_marks(ui.ctx(), &[], &colors(), 1.0);
    });
    output.textures_delta.clear();
    assert!(marks.is_empty());
}
