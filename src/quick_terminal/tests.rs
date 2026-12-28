use std::ffi::OsStr;

use super::*;

#[test]
fn commands_are_read_from_their_line() {
    for command in [
        QuickCommand::Toggle,
        QuickCommand::Show,
        QuickCommand::Hide,
        QuickCommand::Quit,
    ] {
        assert_eq!(QuickCommand::parse(command.as_str()), Some(command));
        assert_eq!(
            QuickCommand::parse(&format!(" {}\n", command.as_str())),
            Some(command)
        );
    }
    assert_eq!(QuickCommand::parse(""), None);
    assert_eq!(QuickCommand::parse("restart"), None);
}

#[test]
fn only_wayland_without_an_x_server_lacks_the_quick_terminal() {
    assert!(supported(false, false));
    assert!(supported(false, true));
    assert!(supported(true, true));
    assert!(!supported(true, false));
}

#[test]
fn x11_is_chosen_when_display_names_a_server() {
    assert!(names_x_server(Some(OsStr::new(":0"))));
    assert!(!names_x_server(Some(OsStr::new(""))));
    assert!(!names_x_server(None));
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> PixelRect {
    PixelRect {
        x,
        y,
        width,
        height,
    }
}

fn monitors() -> Vec<Monitor> {
    vec![
        Monitor {
            name: Some("DP-1".to_owned()),
            rect: rect(0, 0, 1920, 1080),
            work_area: rect(0, 0, 1920, 1040),
        },
        Monitor {
            name: Some("HDMI-1".to_owned()),
            rect: rect(1920, 0, 2560, 1440),
            work_area: rect(1920, 0, 2560, 1400),
        },
    ]
}

#[test]
fn active_screen_is_the_one_under_the_cursor() {
    let monitors = monitors();
    let active = QuickTerminalScreen::Active;
    assert_eq!(
        pick_monitor(&active, &monitors, Some(0), Some((2000, 100))),
        Some(1)
    );
    assert_eq!(
        pick_monitor(&active, &monitors, Some(1), Some((10, 10))),
        Some(0)
    );
    // The right and bottom edges belong to the next screen.
    assert_eq!(
        pick_monitor(&active, &monitors, Some(0), Some((1920, 0))),
        Some(1)
    );
}

#[test]
fn active_screen_without_cursor_is_the_primary_then_the_first() {
    let monitors = monitors();
    let active = QuickTerminalScreen::Active;
    assert_eq!(pick_monitor(&active, &monitors, Some(1), None), Some(1));
    // A cursor outside every screen.
    assert_eq!(
        pick_monitor(&active, &monitors, Some(1), Some((-5, -5))),
        Some(1)
    );
    assert_eq!(pick_monitor(&active, &monitors, None, None), Some(0));
    assert_eq!(pick_monitor(&active, &[], None, Some((0, 0))), None);
}

#[test]
fn primary_screen_is_picked_and_falls_back_to_the_active_one() {
    let monitors = monitors();
    let primary = QuickTerminalScreen::Primary;
    assert_eq!(
        pick_monitor(&primary, &monitors, Some(1), Some((10, 10))),
        Some(1)
    );
    assert_eq!(
        pick_monitor(&primary, &monitors, None, Some((2000, 10))),
        Some(1)
    );
}

#[test]
fn named_screen_is_picked_and_an_absent_name_is_the_active_one() {
    let monitors = monitors();
    assert_eq!(
        pick_monitor(
            &QuickTerminalScreen::Named("HDMI-1".to_owned()),
            &monitors,
            Some(0),
            Some((10, 10))
        ),
        Some(1)
    );
    assert_eq!(
        pick_monitor(
            &QuickTerminalScreen::Named("VGA-9".to_owned()),
            &monitors,
            Some(1),
            Some((10, 10))
        ),
        Some(0)
    );
}

#[test]
fn frame_sticks_to_each_edge() {
    let screen = rect(1920, 100, 2000, 1000);
    assert_eq!(
        frame(screen, QuickTerminalEdge::Top, 40),
        rect(1920, 100, 2000, 400)
    );
    assert_eq!(
        frame(screen, QuickTerminalEdge::Bottom, 40),
        rect(1920, 700, 2000, 400)
    );
    assert_eq!(
        frame(screen, QuickTerminalEdge::Left, 25),
        rect(1920, 100, 500, 1000)
    );
    assert_eq!(
        frame(screen, QuickTerminalEdge::Right, 25),
        rect(3420, 100, 500, 1000)
    );
}

#[test]
fn frame_at_the_size_bounds() {
    let screen = rect(0, 0, 1366, 768);
    assert_eq!(frame(screen, QuickTerminalEdge::Top, 100), screen);
    assert_eq!(frame(screen, QuickTerminalEdge::Right, 100), screen);
    // Rounded to the nearest pixel.
    assert_eq!(
        frame(screen, QuickTerminalEdge::Bottom, 10),
        rect(0, 691, 1366, 77)
    );
    assert_eq!(
        frame(screen, QuickTerminalEdge::Left, 10),
        rect(0, 0, 137, 768)
    );
    // Never empty, never larger than the screen.
    assert_eq!(
        frame(rect(0, 0, 4, 4), QuickTerminalEdge::Top, 10),
        rect(0, 0, 4, 1)
    );
    assert_eq!(
        frame(screen, QuickTerminalEdge::Top, 150),
        frame(screen, QuickTerminalEdge::Top, 100)
    );
}

#[test]
fn insets_shrink_the_screen() {
    let screen = rect(0, 0, 2880, 1800);
    let insets = Insets {
        top: 74,
        bottom: 160,
        left: 0,
        right: 0,
    };
    assert_eq!(screen.inset(insets), rect(0, 74, 2880, 1566));
    let huge = Insets {
        top: 2000,
        ..Insets::default()
    };
    assert_eq!(screen.inset(huge).height, 1);
}

#[test]
fn active_screen_under_a_panel_is_still_that_screen() {
    let monitors = monitors();
    let active = QuickTerminalScreen::Active;
    // The cursor over the bottom panel, outside the work areas.
    assert_eq!(
        pick_monitor(&active, &monitors, Some(1), Some((100, 1060))),
        Some(0)
    );
    assert_eq!(
        pick_monitor(&active, &monitors, Some(0), Some((3000, 1430))),
        Some(1)
    );
}

#[test]
fn frame_at_full_size_fills_the_work_area_for_each_edge() {
    let work_area = rect(2560, 32, 2560, 1368);
    for edge in [
        QuickTerminalEdge::Top,
        QuickTerminalEdge::Bottom,
        QuickTerminalEdge::Left,
        QuickTerminalEdge::Right,
    ] {
        assert_eq!(frame(work_area, edge, 100), work_area, "{edge:?}");
    }
}

#[test]
fn intersection_of_rectangles() {
    let screen = rect(2560, 0, 2560, 1440);
    assert_eq!(
        screen.intersection(rect(0, 0, 5120, 1400)),
        Some(rect(2560, 0, 2560, 1400))
    );
    assert_eq!(screen.intersection(screen), Some(screen));
    // Touching is not overlapping.
    assert_eq!(screen.intersection(rect(0, 0, 2560, 1440)), None);
    assert_eq!(screen.intersection(rect(6000, 0, 10, 10)), None);
}

#[test]
fn rects_are_read_from_groups_of_four_cardinals() {
    assert_eq!(rects_from_cardinals(&[]), Vec::new());
    assert_eq!(
        rects_from_cardinals(&[0, 0, 2560, 1400]),
        vec![rect(0, 0, 2560, 1400)]
    );
    assert_eq!(
        rects_from_cardinals(&[0, 0, 2560, 1400, 2560, 0, 2560, 1400]),
        vec![rect(0, 0, 2560, 1400), rect(2560, 0, 2560, 1400)]
    );
    // An incomplete trailing group is ignored.
    assert_eq!(
        rects_from_cardinals(&[0, 0, 2560, 1400, 2560, 0]),
        vec![rect(0, 0, 2560, 1400)]
    );
    // Negative coordinates come as their two's complement.
    assert_eq!(
        rects_from_cardinals(&[(-1920_i32) as u32, 0, 1920, 1080]),
        vec![rect(-1920, 0, 1920, 1080)]
    );
}

const LEFT: PixelRect = PixelRect {
    x: 0,
    y: 0,
    width: 2560,
    height: 1440,
};
const RIGHT: PixelRect = PixelRect {
    x: 2560,
    y: 0,
    width: 2560,
    height: 1440,
};
const ROOT: (u32, u32) = (5120, 1440);

#[test]
fn gtk_work_area_is_the_one_of_the_screen_clipped_to_it() {
    let areas = [rect(0, 0, 2560, 1400), rect(2560, 0, 2560, 1400)];
    assert_eq!(gtk_work_area(LEFT, &areas), Some(rect(0, 0, 2560, 1400)));
    assert_eq!(
        gtk_work_area(RIGHT, &areas),
        Some(rect(2560, 0, 2560, 1400))
    );
    // An area wider than the screen is clipped to it.
    assert_eq!(
        gtk_work_area(RIGHT, &[rect(0, 0, 5120, 1400)]),
        Some(rect(2560, 0, 2560, 1400))
    );
    assert_eq!(gtk_work_area(rect(6000, 0, 800, 600), &areas), None);
    assert_eq!(gtk_work_area(LEFT, &[]), None);
}

#[test]
fn bottom_panel_of_one_screen_insets_only_that_screen() {
    let panel = Strut {
        bottom: 40,
        bottom_start_x: 2560,
        bottom_end_x: 5119,
        ..Strut::default()
    };
    assert_eq!(strut_insets(LEFT, ROOT, &[panel]), Insets::default());
    assert_eq!(
        strut_insets(RIGHT, ROOT, &[panel]),
        Insets {
            bottom: 40,
            ..Insets::default()
        }
    );
}

#[test]
fn strut_whose_range_misses_the_screen_gives_nothing() {
    let panel = Strut::from_partial(&[0, 0, 30, 0, 0, 0, 0, 0, 0, 2559, 0, 0]);
    assert_eq!(panel.top, 30);
    assert_eq!(panel.top_end_x, 2559);
    assert_eq!(strut_insets(RIGHT, ROOT, &[panel]), Insets::default());
    assert_eq!(
        strut_insets(LEFT, ROOT, &[panel]),
        Insets {
            top: 30,
            ..Insets::default()
        }
    );
}

#[test]
fn panel_on_an_inner_edge_insets_its_screen_only() {
    // A 40 px panel on the left side of the right screen reserves 2600 px from the
    // left edge of the root window: it crosses the whole left screen.
    let panel = Strut {
        left: 2600,
        left_start_y: 0,
        left_end_y: 1439,
        ..Strut::default()
    };
    assert_eq!(strut_insets(LEFT, ROOT, &[panel]), Insets::default());
    assert_eq!(
        strut_insets(RIGHT, ROOT, &[panel]),
        Insets {
            left: 40,
            ..Insets::default()
        }
    );
}

#[test]
fn full_strut_spans_the_whole_edge() {
    let panel = Strut::from_full(&[0, 0, 0, 50], ROOT);
    assert_eq!(panel.bottom_end_x, 5119);
    let expected = Insets {
        bottom: 50,
        ..Insets::default()
    };
    assert_eq!(strut_insets(LEFT, ROOT, &[panel]), expected);
    assert_eq!(strut_insets(RIGHT, ROOT, &[panel]), expected);
    assert_eq!(RIGHT.inset(expected), rect(2560, 0, 2560, 1390));
}

#[test]
fn largest_strut_wins_per_side() {
    let struts = [
        Strut::from_full(&[0, 0, 0, 30], ROOT),
        Strut::from_full(&[0, 0, 0, 50], ROOT),
        Strut::from_full(&[0, 24, 0, 10], ROOT),
    ];
    assert_eq!(
        strut_insets(RIGHT, ROOT, &struts),
        Insets {
            bottom: 50,
            right: 24,
            ..Insets::default()
        }
    );
    assert_eq!(
        strut_insets(LEFT, ROOT, &struts),
        Insets {
            bottom: 50,
            ..Insets::default()
        }
    );
}

#[test]
fn hidden_origin_is_past_each_edge() {
    let frame = rect(1920, 100, 2000, 400);
    assert_eq!(hidden_origin(frame, QuickTerminalEdge::Top), (1920, -300));
    assert_eq!(hidden_origin(frame, QuickTerminalEdge::Bottom), (1920, 500));
    assert_eq!(hidden_origin(frame, QuickTerminalEdge::Left), (-80, 100));
    assert_eq!(hidden_origin(frame, QuickTerminalEdge::Right), (3920, 100));
}

#[test]
fn slide_starts_at_from_and_ends_at_to() {
    let (from, to) = ((0, -400), (0, 0));
    let duration = Duration::from_millis(200);
    assert_eq!(slide_position(from, to, Duration::ZERO, duration), from);
    assert_eq!(slide_position(from, to, duration, duration), to);
    assert_eq!(slide_position(from, to, duration * 2, duration), to);
    // Eased out: past the middle at half the time.
    let (_, y) = slide_position(from, to, duration / 2, duration);
    assert_eq!(y, -50);
    assert_eq!(slide_position(from, to, Duration::ZERO, Duration::ZERO), to);
}

#[test]
fn reversed_slide_goes_back_from_where_it_is_in_its_share_of_the_time() {
    let start = Instant::now();
    let full = Duration::from_millis(200);
    let (hidden, shown) = ((0, -400), (0, 0));
    let showing = Slide::new(hidden, shown, start, full, (hidden, shown), false);
    assert_eq!(showing.duration, full);
    let now = start + Duration::from_millis(100);
    let here = showing.position(now);
    assert!(!showing.is_over(now));
    let hiding = Slide::new(here, hidden, now, full, (hidden, shown), true);
    assert_eq!(hiding.position(now), here);
    assert_eq!(hiding.duration, full.mul_f64(350.0 / 400.0));
    assert!(hiding.is_over(now + hiding.duration));
    assert_eq!(hiding.position(now + hiding.duration), hidden);
    // Already there: no time at all.
    let still = Slide::new(shown, shown, now, full, (hidden, shown), false);
    assert!(still.is_over(now));
}
