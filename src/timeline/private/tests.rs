use super::*;

fn span(from: u64, to: Option<u64>) -> PrivateSpan {
    PrivateSpan { from, to }
}

#[test]
fn a_command_is_private_when_the_mode_was_on_while_it_ran() {
    let mut privacy = Privacy::default();
    privacy.set(true, 100, false);
    privacy.set(false, 200, false);
    // Ran before the mode, or once it was off again.
    assert!(!privacy.covers(10, 100));
    assert!(!privacy.covers(201, 300));
    // Turned on while it ran, off while it ran, or around it.
    assert!(privacy.covers(50, 150));
    assert!(privacy.covers(150, 300));
    assert!(privacy.covers(120, 180));
    assert!(privacy.covers(50, 300));
}

#[test]
fn a_silent_command_toggled_while_it_ran_is_private() {
    let mut privacy = Privacy::default();
    privacy.set(true, 100, false);
    privacy.set(false, 100, false);
    assert!(privacy.covers(100, 140));
    // The next command starts after the mode was left.
    assert!(!privacy.covers(141, 180));
}

#[test]
fn setting_the_current_mode_changes_nothing() {
    let mut privacy = Privacy::default();
    privacy.set(false, 10, false);
    assert!(privacy.saved(10).is_empty());
    privacy.set(true, 20, false);
    privacy.set(true, 30, false);
    assert_eq!(privacy.saved(30), [span(20, None)]);
    assert!(is_on(&privacy.saved(30)));
}

#[test]
fn a_mode_left_before_the_replay_ends_is_left_at_the_present() {
    let mut privacy = Privacy::default();
    privacy.restore(vec![span(100, None)]);
    // Neither before the replay starts nor during it is the offset the present one.
    privacy.set(false, 0, false);
    privacy.set(false, 50, true);
    assert!(privacy.covers(200, 300));
    privacy.replay_ended(400);
    assert_eq!(privacy.saved(400), [span(100, Some(400))]);
}

#[test]
fn a_mode_asked_during_a_replay_is_saved() {
    let mut privacy = Privacy::default();
    privacy.set(true, 50, true);
    assert_eq!(privacy.saved(60), [span(60, None)]);
    privacy.replay_ended(70);
    assert_eq!(privacy.saved(70), [span(70, None)]);
}

#[test]
fn a_pane_without_saved_spans_follows_the_mode_at_once() {
    let mut privacy = Privacy::default();
    privacy.restore(Vec::new());
    privacy.set(true, 0, false);
    assert!(privacy.covers(1, 2));
}
