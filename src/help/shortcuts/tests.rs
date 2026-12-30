use crate::input::platform::Platform;
use winit::keyboard::{Key, ModifiersState, NamedKey, NativeKeyCode, PhysicalKey};

use super::*;
use crate::input::input_editor::editor_command;
use crate::input::keybindings::{Shortcut, default_action};

fn rows_of(groups: &[(SheetGroup, Vec<SheetRow>)], group: SheetGroup) -> &[SheetRow] {
    &groups.iter().find(|(g, _)| *g == group).unwrap().1
}

fn row<'a>(groups: &'a [(SheetGroup, Vec<SheetRow>)], name: &str) -> &'a SheetRow {
    groups
        .iter()
        .flat_map(|(_, rows)| rows)
        .find(|row| row.name == name)
        .unwrap_or_else(|| panic!("no row {name}"))
}

/// The table of Linux, with `config` applied, so the tests hold on macOS too.
fn linux_table(config: &std::collections::BTreeMap<String, String>) -> Keybindings {
    Keybindings::for_platform(Platform::Linux, config, &Default::default())
}

fn linux_keys(entries: &[(&str, &str)]) -> Keybindings {
    linux_table(
        &entries
            .iter()
            .map(|&(key, action)| (key.to_owned(), action.to_owned()))
            .collect(),
    )
}

#[test]
fn a_shortcut_label_splits_into_its_keys() {
    assert_eq!(key_caps("Ctrl+Shift+T"), ["Ctrl", "Shift", "T"]);
    assert_eq!(key_caps("Ctrl++"), ["Ctrl", "+"]);
    assert_eq!(key_caps("+"), ["+"]);
    assert_eq!(key_caps("Escape"), ["Escape"]);
    assert_eq!(key_caps("Ctrl+?"), ["Ctrl", "?"]);
}

#[test]
fn the_keys_of_the_prompt_are_exactly_those_of_the_input_editor() {
    let unidentified = PhysicalKey::Unidentified(NativeKeyCode::Unidentified);
    let ctrl = ModifiersState::CONTROL;
    let shift = ModifiersState::SHIFT;
    let alt = ModifiersState::ALT;
    let cmd = ModifiersState::SUPER;
    let all_mods = [
        ModifiersState::empty(),
        ctrl,
        shift,
        ctrl | shift,
        alt,
        alt | shift,
        cmd,
        cmd | shift,
    ];
    for platform in [Platform::Linux, Platform::Mac] {
        let listed: Vec<Shortcut> = prompt_keys(platform)
            .iter()
            .flat_map(|(_, keys)| keys.iter())
            .map(|label| Shortcut::parse(label).expect(label))
            .collect();
        let keys = [
            NamedKey::ArrowLeft,
            NamedKey::ArrowRight,
            NamedKey::ArrowUp,
            NamedKey::ArrowDown,
            NamedKey::Home,
            NamedKey::End,
            NamedKey::Backspace,
            NamedKey::Delete,
            NamedKey::Enter,
            NamedKey::Tab,
        ]
        .map(Key::Named)
        .into_iter()
        .chain(["a", "e", "k"].map(|c| Key::Character(c.into())));
        let mut found = 0;
        for key in keys {
            for mods in all_mods {
                // Not listed on macOS, where `Cmd` with an arrow is the usual way.
                if platform == Platform::Mac
                    && matches!(key, Key::Named(NamedKey::Home | NamedKey::End))
                {
                    continue;
                }
                let shortcut = Shortcut::from_event(&key, unidentified, mods).unwrap();
                let bound = editor_command(&key, mods, platform).is_some();
                assert_eq!(
                    bound,
                    listed.contains(&shortcut),
                    "{platform:?} {key:?} {mods:?}"
                );
                found += usize::from(bound);
            }
        }
        assert_eq!(found, listed.len(), "{platform:?}");
    }
}

#[test]
fn no_default_shortcut_of_macos_hides_behind_the_prompt_keys() {
    for (_, keys) in prompt_keys(Platform::Mac) {
        for label in *keys {
            let shortcut = Shortcut::parse(label).expect(label);
            assert_eq!(default_action(Platform::Mac, shortcut), None, "{label}");
        }
    }
}

#[test]
fn the_keys_of_the_palette_are_shortcut_labels() {
    for (_, keys) in PALETTE_KEYS {
        for label in *keys {
            assert!(Shortcut::parse(label).is_ok(), "{label}");
        }
    }
}

#[test]
fn the_sheet_lists_the_actions_by_group_then_the_fixed_keys() {
    let groups = sheet(&linux_keys(&[]), Lang::EnUs);
    let order: Vec<SheetGroup> = groups.iter().map(|(group, _)| *group).collect();
    let mut expected: Vec<SheetGroup> = ActionGroup::ALL
        .map(SheetGroup::Actions)
        .into_iter()
        .collect();
    expected.extend(FixedGroup::ALL.map(SheetGroup::Fixed));
    assert_eq!(order, expected);
    // In a group, the order of `Action::ALL`.
    let tabs: Vec<&str> = rows_of(&groups, SheetGroup::Actions(ActionGroup::Tabs))
        .iter()
        .map(|row| row.name.as_str())
        .collect();
    assert_eq!(&tabs[..3], ["New tab", "Close the tab", "Rename the tab"]);
    assert_eq!(row(&groups, "Keyboard shortcuts").shortcuts, ["Ctrl+?"]);
    assert_eq!(row(&groups, "Paste").shortcuts.len(), 3);
    assert_eq!(row(&groups, "Paste").joiner, Joiner::Or);
    assert!(row(&groups, "Rename the tab").shortcuts.is_empty());
    let prompt = rows_of(&groups, SheetGroup::Fixed(FixedGroup::Prompt));
    assert_eq!(prompt.len(), PROMPT_KEYS.len());
    assert_eq!(prompt[0].joiner, Joiner::Pair);
    assert_eq!(prompt[0].shortcuts, ["Ctrl+Left", "Ctrl+Right"]);
}

#[test]
fn a_remapped_action_shows_its_new_shortcut() {
    let keys = linux_table(
        &[
            ("Ctrl+Shift+T".to_owned(), "none".to_owned()),
            ("Ctrl+Alt+T".to_owned(), "new_tab".to_owned()),
        ]
        .into_iter()
        .collect(),
    );
    let groups = sheet(&keys, Lang::Fr);
    assert_eq!(row(&groups, "Nouvel onglet").shortcuts, ["Ctrl+Alt+T"]);
}

#[test]
fn the_filter_keeps_the_rows_by_name_or_by_key_and_every_group() {
    let all = sheet(&linux_keys(&[]), Lang::Fr);
    let count = |groups: &[(SheetGroup, Vec<SheetRow>)]| {
        groups.iter().map(|(_, rows)| rows.len()).sum::<usize>()
    };
    let by_name = filtered(all.clone(), "  parametres ");
    assert_eq!(by_name.len(), all.len());
    let names: Vec<&str> = by_name
        .iter()
        .flat_map(|(_, rows)| rows)
        .map(|row| row.name.as_str())
        .collect();
    assert_eq!(names, ["Paramètres"]);
    assert_eq!(
        rows_of(&by_name, SheetGroup::Actions(ActionGroup::Application))[0].name,
        "Paramètres"
    );
    let by_key = filtered(all.clone(), "ctrl+alt+w");
    assert_eq!(count(&by_key), 1);
    let tabs = rows_of(&by_key, SheetGroup::Actions(ActionGroup::Tabs));
    assert_eq!(tabs[0].shortcuts, ["Ctrl+Alt+W"]);
    assert_eq!(count(&filtered(all.clone(), "")), count(&all));
    assert_eq!(count(&filtered(all, "nothing like this")), 0);
}

#[test]
fn the_filter_unfolds_the_groups_found_and_clearing_it_gives_back_the_others() {
    let tabs = SheetGroup::Actions(ActionGroup::Tabs);
    let font = SheetGroup::Actions(ActionGroup::Font);
    let prompt = SheetGroup::Fixed(FixedGroup::Prompt);
    let mut sheet = ShortcutSheet::default();
    sheet.toggle(tabs);
    assert!(sheet.is_unfolded(tabs));
    sheet.filter = "font".to_owned();
    sheet.filter_changed([font, prompt]);
    assert!(!sheet.is_unfolded(tabs));
    assert!(sheet.is_unfolded(font) && sheet.is_unfolded(prompt));
    sheet.filter = "fon".to_owned();
    sheet.filter_changed([font]);
    assert!(!sheet.is_unfolded(prompt));
    sheet.filter.clear();
    sheet.filter_changed([]);
    assert!(sheet.is_unfolded(tabs));
    assert!(!sheet.is_unfolded(font));
    sheet.unfold_all([tabs, font]);
    assert!(sheet.is_unfolded(font));
    sheet.fold_all();
    assert!(!sheet.is_unfolded(tabs));
    sheet.toggle(tabs);
    sheet.filter = "x".to_owned();
    sheet.reset();
    assert!(sheet.filter.is_empty() && !sheet.is_unfolded(tabs));
}

#[test]
fn a_mac_shortcut_splits_into_its_symbols() {
    assert_eq!(key_caps("⇧⌘T"), ["⇧", "⌘", "T"]);
    assert_eq!(key_caps("⌃⌥⇧⌘←"), ["⌃", "⌥", "⇧", "⌘", "←"]);
    assert_eq!(key_caps("⌘+"), ["⌘", "+"]);
    assert_eq!(key_caps("⇧PageUp"), ["⇧", "PageUp"]);
    assert_eq!(key_caps("⌘"), ["⌘"]);
}

/// The table of macOS with its defaults.
fn mac_table() -> Keybindings {
    Keybindings::for_platform(Platform::Mac, &Default::default(), &Default::default())
}

#[test]
fn the_mac_sheet_shows_symbols_for_the_actions_and_the_fixed_keys() {
    let groups = sheet(&mac_table(), Lang::EnUs);
    assert_eq!(row(&groups, "New tab").shortcuts, ["⌘T"]);
    let prompt = rows_of(&groups, SheetGroup::Fixed(FixedGroup::Prompt));
    assert_eq!(prompt[0].shortcuts, ["⌥←", "⌥→"]);
    assert_eq!(prompt[0].labels, ["Alt+Left", "Alt+Right"]);
}

#[test]
fn the_mac_sheet_filter_finds_a_shortcut_written_either_way() {
    for query in ["⌘T", "cmd+t"] {
        let groups = filtered(sheet(&mac_table(), Lang::EnUs), query);
        let found: Vec<&str> = groups
            .iter()
            .flat_map(|(_, rows)| rows)
            .map(|row| row.name.as_str())
            .collect();
        assert!(found.contains(&"New tab"), "{query}: {found:?}");
    }
}

#[test]
fn the_sheet_lists_the_copy_mode_but_not_the_keys_of_the_mode() {
    let groups = sheet(&linux_keys(&[]), Lang::EnUs);
    assert_eq!(row(&groups, "Copy mode").shortcuts, ["Ctrl+Shift+Y"]);
    let names = groups.iter().flat_map(|(_, rows)| rows);
    assert!(names.into_iter().all(|row| row.name != "Cursor left"));
}
