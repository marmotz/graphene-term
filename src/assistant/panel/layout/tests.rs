use super::*;

fn window(width: f32) -> Rect {
    Rect {
        x: 0.0,
        y: 30.0,
        width,
        height: 800.0,
    }
}

fn widths(sides: Sides) -> (f32, Option<f32>, Option<f32>) {
    (
        sides.terminal.width,
        sides.assistant.map(|area| area.width),
        sides.help.map(|area| area.width),
    )
}

#[test]
fn a_panel_alone_takes_its_width_within_its_bounds() {
    let one = |width, wanted| {
        widths(split(
            window(width),
            1.0,
            200.0,
            200.0,
            Some(wanted),
            None,
            Side::Assistant,
        ))
    };
    assert_eq!(one(1200.0, 380.0), (820.0, Some(380.0), None));
    assert_eq!(one(1200.0, 100.0), (920.0, Some(280.0), None));
    assert_eq!(one(1200.0, 900.0), (600.0, Some(600.0), None));
    // A narrow window: what the terminal leaves.
    assert_eq!(one(420.0, 380.0), (210.0, Some(210.0), None));
    assert_eq!(one(400.0, 380.0), (200.0, Some(200.0), None));
    let closed = split(window(1200.0), 1.0, 200.0, 200.0, None, None, Side::Help);
    assert_eq!(closed.terminal, window(1200.0));
    assert_eq!(
        (closed.assistant, closed.help, closed.tabs),
        (None, None, None)
    );
}

#[test]
fn both_panels_go_terminal_assistant_help() {
    let sides = split(
        window(1600.0),
        1.0,
        200.0,
        200.0,
        Some(380.0),
        Some(420.0),
        Side::Help,
    );
    assert_eq!(widths(sides), (800.0, Some(380.0), Some(420.0)));
    assert_eq!(sides.assistant.map(|area| area.x), Some(800.0));
    assert_eq!(sides.help.map(|area| area.x), Some(1180.0));
    assert_eq!(sides.tabs, None);
}

#[test]
fn both_shrink_in_proportion_without_going_under_their_minimum() {
    let both = |width, a, b| {
        widths(split(
            window(width),
            1.0,
            200.0,
            200.0,
            Some(a),
            Some(b),
            Side::Help,
        ))
    };
    assert_eq!(
        both(1000.0, 400.0, 400.0),
        (200.0, Some(400.0), Some(400.0))
    );
    assert_eq!(both(900.0, 400.0, 400.0), (200.0, Some(350.0), Some(350.0)));
    assert_eq!(both(880.0, 280.0, 440.0), (200.0, Some(280.0), Some(400.0)));
    // Exactly twice the minimum and what the terminal keeps.
    assert_eq!(both(760.0, 380.0, 420.0), (200.0, Some(280.0), Some(280.0)));
}

#[test]
fn a_narrow_window_shows_one_panel_under_a_strip_of_tabs() {
    let one = |front, scale| {
        split(
            window(759.0),
            scale,
            200.0,
            200.0,
            Some(380.0),
            Some(420.0),
            front,
        )
    };
    let assistant = one(Side::Assistant, 1.0);
    // Half of the window at most, as alone.
    assert_eq!(widths(assistant), (380.0, Some(379.0), None));
    assert_eq!(
        assistant.tabs.map(|tabs| (tabs.y, tabs.height)),
        Some((30.0, TAB_HEIGHT))
    );
    assert_eq!(
        assistant.assistant.map(|area| (area.y, area.height)),
        Some((30.0 + TAB_HEIGHT, 800.0 - TAB_HEIGHT))
    );
    let help = one(Side::Help, 1.0);
    assert!(help.assistant.is_none() && help.help.is_some());
    // Wide again, side by side.
    let wide = split(
        window(1600.0),
        1.0,
        200.0,
        200.0,
        Some(380.0),
        Some(420.0),
        Side::Help,
    );
    assert!(wide.tabs.is_none() && wide.assistant.is_some() && wide.help.is_some());
    // The minimum follows the scale of the screen.
    let scaled = split(
        window(1300.0),
        2.0,
        200.0,
        200.0,
        Some(380.0),
        Some(420.0),
        Side::Help,
    );
    assert!(scaled.tabs.is_some());
}

#[test]
fn the_terminal_keeps_more_beside_two_panels_than_beside_one() {
    let both = |width| {
        split(
            window(width),
            1.0,
            200.0,
            600.0,
            Some(380.0),
            Some(420.0),
            Side::Assistant,
        )
    };
    assert!(both(1159.0).tabs.is_some());
    assert_eq!(widths(both(1160.0)), (600.0, Some(280.0), Some(280.0)));
}
