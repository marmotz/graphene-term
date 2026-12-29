use super::*;
use crate::easter_eggs::secrets::Secret;
use crate::input::keybindings::Launch;
use crate::renderer::chrome::command_palette::StartupChoice;
use crate::timeline::BlockId;
use crate::workspace::Workspace;

const NONE: ModifiersState = ModifiersState::empty();
const CTRL: ModifiersState = ModifiersState::CONTROL;
const SHIFT: ModifiersState = ModifiersState::SHIFT;
const ALT: ModifiersState = ModifiersState::ALT;
const SUPER: ModifiersState = ModifiersState::SUPER;

const TAB_ACTIONS: [Action; 10] = [
    Action::NewTab,
    Action::NewWindow,
    Action::CloseTab,
    Action::NextTab,
    Action::PreviousTab,
    Action::GoToTab(1),
    Action::MoveTabLeft,
    Action::MoveTabRight,
    Action::CommandPalette,
    Action::ReopenClosed,
];

#[test]
fn quitting_shortcuts_reach_the_window_unless_a_shortcut_is_captured() {
    for action in [
        Action::Quit,
        Action::QuitQuickTerminal,
        Action::ToggleHelp,
        Action::ShowShortcuts,
        Action::ShowWelcome,
        Action::ShowOnboarding,
        Action::Changelog,
        Action::ToggleFullscreen,
    ] {
        for field_edit in [false, true] {
            assert_eq!(
                window_shortcut(Some(action), false, field_edit),
                Some(action)
            );
            assert_eq!(window_shortcut(Some(action), true, field_edit), None);
        }
    }
    assert_eq!(
        window_shortcut(Some(Action::OpenSettings), false, false),
        None
    );
    assert_eq!(window_shortcut(Some(Action::Copy), false, false), None);
    assert_eq!(
        window_shortcut(Some(Action::SplitRight), false, false),
        None
    );
    assert_eq!(window_shortcut(None, false, false), None);
}

#[test]
fn tab_shortcuts_reach_the_window_unless_captured_or_editing_a_field() {
    for action in TAB_ACTIONS {
        assert_eq!(window_shortcut(Some(action), false, false), Some(action));
        assert_eq!(window_shortcut(Some(action), true, false), None);
        assert_eq!(window_shortcut(Some(action), false, true), None);
    }
}

#[test]
fn typing_and_editing_keys_belong_to_a_text_field() {
    let named = KeyId::Named;
    for (key, mods) in [
        (KeyId::Char('1'), NONE),
        (KeyId::Char('t'), SHIFT),
        (named(NamedKey::Tab), NONE),
        (named(NamedKey::PageDown), SHIFT),
        (KeyId::Char('a'), CTRL),
        (KeyId::Char('c'), CTRL | SHIFT),
        (KeyId::Char('x'), CTRL),
        (KeyId::Char('v'), SUPER),
        (KeyId::Char('z'), CTRL | SHIFT),
        (KeyId::Char('y'), CTRL),
        (named(NamedKey::ArrowLeft), CTRL),
        (named(NamedKey::ArrowUp), ALT | SHIFT),
        (named(NamedKey::Home), SUPER),
        (named(NamedKey::End), CTRL),
        (named(NamedKey::Backspace), ALT),
        (named(NamedKey::Delete), CTRL),
    ] {
        assert!(edits_text(key, mods), "{key:?} {mods:?}");
    }
}

#[test]
fn other_combinations_are_shortcuts_even_in_a_text_field() {
    let named = KeyId::Named;
    for (key, mods) in [
        (KeyId::Digit(1), ALT),
        (KeyId::Char('t'), CTRL | SHIFT),
        (KeyId::Char('a'), ALT),
        (KeyId::Char('c'), CTRL | ALT),
        (named(NamedKey::PageDown), CTRL),
        (named(NamedKey::PageUp), ALT),
        (named(NamedKey::Tab), CTRL),
        (named(NamedKey::F2), NONE),
        (named(NamedKey::F12), SHIFT),
    ] {
        assert!(!edits_text(key, mods), "{key:?} {mods:?}");
    }
}

#[test]
fn close_tab_only_leaves_the_settings() {
    assert_eq!(settings_effect(Action::CloseTab, 3), SettingsEffect::Leave);
}

#[test]
fn next_and_previous_tab_go_to_the_first_and_last_terminal() {
    assert_eq!(
        settings_effect(Action::NextTab, 3),
        SettingsEffect::Select(0)
    );
    assert_eq!(
        settings_effect(Action::PreviousTab, 3),
        SettingsEffect::Select(2)
    );
    assert_eq!(
        settings_effect(Action::PreviousTab, 1),
        SettingsEffect::Select(0)
    );
}

#[test]
fn going_to_a_missing_tab_stays_in_the_settings() {
    assert_eq!(settings_effect(Action::GoToTab(1), 3), SettingsEffect::Run);
    assert_eq!(settings_effect(Action::GoToTab(3), 3), SettingsEffect::Run);
    assert_eq!(
        settings_effect(Action::GoToTab(4), 3),
        SettingsEffect::Nothing
    );
}

#[test]
fn moving_a_tab_does_nothing_from_the_settings() {
    for action in [
        Action::MoveTabLeft,
        Action::MoveTabRight,
        Action::MoveTabToNewWindow,
        Action::MoveTabToWindow,
    ] {
        assert_eq!(settings_effect(action, 3), SettingsEffect::Nothing);
    }
}

#[test]
fn window_actions_run_and_terminal_actions_leave_first() {
    for action in [
        Action::NewTab,
        Action::NewWindow,
        Action::ToggleFullscreen,
        Action::CommandPalette,
        Action::Quit,
        Action::QuitQuickTerminal,
        Action::ToggleHelp,
        Action::ShowShortcuts,
        Action::ShowWelcome,
        Action::Changelog,
        Action::OpenSettings,
    ] {
        assert_eq!(settings_effect(action, 1), SettingsEffect::Run);
    }
    for action in [
        Action::Paste,
        // Never over the settings tab.
        Action::ShowOnboarding,
        Action::SplitRight,
        Action::ClosePane,
        Action::ReopenClosed,
    ] {
        assert_eq!(settings_effect(action, 1), SettingsEffect::LeaveAndRun);
    }
}

#[test]
fn a_palette_entry_that_acts_on_the_terminal_leaves_the_settings() {
    let mut workspace = Workspace::<()>::new();
    let pane = workspace.allocate_id();
    for command in [
        Command::Launch(Launch::SaveLayout),
        Command::Mode("resize".to_owned()),
        Command::Pane(pane),
        Command::Snippet(0),
        Command::Bookmark(pane, BlockId(0)),
        Command::Startup(StartupChoice::EmptyWindow),
        Command::MoveTab(crate::mux::protocol::WindowId(1)),
    ] {
        assert!(leaves_settings(&command), "{command:?}");
    }
}

#[test]
fn a_palette_entry_with_its_own_rule_does_not_leave_the_settings_first() {
    for command in [
        Command::Action(Action::Paste),
        Command::Tab(0),
        Command::Secret(Secret::Graphene),
    ] {
        assert!(!leaves_settings(&command), "{command:?}");
    }
}
