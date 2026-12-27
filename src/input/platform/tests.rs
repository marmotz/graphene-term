use super::*;

fn ch(s: &str) -> Key {
    Key::Character(s.into())
}

#[test]
fn current_follows_the_build_target() {
    let expected = if cfg!(target_os = "macos") {
        Platform::Mac
    } else {
        Platform::Linux
    };
    assert_eq!(Platform::current(), expected);
}

#[test]
fn option_looks_up_the_unmodified_key_on_mac_only() {
    let (composed, plain) = (ch("ç"), ch("c"));
    let option_cmd = ModifiersState::ALT | ModifiersState::SUPER;

    assert_eq!(
        Platform::Mac.shortcut_key(&composed, &plain, ModifiersState::ALT),
        &plain
    );
    assert_eq!(
        Platform::Mac.shortcut_key(&composed, &plain, option_cmd),
        &plain
    );
    assert_eq!(
        Platform::Linux.shortcut_key(&composed, &plain, ModifiersState::ALT),
        &composed
    );
}

#[test]
fn keys_without_option_keep_their_logical_value() {
    let (shifted, plain) = (ch("}"), ch("]"));
    let mods = ModifiersState::SUPER | ModifiersState::SHIFT;

    assert_eq!(Platform::Mac.shortcut_key(&shifted, &plain, mods), &shifted);
}

#[test]
fn the_mouse_modifiers_follow_the_platform() {
    let (ctrl, alt, cmd) = (
        ModifiersState::CONTROL,
        ModifiersState::ALT,
        ModifiersState::SUPER,
    );
    let (linux, mac) = (Platform::Linux, Platform::Mac);

    assert!(linux.mouse_command(ctrl) && !linux.mouse_command(cmd));
    assert!(mac.mouse_command(cmd) && !mac.mouse_command(ctrl));
    assert!(linux.block_select(ctrl) && !linux.block_select(alt));
    assert!(mac.block_select(alt) && !mac.block_select(ctrl) && !mac.block_select(cmd));
}
