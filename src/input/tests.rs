use super::*;
use crate::input::platform::Platform;

fn grouped_actions() -> Vec<Action> {
    Action::ALL
        .into_iter()
        .chain([Action::CommandPalette, Action::Snippets])
        .chain((1..=9).map(Action::GoToTab))
        .collect()
}

#[test]
fn every_action_of_the_shortcuts_list_is_in_a_listed_group() {
    for action in grouped_actions() {
        assert!(ActionGroup::ALL.contains(&action.group()), "{action:?}");
    }
    assert_eq!(Action::GoToTab(3).group(), ActionGroup::Tabs);
    assert_eq!(Action::CommandPalette.group(), ActionGroup::Application);
    assert_eq!(Action::Snippets.group(), ActionGroup::Application);
    assert_eq!(Action::OpenSearch.group(), ActionGroup::Scroll);
    assert_eq!(
        Action::ResizePane(Direction::Up).group(),
        ActionGroup::Panes
    );
}

#[test]
fn no_action_group_is_empty() {
    let actions = grouped_actions();
    for group in ActionGroup::ALL {
        assert!(
            actions.iter().any(|action| action.group() == group),
            "{group:?}"
        );
    }
}
use winit::keyboard::{Key, ModifiersState, NamedKey};

fn ch(s: &str) -> Key {
    Key::Character(s.into())
}

fn named(k: NamedKey) -> Key {
    Key::Named(k)
}

const NONE: ModifiersState = ModifiersState::empty();

#[test]
fn broadcast_action_has_its_stable_id() {
    assert_eq!(Action::ToggleBroadcastAll.id(), "toggle_broadcast_all");
    assert_eq!(
        Action::from_id("toggle_broadcast_all"),
        Some(Action::ToggleBroadcastAll)
    );
    assert!(Action::ALL.contains(&Action::ToggleBroadcastAll));
}

fn resolve(key: &Key, rich: bool, mode: TermMode, is_shortcut: bool) -> Delivery {
    resolve_key(
        &KeyInput::new(key.clone(), None, NONE),
        rich,
        mode,
        0,
        is_shortcut,
        Platform::Linux,
    )
}

/// The kitty "disambiguate escape codes" flag, as pushed by `CSI > 1 u`.
const KITTY: TermMode = TermMode::DISAMBIGUATE_ESC_CODES;

#[test]
fn a_shortcut_is_never_typed() {
    let key = named(NamedKey::ScrollLock);
    assert_eq!(
        resolve(&key, false, TermMode::empty(), true),
        Delivery::Shortcut
    );
}

#[test]
fn an_editor_command_wins_over_a_shortcut_at_the_prompt() {
    let key = named(NamedKey::Home);
    let mods = ModifiersState::SHIFT;
    let input = KeyInput::new(key, None, mods);
    // Shift+Home is an editor command at the prompt, a shortcut elsewhere.
    assert!(matches!(
        resolve_key(&input, true, TermMode::empty(), 0, true, Platform::Linux),
        Delivery::Editor(_)
    ));
    assert_eq!(
        resolve_key(&input, false, TermMode::empty(), 0, true, Platform::Linux),
        Delivery::Shortcut
    );
}

#[test]
fn the_editor_commands_follow_the_platform() {
    let left = named(NamedKey::ArrowLeft);
    let delivery = |mods, platform| {
        let input = KeyInput::new(left.clone(), None, mods);
        resolve_key(&input, true, TermMode::empty(), 0, false, platform)
    };
    let cmd = ModifiersState::SUPER;
    let ctrl = ModifiersState::CONTROL;
    assert!(matches!(delivery(cmd, Platform::Mac), Delivery::Editor(_)));
    assert!(matches!(
        delivery(ctrl, Platform::Linux),
        Delivery::Editor(_)
    ));
    // `Ctrl+Left` goes to the shell on macOS.
    assert!(matches!(
        delivery(ctrl, Platform::Mac),
        Delivery::Input { bytes: Some(_), .. }
    ));
}

#[test]
fn the_same_key_gives_different_bytes_in_two_modes() {
    let up = named(NamedKey::ArrowUp);
    assert_eq!(
        resolve(&up, false, TermMode::empty(), false),
        Delivery::Input {
            replacing: None,
            bytes: Some(b"\x1b[A".to_vec())
        }
    );
    assert_eq!(
        resolve(&up, false, TermMode::APP_CURSOR, false),
        Delivery::Input {
            replacing: None,
            bytes: Some(b"\x1bOA".to_vec())
        }
    );
}

#[test]
fn a_shortcut_is_still_captured_in_a_kitty_mode() {
    let key = named(NamedKey::ScrollLock);
    assert_eq!(resolve(&key, false, KITTY, true), Delivery::Shortcut);
    assert_eq!(
        resolve(&key, false, TermMode::REPORT_ALL_KEYS_AS_ESC, true),
        Delivery::Shortcut
    );
}

#[test]
fn an_editor_command_is_still_run_in_a_kitty_mode() {
    let input = KeyInput::new(named(NamedKey::Home), None, ModifiersState::SHIFT);
    assert!(matches!(
        resolve_key(&input, true, KITTY, 0, false, Platform::Linux),
        Delivery::Editor(_)
    ));
}

#[test]
fn each_pane_encodes_the_key_in_its_own_protocol() {
    // Broadcast resolves the key once per pane, with that pane's state.
    let input = KeyInput::new(ch("a"), Some("a"), ModifiersState::CONTROL);
    let bytes = |mode, modify_other_keys| match resolve_key(
        &input,
        false,
        mode,
        modify_other_keys,
        false,
        Platform::Linux,
    ) {
        Delivery::Input { bytes, .. } => bytes,
        other => panic!("unexpected {other:?}"),
    };
    assert_eq!(bytes(TermMode::empty(), 0), Some(vec![0x01]));
    assert_eq!(bytes(KITTY, 0), Some(b"\x1b[97;5u".to_vec()));
    assert_eq!(bytes(TermMode::empty(), 2), Some(b"\x1b[27;5;97~".to_vec()));
}

#[test]
fn typing_over_a_selection_is_only_offered_at_the_prompt() {
    let input = KeyInput::new(ch("a"), Some("a"), NONE);
    let typed = |rich| match resolve_key(&input, rich, TermMode::empty(), 0, false, Platform::Linux)
    {
        Delivery::Input { replacing, bytes } => (replacing, bytes),
        other => panic!("unexpected {other:?}"),
    };
    assert_eq!(typed(true), (Some(b"a".to_vec()), Some(b"a".to_vec())));
    assert_eq!(typed(false), (None, Some(b"a".to_vec())));
}

#[test]
fn action_ids_are_unique_snake_case() {
    let mut ids: Vec<String> = Action::ALL
        .into_iter()
        .chain([Action::CommandPalette, Action::Snippets])
        .chain((1..=9).map(Action::GoToTab))
        .map(Action::id)
        .collect();
    assert!(
        ids.iter().all(|id| id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')),
        "{ids:?}"
    );
    let count = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), count);
    assert_eq!(Action::FocusPane(Direction::Left).id(), "focus_pane_left");
    assert_eq!(Action::GoToTab(3).id(), "go_to_tab_3");
    assert_eq!(Action::FontSizeReset.id(), "font_size_reset");
    assert_eq!(Action::FontSizeResetAll.id(), "font_size_reset_all");
    assert_eq!(Action::OpenSettings.id(), "open_settings");
    assert_eq!(Action::from_id("open_settings"), Some(Action::OpenSettings));
    assert_eq!(Action::ToggleHelp.id(), "toggle_help");
    assert_eq!(Action::from_id("toggle_help"), Some(Action::ToggleHelp));
    assert!(Action::ALL.contains(&Action::ToggleHelp));
    assert_eq!(Action::CloseTab.id(), "close_tab");
    assert_eq!(Action::Quit.id(), "quit");
    assert_eq!(Action::QuitQuickTerminal.id(), "quit_quick_terminal");
    assert_eq!(Action::Restart.id(), "restart");
    assert_eq!(Action::from_id("restart"), Some(Action::Restart));
    assert_eq!(Action::from_id("close_tab"), Some(Action::CloseTab));
    assert_eq!(Action::from_id("quit"), Some(Action::Quit));
    assert!(Action::ALL.contains(&Action::OpenSettings));
    assert!(Action::ALL.contains(&Action::CloseTab));
    assert!(Action::ALL.contains(&Action::Quit));
}

#[test]
fn from_id_is_the_inverse_of_id() {
    let actions = Action::ALL
        .into_iter()
        .chain([Action::CommandPalette, Action::Snippets])
        .chain((1..=12).map(Action::GoToTab));
    for action in actions {
        assert_eq!(Action::from_id(&action.id()), Some(action), "{action:?}");
    }
    for id in [
        "unknown_action",
        "",
        "Copy",
        "go_to_tab_0",
        "go_to_tab_+1",
        "go_to_tab_",
        "go_to_tab_256",
    ] {
        assert_eq!(Action::from_id(id), None, "{id}");
    }
}

#[test]
fn the_palette_lists_every_action_but_itself_and_the_tab_numbers() {
    assert!(!Action::ALL.contains(&Action::CommandPalette));
    assert!(!Action::ALL.contains(&Action::Snippets));
    assert!(!Action::ALL.iter().any(|a| matches!(a, Action::GoToTab(_))));
    for (index, action) in Action::ALL.iter().enumerate() {
        assert!(!Action::ALL[..index].contains(action), "{action:?} twice");
    }
    // Each label is a distinct text.
    let mut labels: Vec<_> = Action::ALL
        .into_iter()
        .map(|a| crate::i18n::text(crate::i18n::Lang::EnUs, &a.label()))
        .collect();
    labels.sort();
    labels.dedup();
    assert_eq!(labels.len(), Action::ALL.len());
}

#[test]
fn paste_is_bracketed_when_requested() {
    let paste = paste_bytes("a\nb", TermMode::BRACKETED_PASTE);
    assert_eq!(paste.bytes, b"\x1b[200~a\nb\x1b[201~");
    assert!(!paste.removed);
    let paste = paste_bytes("a\nb", TermMode::empty());
    assert_eq!(paste.bytes, b"a\rb");
    assert!(!paste.removed);
}

/// What `paste_bytes` writes for `text`, with and without bracketed paste.
fn assert_pastes(text: &str, expected: &str, removed: bool) {
    let bracketed = paste_bytes(text, TermMode::BRACKETED_PASTE);
    assert_eq!(
        bracketed.bytes,
        format!("\x1b[200~{expected}\x1b[201~").into_bytes(),
        "{text:?}"
    );
    assert_eq!(bracketed.removed, removed, "{text:?}");
    let plain = paste_bytes(text, TermMode::empty());
    assert_eq!(
        plain.bytes,
        expected.replace('\n', "\r").into_bytes(),
        "{text:?}"
    );
    assert_eq!(plain.removed, removed, "{text:?}");
}

#[test]
fn paste_keeps_tabs_and_turns_line_breaks_into_newlines() {
    assert_pastes("a\tb\nc", "a\tb\nc", false);
    assert_pastes("a\r\nb\rc\n", "a\nb\nc\n", false);
    assert_pastes("a\r\r\nb", "a\n\nb", false);
    assert_pastes("é\u{a0}漢", "é\u{a0}漢", false);
}

#[test]
fn paste_removes_every_other_control_character() {
    let controls = (0..=0x1f_u32)
        .chain(0x7f..=0x9f)
        .filter_map(char::from_u32)
        .filter(|c| !matches!(c, '\t' | '\n' | '\r'));
    for control in controls {
        assert_pastes(&format!("a{control}b"), "ab", true);
        assert_pastes(&format!("a{control}\nb"), "a\nb", true);
        assert_pastes(&control.to_string(), "", true);
    }
}
