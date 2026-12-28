use super::*;
use crate::input::keybindings::Shortcut;
use crate::platform::hotkey::{x11_key, x11_modifiers};

/// A combination no desktop binds, so that the test grab disturbs nothing.
const UNUSED: &str = "Ctrl+Shift+Alt+Super+F24";

fn grabber() -> Option<Grabber> {
    if x11rb::connect(None).is_err() {
        eprintln!("skipped: no X11 display");
        return None;
    }
    Some(Grabber::start(Arc::new(|| {})).unwrap())
}

fn parts(text: &str) -> (X11Key, u16) {
    let shortcut = Shortcut::parse(text).unwrap();
    (
        x11_key(shortcut.key()).unwrap(),
        x11_modifiers(shortcut.mods()),
    )
}

#[test]
fn grab_key_takes_the_combination_once() {
    let Some(mut first) = grabber() else {
        return;
    };
    let (key, mods) = parts(UNUSED);
    match first.grab(UNUSED, key, mods) {
        Ok(()) => {}
        Err(HotkeyError::NoEquivalent(_)) => {
            eprintln!("skipped: F24 has no keycode on this keyboard");
            return;
        }
        Err(error) => panic!("{error}"),
    }
    // Another client grabbing it gets `BadAccess`.
    let mut second = grabber().unwrap();
    assert_eq!(
        second.grab(UNUSED, key, mods),
        Err(HotkeyError::Taken(UNUSED.into()))
    );
    // Once released, it is free again.
    first.ungrab();
    assert_eq!(second.grab(UNUSED, key, mods), Ok(()));
    second.ungrab();
}
