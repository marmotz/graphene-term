use winit::keyboard::{NativeKeyCode, PhysicalKey};

use super::*;

#[test]
fn every_letter_key_names_its_letter() {
    let keys = [
        KeyCode::KeyA,
        KeyCode::KeyB,
        KeyCode::KeyC,
        KeyCode::KeyD,
        KeyCode::KeyE,
        KeyCode::KeyF,
        KeyCode::KeyG,
        KeyCode::KeyH,
        KeyCode::KeyI,
        KeyCode::KeyJ,
        KeyCode::KeyK,
        KeyCode::KeyL,
        KeyCode::KeyM,
        KeyCode::KeyN,
        KeyCode::KeyO,
        KeyCode::KeyP,
        KeyCode::KeyQ,
        KeyCode::KeyR,
        KeyCode::KeyS,
        KeyCode::KeyT,
        KeyCode::KeyU,
        KeyCode::KeyV,
        KeyCode::KeyW,
        KeyCode::KeyX,
        KeyCode::KeyY,
        KeyCode::KeyZ,
    ];
    let letters: String = keys
        .into_iter()
        .filter_map(|code| physical_letter(PhysicalKey::Code(code)))
        .collect();

    assert_eq!(letters, "abcdefghijklmnopqrstuvwxyz");
}

#[test]
fn other_keys_name_no_letter() {
    for physical in [
        PhysicalKey::Code(KeyCode::Digit1),
        PhysicalKey::Code(KeyCode::Semicolon),
        PhysicalKey::Code(KeyCode::Space),
        PhysicalKey::Unidentified(NativeKeyCode::Unidentified),
    ] {
        assert_eq!(physical_letter(physical), None, "{physical:?}");
    }
}
