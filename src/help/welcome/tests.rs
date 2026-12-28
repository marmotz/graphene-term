use super::*;

#[test]
fn the_welcome_page_opens_at_the_first_appearance_only() {
    let mut gate = WelcomeGate::default();
    assert!(gate.appear(true, true, || false));
    assert!(!gate.appear(true, true, || false));
}

#[test]
fn the_welcome_page_seen_once_does_not_open_again() {
    let mut gate = WelcomeGate::default();
    assert!(!gate.appear(true, true, || true));
}

#[test]
fn the_welcome_page_does_not_open_with_the_tips_off() {
    let mut gate = WelcomeGate::default();
    let mut read = false;
    assert!(!gate.appear(true, false, || {
        read = true;
        false
    }));
    assert!(!read, "help.json is not read with the tips off");
    assert!(
        !gate.appear(true, true, || false),
        "turned on later, it waits for the next window"
    );
}

#[test]
fn a_quick_terminal_started_hidden_waits_for_its_first_appearance() {
    let mut gate = WelcomeGate::default();
    assert!(!gate.appear(false, true, || false));
    assert!(gate.appear(true, true, || false));
    assert!(!gate.appear(true, true, || false));
}
