use super::*;

#[test]
fn toggle_fails_with_the_activation_message_when_disabled() {
    let mut quick = config::Config::default().quick_terminal;
    quick.enabled = false;
    assert_eq!(
        toggle_gate(&quick),
        Err(quick_terminal::control::ToggleError::Disabled.to_string())
    );
    quick.enabled = true;
    assert_eq!(toggle_gate(&quick), Ok(()));
}

#[test]
fn only_the_disabled_exit_code_has_a_message() {
    assert_eq!(
        quick_exit_message(quick_terminal::control::DISABLED_EXIT_CODE),
        Some(quick_terminal::control::ToggleError::Disabled.to_string())
    );
    assert_eq!(quick_exit_message(0), None);
    assert_eq!(
        quick_exit_message(quick_terminal::control::WAYLAND_EXIT_CODE),
        None
    );
}
