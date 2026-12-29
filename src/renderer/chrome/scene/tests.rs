use alacritty_terminal::vte::ansi::Rgb;

use super::*;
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

/// Rectangles of the lines over the panes.
fn pane_rects(
    layout: &Layout,
    active: Option<PaneId>,
    colors: &UiColors,
    srgb_target: bool,
) -> Vec<RectInstance> {
    build(layout, active, colors, srgb_target).rects
}

/// The interface of the lines over the panes alone.
fn build(layout: &Layout, active: Option<PaneId>, colors: &UiColors, srgb_target: bool) -> UiLayer {
    let mut ui = UiLayer::default();
    panes(layout, active, colors, srgb_target, &mut ui);
    ui
}

/// (position, size, color) of each rect.
fn drawn(rects: &[RectInstance]) -> Vec<([f32; 2], [f32; 2], [f32; 4])> {
    rects
        .iter()
        .map(|r| (r.position, r.size, r.color))
        .collect()
}

#[test]
fn a_single_pane_draws_no_line() {
    let layout = Layout {
        panes: vec![(PaneId(1), area(0.0, 0.0, 200.0, 100.0))],
        dividers: Vec::new(),
        divider: 1.0,
        title_bar: None,
    };
    assert!(pane_rects(&layout, Some(PaneId(1)), &colors(), false).is_empty());
    assert_eq!(
        build(&layout, Some(PaneId(1)), &colors(), false),
        UiLayer::default()
    );
}

#[test]
fn several_panes_draw_the_dividers_then_the_active_border() {
    let rects = pane_rects(&two_columns(), Some(PaneId(2)), &colors(), false);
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
        let rects = pane_rects(&two_columns(), active, &colors(), false);
        assert_eq!(rects.len(), 1);
        assert_eq!(rects[0].color[3], DIVIDER_OPACITY);
    }
}

#[test]
fn colors_follow_the_target_encoding() {
    let rects = pane_rects(&two_columns(), Some(PaneId(1)), &colors(), true);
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

#[test]
fn drop_highlight_is_a_translucent_accent_rect_after_the_panes() {
    let mut ui = build(&two_columns(), Some(PaneId(1)), &colors(), false);
    let drawn_before = ui.rects.len();
    let target = area(101.0, 0.0, 50.0, 100.0);
    drop_highlight(target, &colors(), false, &mut ui);
    assert_eq!(ui.rects.len(), drawn_before + 1);
    let [r, g, b, _] = gpu_color(ACCENT, false);
    assert_eq!(
        drawn(&ui.rects[drawn_before..]),
        vec![([101.0, 0.0], [50.0, 100.0], [r, g, b, DROP_HIGHLIGHT])]
    );
}

const LABEL: Rgb = Rgb { r: 70, g: 0, b: 0 };

#[test]
fn a_tmux_window_draws_its_dividers_but_no_active_border() {
    let layout = Layout {
        title_bar: Some(18.0),
        ..two_columns()
    };
    let rects = pane_rects(&layout, Some(PaneId(2)), &tab_colors(), false);
    // The divider alone: the title tells the active pane.
    assert_eq!(rects.len(), 1);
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

/// The background of a neutral pane bar.
fn bar_fill(colors: &UiColors) -> Rgb {
    blend(PANE, colors.tab_active_text, PANE_BAR_TINT)
}

#[test]
fn a_pane_badge_takes_the_text_color_on_a_bar_filled_with_the_accent() {
    let colors = tab_colors();
    assert_eq!(pane_badge_fill(&colors, ACCENT, LABEL), LABEL);
    assert_eq!(pane_badge_fill(&colors, BAR, LABEL), ACCENT);
}

const WARM: Rgb = Rgb {
    r: 200,
    g: 100,
    b: 0,
};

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
