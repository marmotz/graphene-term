use super::*;

#[test]
fn preset_states_writes_the_maximized_and_quick_states_before_mapping() {
    for states in [&MAXIMIZED[..], &QUICK[..]] {
        preset_states_writes(states);
    }
}

#[test]
fn focus_needs_a_viewable_window_and_gives_it_the_focus() {
    let Ok((connection, screen)) = x11rb::connect(None) else {
        eprintln!("skipped: no X11 display");
        return;
    };
    let root = connection.setup().roots[screen].root;
    let previous = connection.get_input_focus().unwrap().reply().unwrap().focus;
    let window = connection.generate_id().unwrap();
    // Out of the window manager's hands and off screen, so the test window is
    // neither decorated nor seen.
    connection
        .create_window(
            0,
            window,
            root,
            -100,
            -100,
            10,
            10,
            0,
            WindowClass::INPUT_OUTPUT,
            0,
            &CreateWindowAux::new().override_redirect(1),
        )
        .unwrap();
    assert!(focus_on(&connection, window).is_err(), "unmapped window");

    connection.map_window(window).unwrap();
    connection.sync().unwrap();
    focus_on(&connection, window).unwrap();
    let focused = connection.get_input_focus().unwrap().reply().unwrap().focus;
    assert_eq!(focused, window);

    connection
        .set_input_focus(InputFocus::PARENT, previous, x11rb::CURRENT_TIME)
        .unwrap();
    connection.destroy_window(window).unwrap();
    connection.flush().unwrap();
}

#[test]
fn cursor_position_is_read_on_the_root_window() {
    if x11rb::connect(None).is_err() {
        eprintln!("skipped: no X11 display");
        return;
    }
    let (x, y) = cursor_position().unwrap();
    assert!(x >= 0 && y >= 0, "cursor at {x},{y}");
}

#[test]
fn work_areas_give_one_rectangle_per_screen_inside_it() {
    let Ok((connection, screen)) = x11rb::connect(None) else {
        eprintln!("skipped: no X11 display");
        return;
    };
    let screen = &connection.setup().roots[screen];
    let (width, height) = (
        u32::from(screen.width_in_pixels),
        u32::from(screen.height_in_pixels),
    );
    let halves = [
        PixelRect {
            x: 0,
            y: 0,
            width: width / 2,
            height,
        },
        PixelRect {
            x: (width / 2) as i32,
            y: 0,
            width: width - width / 2,
            height,
        },
    ];

    let areas = work_areas(&halves).unwrap();

    assert_eq!(areas.len(), halves.len());
    for (area, half) in areas.iter().zip(halves) {
        assert_eq!(
            half.intersection(*area),
            Some(*area),
            "{area:?} in {half:?}"
        );
    }
}

#[test]
fn work_areas_skip_the_struts_of_client_windows() {
    let Ok((connection, screen)) = x11rb::connect(None) else {
        eprintln!("skipped: no X11 display");
        return;
    };
    let root = connection.setup().roots[screen].root;
    // A fake root window, so the test does not depend on the desktop it runs on.
    let fake_root = connection.generate_id().unwrap();
    let panel = connection.generate_id().unwrap();
    for window in [fake_root, panel] {
        connection
            .create_window(
                0,
                window,
                root,
                -100,
                -100,
                10,
                10,
                0,
                WindowClass::INPUT_OUTPUT,
                0,
                &CreateWindowAux::new().override_redirect(1),
            )
            .unwrap();
    }
    let atom = |name: &str| {
        connection
            .intern_atom(false, name.as_bytes())
            .unwrap()
            .reply()
            .unwrap()
            .atom
    };
    let gone = connection.generate_id().unwrap();
    connection
        .change_property32(
            PropMode::REPLACE,
            fake_root,
            atom("_NET_CLIENT_LIST"),
            AtomEnum::WINDOW,
            &[gone, panel],
        )
        .unwrap();
    // A 40-pixel panel along the bottom of the left screen only.
    connection
        .change_property32(
            PropMode::REPLACE,
            panel,
            atom("_NET_WM_STRUT_PARTIAL"),
            AtomEnum::CARDINAL,
            &[0, 0, 0, 40, 0, 0, 0, 0, 0, 0, 0, 999],
        )
        .unwrap();
    connection.sync().unwrap();
    let left = PixelRect {
        x: 0,
        y: 0,
        width: 1000,
        height: 800,
    };
    let right = PixelRect { x: 1000, ..left };

    let areas = work_areas_on(&connection, (fake_root, (2000, 800)), &[left, right]);

    connection.destroy_window(panel).unwrap();
    connection.destroy_window(fake_root).unwrap();
    connection.flush().unwrap();
    let areas = areas.unwrap();
    // `_GTK_WORKAREAS_D<n>` is read on the fake root, which has none.
    assert_eq!(
        areas,
        [
            PixelRect {
                height: 760,
                ..left
            },
            right
        ]
    );
}

fn preset_states_writes(states: &[&str]) {
    let Ok((connection, screen)) = x11rb::connect(None) else {
        eprintln!("skipped: no X11 display");
        return;
    };
    let root = connection.setup().roots[screen].root;
    let window = connection.generate_id().unwrap();
    connection
        .create_window(
            0,
            window,
            root,
            0,
            0,
            10,
            10,
            0,
            WindowClass::INPUT_OUTPUT,
            0,
            &CreateWindowAux::new(),
        )
        .unwrap();

    preset_states_on(&connection, window, states).unwrap();

    let state = connection
        .intern_atom(false, b"_NET_WM_STATE")
        .unwrap()
        .reply()
        .unwrap()
        .atom;
    let value: Vec<u32> = connection
        .get_property(false, window, state, AtomEnum::ATOM, 0, 16)
        .unwrap()
        .reply()
        .unwrap()
        .value32()
        .unwrap()
        .collect();
    let names: Vec<String> = value
        .iter()
        .map(|&atom| {
            let reply = connection.get_atom_name(atom).unwrap().reply().unwrap();
            String::from_utf8(reply.name).unwrap()
        })
        .collect();
    assert_eq!(names, states);
    connection.destroy_window(window).unwrap();
    connection.flush().unwrap();
}

#[test]
fn a_followed_window_is_held_by_its_title_bar_a_quarter_along() {
    assert_eq!(held_position((1000, 50), 800), (800, 38));
    assert_eq!(held_position((0, 0), 1), (0, -12));
}

fn published() -> PublishedBar {
    PublishedBar {
        area: [0, 0, 800, 30],
        gaps: vec![30.0, 230.5, 430.0],
        vertical: false,
    }
}

#[test]
fn a_tab_bar_is_read_back_only_by_the_windows_of_its_server() {
    let value = tab_bar_value("/run/a", 7, &published());
    assert_eq!(parse_tab_bar(&value, "/run/a"), Some((7, published())));
    assert_eq!(parse_tab_bar(&value, "/run/b"), None);
    assert_eq!(parse_tab_bar("", "/run/a"), None);
}

#[test]
fn a_tab_is_dropped_on_the_tab_bar_of_the_topmost_window_only() {
    let bar = Some((7, published()));
    let window = [100, 100, 800, 600];
    let at = |pointer, windows: &[Seen]| {
        drop_target(pointer, windows.iter().cloned()).map(|target| (target.id, target.cursor))
    };
    assert_eq!(
        at((150, 110), &[(window, bar.clone())]),
        Some((7, (50, 10)))
    );
    assert_eq!(at((150, 300), &[(window, bar.clone())]), None);
    assert_eq!(at((50, 110), &[(window, bar.clone())]), None);
    // Another window covers the bar.
    assert_eq!(at((150, 110), &[(window, None), (window, bar)]), None);
}
