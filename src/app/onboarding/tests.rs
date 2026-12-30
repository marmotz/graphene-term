use std::collections::BTreeMap;

use super::*;
use crate::input::keybindings::ModeTables;
use crate::input::platform::Platform;

const THREE: [Step; 3] = [Step::Shortcuts, Step::Shortcuts, Step::Shortcuts];

fn keybindings() -> Keybindings {
    Keybindings::for_platform(Platform::Linux, &BTreeMap::new(), &ModeTables::new())
}

#[test]
fn next_and_previous_walk_through_the_steps_and_the_last_next_closes() {
    let mut window = Onboarding::new(&THREE, &keybindings());
    assert_eq!(window.apply(Request::Previous), Outcome::Stay);
    assert_eq!(window.current, 0);
    assert_eq!(window.apply(Request::Next), Outcome::Stay);
    assert_eq!(window.apply(Request::Next), Outcome::Stay);
    assert_eq!(window.current, 2);
    assert!(window.is_last());
    assert_eq!(window.apply(Request::Previous), Outcome::Stay);
    assert_eq!(window.current, 1);
    assert_eq!(window.apply(Request::Next), Outcome::Stay);
    assert_eq!(window.apply(Request::Next), Outcome::Close);
}

#[test]
fn skip_closes_from_any_step_and_the_link_opens_the_help() {
    let mut window = Onboarding::new(&THREE, &keybindings());
    assert_eq!(window.apply(Request::Skip), Outcome::Close);
    assert_eq!(window.apply(Request::Welcome), Outcome::Welcome);
}

#[test]
fn the_shortcuts_step_holds_the_keys_in_use() {
    let keybindings = keybindings();
    let window = Onboarding::new(&Step::ALL, &keybindings);
    let actions: Vec<Action> = window.shortcuts.iter().map(|(action, _)| *action).collect();
    assert_eq!(actions, SHORTCUTS);
    for (action, keys) in &window.shortcuts {
        assert_eq!(*keys, keybindings.label(*action));
        assert!(keys.is_some(), "{action:?} has a default shortcut");
    }
}

#[test]
fn the_shortcuts_step_shows_a_changed_shortcut() {
    let config = BTreeMap::from([("Ctrl+Shift+Y".to_owned(), "open_search".to_owned())]);
    let mut keybindings = Keybindings::for_platform(Platform::Linux, &config, &ModeTables::new());
    let changed = Onboarding::new(&Step::ALL, &keybindings).shortcuts;
    assert!(changed.contains(&(Action::OpenSearch, keybindings.label(Action::OpenSearch))));
    keybindings = Keybindings::for_platform(
        Platform::Linux,
        &BTreeMap::from([("Ctrl+Shift+F".to_owned(), "none".to_owned())]),
        &ModeTables::new(),
    );
    let unbound = Onboarding::new(&Step::ALL, &keybindings).shortcuts;
    assert!(unbound.contains(&(Action::OpenSearch, None)));
}

#[test]
fn the_shortcuts_come_last_so_that_the_help_link_leaves_nothing_behind() {
    assert_eq!(
        Step::ALL,
        [Step::Theme, Step::Font, Step::Assistant, Step::Shortcuts]
    );
    assert_eq!(
        Step::Theme.settings(),
        Some((
            SettingsSection::Theme,
            [
                SettingsField::ThemeFollow,
                SettingsField::ThemeName,
                SettingsField::ThemeLight,
                SettingsField::ThemeDark,
            ]
            .as_slice()
        ))
    );
    assert_eq!(
        Step::Font.settings(),
        Some((
            SettingsSection::Font,
            [SettingsField::FontFamily, SettingsField::FontSize].as_slice()
        ))
    );
    assert_eq!(Step::Shortcuts.settings(), None);
    assert_eq!(
        Step::Assistant.settings(),
        Some((
            SettingsSection::Assistant,
            [SettingsField::HelpTips].as_slice()
        ))
    );
}

#[test]
fn a_tab_is_wanted_only_for_steps_with_settings() {
    assert!(Onboarding::new(&Step::ALL, &keybindings()).wants_settings());
    assert!(Onboarding::new(&[Step::Assistant], &keybindings()).wants_settings());
    assert!(!Onboarding::new(&THREE, &keybindings()).wants_settings());
}
