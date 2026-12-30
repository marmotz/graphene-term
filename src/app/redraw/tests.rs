use super::*;

const CREATED: PhysicalSize<u32> = PhysicalSize::new(960, 600);

#[test]
fn maximize_hold_waits_for_the_maximized_size_but_not_for_ever() {
    let shown = Instant::now();
    let hold = MaximizeHold::new(CREATED, shown);
    assert_eq!(hold.wait(CREATED, shown), Some(shown + MAXIMIZE_WAIT));
    assert_eq!(hold.wait(PhysicalSize::new(2560, 1370), shown), None);
    assert_eq!(hold.wait(CREATED, shown + MAXIMIZE_WAIT), None);
}
