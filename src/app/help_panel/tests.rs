use super::*;

const ESCAPE: Key = Key::Named(NamedKey::Escape);

#[test]
fn escape_closes_the_panel_unless_egui_takes_it_or_a_modifier_is_held() {
    assert_eq!(help_key(&ESCAPE, true, None, false), HelpKey::Close);
    assert_eq!(help_key(&ESCAPE, true, None, true), HelpKey::Egui);
    assert_eq!(help_key(&ESCAPE, false, None, false), HelpKey::Egui);
}

#[test]
fn the_shortcuts_of_the_window_still_run_from_the_panel() {
    assert_eq!(
        help_key(
            &Key::Named(NamedKey::F1),
            false,
            Some(Action::ToggleHelp),
            false
        ),
        HelpKey::Shortcut(Action::ToggleHelp)
    );
    assert_eq!(
        help_key(&Key::Character("c".into()), false, None, false),
        HelpKey::Egui
    );
}
