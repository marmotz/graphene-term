use super::*;

#[test]
fn quitting_shortcuts_reach_the_window_unless_a_shortcut_is_captured() {
    for action in [
        Action::Quit,
        Action::QuitQuickTerminal,
        Action::ToggleHelp,
        Action::ShowShortcuts,
        Action::ShowWelcome,
        Action::Changelog,
    ] {
        assert_eq!(window_shortcut(Some(action), false), Some(action));
        assert_eq!(window_shortcut(Some(action), true), None);
    }
    assert_eq!(window_shortcut(Some(Action::NewTab), false), None);
    assert_eq!(window_shortcut(Some(Action::OpenSettings), false), None);
    assert_eq!(window_shortcut(None, false), None);
}
