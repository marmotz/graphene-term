use super::*;

const CREATED: PhysicalSize<u32> = PhysicalSize::new(960, 600);

#[test]
fn maximize_hold_waits_while_the_window_keeps_its_creation_size() {
    let shown = Instant::now();
    let hold = MaximizeHold::new(CREATED, shown);
    assert_eq!(hold.wait(CREATED, shown), Some(shown + MAXIMIZE_WAIT));
}

#[test]
fn maximize_hold_draws_once_the_window_is_maximized() {
    let shown = Instant::now();
    let hold = MaximizeHold::new(CREATED, shown);
    assert_eq!(hold.wait(PhysicalSize::new(2560, 1370), shown), None);
}

#[test]
fn maximize_hold_draws_anyway_after_its_longest_wait() {
    let shown = Instant::now();
    let hold = MaximizeHold::new(CREATED, shown);
    assert_eq!(hold.wait(CREATED, shown + MAXIMIZE_WAIT), None);
}
