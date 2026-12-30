use super::*;

fn appeared() -> OnboardingGate {
    let mut gate = OnboardingGate::default();
    gate.appear(true);
    gate
}

#[test]
fn the_first_steps_open_once_at_the_first_appearance() {
    let mut gate = appeared();
    assert!(gate.due(false, || false));
    assert!(!gate.due(false, || false));
    gate.appear(true);
    assert!(!gate.due(false, || false), "a second appearance");
}

#[test]
fn the_first_steps_seen_once_do_not_open_again() {
    assert!(!appeared().due(false, || true));
}

#[test]
fn a_quick_terminal_started_hidden_waits_for_its_first_appearance() {
    let mut gate = OnboardingGate::default();
    gate.appear(false);
    assert!(!gate.due(false, || false));
    gate.appear(true);
    assert!(gate.due(false, || false));
}

#[test]
fn the_decision_waits_for_the_open_box_to_close() {
    let mut gate = appeared();
    let mut read = false;
    assert!(!gate.due(true, || {
        read = true;
        false
    }));
    assert!(!read, "help.json is read when deciding");
    assert!(gate.due(false, || false));
}
