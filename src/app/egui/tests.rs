use super::*;

const ALL: [EventKind; 6] = [
    EventKind::Keyboard,
    EventKind::Press,
    EventKind::Wheel,
    EventKind::Redraw,
    EventKind::Close,
    EventKind::Other,
];

fn route(egui: bool, window: bool) -> EguiRoute {
    EguiRoute { egui, window }
}

fn state(overlay: bool, over_egui: bool, keyboard: bool) -> EguiState {
    EguiState {
        overlay,
        modal: false,
        over_egui,
        keyboard,
    }
}

#[test]
fn egui_takes_the_keyboard_when_it_has_it_and_no_overlay_is_open() {
    assert_eq!(
        egui_route(EventKind::Keyboard, state(false, false, true)),
        route(true, false)
    );
    // Over the tab bar too: the keyboard does not follow the mouse.
    assert_eq!(
        egui_route(EventKind::Keyboard, state(false, true, true)),
        route(true, false)
    );
    assert_eq!(
        egui_route(EventKind::Keyboard, state(true, true, true)),
        route(false, true)
    );
    // An unfocused egui view leaves the keyboard to the active pane.
    assert_eq!(
        egui_route(EventKind::Keyboard, state(false, true, false)),
        route(false, true)
    );
}

#[test]
fn presses_and_the_wheel_go_to_egui_over_its_area_unless_an_overlay_is_open() {
    for kind in [EventKind::Press, EventKind::Wheel] {
        assert_eq!(
            egui_route(kind, state(false, true, true)),
            route(true, false)
        );
        // Over the tab bar or the banner.
        assert_eq!(
            egui_route(kind, state(false, false, true)),
            route(false, true)
        );
        assert_eq!(
            egui_route(kind, state(true, true, true)),
            route(false, true)
        );
        // The keyboard does not decide where the mouse goes.
        assert_eq!(
            egui_route(kind, state(false, true, false)),
            route(true, false)
        );
    }
}

#[test]
fn the_window_draws_and_closes_alone() {
    for kind in [EventKind::Redraw, EventKind::Close] {
        assert_eq!(
            egui_route(kind, state(false, true, true)),
            route(false, true)
        );
    }
}

#[test]
fn moves_releases_and_window_changes_go_to_both() {
    assert_eq!(
        egui_route(EventKind::Other, state(false, false, true)),
        route(true, true)
    );
    assert_eq!(
        egui_route(EventKind::Other, state(true, true, false)),
        route(true, true)
    );
}

#[test]
fn every_event_reaches_someone() {
    for kind in ALL {
        for overlay in [false, true] {
            for over_egui in [false, true] {
                for keyboard in [false, true] {
                    let route = egui_route(kind, state(overlay, over_egui, keyboard));
                    assert!(route.egui || route.window, "{kind:?}");
                }
            }
        }
    }
}

#[test]
fn the_egui_frame_holds_the_settings_tab_and_the_help_panel() {
    let settings = Rect {
        x: 0.0,
        y: 70.0,
        width: 1200.0,
        height: 830.0,
    };
    let help = Rect {
        x: 1200.0,
        y: 30.0,
        width: 400.0,
        height: 870.0,
    };
    assert_eq!(egui_area(&[Some(settings), None]), settings);
    assert_eq!(egui_area(&[None, Some(help)]), help);
    assert_eq!(
        egui_area(&[Some(settings), Some(help)]),
        Rect {
            x: 0.0,
            y: 30.0,
            width: 1600.0,
            height: 870.0,
        }
    );
}

#[test]
fn events_are_sorted_by_kind() {
    assert_eq!(
        EventKind::of(&WindowEvent::RedrawRequested),
        EventKind::Redraw
    );
    assert_eq!(
        EventKind::of(&WindowEvent::CloseRequested),
        EventKind::Close
    );
    assert_eq!(
        EventKind::of(&WindowEvent::Ime(winit::event::Ime::Enabled)),
        EventKind::Keyboard
    );
    assert_eq!(EventKind::of(&WindowEvent::Focused(true)), EventKind::Other);
}

#[test]
fn a_modal_box_takes_the_mouse_and_leaves_the_keyboard_to_the_window() {
    let modal = EguiState {
        modal: true,
        ..state(false, false, true)
    };
    assert_eq!(egui_route(EventKind::Keyboard, modal), route(false, true));
    for kind in [EventKind::Press, EventKind::Wheel] {
        assert_eq!(egui_route(kind, modal), route(true, false));
    }
    assert_eq!(egui_route(EventKind::Redraw, modal), route(false, true));
    assert_eq!(egui_route(EventKind::Other, modal), route(true, true));
}

#[test]
fn escape_is_left_to_an_open_list_or_field_of_the_first_steps_window() {
    let keybindings = crate::input::keybindings::Keybindings::for_platform(
        crate::input::platform::Platform::Linux,
        &Default::default(),
        &Default::default(),
    );
    let window =
        crate::app::onboarding::Onboarding::new(&crate::app::onboarding::Step::ALL, &keybindings);
    let onboarding = Overlay::Onboarding(Box::new(window));
    assert!(escape_closes(&onboarding, false));
    assert!(!escape_closes(&onboarding, true));
    // A box whose keys are the window's is not closed here.
    assert!(!escape_closes(&Overlay::Art, false));
}
