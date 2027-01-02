use winit::keyboard::{Key, ModifiersState};

use super::*;

#[test]
fn n_and_p_move_between_differences_unless_a_modifier_is_held() {
    let key = |c: &str| Key::Character(c.into());
    let none = ModifiersState::empty();

    assert_eq!(jump_of(&key("n"), none), Some(Jump::Next));
    assert_eq!(
        jump_of(&key("P"), ModifiersState::SHIFT),
        Some(Jump::Previous)
    );
    assert_eq!(jump_of(&key("x"), none), None);
    for held in [
        ModifiersState::CONTROL,
        ModifiersState::ALT,
        ModifiersState::SUPER,
    ] {
        assert_eq!(jump_of(&key("n"), held), None, "{held:?}");
    }
}
