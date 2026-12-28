use crate::renderer::chrome::pane_bar;
use alacritty_terminal::vte::ansi::Rgb;

use super::*;
use crate::renderer::chrome::tab_bar::UiMetrics;
use crate::renderer::chrome::tip::CLOSE_GLYPH;
use crate::terminal::progress::{ProgressState, ProgressView};
use crate::theme::palette::Palette;
use crate::workspace::TabBarPosition;
use crate::workspace::tree::{Axis, Branch, Divider};

const BORDER: Rgb = Rgb { r: 1, g: 2, b: 3 };
const MUTED: Rgb = Rgb { r: 4, g: 5, b: 6 };
const ACCENT: Rgb = Rgb {
    r: 200,
    g: 100,
    b: 50,
};

fn colors() -> UiColors {
    UiColors {
        pane_border: BORDER,
        tab_inactive_text: MUTED,
        palette_match: ACCENT,
        ..UiColors::uniform(Rgb { r: 0, g: 0, b: 0 })
    }
}

fn area(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

/// Two panes side by side in a 201 x 100 area, split by a 1 px divider.
fn two_columns() -> Layout {
    Layout {
        panes: vec![
            (PaneId(1), area(0.0, 0.0, 100.0, 100.0)),
            (PaneId(2), area(101.0, 0.0, 100.0, 100.0)),
        ],
        dividers: vec![Divider {
            node_path: Vec::<Branch>::new(),
            axis: Axis::Horizontal,
            rect: area(100.0, 0.0, 1.0, 100.0),
        }],
        divider: 1.0,
        title_bar: None,
    }
}

/// Rectangles of the pane chrome alone.
fn pane_rects(
    layout: &Layout,
    active: Option<PaneId>,
    bars: &[PaneBarLayout],
    colors: &UiColors,
    srgb_target: bool,
) -> Vec<RectInstance> {
    let mut ui = UiLayer::default();
    panes(layout, active, bars, colors, srgb_target, &mut ui);
    ui.rects
}

/// (position, size, color) of each rect.
fn drawn(rects: &[RectInstance]) -> Vec<([f32; 2], [f32; 2], [f32; 4])> {
    rects
        .iter()
        .map(|r| (r.position, r.size, r.color))
        .collect()
}

#[test]
fn a_single_pane_without_bar_draws_nothing() {
    let layout = Layout {
        panes: vec![(PaneId(1), area(0.0, 0.0, 200.0, 100.0))],
        dividers: Vec::new(),
        divider: 1.0,
        title_bar: None,
    };
    assert!(pane_rects(&layout, Some(PaneId(1)), &[], &colors(), false).is_empty());
    assert_eq!(
        build(&layout, Some(PaneId(1)), &[], None, None, &colors(), false),
        UiLayer::default()
    );
}

#[test]
fn several_panes_draw_the_dividers_then_the_active_border() {
    let rects = pane_rects(&two_columns(), Some(PaneId(2)), &[], &colors(), false);
    let [r, g, b, _] = gpu_color(MUTED, false);
    let accent = gpu_color(ACCENT, false);
    assert_eq!(
        drawn(&rects),
        vec![
            // A single 1 px line, in the translucent inactive text color.
            ([100.0, 0.0], [1.0, 100.0], [r, g, b, DIVIDER_OPACITY]),
            // Inside the active pane, 2 px thick: top, bottom, left, right.
            ([101.0, 0.0], [100.0, 2.0], accent),
            ([101.0, 98.0], [100.0, 2.0], accent),
            ([101.0, 2.0], [2.0, 96.0], accent),
            ([199.0, 2.0], [2.0, 96.0], accent),
        ]
    );
}

#[test]
fn unknown_active_pane_draws_only_the_dividers() {
    for active in [Some(PaneId(9)), None] {
        let rects = pane_rects(&two_columns(), active, &[], &colors(), false);
        assert_eq!(rects.len(), 1);
        assert_eq!(rects[0].color[3], DIVIDER_OPACITY);
    }
}

#[test]
fn colors_follow_the_target_encoding() {
    let rects = pane_rects(&two_columns(), Some(PaneId(1)), &[], &colors(), true);
    let [r, g, b, _] = gpu_color(MUTED, true);
    assert_eq!(rects[0].color, [r, g, b, DIVIDER_OPACITY]);
    assert_eq!(rects[1].color, gpu_color(ACCENT, true));
}

const BAR: Rgb = Rgb { r: 10, g: 0, b: 0 };
/// Terminal background of the panes.
const PANE: Rgb = Rgb { r: 0, g: 10, b: 0 };

const ACTIVE_TAB: Rgb = Rgb { r: 20, g: 0, b: 0 };
const ACTIVE_TEXT: Rgb = Rgb { r: 30, g: 0, b: 0 };
const INACTIVE_TEXT: Rgb = Rgb { r: 40, g: 0, b: 0 };

fn tab_colors() -> UiColors {
    UiColors {
        tab_bar_background: BAR,
        tab_active_background: ACTIVE_TAB,
        tab_active_text: ACTIVE_TEXT,
        tab_inactive_text: INACTIVE_TEXT,
        ..colors()
    }
}

fn bar() -> TabBarLayout {
    let metrics = UiMetrics {
        line_height: 18.0,
        scale: 1.0,
    };
    let titles = ["one".to_owned(), "two".to_owned()];
    let window = Rect {
        x: 0.0,
        y: 0.0,
        width: 1000.0,
        height: 600.0,
    };
    TabBarLayout::new(window, TabBarPosition::Top, &titles, 1, metrics)
}

#[test]
fn tab_bar_draws_its_background_the_shown_tab_and_the_titles() {
    let single = Layout {
        panes: vec![(PaneId(1), area(0.0, 30.0, 1000.0, 100.0))],
        dividers: Vec::new(),
        divider: 1.0,
        title_bar: None,
    };
    let bar = bar();
    let ui = build(
        &single,
        Some(PaneId(1)),
        &[],
        Some(&bar),
        None,
        &tab_colors(),
        false,
    );
    let color = |c| gpu_color(c, false);
    assert_eq!(ui.rects[0].position, [0.0, 0.0]);
    assert_eq!(ui.rects[0].size, [1000.0, bar.rect.height]);
    assert_eq!(ui.rects[0].color, color(BAR));
    // The settings icon, inside its slot.
    let icon = ui.rects[1];
    assert!(bar.settings.contains(icon.position[0], icon.position[1]));
    assert_eq!(icon.color, color(INACTIVE_TEXT));
    // Only the shown tab (the second) gets a background.
    assert_eq!(ui.rects[2].position, [bar.tabs[1].rect.x, 0.0]);
    assert_eq!(ui.rects[2].color, color(ACTIVE_TAB));
    // Then the two strokes of the `+` button, inside it, and the two rows of the
    // chevron, inside it.
    assert_eq!(ui.rects.len(), 7);
    assert!(
        ui.rects[3..5]
            .iter()
            .all(|r| bar.new_tab.contains(r.position[0], r.position[1]))
    );
    assert!(
        ui.rects[5..]
            .iter()
            .all(|r| bar.new_tab_menu.contains(r.position[0], r.position[1]))
    );

    let titles: Vec<(&str, [f32; 4])> = ui
        .texts
        .iter()
        .map(|t| (t.text.as_str(), t.color))
        .collect();
    assert_eq!(
        titles,
        [
            ("one", color(INACTIVE_TEXT)),
            (CLOSE, color(INACTIVE_TEXT)),
            ("two", color(ACTIVE_TEXT)),
            (CLOSE, color(ACTIVE_TEXT)),
        ]
    );
    assert_eq!(ui.texts[2].x, bar.tabs[1].title_x);
    assert_eq!(ui.texts[2].max_width, bar.tabs[1].title_width);
    assert!(ui.texts.iter().all(|t| t.y == bar.tabs[0].title_y));
}

#[test]
fn a_tab_badge_is_an_accent_pill_with_its_count_after_the_title() {
    let single = Layout {
        panes: vec![(PaneId(1), area(0.0, 30.0, 1000.0, 100.0))],
        dividers: Vec::new(),
        divider: 1.0,
        title_bar: None,
    };
    let colors = UiColors {
        palette_background: LABEL,
        ..tab_colors()
    };
    let mut bar = bar();
    bar.set_badges(&[0, 150]);
    let ui = build(
        &single,
        Some(PaneId(1)),
        &[],
        Some(&bar),
        None,
        &colors,
        false,
    );
    let pill = bar.tabs[1].pill.as_ref().unwrap();
    let drawn_pill = ui
        .rects
        .iter()
        .find(|r| r.position == [pill.rect.x, pill.rect.y])
        .unwrap();
    assert_eq!(drawn_pill.color, gpu_color(ACCENT, false));
    assert_eq!(drawn_pill.radius, pill.rect.height / 2.0);
    let label = ui.texts.iter().find(|t| t.text == "99+").unwrap();
    assert_eq!(label.x, pill.label_x);
    assert_eq!(label.color, gpu_color(readable_on(LABEL, ACCENT), false));
    // The tab without unseen notifications has no pill.
    assert!(bar.tabs[0].pill.is_none());
    assert_eq!(ui.texts.len(), 5);
}

#[test]
fn tab_bar_comes_after_the_pane_rects() {
    let bar = bar();
    let ui = build(
        &two_columns(),
        Some(PaneId(1)),
        &[],
        Some(&bar),
        None,
        &tab_colors(),
        false,
    );
    let [r, g, b, _] = gpu_color(INACTIVE_TEXT, false);
    assert_eq!(ui.rects[0].color, [r, g, b, DIVIDER_OPACITY]);
    assert_eq!(ui.rects[1 + 4].color, gpu_color(BAR, false));
    assert!(ui.overlay_rects.is_empty() && ui.overlay_texts.is_empty());
}

#[test]
fn drop_highlight_is_a_translucent_accent_rect_after_the_tab_bar() {
    let bar = bar();
    let mut ui = build(
        &two_columns(),
        Some(PaneId(1)),
        &[],
        Some(&bar),
        None,
        &colors(),
        false,
    );
    let drawn_before = ui.rects.len();
    let target = area(101.0, 0.0, 50.0, 100.0);
    drop_highlight(target, &colors(), false, &mut ui);
    assert_eq!(ui.rects.len(), drawn_before + 1);
    let [r, g, b, _] = gpu_color(ACCENT, false);
    assert_eq!(
        drawn(&ui.rects[drawn_before..]),
        vec![([101.0, 0.0], [50.0, 100.0], [r, g, b, DROP_HIGHLIGHT])]
    );
    assert!(ui.overlay_rects.is_empty());
}

const LABEL: Rgb = Rgb { r: 70, g: 0, b: 0 };

#[test]
fn a_tmux_window_draws_its_dividers_but_no_active_border() {
    let layout = Layout {
        title_bar: Some(18.0),
        ..two_columns()
    };
    let colors = tab_colors();
    let bars = pane_bars_of(&layout, Some(PaneId(2)));
    let rects = pane_rects(&layout, Some(PaneId(2)), &bars, &colors, false);
    // The two neutral bars, then the divider: the title alone tells the active one.
    assert_eq!(rects.len(), 3);
    assert!(
        rects[..2]
            .iter()
            .all(|r| r.color == gpu_color(bar_fill(&colors), false))
    );
}

#[test]
fn a_tmux_tab_shows_a_split_window_before_its_title() {
    let titles = ["one".to_owned(), "two".to_owned()];
    let window = area(0.0, 0.0, 1000.0, 600.0);
    let metrics = pane_bar_metrics();
    let mut bar = TabBarLayout::new(window, TabBarPosition::Top, &titles, 0, metrics);
    let plain = bar_rects(&bar);
    bar.set_tmux(&[true, false]);
    let icon = bar.tabs[0].tmux_icon.unwrap();
    let rects: Vec<_> = bar_rects(&bar)
        .into_iter()
        .filter(|rect| !plain.contains(rect))
        .collect();
    // The frame, the border between the panes and the status line, all in the icon.
    assert_eq!(rects.len(), 4 + 2);
    for (position, size) in &rects {
        assert!(position[0] >= icon.x && position[1] >= icon.y);
        assert!(position[0] + size[0] <= icon.x + icon.width);
        assert!(position[1] + size[1] <= icon.y + icon.height);
        assert!(size.iter().all(|side| *side >= 1.0));
    }
    let (split, status) = (rects[4], rects[5]);
    assert_eq!(split.0[1] + split.1[1], status.0[1], "they touch");
    assert!(icon.x + icon.width < bar.tabs[0].title_x);
}

/// Position and size of the rectangles of a tab bar.
fn bar_rects(bar: &TabBarLayout) -> Vec<([f32; 2], [f32; 2])> {
    let mut ui = UiLayer::default();
    tabs(bar, &tab_colors(), false, &mut ui);
    ui.rects.iter().map(|r| (r.position, r.size)).collect()
}

fn pane_bar_metrics() -> UiMetrics {
    UiMetrics {
        line_height: 18.0,
        scale: 1.0,
    }
}

/// The background of a neutral pane bar.
fn bar_fill(colors: &UiColors) -> Rgb {
    blend(PANE, colors.tab_active_text, PANE_BAR_TINT)
}

fn pane_bars_of(layout: &Layout, active: Option<PaneId>) -> Vec<PaneBarLayout> {
    layout
        .panes
        .iter()
        .map(|&(id, rect)| {
            let title = format!("pane {}", id.0);
            PaneBarLayout::new(
                id,
                rect,
                title,
                Some(id) == active,
                pane_bar::height(pane_bar_metrics()),
                pane_bar_metrics(),
            )
            .with_background(PANE)
        })
        .collect()
}

#[test]
fn a_single_pane_draws_its_title_bar_but_no_border() {
    let layout = Layout {
        panes: vec![(PaneId(1), area(0.0, 0.0, 200.0, 100.0))],
        dividers: Vec::new(),
        divider: 1.0,
        title_bar: None,
    };
    let colors = tab_colors();
    let bars = pane_bars_of(&layout, Some(PaneId(1)));
    let ui = build(&layout, Some(PaneId(1)), &bars, None, None, &colors, false);
    let color = |c| gpu_color(c, false);
    assert_eq!(
        drawn(&ui.rects),
        vec![(
            [0.0, 0.0],
            [200.0, bars[0].rect.height],
            color(bar_fill(&colors))
        )]
    );
    let texts: Vec<(&str, [f32; 4], f32)> = ui
        .texts
        .iter()
        .map(|t| (t.text.as_str(), t.color, t.max_width))
        .collect();
    assert_eq!(
        texts,
        [
            (
                "pane 1",
                color(readable_on(ACTIVE_TEXT, bar_fill(&colors))),
                bars[0].title_width
            ),
            (
                CLOSE,
                color(readable_on(ACTIVE_TEXT, bar_fill(&colors))),
                bars[0].close.width
            ),
        ]
    );
    assert!(ui.texts.iter().all(|t| t.font == UiFont::Chrome));
    assert_eq!(ui.texts[0].x, bars[0].title_x);
    assert!(ui.texts.iter().all(|t| t.y == bars[0].title_y));
}

#[test]
fn pane_bars_come_before_the_dividers_and_the_active_border() {
    let layout = two_columns();
    let colors = tab_colors();
    let bars = pane_bars_of(&layout, Some(PaneId(2)));
    let rects = pane_rects(&layout, Some(PaneId(2)), &bars, &colors, false);
    let color = |c| gpu_color(c, false);
    assert_eq!(rects.len(), 2 + 1 + 4);
    assert_eq!(rects[0].position, [0.0, 0.0]);
    assert_eq!(rects[0].color, color(bar_fill(&colors)));
    assert_eq!(rects[1].position, [101.0, 0.0]);
    assert_eq!(rects[1].color, color(bar_fill(&colors)));
    let [r, g, b, _] = color(INACTIVE_TEXT);
    assert_eq!(rects[2].color, [r, g, b, DIVIDER_OPACITY]);
    assert!(rects[3..].iter().all(|r| r.color == color(ACCENT)));
}

#[test]
fn a_pane_badge_takes_the_text_color_on_a_bar_filled_with_the_accent() {
    let colors = tab_colors();
    assert_eq!(pane_badge_fill(&colors, ACCENT, LABEL), LABEL);
    assert_eq!(pane_badge_fill(&colors, BAR, LABEL), ACCENT);
}

#[test]
fn a_pane_badge_is_an_accent_pill_on_both_bars() {
    let layout = two_columns();
    let colors = UiColors {
        palette_background: LABEL,
        ..tab_colors()
    };
    let bars: Vec<PaneBarLayout> = pane_bars_of(&layout, Some(PaneId(2)))
        .into_iter()
        .map(|bar| bar.with_badge(3, pane_bar_metrics()))
        .collect();
    let ui = build(&layout, Some(PaneId(2)), &bars, None, None, &colors, false);
    let fill_of = |bar: &PaneBarLayout| {
        let pill = bar.pill.as_ref().unwrap();
        ui.rects
            .iter()
            .find(|r| r.position == [pill.rect.x, pill.rect.y] && r.radius > 0.0)
            .unwrap()
            .color
    };
    // Both bars are neutral: the accent shows on each.
    assert_eq!(fill_of(&bars[0]), gpu_color(ACCENT, false));
    assert_eq!(fill_of(&bars[1]), gpu_color(ACCENT, false));
    let labels: Vec<[f32; 4]> = ui
        .texts
        .iter()
        .filter(|t| t.text == "3")
        .map(|t| t.color)
        .collect();
    assert_eq!(
        labels,
        [
            gpu_color(readable_on(LABEL, ACCENT), false),
            gpu_color(readable_on(LABEL, ACCENT), false),
        ]
    );
}

#[test]
fn pane_bars_are_a_tint_of_the_terminal_background_and_the_title_tells_the_active_one() {
    let colors = tab_colors();
    assert_eq!(
        pane_bar_colors(&colors, PANE, true, false),
        (
            bar_fill(&colors),
            readable_on(ACTIVE_TEXT, bar_fill(&colors))
        )
    );
    assert_eq!(
        pane_bar_colors(&colors, PANE, false, false),
        (
            bar_fill(&colors),
            readable_on(INACTIVE_TEXT, bar_fill(&colors))
        )
    );
}

#[test]
fn an_inactive_pane_title_keeps_the_theme_color_unless_too_faint() {
    let dark = Rgb {
        r: 10,
        g: 10,
        b: 10,
    };
    let readable = Rgb {
        r: 160,
        g: 160,
        b: 160,
    };
    let faint = Rgb {
        r: 60,
        g: 60,
        b: 60,
    };
    let title = |text| {
        let colors = UiColors {
            tab_inactive_text: text,
            ..tab_colors()
        };
        pane_bar_colors(&colors, dark, false, false).1
    };
    assert_eq!(title(readable), readable);
    assert!(
        contrast_ratio(title(faint), blend(dark, ACTIVE_TEXT, PANE_BAR_TINT)) >= BAR_TEXT_CONTRAST
    );
}

const WARM: Rgb = Rgb {
    r: 200,
    g: 100,
    b: 0,
};

#[test]
fn a_pane_bar_of_a_profile_takes_its_own_colors() {
    let layout = two_columns();
    let colors = tab_colors();
    let mut palette = Palette::blank();
    palette.ui = UiColors {
        tab_active_text: WARM,
        ..tab_colors()
    };
    let mut bars = pane_bars_of(&layout, Some(PaneId(2)));
    bars[1] = bars[1].clone().with_palette(
        &palette,
        ProgressColors::resolve(&palette, &Default::default()),
    );

    let ui = build(&layout, Some(PaneId(2)), &bars, None, None, &colors, false);

    let color = |c| gpu_color(c, false);
    assert_eq!(ui.rects[0].color, color(bar_fill(&colors)));
    assert_eq!(
        ui.rects[1].color,
        color(blend(palette.background, WARM, PANE_BAR_TINT))
    );
    // The active border stays in the colors of the window.
    assert_eq!(ui.rects.last().unwrap().color, color(ACCENT));
}

#[test]
fn a_broadcast_pane_bar_uses_the_broadcast_color() {
    let colors = UiColors {
        palette_background: LABEL,
        pane_broadcast: WARM,
        ..tab_colors()
    };
    assert_eq!(pane_bar_colors(&colors, PANE, true, true), (WARM, LABEL));
    let (background, text) = pane_bar_colors(&colors, PANE, false, true);
    assert_eq!(background, blend(BAR, WARM, INACTIVE_BROADCAST_BAR));
    assert!(contrast_ratio(text, background) >= BAR_TEXT_CONTRAST);
    assert_ne!(background, BAR);
}

#[test]
fn readable_on_keeps_a_readable_text_and_fixes_a_dim_one() {
    let dark = Rgb {
        r: 10,
        g: 40,
        b: 45,
    };
    let good = Rgb {
        r: 240,
        g: 240,
        b: 240,
    };
    assert_eq!(readable_on(good, dark), good);
    let dim = Rgb {
        r: 90,
        g: 110,
        b: 110,
    };
    let fixed = readable_on(dim, dark);
    assert!(contrast_ratio(fixed, dark) >= BAR_TEXT_CONTRAST);
    let light = Rgb {
        r: 235,
        g: 230,
        b: 215,
    };
    let pale = Rgb {
        r: 170,
        g: 165,
        b: 150,
    };
    let fixed = readable_on(pale, light);
    assert!(contrast_ratio(fixed, light) >= BAR_TEXT_CONTRAST);
    assert!(luminance(fixed) < luminance(pale));
}

const RED: Rgb = Rgb { r: 200, g: 0, b: 0 };

fn progress_colors() -> ProgressColors {
    ProgressColors {
        normal: ACCENT,
        error: RED,
        paused: WARM,
        track: INACTIVE_TEXT,
    }
}

fn progress_view(state: ProgressState, value: u8) -> ProgressView {
    ProgressView {
        state,
        value,
        offset: 0.0,
    }
}

/// Color of the filled part of the progress bar drawn on `band`.
fn progress_fill(ui: &UiLayer, band: Rect) -> [f32; 4] {
    let pair = ui
        .rects
        .windows(2)
        .find(|pair| pair[0].position == [band.x, band.y] && pair[0].size[1] == band.height)
        .expect("a progress bar");
    pair[1].color
}

#[test]
fn a_tab_shows_its_progress_on_its_bottom_edge() {
    let mut tabs = bar();
    tabs.set_progress(
        &[Some(progress_view(ProgressState::Paused, 50)), None],
        progress_colors(),
    );
    let band = tabs.tabs[0].progress.unwrap().rect;
    let ui = build(
        &two_columns(),
        None,
        &[],
        Some(&tabs),
        None,
        &tab_colors(),
        false,
    );
    let [r, g, b, _] = gpu_color(INACTIVE_TEXT, false);
    let track = ui
        .rects
        .iter()
        .find(|rect| rect.position == [band.x, band.y])
        .expect("the track");
    assert_eq!(track.size, [band.width, band.height]);
    assert_eq!(
        track.color,
        [r, g, b, crate::terminal::progress::PROGRESS_TRACK_OPACITY]
    );
    assert_eq!(progress_fill(&ui, band), gpu_color(WARM, false));
    let bars = ui
        .rects
        .iter()
        .filter(|rect| rect.size[1] == band.height && rect.position[1] == band.y)
        .count();
    assert_eq!(bars, 2, "only the first tab has a progress bar");
}

#[test]
fn a_pane_bar_shows_its_progress_in_the_accent() {
    let layout = two_columns();
    let colors = tab_colors();
    let metrics = pane_bar_metrics();
    let bars: Vec<_> = pane_bars_of(&layout, Some(PaneId(2)))
        .into_iter()
        .map(|bar| {
            bar.with_progress(
                Some(progress_view(ProgressState::Normal, 30)),
                progress_colors(),
                metrics,
            )
        })
        .collect();
    let ui = build(&layout, Some(PaneId(2)), &bars, None, None, &colors, false);
    let inactive = bars[0].progress.unwrap().rect;
    let active = bars[1].progress.unwrap().rect;
    assert_eq!(
        inactive.y + inactive.height,
        bars[0].rect.y + bars[0].rect.height
    );
    // Both bars are neutral: the accent shows on each.
    assert_eq!(progress_fill(&ui, inactive), gpu_color(ACCENT, false));
    assert_eq!(progress_fill(&ui, active), gpu_color(ACCENT, false));
}

#[test]
fn an_error_keeps_its_color_on_a_bar_filled_with_the_accent() {
    let colors = pane_progress_colors(progress_colors(), ACCENT, LABEL);
    assert_eq!(colors.bar(ProgressState::Error), RED);
    assert_eq!(colors.bar(ProgressState::Normal), LABEL);
    assert_eq!(colors.bar(ProgressState::Indeterminate), LABEL);
    assert_eq!(
        pane_progress_colors(progress_colors(), BAR, LABEL),
        progress_colors()
    );
}

#[test]
fn a_broadcast_pane_bar_shows_the_set_size_before_the_title() {
    let layout = two_columns();
    let colors = UiColors {
        pane_broadcast: WARM,
        ..tab_colors()
    };
    let mut bars = pane_bars_of(&layout, Some(PaneId(2)));
    let plain = build(&layout, Some(PaneId(2)), &bars, None, None, &colors, false);
    assert_eq!(plain.texts[0].text, "pane 1");
    bars[0].broadcast = Some(2);
    bars[1].broadcast = Some(2);
    let ui = build(&layout, Some(PaneId(2)), &bars, None, None, &colors, false);
    assert_eq!(ui.texts[0].text, "»2 pane 1");
    assert_eq!(ui.texts[0].max_width, bars[0].title_width);
    assert_eq!(
        ui.rects[1].color,
        gpu_color(WARM, false),
        "the active bar of the set"
    );
}

#[test]
fn a_hovered_pane_close_button_gets_a_translucent_text_background() {
    let layout = two_columns();
    let colors = tab_colors();
    let mut bars = pane_bars_of(&layout, Some(PaneId(2)));
    let plain = pane_rects(&layout, Some(PaneId(2)), &bars, &colors, false);
    bars[1].close_hovered = true;
    let rects = pane_rects(&layout, Some(PaneId(2)), &bars, &colors, false);
    assert_eq!(rects.len(), plain.len() + 1);
    // Right after the background of the hovered bar, in its text color.
    let [r, g, b, _] = gpu_color(readable_on(ACTIVE_TEXT, bar_fill(&colors)), false);
    assert_eq!(
        drawn(&rects[2..3]),
        vec![(
            [bars[1].close.x, bars[1].close.y],
            [bars[1].close.width, bars[1].close.height],
            [r, g, b, BUTTON_HOVER]
        )]
    );
    assert_eq!(rects[3..], plain[2..]);
}

#[test]
fn a_hovered_tab_close_button_gets_a_translucent_text_background() {
    let single = Layout {
        panes: vec![(PaneId(1), area(0.0, 30.0, 1000.0, 100.0))],
        dividers: Vec::new(),
        divider: 1.0,
        title_bar: None,
    };
    let mut bar = bar();
    bar.tabs[0].close_hovered = true;
    let ui = build(&single, None, &[], Some(&bar), None, &tab_colors(), false);
    // Bar background, settings icon, hover of the first tab's button (the first tab
    // is not shown: inactive text color), shown tab background, then the `+` strokes.
    let [r, g, b, _] = gpu_color(INACTIVE_TEXT, false);
    let close = bar.tabs[0].close;
    assert_eq!(ui.rects.len(), 8);
    assert_eq!(
        drawn(&ui.rects[2..3]),
        vec![(
            [close.x, close.y],
            [close.width, close.height],
            [r, g, b, BUTTON_HOVER]
        )]
    );
}

#[test]
fn a_hovered_new_tab_button_gets_a_translucent_text_background() {
    let single = Layout {
        panes: vec![(PaneId(1), area(0.0, 30.0, 1000.0, 100.0))],
        dividers: Vec::new(),
        divider: 1.0,
        title_bar: None,
    };
    let mut bar = bar();
    bar.new_tab_hovered = true;
    let ui = build(&single, None, &[], Some(&bar), None, &tab_colors(), false);
    // Bar background, settings icon, shown tab background, hover of the `+` button,
    // its strokes.
    let [r, g, b, _] = gpu_color(INACTIVE_TEXT, false);
    let plus = bar.new_tab;
    assert_eq!(ui.rects.len(), 8);
    assert_eq!(
        drawn(&ui.rects[3..4]),
        vec![(
            [plus.x, plus.y],
            [plus.width, plus.height],
            [r, g, b, BUTTON_HOVER]
        )]
    );
}

#[test]
fn the_shown_settings_tab_gets_the_shown_tab_background() {
    let mut bar = bar();
    bar.set_settings_active(true);
    let ui = build(
        &Layout::default(),
        None,
        &[],
        Some(&bar),
        None,
        &tab_colors(),
        false,
    );
    let color = |c| gpu_color(c, false);
    let slot = bar.settings;
    assert_eq!(
        drawn(&ui.rects[1..2]),
        vec![(
            [slot.x, slot.y],
            [slot.width, slot.height],
            color(ACTIVE_TAB)
        )]
    );
    // The icon in the shown tab's text color, centered in the slot; no tab
    // background after it.
    let icon = ui.rects[2];
    assert_eq!(
        (icon.shape, icon.color),
        (
            RectInstance::new([0.0; 2], [0.0; 2], [0.0; 4])
                .sliders()
                .shape,
            color(ACTIVE_TEXT)
        )
    );
    let side = (slot.width.min(slot.height) * ICON_SIZE).round();
    assert_eq!(icon.size, [side, side]);
    assert!((icon.position[0] + side / 2.0 - (slot.x + slot.width / 2.0)).abs() <= 0.5);
    assert_eq!(ui.rects.len(), 7);
}

#[test]
fn a_hovered_settings_tab_gets_a_translucent_text_background() {
    let mut bar = bar();
    bar.settings_hovered = true;
    let ui = build(
        &Layout::default(),
        None,
        &[],
        Some(&bar),
        None,
        &tab_colors(),
        false,
    );
    let [r, g, b, _] = gpu_color(INACTIVE_TEXT, false);
    let slot = bar.settings;
    assert_eq!(
        drawn(&ui.rects[1..2]),
        vec![(
            [slot.x, slot.y],
            [slot.width, slot.height],
            [r, g, b, BUTTON_HOVER]
        )]
    );
}

const DIALOG_BACKGROUND: Rgb = Rgb { r: 50, g: 0, b: 0 };
const DIALOG_TEXT: Rgb = Rgb { r: 60, g: 0, b: 0 };

#[test]
fn art_is_drawn_in_the_overlay_with_the_mono_font() {
    use crate::easter_eggs::art::GRAPHENE_ART;
    let colors = UiColors {
        palette_background: DIALOG_BACKGROUND,
        palette_text: DIALOG_TEXT,
        ..tab_colors()
    };
    let metrics = UiMetrics {
        line_height: 18.0,
        scale: 1.0,
    };
    let art = ArtLayout::new(area(0.0, 0.0, 1000.0, 600.0), metrics, |t| {
        t.chars().count() as f32 * 8.0
    });
    let ui = build(
        &two_columns(),
        Some(PaneId(1)),
        &[],
        None,
        Some(Overlay::Art(&art)),
        &colors,
        false,
    );
    let background = gpu_color(DIALOG_BACKGROUND, false);
    assert_eq!(
        drawn(&ui.overlay_rects[..1]),
        vec![(
            [art.rect.x, art.rect.y],
            [art.rect.width, art.rect.height],
            background
        )]
    );
    let texts: Vec<&str> = ui.overlay_texts.iter().map(|t| t.text.as_str()).collect();
    assert_eq!(texts, GRAPHENE_ART);
    assert!(ui.overlay_texts.iter().all(|t| t.font == UiFont::Mono
        && t.color == gpu_color(DIALOG_TEXT, false)
        && t.x == art.text_x));
}

#[test]
fn dialog_is_drawn_in_the_overlay() {
    use crate::i18n::Lang;
    use crate::renderer::chrome::dialog::{ConfirmClose, Target};
    let colors = UiColors {
        palette_background: DIALOG_BACKGROUND,
        palette_text: DIALOG_TEXT,
        ..tab_colors()
    };
    let confirm = ConfirmClose {
        target: Target::Window,
        programs: vec!["vim".to_owned()],
        background: false,
        dont_ask: false,
    };
    let metrics = UiMetrics {
        line_height: 18.0,
        scale: 1.0,
    };
    let dialog = DialogLayout::new(
        &confirm,
        Lang::EnUs,
        area(0.0, 0.0, 1000.0, 600.0),
        metrics,
        |t| t.chars().count() as f32 * 8.0,
    );
    let bar = bar();
    let ui = build(
        &two_columns(),
        Some(PaneId(1)),
        &[],
        Some(&bar),
        Some(Overlay::Dialog(&dialog)),
        &colors,
        false,
    );
    let color = |c| gpu_color(c, false);
    // The interface is unchanged: the dialog only adds to the overlay.
    let without = build(
        &two_columns(),
        Some(PaneId(1)),
        &[],
        Some(&bar),
        None,
        &colors,
        false,
    );
    assert_eq!((&ui.rects, &ui.texts), (&without.rects, &without.texts));
    // Box, its 4 border sides, then the two buttons.
    assert_eq!(ui.overlay_rects.len(), 7);
    assert_eq!(ui.overlay_rects[0].position, [dialog.rect.x, dialog.rect.y]);
    assert_eq!(ui.overlay_rects[0].color, color(DIALOG_BACKGROUND));
    assert!(
        ui.overlay_rects[1..5]
            .iter()
            .all(|r| r.color == color(BORDER))
    );
    assert_eq!(ui.overlay_rects[5].color, color(BAR));
    assert_eq!(ui.overlay_rects[6].color, color(ACCENT));
    let texts: Vec<(&str, [f32; 4])> = ui
        .overlay_texts
        .iter()
        .map(|t| (t.text.as_str(), t.color))
        .collect();
    assert_eq!(
        texts,
        [
            ("Close the window?", color(DIALOG_TEXT)),
            ("vim is still running", color(DIALOG_TEXT)),
            ("Cancel", color(DIALOG_TEXT)),
            ("Close", color(DIALOG_BACKGROUND)),
        ]
    );
}

#[test]
fn the_ssh_dialog_dims_its_explanation_and_highlights_the_default() {
    use crate::i18n::Lang;
    use crate::renderer::chrome::dialog::SshModeRequest;
    let colors = UiColors {
        palette_background: DIALOG_BACKGROUND,
        palette_text: DIALOG_TEXT,
        ..tab_colors()
    };
    let request = SshModeRequest {
        pane: PaneId(1),
        id: 1,
        host: "deploy@prod".to_owned(),
        from: None,
    };
    let metrics = UiMetrics {
        line_height: 18.0,
        scale: 1.0,
    };
    let dialog = DialogLayout::ssh(
        &request,
        Lang::EnUs,
        area(0.0, 0.0, 1400.0, 600.0),
        metrics,
        |t| t.chars().count() as f32 * 8.0,
    );
    let ui = build(
        &two_columns(),
        Some(PaneId(1)),
        &[],
        None,
        Some(Overlay::Dialog(&dialog)),
        &colors,
        false,
    );
    let color = |c| gpu_color(c, false);
    // Box and border, then the three buttons, the last one the default.
    assert_eq!(ui.overlay_rects.len(), 5 + 3);
    assert_eq!(ui.overlay_rects[5].color, color(BAR));
    assert_eq!(ui.overlay_rects[7].color, color(ACCENT));
    assert_eq!(ui.overlay_texts[0].color, color(DIALOG_TEXT));
    assert_eq!(ui.overlay_texts[1].color, color(colors.tab_inactive_text));
    assert_eq!(ui.overlay_texts.len(), 5);
}

#[test]
fn the_paste_dialog_draws_its_preview_in_a_frame() {
    use crate::i18n::Lang;
    use crate::renderer::UiFont;
    use crate::renderer::chrome::dialog::GuardRequest;
    let colors = UiColors {
        palette_background: DIALOG_BACKGROUND,
        palette_text: DIALOG_TEXT,
        ..tab_colors()
    };
    let metrics = UiMetrics {
        line_height: 18.0,
        scale: 1.0,
    };
    let request = GuardRequest::paste("ls\n".repeat(10), vec![PaneId(1)]);
    let dialog = DialogLayout::guard(
        &request,
        Lang::EnUs,
        area(0.0, 0.0, 1000.0, 600.0),
        metrics,
        metrics,
        |_, t| t.chars().count() as f32 * 8.0,
    );
    let ui = build(
        &two_columns(),
        Some(PaneId(1)),
        &[],
        None,
        Some(Overlay::Dialog(&dialog)),
        &colors,
        false,
    );
    let color = |c| gpu_color(c, false);
    let preview = dialog.preview.as_ref().expect("a preview");
    // Box and border, the preview and its border, the square's sides, then the buttons.
    assert_eq!(ui.overlay_rects.len(), 5 + 5 + 4 + 2);
    assert_eq!(
        ui.overlay_rects[5].position,
        [preview.rect.x, preview.rect.y]
    );
    assert_eq!(ui.overlay_rects[5].color, color(BAR));
    // "Cancel" has the focus.
    assert_eq!(ui.overlay_rects[14].color, color(ACCENT));
    let lines: Vec<_> = ui
        .overlay_texts
        .iter()
        .filter(|t| t.font == UiFont::Mono)
        .collect();
    assert_eq!(lines.len(), 8);
    assert!(
        lines
            .iter()
            .all(|t| t.text == "ls" && t.x == preview.text_x)
    );
    let notice = ui
        .overlay_texts
        .iter()
        .find(|t| t.text == "+ 2 lines")
        .expect("a notice");
    assert_eq!(notice.color, color(colors.tab_inactive_text));
}

#[test]
fn the_ssh_dialog_draws_the_origin_between_the_title_and_the_explanation() {
    use crate::i18n::Lang;
    use crate::renderer::chrome::dialog::SshModeRequest;
    let colors = UiColors {
        palette_background: DIALOG_BACKGROUND,
        palette_text: DIALOG_TEXT,
        ..tab_colors()
    };
    let request = SshModeRequest {
        pane: PaneId(1),
        id: 1,
        host: "deploy@db".to_owned(),
        from: Some("deploy@prod".into()),
    };
    let metrics = UiMetrics {
        line_height: 18.0,
        scale: 1.0,
    };
    let dialog = DialogLayout::ssh(
        &request,
        Lang::EnUs,
        area(0.0, 0.0, 1400.0, 600.0),
        metrics,
        |t| t.chars().count() as f32 * 8.0,
    );
    let ui = build(
        &two_columns(),
        Some(PaneId(1)),
        &[],
        None,
        Some(Overlay::Dialog(&dialog)),
        &colors,
        false,
    );
    let origin = &ui.overlay_texts[1];
    assert_eq!(origin.text, "Requested from deploy@prod");
    // Not dimmed like the explanation below it.
    assert_eq!(origin.color, gpu_color(DIALOG_TEXT, false));
    assert!(ui.overlay_texts[0].y < origin.y && origin.y < ui.overlay_texts[2].y);
    assert_eq!(ui.overlay_texts.len(), 6);
}

#[test]
fn the_keep_dialog_draws_its_box_to_check_then_three_buttons() {
    use crate::i18n::Lang;
    use crate::renderer::chrome::dialog::{ConfirmClose, Target};
    let colors = UiColors {
        palette_background: DIALOG_BACKGROUND,
        palette_text: DIALOG_TEXT,
        ..tab_colors()
    };
    let metrics = UiMetrics {
        line_height: 18.0,
        scale: 1.0,
    };
    let draw = |dont_ask: bool| {
        let confirm = ConfirmClose {
            target: Target::Window,
            programs: vec!["vim".to_owned()],
            background: true,
            dont_ask,
        };
        let dialog = DialogLayout::new(
            &confirm,
            Lang::EnUs,
            area(0.0, 0.0, 1000.0, 600.0),
            metrics,
            |t| t.chars().count() as f32 * 8.0,
        );
        let ui = build(
            &two_columns(),
            Some(PaneId(1)),
            &[],
            None,
            Some(Overlay::Dialog(&dialog)),
            &colors,
            false,
        );
        (dialog, ui)
    };
    let color = |c| gpu_color(c, false);
    let (dialog, ui) = draw(false);
    let check = dialog.check.as_ref().expect("the box is offered");
    // Box and border, the square's 4 sides, then the three buttons.
    assert_eq!(ui.overlay_rects.len(), 5 + 4 + 3);
    assert!(
        ui.overlay_rects[5..9]
            .iter()
            .all(|r| r.color == color(BORDER))
    );
    assert_eq!(
        ui.overlay_rects[5].position,
        [check.square.x, check.square.y]
    );
    assert_eq!(ui.overlay_rects[11].color, color(ACCENT));
    let texts: Vec<&str> = ui.overlay_texts.iter().map(|t| t.text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "Close the window?",
            "vim is still running",
            "Don't ask again",
            "Cancel",
            "Stop all",
            "Keep in background",
        ]
    );
    // The label sits on the square's line, right of it.
    let label = &ui.overlay_texts[2];
    assert_eq!(label.y, check.square.y);
    assert!(label.x > check.square.x + check.square.width);

    // Checked: the square is filled in the accent color, inside its border.
    let (dialog, ui) = draw(true);
    let check = dialog.check.as_ref().unwrap();
    assert_eq!(ui.overlay_rects.len(), 5 + 4 + 1 + 3);
    let fill = &ui.overlay_rects[9];
    assert_eq!(fill.color, color(ACCENT));
    assert!(fill.position[0] > check.square.x && fill.position[1] > check.square.y);
}

#[test]
fn rename_box_is_drawn_in_the_overlay() {
    use crate::i18n::Lang;
    use crate::renderer::chrome::name_box::{NameBox, NameBoxLayout};
    const SELECTION: Rgb = Rgb { r: 70, g: 0, b: 0 };
    let colors = UiColors {
        palette_background: DIALOG_BACKGROUND,
        palette_text: DIALOG_TEXT,
        palette_selection_background: SELECTION,
        ..tab_colors()
    };
    let metrics = UiMetrics {
        line_height: 18.0,
        scale: 1.0,
    };
    let draw = |rename: &NameBox| {
        let layout = NameBoxLayout::new(
            rename,
            Lang::EnUs,
            area(0.0, 0.0, 1000.0, 600.0),
            metrics,
            |t| t.chars().count() as f32 * 8.0,
        );
        build(
            &two_columns(),
            Some(PaneId(1)),
            &[],
            None,
            Some(Overlay::Name(&layout)),
            &colors,
            false,
        )
    };
    let color = |c| gpu_color(c, false);
    let mut rename = NameBox::new(PaneId(1), "~/dev");
    let ui = draw(&rename);
    // Box, its 4 border sides, the field, the selection and the text cursor.
    assert_eq!(ui.overlay_rects.len(), 8);
    assert_eq!(ui.overlay_rects[0].color, color(DIALOG_BACKGROUND));
    assert_eq!(ui.overlay_rects[5].color, color(BAR));
    assert_eq!(ui.overlay_rects[6].color, color(SELECTION));
    assert_eq!(ui.overlay_rects[7].color, color(DIALOG_TEXT));
    let texts: Vec<&str> = ui.overlay_texts.iter().map(|t| t.text.as_str()).collect();
    assert_eq!(texts, ["Rename the tab", "~/dev"]);
    assert!(ui.overlay_texts.iter().all(|t| t.font == UiFont::Palette));
    // Once edited, the selection is gone.
    rename.key(
        &winit::keyboard::Key::Character("x".into()),
        Some("x"),
        winit::keyboard::ModifiersState::empty(),
    );
    assert_eq!(draw(&rename).overlay_rects.len(), 7);
}

#[test]
#[expect(clippy::too_many_lines, reason = "one scenario with its assertions")]
fn snippet_popup_is_drawn_in_the_overlay() {
    use crate::renderer::chrome::snippet_popup::{LineHeights, PopupText, SnippetPopupLayout};
    use crate::snippets::fill::SnippetFill;
    use crate::snippets::{Origin, Param, Snippet};
    const SELECTION: Rgb = Rgb { r: 70, g: 0, b: 0 };
    const TERMINAL_BACKGROUND: Rgb = Rgb { r: 1, g: 2, b: 3 };
    const TERMINAL_TEXT: Rgb = Rgb { r: 4, g: 5, b: 6 };
    const TERMINAL_SELECTION: Rgb = Rgb { r: 7, g: 8, b: 9 };
    const TERMINAL_SELECTED_TEXT: Rgb = Rgb {
        r: 10,
        g: 11,
        b: 12,
    };
    const MATCH: Rgb = Rgb {
        r: 90,
        g: 91,
        b: 92,
    };
    let colors = UiColors {
        palette_background: DIALOG_BACKGROUND,
        palette_text: DIALOG_TEXT,
        palette_selection_background: SELECTION,
        palette_match: MATCH,
        ..tab_colors()
    };
    let terminal = PopupColors {
        background: TERMINAL_BACKGROUND,
        text: TERMINAL_TEXT,
        selection: TERMINAL_SELECTION,
        selected_text: TERMINAL_SELECTED_TEXT,
    };
    let metrics = UiMetrics {
        line_height: 18.0,
        scale: 1.0,
    };
    let snippet = Snippet {
        name: "Checkout".into(),
        command: "git checkout {{branch}} {{remote}}".into(),
        description: "Switch".into(),
        tags: Vec::new(),
        author: None,
        url: None,
        mail: None,
        updated: None,
        params: vec![Param {
            name: "branch".into(),
            default: "main".into(),
            description: "Where to".into(),
        }],
        origin: Origin::Global,
    };
    let mut fill = SnippetFill::new(&snippet);
    let draw = |fill: &SnippetFill| {
        let layout = SnippetPopupLayout::new(
            fill,
            PopupText {
                composition: None,
                keys: "Enter: insert",
            },
            area(0.0, 0.0, 1000.0, 600.0),
            metrics,
            LineHeights {
                mono: 16.0,
                hint: 14.0,
            },
            |_, t| t.chars().count() as f32 * 8.0,
        );
        let ui = build(
            &two_columns(),
            Some(PaneId(1)),
            &[],
            None,
            Some(Overlay::SnippetPopup(&layout, terminal)),
            &colors,
            false,
        );
        (layout, ui)
    };
    let (layout, ui) = draw(&fill);
    let color = |c| gpu_color(c, false);
    // Box and its 4 border sides, the command and its 4 sides, a tag per value (2)
    // with the frame of the active one (4), the selection, the text cursor.
    assert_eq!(ui.overlay_rects.len(), 18);
    assert_eq!(ui.overlay_rects[0].color, color(DIALOG_BACKGROUND));
    assert_eq!(ui.overlay_rects[5].color, color(TERMINAL_BACKGROUND));
    // The tags are one color, the active value framed in the accent.
    assert_eq!(ui.overlay_rects[10].color, color(SELECTION));
    assert_eq!(ui.overlay_rects[11].color, color(MATCH));
    assert_eq!(ui.overlay_rects[15].color, color(SELECTION));
    assert_eq!(ui.overlay_rects[16].color, color(TERMINAL_SELECTION));
    assert_eq!(ui.overlay_rects[17].color, color(TERMINAL_TEXT));
    let texts: Vec<&str> = ui.overlay_texts.iter().map(|t| t.text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "Checkout",
            "Switch",
            "git checkout ",
            "main",
            " ",
            "{{remote}}",
            "branch",
            "1/2",
            "Where to",
            "Enter: insert"
        ]
    );
    // The command is in the fixed-width font and in the terminal colors, the values
    // in the accent, the rest of the popup in the interface font.
    let by_text = |text: &str| ui.overlay_texts.iter().find(|t| t.text == text).unwrap();
    assert_eq!(by_text("git checkout ").color, color(TERMINAL_TEXT));
    assert_eq!(by_text("git checkout ").font, UiFont::Mono);
    assert_eq!(by_text("main").color, color(TERMINAL_SELECTED_TEXT));
    assert_eq!(by_text("{{remote}}").color, color(INACTIVE_TEXT));
    assert_eq!(by_text("branch").color, color(MATCH));
    assert_eq!(by_text("Checkout").font, UiFont::Palette);
    // Every text starts inside the box.
    let inside = |x: f32, y: f32| layout.rect.contains(x, y);
    assert!(ui.overlay_texts.iter().all(|t| inside(t.x, t.y)));

    // Once the selection is dropped the value is in the accent, and nothing is
    // highlighted any more.
    fill.key(
        &winit::keyboard::Key::Named(winit::keyboard::NamedKey::ArrowRight),
        None,
        winit::keyboard::ModifiersState::empty(),
        crate::input::platform::Platform::Linux,
    );
    let (_, ui) = draw(&fill);
    assert_eq!(ui.overlay_rects.len(), 17);
    let main = ui.overlay_texts.iter().find(|t| t.text == "main").unwrap();
    assert_eq!(main.color, color(MATCH));
}

#[test]
#[expect(clippy::too_many_lines, reason = "one scenario with its assertions")]
fn palette_is_drawn_in_the_overlay() {
    use crate::i18n::Lang;
    use crate::input::Action;
    use crate::renderer::chrome::command_palette::{Command, CommandPalette, Entry, PaletteLayout};
    use winit::keyboard::Key;
    const SELECTED_ROW: Rgb = Rgb { r: 50, g: 0, b: 0 };
    let colors = UiColors {
        palette_background: DIALOG_BACKGROUND,
        palette_text: DIALOG_TEXT,
        palette_selection_background: SELECTED_ROW,
        ..tab_colors()
    };
    let entry = |label: &str, action, shortcut: Option<&str>| Entry {
        command: Command::Action(action),
        label: UiText::user(label),
        shortcut: shortcut.map(str::to_owned),
        keywords: String::new(),
        description: None,
        topic: None,
    };
    let mut palette = CommandPalette::new(
        Lang::EnUs,
        vec![
            Entry {
                description: Some(UiText::user("Splits the pane in two")),
                ..entry("Split right", Action::SplitRight, Some("Ctrl+Shift+E"))
            },
            Entry {
                description: Some(UiText::user("Not selected: not shown")),
                ..entry("Split down", Action::SplitDown, None)
            },
        ],
        Vec::new(),
    );
    palette.key(
        &Key::Character("s".into()),
        Some("s"),
        winit::keyboard::ModifiersState::empty(),
    );
    let metrics = UiMetrics {
        line_height: 18.0,
        scale: 1.0,
    };
    let layout = PaletteLayout::new(
        &palette,
        None,
        Lang::EnUs,
        area(0.0, 0.0, 1000.0, 600.0),
        metrics,
        16.0,
        |_, t| t.chars().count() as f32 * 8.0,
    );
    let ui = build(
        &two_columns(),
        Some(PaneId(1)),
        &[],
        None,
        Some(Overlay::Palette(&layout)),
        &colors,
        false,
    );
    let color = |c| gpu_color(c, false);
    // Box, its 4 border sides, the search field, the text cursor, the selected row
    // and its accent bar, then the line above the foot, the key cap and its 4 sides.
    assert_eq!(ui.overlay_rects.len(), 15);
    assert_eq!(ui.overlay_rects[0].color, color(DIALOG_BACKGROUND));
    assert_eq!(ui.overlay_rects[5].color, color(BAR));
    assert_eq!(ui.overlay_rects[6].color, color(DIALOG_TEXT));
    assert_eq!(ui.overlay_rects[7].color, color(SELECTED_ROW));
    assert_ne!(
        ui.overlay_rects[7].color,
        color(ACTIVE_TAB),
        "the selection does not reuse the active tab color"
    );
    assert_eq!(
        ui.overlay_rects[7].position,
        [layout.rows[0].rect.x, layout.rows[0].rect.y]
    );
    let marker = layout.marker.expect("marker");
    assert_eq!(ui.overlay_rects[8].color, color(ACCENT));
    assert_eq!(
        ui.overlay_rects[8].position,
        [layout.rows[0].rect.x, layout.rows[0].rect.y]
    );
    assert_eq!(ui.overlay_rects[8].size, [marker.width, marker.height]);
    let footer = &layout.footer;
    assert_eq!(
        ui.overlay_rects[9].position,
        [footer.separator.x, footer.separator.y]
    );
    assert_eq!(ui.overlay_rects[9].color, color(BORDER));
    assert_eq!(ui.overlay_rects[10].position, [footer.key.x, footer.key.y]);
    assert_eq!(ui.overlay_rects[10].color, color(BAR));
    assert!(
        ui.overlay_rects[11..]
            .iter()
            .all(|r| r.color == color(BORDER))
    );
    let texts: Vec<(&str, [f32; 4])> = ui
        .overlay_texts
        .iter()
        .map(|t| (t.text.as_str(), t.color))
        .collect();
    assert_eq!(
        texts,
        [
            ("s", color(DIALOG_TEXT)),
            ("S", color(ACCENT)),
            ("plit right", color(DIALOG_TEXT)),
            ("Ctrl+Shift+E", color(INACTIVE_TEXT)),
            ("Splits the pane in two", color(INACTIVE_TEXT)),
            ("S", color(ACCENT)),
            ("plit down", color(DIALOG_TEXT)),
            ("F1", color(DIALOG_TEXT)),
            ("Help", color(INACTIVE_TEXT)),
        ]
    );
    let fonts: Vec<UiFont> = ui.overlay_texts.iter().map(|t| t.font).collect();
    assert_eq!(fonts[4], UiFont::Chrome, "the description is smaller");
    assert_eq!(fonts[7..], [UiFont::Chrome, UiFont::Chrome]);
    assert!(fonts[..4].iter().all(|font| *font == UiFont::Palette));
}

#[test]
fn empty_palette_query_shows_its_hint_dimmed() {
    use crate::i18n::Lang;
    use crate::renderer::chrome::command_palette::{CommandPalette, PaletteLayout};
    let palette = CommandPalette::new(Lang::EnUs, Vec::new(), Vec::new());
    let layout = PaletteLayout::new(
        &palette,
        None,
        Lang::EnUs,
        area(0.0, 0.0, 1000.0, 600.0),
        UiMetrics {
            line_height: 18.0,
            scale: 1.0,
        },
        16.0,
        |_, t| t.chars().count() as f32 * 8.0,
    );
    let ui = build(
        &two_columns(),
        Some(PaneId(1)),
        &[],
        None,
        Some(Overlay::Palette(&layout)),
        &tab_colors(),
        false,
    );
    // The hint, then the key of the foot and what it does.
    assert_eq!(ui.overlay_texts.len(), 3);
    assert_eq!(ui.overlay_texts[0].text, "Type a command, a tab or a pane");
    assert_eq!(ui.overlay_texts[0].color, gpu_color(INACTIVE_TEXT, false));
    assert_eq!(ui.overlay_texts[1].text, "F1");
    assert_eq!(ui.overlay_texts[2].text, "Help");
    // No row, so no selected row: box, border, field and cursor, then the line
    // above the foot, the key cap and its border.
    assert_eq!(ui.overlay_rects.len(), 13);
}

#[test]
fn palette_composition_is_underlined_after_the_query() {
    use crate::i18n::Lang;
    use crate::renderer::chrome::command_palette::{CommandPalette, PaletteLayout};
    let mut palette = CommandPalette::new(Lang::EnUs, Vec::new(), Vec::new());
    palette.insert("ab");
    let layout = PaletteLayout::new(
        &palette,
        Some("にほ"),
        Lang::EnUs,
        area(0.0, 0.0, 1000.0, 600.0),
        UiMetrics {
            line_height: 18.0,
            scale: 1.0,
        },
        16.0,
        |_, t| t.chars().count() as f32 * 8.0,
    );
    let ui = build(
        &two_columns(),
        Some(PaneId(1)),
        &[],
        None,
        Some(Overlay::Palette(&layout)),
        &tab_colors(),
        false,
    );
    // Box, border, field, cursor, the line under the composition, then the foot.
    assert_eq!(ui.overlay_rects.len(), 14);
    let line = layout.composition.expect("composition line");
    let drawn = &ui.overlay_rects[7];
    assert_eq!(drawn.position, [line.x, line.y]);
    assert_eq!(drawn.size, [16.0, 1.0]);
    assert_eq!(
        drawn.color, ui.overlay_rects[6].color,
        "in the text cursor color"
    );
    assert_eq!(line.x, layout.text_x + 16.0, "after the query");
    assert_eq!(
        line.y + line.height,
        layout.input_text_y + 18.0,
        "at the text bottom"
    );
    assert_eq!(ui.overlay_texts[0].text, "abにほ");
    assert_ne!(ui.overlay_texts[0].color, gpu_color(INACTIVE_TEXT, false));
}

#[test]
fn context_menu_uses_chrome_colors_and_palette_font() {
    use crate::input::Action;
    use crate::renderer::chrome::context_menu::{
        Command, ContextMenu, Item, MenuHit, MenuLayout, MenuLevel,
    };
    const HOVER_SELECTION: Rgb = Rgb {
        r: 150,
        g: 100,
        b: 50,
    };
    let colors = UiColors {
        palette_background: DIALOG_BACKGROUND,
        palette_selection_background: HOVER_SELECTION,
        palette_text: DIALOG_TEXT,
        tab_active_background: ACTIVE_TAB,
        tab_inactive_text: INACTIVE_TEXT,
        ..colors()
    };
    let mut menu = ContextMenu::new(
        (20.0, 20.0),
        vec![Item::Entry {
            label: UiText::user("Copy"),
            shortcut: Some("Ctrl+C".into()),
            accelerator: None,
            enabled: true,
            command: Command::Action(Action::Copy),
        }],
    );
    let metrics = UiMetrics {
        line_height: 18.0,
        scale: 1.0,
    };
    let layout = MenuLayout::new(&menu, area(0.0, 0.0, 300.0, 200.0), metrics, |text| {
        text.chars().count() as f32 * 8.0
    });
    menu.hover(MenuHit::Entry {
        level: MenuLevel(0),
        index: layout.rows[0].index,
    });
    let layout = MenuLayout::new(&menu, area(0.0, 0.0, 300.0, 200.0), metrics, |text| {
        text.chars().count() as f32 * 8.0
    });
    let ui = build(
        &two_columns(),
        Some(PaneId(1)),
        &[],
        None,
        Some(Overlay::Menu(&layout)),
        &colors,
        false,
    );
    let color = |c| gpu_color(c, false);
    assert_eq!(ui.overlay_rects[0].color, color(DIALOG_BACKGROUND));
    assert_eq!(ui.overlay_rects[1].color, color(BORDER));
    assert_eq!(
        ui.overlay_rects[5].color,
        color(Rgb {
            r: 95,
            g: 45,
            b: 23,
        })
    );
    let texts: Vec<_> = ui
        .overlay_texts
        .iter()
        .map(|text| (text.text.as_str(), text.color, text.font))
        .collect();
    assert_eq!(
        texts,
        [
            ("Copy", color(DIALOG_TEXT), UiFont::Palette),
            ("Ctrl+C", color(INACTIVE_TEXT), UiFont::Palette)
        ]
    );
}

#[test]
fn tooltip_is_drawn_last_in_the_overlay() {
    let colors = UiColors {
        palette_background: DIALOG_BACKGROUND,
        palette_text: DIALOG_TEXT,
        ..colors()
    };
    let metrics = UiMetrics {
        line_height: 18.0,
        scale: 1.0,
    };
    let layout = TooltipLayout::new(
        "https://example.com",
        (10.0, 10.0),
        area(0.0, 0.0, 1000.0, 600.0),
        metrics,
        |t| t.chars().count() as f32 * 8.0,
    )
    .unwrap();
    let mut ui = build(
        &two_columns(),
        Some(PaneId(1)),
        &[],
        None,
        None,
        &colors,
        false,
    );
    let before = ui.clone();
    tooltip(&layout, &colors, false, &mut ui);
    assert_eq!((&ui.rects, &ui.texts), (&before.rects, &before.texts));
    // Box then its border, then the URI.
    assert_eq!(ui.overlay_rects.len(), 5);
    assert_eq!(ui.overlay_rects[0].position, [layout.rect.x, layout.rect.y]);
    assert_eq!(
        ui.overlay_rects[0].color,
        gpu_color(DIALOG_BACKGROUND, false)
    );
    assert!(
        ui.overlay_rects[1..]
            .iter()
            .all(|r| r.color == gpu_color(BORDER, false))
    );
    assert_eq!(
        ui.overlay_texts,
        vec![UiTextItem {
            text: "https://example.com".to_owned(),
            x: layout.text_x,
            y: layout.text_y,
            color: gpu_color(DIALOG_TEXT, false),
            max_width: layout.text_width,
            font: UiFont::Chrome,
        }]
    );
}

fn tip_layout() -> TipLayout {
    use crate::renderer::chrome::tip::{TipContent, TipRow};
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
    let metrics = UiMetrics {
        line_height: 18.0,
        scale: 1.0,
    };
    TipLayout::new(
        &content,
        area(0.0, 0.0, 1000.0, 600.0),
        metrics,
        metrics,
        |_, t| t.chars().count() as f32 * 8.0,
    )
    .unwrap()
}

#[test]
fn a_tip_is_a_rounded_card_over_a_soft_shadow_in_the_overlay() {
    let colors = UiColors {
        palette_background: DIALOG_BACKGROUND,
        palette_text: DIALOG_TEXT,
        ..colors()
    };
    let layout = tip_layout();
    let mut ui = UiLayer::default();
    tip(&layout, &colors, false, &mut ui);
    assert!(ui.rects.is_empty() && ui.texts.is_empty());
    let shadows = &ui.overlay_rects[..TIP_SHADOW_LAYERS];
    assert!(
        shadows
            .iter()
            .all(|r| r.color[..3] == [0.0; 3] && r.color[3] < 0.1 && r.radius > 0.0)
    );
    // Each layer of the shadow is wider than the card and falls below it.
    let card = layout.rect;
    assert!(
        shadows
            .iter()
            .all(|r| r.size[0] > card.width && r.position[1] + r.size[1] > card.y + card.height)
    );
    let (border, face) = (
        &ui.overlay_rects[TIP_SHADOW_LAYERS],
        &ui.overlay_rects[TIP_SHADOW_LAYERS + 1],
    );
    assert_eq!(border.position, [card.x, card.y]);
    assert_eq!(border.color, gpu_color(BORDER, false));
    assert_eq!(face.color, gpu_color(DIALOG_BACKGROUND, false));
    assert_eq!(border.radius, TIP_RADIUS);
    // The badge and the link in the accent, the title in the palette font.
    let text = |s: &str| ui.overlay_texts.iter().find(|t| t.text == s).unwrap();
    assert_eq!(text("Tip").color, gpu_color(ACCENT, false));
    assert_eq!(text("Learn more").color, gpu_color(ACCENT, false));
    assert_eq!(text("Split the pane").font, UiFont::Palette);
    assert_eq!(text("Split the pane").color, gpu_color(DIALOG_TEXT, false));
    assert_eq!(text("Ctrl").color, gpu_color(DIALOG_TEXT, false));
    assert_eq!(text(CLOSE_GLYPH).color, gpu_color(MUTED, false));
    // Each key cap is a rounded border and a face.
    let caps = ui
        .overlay_rects
        .iter()
        .filter(|r| r.radius == TIP_CAP_RADIUS && r.color == gpu_color(BORDER, false))
        .count();
    assert_eq!(caps, 2);
}

#[test]
fn a_toast_is_a_rounded_card_with_its_message_under_the_overlay() {
    let colors = UiColors {
        palette_background: DIALOG_BACKGROUND,
        palette_text: DIALOG_TEXT,
        ..colors()
    };
    let metrics = UiMetrics {
        line_height: 18.0,
        scale: 1.0,
    };
    let mut layout = ToastLayout::new(
        "Characters removed",
        area(0.0, 0.0, 1000.0, 600.0),
        metrics,
        |t| t.chars().count() as f32 * 8.0,
    )
    .unwrap();
    let drawn = |layout: &ToastLayout| {
        let mut ui = UiLayer::default();
        toast(layout, &colors, false, &mut ui);
        assert!(ui.overlay_rects.is_empty() && ui.overlay_texts.is_empty());
        ui
    };

    let ui = drawn(&layout);
    let (border, face) = (
        &ui.rects[TIP_SHADOW_LAYERS],
        &ui.rects[TIP_SHADOW_LAYERS + 1],
    );
    assert_eq!(border.position, [layout.rect.x, layout.rect.y]);
    assert_eq!(border.size, [layout.rect.width, layout.rect.height]);
    assert_eq!(border.radius, TOAST_RADIUS);
    assert_eq!(border.color, gpu_color(BORDER, false));
    assert_eq!(face.color, gpu_color(DIALOG_BACKGROUND, false));
    assert_eq!(ui.texts.len(), 1);
    assert_eq!(ui.texts[0].text, "Characters removed");
    assert_eq!(ui.texts[0].color, gpu_color(DIALOG_TEXT, false));

    layout.hovered = true;
    assert_eq!(
        drawn(&layout).rects[TIP_SHADOW_LAYERS].color,
        gpu_color(ACCENT, false)
    );
}

#[test]
fn a_tmux_card_is_drawn_over_its_faded_pane_under_the_overlay() {
    use crate::renderer::chrome::tmux_card::TmuxCardContent;
    let colors = UiColors {
        palette_background: DIALOG_BACKGROUND,
        palette_text: DIALOG_TEXT,
        ..colors()
    };
    let metrics = UiMetrics {
        line_height: 18.0,
        scale: 1.0,
    };
    let drawn = |detaching, hovered| {
        let content = TmuxCardContent {
            title: "work".to_owned(),
            rows: vec![("Host".to_owned(), "prod".to_owned())],
            hint: "Leaves the programs running.".to_owned(),
            detach: "Detach".to_owned(),
            detaching,
            force_exit: "Force exit".to_owned(),
        };
        let pane = area(0.0, 0.0, 800.0, 600.0);
        let card = TmuxCardLayout::new(PaneId(1), pane, &content, metrics, metrics, |_, text| {
            text.chars().count() as f32 * 8.0
        });
        let mut ui = UiLayer::default();
        tmux_card(&card, hovered, &colors, false, &mut ui);
        assert!(ui.overlay_rects.is_empty() && ui.overlay_texts.is_empty());
        (card, ui)
    };
    let (card, ui) = drawn(false, None);
    let backdrop = &ui.rects[0];
    assert_eq!(backdrop.size, [800.0, 600.0]);
    assert_eq!(backdrop.color[3], TMUX_BACKDROP);
    assert_eq!(ui.rects[1].position, [card.rect.x, card.rect.y]);
    assert_eq!(ui.rects[1].radius, TMUX_RADIUS);
    let background = gpu_color(DIALOG_BACKGROUND, false);
    assert_eq!(ui.rects[2].color, background);
    let text = |ui: &UiLayer, s: &str| {
        ui.texts
            .iter()
            .find(|t| t.text == s)
            .map(|t| (t.color, t.font))
            .unwrap()
    };
    let (strong, dim) = (gpu_color(DIALOG_TEXT, false), gpu_color(MUTED, false));
    assert_eq!(text(&ui, "work"), (strong, UiFont::Palette));
    assert_eq!(text(&ui, "Host"), (dim, UiFont::Chrome));
    assert_eq!(text(&ui, "prod"), (strong, UiFont::Chrome));
    // The face of each button is the second of its two rectangles.
    let face = |ui: &UiLayer, button: usize| ui.rects[4 + 2 * button].color;
    assert_eq!(face(&ui, 1), gpu_color(ACCENT, false));
    assert_ne!(face(&ui, 0), face(&ui, 1));

    let (_, hovered) = drawn(false, Some(TmuxButton::ForceExit));
    assert_ne!(face(&hovered, 0), face(&ui, 0));
    assert_eq!(face(&hovered, 1), face(&ui, 1));

    let (_, waiting) = drawn(true, Some(TmuxButton::Detach));
    assert_eq!(text(&waiting, "Detach").0, dim);
    assert_eq!(face(&waiting, 1), face(&ui, 0));
}

#[test]
fn a_hovered_tip_control_is_highlighted() {
    let colors = UiColors {
        palette_text: DIALOG_TEXT,
        ..colors()
    };
    let mut layout = tip_layout();
    let mut plain = UiLayer::default();
    tip(&layout, &colors, false, &mut plain);

    layout.hovered = Some(TipHit::LearnMore);
    let mut link = UiLayer::default();
    tip(&layout, &colors, false, &mut link);
    let underline = link.overlay_rects.last().unwrap();
    assert_eq!(link.overlay_rects.len(), plain.overlay_rects.len() + 1);
    assert_eq!(underline.color, gpu_color(ACCENT, false));
    assert_eq!(underline.position[0], layout.link_text.x);

    layout.hovered = Some(TipHit::Close);
    let mut close = UiLayer::default();
    tip(&layout, &colors, false, &mut close);
    assert_eq!(close.overlay_rects.len(), plain.overlay_rects.len() + 1);
    let glyph = close
        .overlay_texts
        .iter()
        .find(|t| t.text == CLOSE_GLYPH)
        .unwrap();
    assert_eq!(glyph.color, gpu_color(DIALOG_TEXT, false));
}

#[test]
fn the_hint_bar_covers_a_horizontal_tab_bar_and_the_bottom_of_a_side_one() {
    let metrics = UiMetrics {
        line_height: 20.0,
        scale: 1.0,
    };
    let colors = UiColors::uniform(Rgb { r: 0, g: 0, b: 0 });
    let drawn = |bar: Rect, lines: &[String]| {
        let mut ui = UiLayer::default();
        hint_bar(bar, lines, 1.0, metrics, &colors, false, &mut ui);
        assert!(
            ui.rects.is_empty() && ui.texts.is_empty(),
            "under the tab titles"
        );
        let strip = &ui.overlay_rects[0];
        (strip.position, strip.size, ui.overlay_texts.len())
    };
    let top = Rect {
        x: 0.0,
        y: 0.0,
        width: 800.0,
        height: 30.0,
    };
    assert_eq!(drawn(top, &["help".into()]), ([0.0, 0.0], [800.0, 30.0], 1));
    let side = Rect {
        x: 0.0,
        y: 0.0,
        width: 150.0,
        height: 600.0,
    };
    let (position, size, texts) = drawn(side, &["a".into(), "b".into()]);
    assert_eq!(position[1] + size[1], side.height);
    assert!(size[1] >= 2.0 * metrics.line_height && size[1] < side.height);
    assert_eq!(texts, 2);
}

#[test]
fn the_hint_bar_flashes_in_the_label_color_before_its_text_appears() {
    let mut colors = UiColors::uniform(Rgb { r: 0, g: 0, b: 0 });
    colors.hint_label_background = Rgb { r: 255, g: 0, b: 0 };
    colors.palette_text = Rgb { r: 0, g: 255, b: 0 };
    let bar = Rect {
        x: 0.0,
        y: 0.0,
        width: 800.0,
        height: 30.0,
    };
    let metrics = UiMetrics {
        line_height: 20.0,
        scale: 1.0,
    };
    let drawn = |fade| {
        let mut ui = UiLayer::default();
        let lines = ["help".to_owned()];
        hint_bar(bar, &lines, fade, metrics, &colors, false, &mut ui);
        (ui.overlay_rects[0].color, ui.overlay_texts[0].color)
    };
    let black = gpu_color(Rgb { r: 0, g: 0, b: 0 }, false);
    let red = gpu_color(colors.hint_label_background, false);
    assert_eq!(drawn(0.0), (black, black));
    assert_eq!(drawn(HINT_FLASH), (red, red));
    assert_eq!(drawn(1.0), (black, gpu_color(colors.palette_text, false)));
}

#[test]
fn a_search_bar_draws_its_box_field_and_controls_with_an_error_border() {
    use crate::renderer::chrome::search_bar::{SearchBarHit, SearchBarView};
    const ERROR: Rgb = Rgb { r: 90, g: 0, b: 0 };
    let colors = UiColors {
        palette_background: DIALOG_BACKGROUND,
        palette_text: DIALOG_TEXT,
        ..tab_colors()
    };
    let view = |invalid| SearchBarView {
        text: "foo(".to_owned(),
        caret: 4,
        selection: None,
        focused: true,
        placeholder: UiText::user("Search"),
        counter: UiText::user(if invalid { "Invalid regex" } else { "1/2" }),
        invalid,
        case_sensitive: false,
        regex: true,
        whole_word: false,
        zone: UiText::user("All"),
        status: UiText::user("Any"),
        filters: false,
        zone_active: false,
        status_active: false,
    };
    let metrics = UiMetrics {
        line_height: 18.0,
        scale: 1.0,
    };
    let layout = |invalid| {
        SearchBarLayout::new(
            PaneId(1),
            area(0.0, 30.0, 1000.0, 400.0),
            &view(invalid),
            metrics,
            |t| t.chars().count() as f32 * 8.0,
        )
    };
    let color = |c| gpu_color(c, false);
    let bar = layout(true);
    let mut ui = UiLayer::default();
    search_bar(&bar, &colors, ERROR, false, &mut ui);
    assert_eq!(ui.rects[0].position, [bar.rect.x, bar.rect.y]);
    assert_eq!(ui.rects[0].color, color(DIALOG_BACKGROUND));
    assert_eq!(ui.rects[1].position, [bar.field.x, bar.field.y]);
    // Caret, the active regex toggle, then the four border sides in the error color.
    assert_eq!(ui.rects[2].color, color(DIALOG_TEXT));
    let regex = bar
        .buttons
        .iter()
        .find(|b| b.hit == SearchBarHit::Regex)
        .expect("regex toggle");
    assert_eq!(ui.rects[3].position, [regex.rect.x, regex.rect.y]);
    assert_eq!(ui.rects[3].color, color(ACCENT));
    assert_eq!(ui.rects.len(), 8);
    assert!(ui.rects[4..].iter().all(|r| r.color == color(ERROR)));
    let text_color = |text: &str| {
        ui.texts
            .iter()
            .find(|t| t.text == text)
            .map(|t| t.color)
            .expect(text)
    };
    assert_eq!(text_color("foo("), color(DIALOG_TEXT));
    assert_eq!(text_color("Invalid regex"), color(ERROR));
    // Greyed out selectors without blocks.
    assert_eq!(text_color("All"), color(INACTIVE_TEXT));

    // A valid query has the accent border while the bar has the keyboard.
    let bar = layout(false);
    let mut ui = UiLayer::default();
    search_bar(&bar, &colors, ERROR, false, &mut ui);
    assert!(
        ui.rects[ui.rects.len() - 4..]
            .iter()
            .all(|r| r.color == color(ACCENT))
    );
    assert!(ui.overlay_rects.is_empty() && ui.overlay_texts.is_empty());
}

#[test]
fn a_dragged_tab_hides_the_titles_under_it() {
    let mut bar = bar();
    bar.dragged(0, bar.tab_width / 4.0);
    let title = bar.tabs.last().unwrap().title.clone();
    let mut ui = UiLayer::default();

    tabs(&bar, &tab_colors(), false, &mut ui);

    assert!(ui.overlay_texts.iter().any(|item| item.text == title));
    assert!(ui.texts.iter().all(|item| item.text != title));
    let dragged = bar.tabs.last().unwrap().rect;
    assert!(
        ui.overlay_rects
            .iter()
            .any(|drawn| drawn.position == [dragged.x, dragged.y])
    );
}
