use alacritty_terminal::vte::ansi::Rgb;
use egui::{Color32, Context, Rect, Shape, pos2, vec2};

use super::*;
use crate::renderer::chrome::tab_bar::{BarGroup, UiMetrics};
use crate::renderer::chrome::tab_icon::TabIcon;
use crate::renderer::egui_layer::fonts;
use crate::terminal::progress::{
    PROGRESS_TRACK_OPACITY, ProgressColors, ProgressState, ProgressView,
};
use crate::workspace::TabBarPosition;

const BAR: Rgb = Rgb { r: 10, g: 0, b: 0 };
const ACTIVE: Rgb = Rgb { r: 20, g: 0, b: 0 };
const ACTIVE_TEXT: Rgb = Rgb { r: 30, g: 0, b: 0 };
const INACTIVE_TEXT: Rgb = Rgb { r: 40, g: 0, b: 0 };
const ACCENT: Rgb = Rgb { r: 0, g: 0, b: 50 };
const LINE: f32 = 18.0;

fn colors() -> UiColors {
    UiColors {
        tab_bar_background: BAR,
        tab_active_background: ACTIVE,
        tab_active_text: ACTIVE_TEXT,
        tab_inactive_text: INACTIVE_TEXT,
        palette_match: ACCENT,
        ..crate::theme::palette::Palette::default().ui
    }
}

fn layout(position: TabBarPosition, titles: &[&str], scale: f32) -> TabBarLayout {
    let window = LayoutRect {
        x: 0.0,
        y: 0.0,
        width: 1000.0 * scale,
        height: 600.0 * scale,
    };
    let titles: Vec<String> = titles.iter().map(|title| (*title).to_owned()).collect();
    let metrics = UiMetrics {
        line_height: LINE * scale,
        scale,
    };
    TabBarLayout::new(window, position, &titles, 1, metrics)
}

fn bar() -> TabBarLayout {
    layout(TabBarPosition::Top, &["one", "two"], 1.0)
}

/// The shapes of `bar` drawn with the fonts of the layer.
fn draw(bar: &TabBarLayout, scale: f32) -> Vec<ClippedShape> {
    let ctx = Context::default();
    ctx.set_fonts(fonts::definitions(fonts::Faces::default()));
    let mut shapes = Vec::new();
    let output = ctx.run_ui(egui::RawInput::default(), |ui| {
        shapes = tab_bar(ui.ctx(), bar, &colors(), LINE * scale, scale);
    });
    let mut output = output;
    output.textures_delta.clear();
    shapes
}

fn rects(shapes: &[ClippedShape]) -> Vec<(Rect, Color32)> {
    shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Rect(rect) => Some((rect.rect, rect.fill)),
            _ => None,
        })
        .collect()
}

fn texts(shapes: &[ClippedShape]) -> Vec<(String, Rect, Color32)> {
    shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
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

#[test]
fn the_bar_draws_its_background_the_shown_tab_and_the_titles() {
    let bar = bar();
    let shapes = draw(&bar, 1.0);
    let rects = rects(&shapes);
    assert_eq!(rects[0], (egui_rect(bar.rect), color(BAR)));
    assert!(rects.contains(&(egui_rect(bar.tabs[1].rect), color(ACTIVE))));
    assert!(
        !rects
            .iter()
            .any(|(rect, _)| *rect == egui_rect(bar.tabs[0].rect))
    );

    let texts = texts(&shapes);
    let drawn: Vec<_> = texts
        .iter()
        .map(|(text, _, tone)| (text.as_str(), *tone))
        .collect();
    assert_eq!(
        drawn,
        [
            ("one", color(INACTIVE_TEXT)),
            (CLOSE, color(INACTIVE_TEXT)),
            ("two", color(ACTIVE_TEXT)),
            (CLOSE, color(ACTIVE_TEXT)),
        ]
    );
    assert_eq!(texts[2].1.left(), bar.tabs[1].title_x);
    assert!(egui_rect(bar.tabs[1].close).contains(texts[3].1.center()));
    assert!(shapes.iter().all(|s| s.clip_rect == egui_rect(bar.rect)));
}

#[test]
fn a_long_title_is_truncated_to_its_room() {
    let long = "a very long title ".repeat(20);
    let bar = layout(TabBarPosition::Top, &[&long, "two"], 1.0);
    let (text, rect, _) = texts(&draw(&bar, 1.0))[0].clone();
    assert!(text.ends_with('\u{2026}'), "{text}");
    assert!(rect.width() <= bar.tabs[0].title_width + 0.5);
}

#[test]
fn the_pixels_of_the_layout_are_divided_by_the_scale() {
    let bar = layout(TabBarPosition::Left, &["one", "two"], 2.0);
    let shapes = draw(&bar, 2.0);
    let halved = Rect::from_min_size(
        pos2(bar.rect.x / 2.0, bar.rect.y / 2.0),
        vec2(bar.rect.width / 2.0, bar.rect.height / 2.0),
    );
    assert_eq!(rects(&shapes)[0].0, halved);
}

#[test]
fn hovered_buttons_get_a_translucent_background() {
    let mut bar = bar();
    bar.settings_hovered = true;
    bar.new_tab_hovered = true;
    bar.new_tab_menu_hovered = true;
    bar.tabs[0].close_hovered = true;
    let rects = rects(&draw(&bar, 1.0));
    let hover = faded(INACTIVE_TEXT, BUTTON_HOVER);
    for area in [
        bar.settings,
        bar.new_tab,
        bar.new_tab_menu,
        bar.tabs[0].close,
    ] {
        assert!(rects.contains(&(egui_rect(area), hover)), "{area:?}");
    }
}

#[test]
fn the_settings_button_is_never_active_and_its_icon_stays_in_its_slot() {
    let bar = bar();
    let shapes = draw(&bar, 1.0);
    assert!(!rects(&shapes).contains(&(egui_rect(bar.settings), color(ACTIVE))));
    let circles: Vec<_> = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Circle(circle) => Some(circle),
            _ => None,
        })
        .collect();
    // The round ends of the two bars, then each knob and its hole.
    assert_eq!(circles.len(), 8);
    assert!(
        circles
            .iter()
            .all(|c| egui_rect(bar.settings).contains(c.center))
    );
}

#[test]
fn a_badge_progress_and_tmux_icon_are_drawn_on_their_tab() {
    let mut bar = bar();
    bar.set_badges(&[0, 150]);
    bar.set_tmux(&[true, false]);
    let progress = ProgressColors {
        normal: ACCENT,
        error: ACCENT,
        paused: ACCENT,
        track: INACTIVE_TEXT,
    };
    let view = ProgressView {
        state: ProgressState::Normal,
        value: 50,
        offset: 0.0,
    };
    bar.set_progress(&[Some(view), None], progress);
    let shapes = draw(&bar, 1.0);
    let rects = rects(&shapes);
    let pill = bar.tabs[1].pill.as_ref().unwrap();
    assert!(rects.contains(&(egui_rect(pill.rect), color(ACCENT))));
    assert!(texts(&shapes).iter().any(|(text, _, _)| text == "99+"));
    let line = bar.tabs[0].progress.as_ref().unwrap().rect;
    assert!(rects.contains(&(
        egui_rect(line),
        faded(INACTIVE_TEXT, PROGRESS_TRACK_OPACITY)
    )));
    let icon = egui_rect(bar.tabs[0].tmux_icon.unwrap());
    assert!(rects.iter().any(|(rect, _)| *rect == icon));
}

#[test]
fn a_dragged_tab_is_drawn_over_the_others() {
    let mut bar = bar();
    bar.dragged(0, bar.tab_width / 4.0);
    let dragged = bar.tabs.last().unwrap();
    let title = dragged.title.clone();
    let shapes = draw(&bar, 1.0);
    // Its opaque background comes after the titles of the others, its own after it.
    let background = shapes
        .iter()
        .position(|clipped| {
            matches!(&clipped.shape, Shape::Rect(rect)
                if rect.rect == egui_rect(dragged.rect))
        })
        .unwrap();
    let title_at = |name: &str| {
        shapes
            .iter()
            .position(|clipped| {
                matches!(&clipped.shape, Shape::Text(text) if text.galley.job.text == name)
            })
            .unwrap()
    };
    assert!(title_at(&bar.tabs[0].title) < background);
    assert!(background < title_at(&title));
}

#[test]
fn a_private_tab_draws_its_lock_on_the_accent() {
    let mut bar = bar();
    bar.set_private(&[true]);
    let shapes = draw(&bar, 1.0);
    let rects = rects(&shapes);
    let lock = egui_rect(bar.tabs[0].private.unwrap());
    assert!(rects.contains(&(lock, color(ACCENT))));
    // The body of the padlock, inside the badge.
    assert!(
        rects
            .iter()
            .any(|(rect, _)| *rect != lock && lock.contains_rect(*rect))
    );
}

#[test]
fn a_colored_tab_is_tinted_more_when_shown() {
    let color = Rgb { r: 0, g: 200, b: 0 };
    let mut bar = bar();
    bar.set_colors(&[Some(color), Some(color)]);
    let shapes = draw(&bar, 1.0);
    let fill = |index: usize| {
        let tab = egui_rect(bar.tabs[index].rect);
        rects(&shapes)
            .into_iter()
            .find(|(rect, _)| *rect == tab)
            .map(|(_, fill)| fill)
            .expect("tinted background")
    };
    // Tab 1 is the shown one.
    let inactive = tinted(BAR, color, INACTIVE_TEXT, INACTIVE_TINT);
    let active = tinted(ACTIVE, color, ACTIVE_TEXT, ACTIVE_TINT);
    assert_eq!(
        fill(0),
        Color32::from_rgb(inactive.r, inactive.g, inactive.b)
    );
    assert_eq!(fill(1), Color32::from_rgb(active.r, active.g, active.b));
    assert!(fill(1).g() > fill(0).g());
}

#[test]
fn the_icon_of_a_tab_is_drawn_in_its_square() {
    let mut bar = bar();
    bar.set_icons(&[Some(TabIcon::Editor), None]);
    let shapes = draw(&bar, 1.0);
    let glyph = TabIcon::Editor.glyph().to_string();
    let drawn: Vec<_> = texts(&shapes)
        .into_iter()
        .filter(|(text, _, _)| *text == glyph)
        .collect();
    assert_eq!(drawn.len(), 1);
    let square = egui_rect(bar.tabs[0].icon.unwrap().1);
    assert!(square.expand(3.0).contains(drawn[0].1.center()));
}

#[test]
fn every_tab_icon_is_a_glyph_of_the_icon_font() {
    let ctx = Context::default();
    ctx.set_fonts(fonts::definitions(fonts::Faces::default()));
    let font = egui::FontId::new(14.0, egui::FontFamily::Name(fonts::ICONS.into()));
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        for icon in TabIcon::ALL {
            let known = ui
                .ctx()
                .fonts_mut(|fonts| fonts.has_glyph(&font, icon.glyph()));
            assert!(known, "{icon:?}");
        }
    });
    output.textures_delta.clear();
}

#[test]
fn a_group_label_draws_its_name_and_count_on_its_color() {
    let red = Rgb { r: 200, g: 0, b: 0 };
    let mut bar = layout(TabBarPosition::Top, &["one", "two", "three"], 1.0);
    bar.set_groups(vec![BarGroup {
        id: uuid::Uuid::from_u128(1),
        name: "api".to_owned(),
        color: red,
        collapsed: true,
        tabs: 1..3,
        badge: 0,
        error: None,
    }]);
    let label = bar.groups[0].clone();
    let shapes = draw(&bar, 1.0);

    let texts: Vec<String> = texts(&shapes).into_iter().map(|(text, ..)| text).collect();
    assert!(texts.iter().any(|text| text == "api"), "{texts:?}");
    assert!(texts.iter().any(|text| text == "2"), "{texts:?}");
    assert!(!texts.iter().any(|text| text == "two"), "{texts:?}");
    assert!(
        rects(&shapes)
            .iter()
            .any(|&(rect, fill)| rect == egui_rect(label.line) && fill == color(red))
    );
}
