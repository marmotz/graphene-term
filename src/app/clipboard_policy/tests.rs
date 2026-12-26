use super::*;

#[test]
fn deny_says_nothing_wherever_the_pane_is() {
    for focused in [false, true] {
        for active in [false, true] {
            assert_eq!(decide(ProgramWrite::Deny, focused, active), Decision::Deny);
        }
    }
}

#[test]
fn only_the_active_pane_of_the_focused_window_may_copy() {
    for setting in [ProgramWrite::Allow, ProgramWrite::Ask] {
        for (focused, active) in [(false, false), (false, true), (true, false)] {
            assert_eq!(decide(setting, focused, active), Decision::RefuseUnfocused);
        }
    }
}

#[test]
fn the_setting_decides_for_the_watched_pane() {
    assert_eq!(decide(ProgramWrite::Allow, true, true), Decision::Write);
    assert_eq!(decide(ProgramWrite::Ask, true, true), Decision::Ask);
}
