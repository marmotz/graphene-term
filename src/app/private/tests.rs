use super::toggled;

#[test]
fn toggling_makes_private_until_every_pane_is() {
    assert!(toggled([false]));
    assert!(!toggled([true]));
    assert!(toggled([true, false]));
    assert!(!toggled([true, true]));
}
