use super::*;

#[test]
fn a_program_copies_only_from_the_watched_pane_as_the_setting_says() {
    for focused in [false, true] {
        for active in [false, true] {
            assert_eq!(decide(ProgramWrite::Deny, focused, active), Decision::Deny);
        }
    }
    for setting in [ProgramWrite::Allow, ProgramWrite::Ask] {
        for (focused, active) in [(false, false), (false, true), (true, false)] {
            assert_eq!(decide(setting, focused, active), Decision::RefuseUnfocused);
        }
    }
    assert_eq!(decide(ProgramWrite::Allow, true, true), Decision::Write);
    assert_eq!(decide(ProgramWrite::Ask, true, true), Decision::Ask);
}
