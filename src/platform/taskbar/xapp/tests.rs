use super::*;
use x11rb::protocol::xproto::{CreateWindowAux, WindowClass};

fn shown(state: ProgressState, value: u8) -> Option<Shown> {
    Some(Shown { state, value })
}

#[test]
fn a_value_is_the_progress_hint() {
    assert_eq!(hint_values(shown(ProgressState::Normal, 0)), (0, 0));
    assert_eq!(hint_values(shown(ProgressState::Normal, 42)), (42, 0));
    assert_eq!(hint_values(shown(ProgressState::Error, 60)), (60, 0));
    assert_eq!(hint_values(shown(ProgressState::Paused, 30)), (30, 0));
    assert_eq!(hint_values(shown(ProgressState::Normal, 100)), (100, 0));
}

#[test]
fn an_indeterminate_progress_pulses() {
    assert_eq!(hint_values(shown(ProgressState::Indeterminate, 0)), (0, 1));
}

#[test]
fn no_progress_clears_both_hints() {
    assert_eq!(hint_values(None), (0, 0));
}

fn cardinal(connection: &RustConnection, window: u32, atom: u32) -> Vec<u32> {
    connection
        .get_property(false, window, atom, AtomEnum::CARDINAL, 0, 1)
        .unwrap()
        .reply()
        .unwrap()
        .value32()
        .unwrap()
        .collect()
}

#[test]
fn show_writes_both_hints_on_the_window() {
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
    connection.flush().unwrap();
    let (reader, _) = x11rb::connect(None).unwrap();
    let hints = XAppHints::on(connection, window).unwrap();

    hints.show(shown(ProgressState::Normal, 42)).unwrap();
    hints.connection.sync().unwrap();
    assert_eq!(cardinal(&reader, window, hints.progress), [42]);
    assert_eq!(cardinal(&reader, window, hints.pulse), [0]);

    hints.show(shown(ProgressState::Indeterminate, 0)).unwrap();
    hints.connection.sync().unwrap();
    assert_eq!(cardinal(&reader, window, hints.progress), [0]);
    assert_eq!(cardinal(&reader, window, hints.pulse), [1]);

    hints.show(None).unwrap();
    hints.connection.sync().unwrap();
    assert_eq!(cardinal(&reader, window, hints.progress), [0]);
    assert_eq!(cardinal(&reader, window, hints.pulse), [0]);

    hints.connection.destroy_window(window).unwrap();
    hints.connection.flush().unwrap();
}
