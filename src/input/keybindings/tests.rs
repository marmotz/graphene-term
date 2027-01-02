use super::*;

fn ch(s: &str) -> Key {
    Key::Character(s.into())
}

fn named(k: NamedKey) -> Key {
    Key::Named(k)
}

const NONE: ModifiersState = ModifiersState::empty();
const CTRL: ModifiersState = ModifiersState::CONTROL;
const SHIFT: ModifiersState = ModifiersState::SHIFT;
const ALT: ModifiersState = ModifiersState::ALT;

fn cs() -> ModifiersState {
    CTRL | SHIFT
}

fn csa() -> ModifiersState {
    CTRL | SHIFT | ALT
}

/// No physical key information, as for synthetic events.
const UNIDENTIFIED: PhysicalKey =
    PhysicalKey::Unidentified(winit::keyboard::NativeKeyCode::Unidentified);

fn digit_code(digit: u8) -> KeyCode {
    [
        KeyCode::Digit0,
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
    ][usize::from(digit)]
}

fn defaults() -> Keybindings {
    with(&[])
}

fn with(entries: &[(&str, &str)]) -> Keybindings {
    table(Platform::Linux, entries)
}

fn table(platform: Platform, entries: &[(&str, &str)]) -> Keybindings {
    Keybindings::for_platform(
        platform,
        &entries
            .iter()
            .map(|&(k, a)| (k.to_owned(), a.to_owned()))
            .collect(),
        &ModeTables::new(),
    )
}

fn action_for(bindings: &Keybindings, key: &Key, mods: ModifiersState) -> Option<Action> {
    bindings.action(key, UNIDENTIFIED, mods)
}

/// The key event a shortcut label names (`Ctrl+Shift+Left`, `Alt+3`).
fn event(label: &str) -> (Key, PhysicalKey, ModifiersState) {
    let shortcut = Shortcut::parse(label).expect(label);
    match shortcut.key {
        KeyId::Char(c) => (ch(&c.to_string()), UNIDENTIFIED, shortcut.mods),
        KeyId::Named(key) => (named(key), UNIDENTIFIED, shortcut.mods),
        KeyId::Digit(digit) => (
            ch(&digit.to_string()),
            PhysicalKey::Code(digit_code(digit)),
            shortcut.mods,
        ),
    }
}

#[test]
fn every_default_shortcut_triggers_its_action() {
    for (platform, table_of_platform) in
        [(Platform::Linux, DEFAULTS), (Platform::Mac, MAC_DEFAULTS)]
    {
        let bindings = table(platform, &[]);
        assert_eq!(bindings.platform(), platform);
        for &(label, action) in table_of_platform {
            let (key, physical, mods) = event(label);
            assert_eq!(
                bindings.action(&key, physical, mods),
                Some(action),
                "{platform:?} {label}"
            );
        }
    }
}

#[test]
fn labels_are_the_first_default_shortcut() {
    let bindings = defaults();
    let actions = Action::ALL
        .into_iter()
        .chain([Action::CommandPalette, Action::Snippets])
        .chain((1..=9).map(Action::GoToTab));
    for action in actions {
        let Some(label) = bindings.label(action) else {
            assert!(
                matches!(
                    action,
                    Action::EqualisePanes
                        | Action::SelectAllBlocks
                        | Action::ClearBlockSelection
                        | Action::RerunBlock
                        | Action::CompareBlocks
                        | Action::ComparePrevious
                        | Action::MarkForCompare
                        | Action::CompareWithMarked
                        | Action::SshReconnect
                        | Action::WatchBlock
                        | Action::StopWatch
                        | Action::DetachPane
                        | Action::TogglePanePrivate
                        | Action::OpenHistory
                        | Action::ToggleTabPrivate
                        | Action::RenameTab
                        | Action::TabColor(_)
                        | Action::TabIcon(_)
                        | Action::NewTabGroup
                        | Action::RemoveTabFromGroup
                        | Action::RenameTabGroup
                        | Action::CollapseTabGroup
                        | Action::UngroupTabs
                        | Action::TabGroupColor(_)
                        | Action::CopyMove(_)
                        | Action::CopySelect(_)
                        | Action::CopyExtend(_)
                        | Action::NameBookmark
                        | Action::ListBookmarks
                        | Action::AssistantExplain
                        | Action::AssistantFix
                        | Action::AssistantSuggest
                        | Action::CreateTrigger
                        | Action::ShowWelcome
                        | Action::ShowOnboarding
                        | Action::Changelog
                        | Action::QuitQuickTerminal
                        | Action::Restart
                        | Action::TogglePresentationMode
                        | Action::ScrollLineUp
                        | Action::ScrollLineDown
                        | Action::MoveTabLeft
                        | Action::MoveTabRight
                        | Action::MoveTabToNewWindow
                        | Action::MoveTabToWindow
                ),
                "{action:?} has no label"
            );
            continue;
        };
        let first = DEFAULTS
            .iter()
            .find(|&&(_, a)| a == action)
            .map(|(l, _)| *l);
        assert_eq!(Some(label.as_str()), first, "{action:?}");
    }
    assert_eq!(bindings.label(Action::GoToTab(10)), None);
    assert_eq!(
        bindings.label(Action::FontSizeIncrease).as_deref(),
        Some("Ctrl+=")
    );
    assert_eq!(
        bindings
            .label(Action::FocusPane(Direction::Left))
            .as_deref(),
        Some("Ctrl+Shift+Left")
    );
}

#[test]
fn ctrl_shift_question_mark_shows_the_shortcuts_in_qwerty_and_azerty() {
    let bindings = defaults();
    // QWERTY: `?` is `Shift+/`.
    assert_eq!(
        bindings.action(&ch("?"), PhysicalKey::Code(KeyCode::Slash), cs()),
        Some(Action::ShowShortcuts)
    );
    // AZERTY: `?` is `Shift+,`, on the physical M key.
    assert_eq!(
        bindings.action(&ch("?"), PhysicalKey::Code(KeyCode::KeyM), cs()),
        Some(Action::ShowShortcuts)
    );
    // Without Shift, the key types `/` or `,`: another shortcut.
    assert_eq!(
        bindings.action(&ch("/"), PhysicalKey::Code(KeyCode::Slash), CTRL),
        None
    );
    assert_eq!(
        bindings.label(Action::ShowShortcuts).as_deref(),
        Some("Ctrl+?")
    );
    assert_eq!(
        Shortcut::parse("Ctrl+Shift+?"),
        Shortcut::parse("Ctrl+?"),
        "Shift is dropped for a symbol"
    );
}

#[test]
fn no_default_shortcut_is_bound_twice() {
    let mut seen = HashMap::new();
    for &(label, action) in DEFAULTS {
        let shortcut = Shortcut::parse(label).expect(label);
        if let Some(other) = seen.insert(shortcut, (label, action)) {
            panic!("{label} ({action:?}) and {} ({:?})", other.0, other.1);
        }
    }
}

#[test]
fn the_rows_list_every_action_once_with_its_shortcuts() {
    let rows = with(&[("Alt+0", "go_to_tab_12"), ("Ctrl+Alt+C", "copy")]).rows();
    let actions: Vec<Action> = rows.iter().map(|(action, _)| *action).collect();
    assert_eq!(&actions[..Action::ALL.len()], &Action::ALL);
    assert_eq!(actions[Action::ALL.len()], Action::CommandPalette);
    assert_eq!(actions[Action::ALL.len() + 1], Action::Snippets);
    assert!(actions.contains(&Action::GoToTab(9)));
    assert_eq!(actions.last(), Some(&Action::GoToTab(12)));
    let mut unique = actions.clone();
    unique.sort_by_key(|action| action.id());
    unique.dedup();
    assert_eq!(unique.len(), actions.len());
    let copy = &rows
        .iter()
        .find(|(action, _)| *action == Action::Copy)
        .unwrap()
        .1;
    let labels: Vec<String> = copy
        .iter()
        .map(|shortcut| shortcut.label_on(Platform::current()))
        .collect();
    assert_eq!(labels, ["Ctrl+Shift+C", "Copy", "Ctrl+Alt+C"]);
}

#[test]
fn window_actions_have_the_shortcut_of_the_platform() {
    for (linux, mac_key, id, action) in [
        (
            (ch("N"), cs()),
            (ch("n"), SUPER),
            "new_window",
            Action::NewWindow,
        ),
        (
            (named(NamedKey::F11), NONE),
            (ch("f"), CTRL | SUPER),
            "toggle_fullscreen",
            Action::ToggleFullscreen,
        ),
        (
            (ch("u"), CTRL | ALT),
            (ch("t"), SUPER | SHIFT),
            "reopen_closed",
            Action::ReopenClosed,
        ),
    ] {
        assert_eq!(
            action_for(&defaults(), &linux.0, linux.1),
            Some(action),
            "{id}"
        );
        assert_eq!(
            action_for(&mac(), &mac_key.0, mac_key.1),
            Some(action),
            "{id}"
        );
        assert_eq!(
            Action::from_id(id),
            Some(action),
            "bound in keybindings.toml"
        );
    }
}

#[test]
fn app_actions() {
    let bindings = defaults();
    let get = |key: &Key, mods| action_for(&bindings, key, mods);
    assert_eq!(get(&ch("C"), cs()), Some(Action::Copy));
    assert_eq!(get(&ch("V"), cs()), Some(Action::Paste));
    assert_eq!(get(&ch("c"), CTRL), None);
    assert_eq!(
        get(&named(NamedKey::PageUp), SHIFT),
        Some(Action::ScrollPageUp)
    );
    assert_eq!(get(&named(NamedKey::PageUp), NONE), None);
    assert_eq!(get(&ch("="), CTRL), Some(Action::FontSizeIncrease));
    assert_eq!(get(&ch("+"), CTRL), Some(Action::FontSizeIncrease));
    assert_eq!(get(&ch("-"), CTRL), Some(Action::FontSizeDecrease));
    assert_eq!(get(&ch("0"), CTRL), Some(Action::FontSizeReset));
    assert_eq!(
        bindings.label(Action::FontSizeResetAll).as_deref(),
        Some("Ctrl+Shift+0")
    );
    assert_eq!(get(&named(NamedKey::Insert), SHIFT), Some(Action::Paste));
    assert_eq!(get(&named(NamedKey::Paste), NONE), Some(Action::Paste));
    assert_eq!(get(&named(NamedKey::Copy), NONE), Some(Action::Copy));
    assert_eq!(get(&ch("P"), cs()), Some(Action::CommandPalette));
    assert_eq!(get(&ch("p"), cs()), Some(Action::CommandPalette));
    assert_eq!(get(&ch("S"), cs()), Some(Action::Snippets));
    assert_eq!(get(&ch("s"), cs()), Some(Action::Snippets));
    assert_eq!(get(&ch(","), CTRL), Some(Action::OpenSettings));
    assert_eq!(
        bindings.label(Action::OpenSettings).as_deref(),
        Some("Ctrl+,")
    );
    assert_eq!(get(&named(NamedKey::F1), cs()), Some(Action::ToggleHelp));
    assert_eq!(get(&named(NamedKey::F1), NONE), None);
    assert_eq!(
        bindings.label(Action::ToggleHelp).as_deref(),
        Some("Ctrl+Shift+F1")
    );
    assert_eq!(
        bindings.label(Action::CloseTab).as_deref(),
        Some("Ctrl+Alt+W")
    );
    assert_eq!(
        bindings.label(Action::Quit).as_deref(),
        Some("Ctrl+Shift+Q")
    );
}

#[test]
fn block_actions() {
    let bindings = defaults();
    let get = |key: &Key, mods| action_for(&bindings, key, mods);
    assert_eq!(
        get(&named(NamedKey::PageUp), cs()),
        Some(Action::PreviousBlock)
    );
    assert_eq!(
        get(&named(NamedKey::PageDown), cs()),
        Some(Action::NextBlock)
    );
    assert_eq!(get(&ch("C"), csa()), Some(Action::CopyCommand));
    assert_eq!(get(&ch("c"), csa()), Some(Action::CopyCommand));
    assert_eq!(get(&ch("O"), csa()), Some(Action::CopyOutput));
    assert_eq!(get(&ch("Z"), cs()), Some(Action::ToggleFold));
    assert_eq!(get(&ch("z"), cs()), Some(Action::ToggleFold));
    assert_eq!(get(&ch("Z"), csa()), Some(Action::ToggleFoldAll));
    assert_eq!(get(&ch("m"), cs()), Some(Action::ToggleBookmark));
    assert_eq!(get(&ch("J"), cs()), Some(Action::ToggleStructuredView));
    assert_eq!(get(&ch("l"), cs()), Some(Action::ToggleFilter));
    assert_eq!(
        get(&named(NamedKey::PageUp), CTRL | ALT),
        Some(Action::PreviousBookmark)
    );
    assert_eq!(
        get(&named(NamedKey::PageDown), CTRL | ALT),
        Some(Action::NextBookmark)
    );
    assert_eq!(get(&ch("z"), CTRL), None);
    // The search bar took Ctrl+Shift+F from the folding.
    assert_eq!(get(&ch("F"), cs()), Some(Action::OpenSearch));
    assert_eq!(get(&ch("f"), cs()), Some(Action::OpenSearch));
    assert_eq!(get(&ch("F"), csa()), None);
    assert_eq!(get(&ch("f"), CTRL), None);
    assert_eq!(get(&ch("V"), csa()), None);
    assert_eq!(get(&named(NamedKey::PageUp), ALT), None);
}

#[test]
fn pane_actions() {
    let bindings = defaults();
    let get = |key: &Key, mods| action_for(&bindings, key, mods);
    for (letter, action) in [
        ("E", Action::SplitRight),
        ("O", Action::SplitDown),
        ("W", Action::ClosePane),
        ("X", Action::ToggleZoom),
    ] {
        assert_eq!(get(&ch(letter), cs()), Some(action), "{letter}");
        assert_eq!(
            get(&ch(&letter.to_lowercase()), cs()),
            Some(action),
            "{letter}"
        );
        assert_eq!(get(&ch(letter), CTRL), None, "{letter}");
    }
    for (key, direction) in [
        (NamedKey::ArrowLeft, Direction::Left),
        (NamedKey::ArrowRight, Direction::Right),
        (NamedKey::ArrowUp, Direction::Up),
        (NamedKey::ArrowDown, Direction::Down),
    ] {
        assert_eq!(get(&named(key), cs()), Some(Action::FocusPane(direction)));
        assert_eq!(get(&named(key), csa()), Some(Action::ResizePane(direction)));
        assert_eq!(get(&named(key), CTRL), None);
    }
    assert_eq!(get(&ch("B"), cs()), Some(Action::ToggleBroadcastAll));
    assert_eq!(get(&named(NamedKey::Tab), CTRL), Some(Action::NextPane));
    assert_eq!(get(&named(NamedKey::Tab), cs()), Some(Action::PreviousPane));
    assert_eq!(
        get(&named(NamedKey::PageUp), csa()),
        Some(Action::ResizePane(Direction::Up))
    );
    assert_eq!(
        get(&named(NamedKey::PageDown), csa()),
        Some(Action::ResizePane(Direction::Down))
    );
}

#[test]
fn tab_actions() {
    let bindings = defaults();
    let get = |key: &Key, mods| action_for(&bindings, key, mods);
    assert_eq!(get(&ch("T"), cs()), Some(Action::NewTab));
    assert_eq!(get(&named(NamedKey::PageDown), CTRL), Some(Action::NextTab));
    assert_eq!(
        get(&named(NamedKey::PageUp), CTRL),
        Some(Action::PreviousTab)
    );
    assert_eq!(get(&named(NamedKey::Tab), NONE), None);
    // Ctrl+Tab now moves between panes, not tabs.
    assert_ne!(get(&named(NamedKey::Tab), CTRL), Some(Action::NextTab));
    assert_ne!(get(&named(NamedKey::Tab), cs()), Some(Action::PreviousTab));
}

#[test]
fn alt_digits_go_to_a_tab_by_their_physical_key() {
    let bindings = defaults();
    for number in 1..=9 {
        let physical = PhysicalKey::Code(digit_code(number));
        assert_eq!(
            bindings.action(&ch(&number.to_string()), physical, ALT),
            Some(Action::GoToTab(number))
        );
    }
    // AZERTY: the Digit1 key types `&` without Shift.
    let digit1 = PhysicalKey::Code(KeyCode::Digit1);
    assert_eq!(
        bindings.action(&ch("&"), digit1, ALT),
        Some(Action::GoToTab(1))
    );
    // Digit0, other modifiers and the logical digit alone are not tab shortcuts.
    let digit0 = PhysicalKey::Code(KeyCode::Digit0);
    assert_eq!(bindings.action(&ch("0"), digit0, ALT), None);
    assert_eq!(bindings.action(&ch("1"), digit1, ALT | CTRL), None);
    assert_eq!(action_for(&bindings, &ch("1"), ALT), None);
}

#[test]
fn ctrl_shift_0_resets_every_pane_by_its_physical_key() {
    let bindings = defaults();
    let digit0 = PhysicalKey::Code(KeyCode::Digit0);
    // US layout: Shift+0 types `)`.
    assert_eq!(
        bindings.action(&ch(")"), digit0, cs()),
        Some(Action::FontSizeResetAll)
    );
    // AZERTY: Shift on the Digit0 key types `0`.
    assert_eq!(
        bindings.action(&ch("0"), digit0, cs()),
        Some(Action::FontSizeResetAll)
    );
    assert_eq!(
        bindings.action(&ch("0"), digit0, CTRL),
        Some(Action::FontSizeReset)
    );
    // The keypad 0, with Num Lock (`0`) or without (`Insert`).
    let numpad0 = PhysicalKey::Code(KeyCode::Numpad0);
    assert_eq!(
        bindings.action(&ch("0"), numpad0, cs()),
        Some(Action::FontSizeResetAll)
    );
    assert_eq!(
        bindings.action(&named(NamedKey::Insert), numpad0, cs()),
        Some(Action::FontSizeResetAll)
    );
}

#[test]
fn ctrl_digit_falls_back_on_the_physical_key() {
    let bindings = defaults();
    // AZERTY: the Digit0 key types `à` without Shift.
    let digit0 = PhysicalKey::Code(KeyCode::Digit0);
    assert_eq!(
        bindings.action(&ch("à"), digit0, CTRL),
        Some(Action::FontSizeReset)
    );
    // The typed character wins: AZERTY's Digit6 key types `-`.
    assert_eq!(
        bindings.action(&ch("-"), PhysicalKey::Code(KeyCode::Digit6), CTRL),
        Some(Action::FontSizeDecrease)
    );
    assert_eq!(bindings.action(&ch("à"), digit0, NONE), None);
}

#[test]
fn letters_fall_back_on_the_physical_key() {
    let bindings = defaults();
    let cyrillic = ch("У");
    assert_eq!(
        bindings.action(&cyrillic, PhysicalKey::Code(KeyCode::KeyE), cs()),
        Some(Action::SplitRight)
    );
    // The typed letter wins over its physical place (AZERTY: the typed letter on the W key).
    assert_eq!(
        bindings.action(&ch("X"), PhysicalKey::Code(KeyCode::KeyW), cs()),
        Some(Action::ToggleZoom)
    );
    assert_eq!(action_for(&bindings, &cyrillic, cs()), None);
}

#[test]
fn unmapped_ctrl_shift_letters_stay_with_the_shell() {
    let bindings = defaults();
    for letter in ["D", "G"] {
        assert_eq!(action_for(&bindings, &ch(letter), cs()), None, "{letter}");
    }
}

#[test]
fn the_assistant_keys_stay_with_the_shell_while_it_is_off() {
    let mut config = Config::default();
    // `Cmd+Shift+A` or `Ctrl+Shift+A`: the table of a window follows the build.
    let mods = match Platform::current() {
        Platform::Linux => cs(),
        Platform::Mac => ModifiersState::SUPER | SHIFT,
    };
    let off = Keybindings::for_window(&config);
    assert_eq!(action_for(&off, &ch("A"), mods), None);
    assert!(off.rows().iter().all(|(action, _)| !action.is_assistant()));
    config.ai.enabled = true;
    let on = Keybindings::for_window(&config);
    assert_eq!(
        action_for(&on, &ch("A"), mods),
        Some(Action::ToggleAssistant)
    );
    assert!(on.rows().iter().any(|(action, _)| action.is_assistant()));
}

#[test]
fn shift_is_ignored_for_symbols_but_not_for_letters() {
    let bindings = defaults();
    // US layout: `+` is Shift+=.
    assert_eq!(
        action_for(&bindings, &ch("+"), cs()),
        Some(Action::FontSizeIncrease)
    );
    assert_eq!(
        action_for(&bindings, &ch("_"), cs()),
        Some(Action::FontSizeDecrease)
    );
    // `Ctrl+C` is not `Ctrl+Shift+C`.
    assert_eq!(action_for(&bindings, &ch("C"), CTRL), None);
    // A symbol bound with Shift is stored without it.
    let bindings = with(&[("Ctrl+Shift+!", "new_tab")]);
    assert_eq!(action_for(&bindings, &ch("!"), cs()), Some(Action::NewTab));
    assert_eq!(action_for(&bindings, &ch("!"), CTRL), Some(Action::NewTab));
    assert_eq!(bindings.label(Action::NewTab).as_deref(), Some("Ctrl+!"));
}

#[test]
fn a_configured_shortcut_remaps_an_action() {
    let bindings = with(&[("Ctrl+Alt+T", "new_tab"), ("ctrl+shift+c", "paste")]);
    let get = |key: &Key, mods| action_for(&bindings, key, mods);
    assert_eq!(get(&ch("t"), CTRL | ALT), Some(Action::NewTab));
    assert_eq!(get(&ch("C"), cs()), Some(Action::Paste));
    // The default key of the action still works; the label shows the configured one.
    assert_eq!(get(&ch("T"), cs()), Some(Action::NewTab));
    assert_eq!(
        bindings.label(Action::NewTab).as_deref(),
        Some("Ctrl+Alt+T")
    );
    // Copy lost its first shortcut: the next one is shown.
    assert_eq!(bindings.label(Action::Copy).as_deref(), Some("Copy"));
    // An action without default key gets one.
    let bindings = with(&[("F7", "equalise_panes"), ("Alt+0", "go_to_tab_10")]);
    assert_eq!(
        action_for(&bindings, &named(NamedKey::F7), NONE),
        Some(Action::EqualisePanes)
    );
    assert_eq!(
        bindings.action(&ch("0"), PhysicalKey::Code(KeyCode::Digit0), ALT),
        Some(Action::GoToTab(10))
    );
    assert_eq!(
        bindings.label(Action::GoToTab(10)).as_deref(),
        Some("Alt+0")
    );
}

#[test]
fn none_gives_the_key_back_to_the_shell() {
    let bindings = with(&[("Shift+PageUp", "none"), ("Ctrl+Shift+C", "none")]);
    assert_eq!(action_for(&bindings, &named(NamedKey::PageUp), SHIFT), None);
    assert_eq!(bindings.label(Action::ScrollPageUp), None);
    assert_eq!(action_for(&bindings, &ch("C"), cs()), None);
    assert_eq!(bindings.label(Action::Copy).as_deref(), Some("Copy"));
    // Removing a key that has no action is harmless.
    let bindings = with(&[("Ctrl+Shift+G", "none")]);
    assert_eq!(action_for(&bindings, &ch("G"), cs()), None);
}

#[test]
fn invalid_entries_are_skipped() {
    let bindings = with(&[("Ctrl+Hyper+T", "new_tab"), ("Ctrl+T", "not_an_action")]);
    assert_eq!(action_for(&bindings, &ch("t"), CTRL), None);
    assert_eq!(action_for(&bindings, &ch("T"), cs()), Some(Action::NewTab));
}

#[test]
fn shortcut_syntax() {
    let parse = |text| Shortcut::parse(text).map(|s| s.label_on(Platform::Linux));
    assert_eq!(parse("Ctrl+Shift+c").as_deref(), Ok("Ctrl+Shift+C"));
    assert_eq!(parse("shift+ctrl+C").as_deref(), Ok("Ctrl+Shift+C"));
    assert_eq!(parse("Super+Enter").as_deref(), Ok("Super+Enter"));
    assert_eq!(parse("Ctrl+pageup").as_deref(), Ok("Ctrl+PageUp"));
    assert_eq!(parse("Ctrl+ArrowLeft").as_deref(), Ok("Ctrl+Left"));
    assert_eq!(parse("F5").as_deref(), Ok("F5"));
    assert_eq!(parse("Ctrl++").as_deref(), Ok("Ctrl++"));
    assert_eq!(parse("+").as_deref(), Ok("+"));
    assert_eq!(parse("Ctrl+ ").as_deref(), Ok("Ctrl+Space"));
    assert_eq!(parse("Alt+3").as_deref(), Ok("Alt+3"));
    assert_eq!(parse("Ctrl+é").as_deref(), Ok("Ctrl+É"));
    assert_eq!(
        parse("Ctrl+Hyper+C"),
        Err(ValueError::UnknownModifier {
            modifier: "Hyper".into(),
            shortcut: "Ctrl+Hyper+C".into(),
        })
    );
    assert_eq!(
        parse("Ctrl+PgUp"),
        Err(ValueError::UnknownKeyName {
            key: "PgUp".into(),
            shortcut: "Ctrl+PgUp".into(),
        })
    );
    assert_eq!(parse("Ctrl+"), Err(ValueError::MissingKey("Ctrl+".into())));
    assert_eq!(parse(""), Err(ValueError::MissingKey(String::new())));
    assert!(parse("Ctrl++C").is_err());
}

/// The shortcut of an event, checked to trigger the action it is bound to.
fn captured(key: &Key, physical: PhysicalKey, mods: ModifiersState) -> Option<String> {
    let shortcut = Shortcut::from_event(key, physical, mods)?;
    let label = shortcut.label();
    assert_eq!(Shortcut::parse(&label), Ok(shortcut), "{label}");
    let bindings = with(&[(label.as_str(), "new_tab")]);
    assert_eq!(
        bindings.action(key, physical, mods),
        Some(Action::NewTab),
        "{label}"
    );
    Some(label)
}

#[test]
fn from_event_is_the_inverse_of_action() {
    let code = |code| PhysicalKey::Code(code);
    assert_eq!(
        captured(&ch("C"), code(KeyCode::KeyC), cs()).as_deref(),
        Some("Ctrl+Shift+C")
    );
    assert_eq!(
        captured(&ch("t"), code(KeyCode::KeyT), CTRL | ALT).as_deref(),
        Some("Ctrl+Alt+T")
    );
    // AZERTY: the letter typed, not its physical place.
    assert_eq!(
        captured(&ch("z"), code(KeyCode::KeyW), cs()).as_deref(),
        Some("Ctrl+Shift+Z")
    );
    // A non-Latin layout: the physical letter key.
    assert_eq!(
        captured(&ch("У"), code(KeyCode::KeyE), cs()).as_deref(),
        Some("Ctrl+Shift+E")
    );
    assert_eq!(
        captured(&ch("é"), code(KeyCode::Digit2), CTRL).as_deref(),
        Some("Ctrl+É")
    );
    assert_eq!(
        captured(&named(NamedKey::PageUp), UNIDENTIFIED, SHIFT).as_deref(),
        Some("Shift+PageUp")
    );
    assert_eq!(
        captured(&named(NamedKey::F5), UNIDENTIFIED, NONE).as_deref(),
        Some("F5")
    );
    assert_eq!(
        captured(&named(NamedKey::ArrowLeft), UNIDENTIFIED, csa()).as_deref(),
        Some("Ctrl+Shift+Alt+Left")
    );
    // US layout: `+` is Shift+=, written without Shift.
    assert_eq!(
        captured(&ch("+"), code(KeyCode::Equal), cs()).as_deref(),
        Some("Ctrl++")
    );
    assert_eq!(
        captured(&ch(","), code(KeyCode::Comma), CTRL).as_deref(),
        Some("Ctrl+,")
    );
    // AZERTY: the Digit1 key types `&`; with Alt it is the digit.
    assert_eq!(
        captured(&ch("&"), code(KeyCode::Digit1), ALT).as_deref(),
        Some("Alt+1")
    );
    assert_eq!(
        captured(&ch("1"), code(KeyCode::Digit1), ALT | CTRL).as_deref(),
        Some("Ctrl+Alt+1")
    );
    assert_eq!(
        captured(&ch("1"), code(KeyCode::Digit1), CTRL).as_deref(),
        Some("Ctrl+1")
    );
    // US layout: Ctrl+Shift on the Digit0 key is the digit, not `)`.
    assert_eq!(
        captured(&ch(")"), code(KeyCode::Digit0), cs()).as_deref(),
        Some("Ctrl+Shift+0")
    );
    // Ctrl+Shift on the keypad 0 is the same digit.
    assert_eq!(
        captured(&ch("0"), code(KeyCode::Numpad0), cs()).as_deref(),
        Some("Ctrl+Shift+0")
    );
    assert_eq!(
        captured(&named(NamedKey::Insert), code(KeyCode::Numpad0), cs()).as_deref(),
        Some("Ctrl+Shift+0")
    );
}

#[test]
fn from_event_rejects_keys_a_shortcut_cannot_name() {
    for key in [
        NamedKey::Shift,
        NamedKey::Control,
        NamedKey::Alt,
        NamedKey::Super,
        NamedKey::CapsLock,
    ] {
        assert_eq!(
            Shortcut::from_event(&named(key), UNIDENTIFIED, CTRL),
            None,
            "{key:?}"
        );
    }
    // A digit with Alt off the digit row is never matched.
    assert_eq!(
        Shortcut::from_event(&ch("1"), PhysicalKey::Code(KeyCode::Numpad1), ALT),
        None
    );
    // No single character and no letter key.
    assert_eq!(Shortcut::from_event(&ch("ab"), UNIDENTIFIED, CTRL), None);
    assert_eq!(
        Shortcut::from_event(&Key::Dead(None), UNIDENTIFIED, CTRL),
        None
    );
    // A composed text on a letter key: the physical letter.
    assert_eq!(
        Shortcut::from_event(&ch("ab"), PhysicalKey::Code(KeyCode::KeyA), CTRL)
            .map(|s| s.label())
            .as_deref(),
        Some("Ctrl+A")
    );
}

#[test]
fn shortcuts_of_an_action_are_listed_configured_first() {
    let shortcut = |label| Shortcut::parse(label).unwrap();
    let labels = |bindings: &Keybindings, action| -> Vec<String> {
        bindings
            .shortcuts(action)
            .into_iter()
            .map(|s| s.label_on(Platform::current()))
            .collect()
    };
    let bindings = defaults();
    assert_eq!(labels(&bindings, Action::Copy), ["Ctrl+Shift+C", "Copy"]);
    assert!(labels(&bindings, Action::EqualisePanes).is_empty());
    let bindings = with(&[
        ("Ctrl+Alt+C", "copy"),
        ("Copy", "none"),
        ("ctrl+shift+c", "copy"),
        ("Ctrl+Shift+V", "copy"),
    ]);
    assert_eq!(
        labels(&bindings, Action::Copy),
        // The default first, then the file's keys in order: lowercase keys come last.
        ["Ctrl+Shift+C", "Ctrl+Alt+C", "Ctrl+Shift+V"]
    );
    assert_eq!(labels(&bindings, Action::Paste), ["Shift+Insert", "Paste"]);
    assert_eq!(
        bindings.bound(&shortcut("Ctrl+Shift+V").into()),
        Some(Action::Copy.into())
    );
    assert_eq!(bindings.bound(&shortcut("Copy").into()), None);
    assert_eq!(
        default_action(Platform::Linux, shortcut("Copy")),
        Some(Action::Copy)
    );
    assert_eq!(
        default_action(Platform::Linux, shortcut("Ctrl+Alt+C")),
        None
    );
}

#[test]
fn binding_syntax() {
    assert_eq!(
        parse_binding("Ctrl+T", "new_tab").map(|(_, a)| a),
        Ok(Some(Target::Binding(Action::NewTab.into())))
    );
    assert_eq!(parse_binding("Ctrl+T", "none").map(|(_, a)| a), Ok(None));
    assert_eq!(
        parse_binding("Ctrl+T", "not_an_action"),
        Err(ValueError::UnknownAction("not_an_action".into()))
    );
    assert!(parse_binding("Hyper+T", "copy").is_err());
}

#[test]
fn launch_ids_round_trip_and_keep_the_name() {
    for launch in Launch::all(&["work".to_owned()], &["dev:2".to_owned()]) {
        assert_eq!(Launch::from_id(&launch.id()), Some(launch.clone()));
    }
    assert_eq!(
        Binding::from_id("open_layout:a:b"),
        Some(Binding::Launch(Launch::OpenLayout("a:b".into())))
    );
    assert_eq!(
        Binding::from_id("new_tab"),
        Some(Binding::Action(Action::NewTab))
    );
    for id in ["open_layout:", "open_layout", "close_layout:dev", "nope"] {
        assert_eq!(Binding::from_id(id), None, "{id}");
    }
}

#[test]
fn a_shortcut_can_launch_a_profile_that_has_no_file() {
    let config = BTreeMap::from([("Ctrl+Alt+W".to_owned(), "new_tab_profile:work".to_owned())]);
    let keys = Keybindings::for_platform(Platform::Linux, &config, &Default::default());
    let shortcut = Shortcut::parse("Ctrl+Alt+W").unwrap();
    let launch = Launch::NewTab("work".into());
    assert_eq!(keys.bound(&shortcut.into()), Some(launch.clone().into()));
    assert_eq!(keys.label(launch.clone()).as_deref(), Some("Ctrl+Alt+W"));
    // Kept in the list without a file, and never taken for an action.
    let rows = keys.launch_rows(&[], &[]);
    assert!(rows.contains(&(launch, vec![shortcut.into()])));
    assert!(
        !keys
            .rows()
            .iter()
            .any(|(_, keys)| keys.contains(&shortcut.into()))
    );
}

fn modes_of(tables: &[(&str, &[(&str, &str)])]) -> ModeTables {
    tables
        .iter()
        .map(|&(name, keys)| {
            let keys = keys
                .iter()
                .map(|&(k, v)| (k.to_owned(), v.to_owned()))
                .collect();
            (name.to_owned(), keys)
        })
        .collect()
}

fn entries(list: &[(&str, &str)]) -> BTreeMap<String, String> {
    list.iter()
        .map(|&(k, v)| (k.to_owned(), v.to_owned()))
        .collect()
}

fn press(keys: &Keybindings, pending: &[&str], label: &str) -> Step {
    let pending: Vec<Shortcut> = pending
        .iter()
        .map(|k| Shortcut::parse(k).expect(k))
        .collect();
    let (key, physical, mods) = event(label);
    keys.step(&pending, &key, physical, mods)
}

fn run(action: Action) -> Step {
    Step::Run(Command::Binding(action.into()))
}

fn reasons(rejected: &[Rejected]) -> Vec<(String, ValueError)> {
    rejected
        .iter()
        .map(|r| (r.path.join("/"), r.reason.clone()))
        .collect()
}

#[test]
fn a_sequence_is_split_on_spaces_and_labelled_with_one() {
    let sequence = KeySequence::parse("ctrl+a   v").unwrap();
    assert_eq!(sequence.keys().len(), 2);
    assert_eq!(sequence.label_on(Platform::current()), "Ctrl+A V");
    assert_eq!(
        KeySequence::parse(" ")
            .unwrap()
            .label_on(Platform::current()),
        "Space"
    );
    assert_eq!(
        KeySequence::parse("Ctrl+ ")
            .unwrap()
            .label_on(Platform::current()),
        "Ctrl+Space"
    );
    assert_eq!(
        KeySequence::parse("Escape")
            .unwrap()
            .label_on(Platform::current()),
        "Escape"
    );
    assert_eq!(
        KeySequence::parse("Ctrl+A Escape"),
        Err(ValueError::EscapeReserved)
    );
    assert!(KeySequence::parse("Ctrl+A Nope").is_err());
}

#[test]
fn a_sequence_of_three_keys_is_stepped_through() {
    let keys = with(&[("Ctrl+A W V", "split_right")]);
    let ctrl_a = Shortcut::parse("Ctrl+A").unwrap();
    assert_eq!(press(&keys, &[], "Ctrl+A"), Step::Pending(ctrl_a));
    assert_eq!(
        press(&keys, &["Ctrl+A"], "W"),
        Step::Pending(Shortcut::parse("W").unwrap())
    );
    assert_eq!(press(&keys, &["Ctrl+A", "W"], "V"), run(Action::SplitRight));
    assert_eq!(press(&keys, &["Ctrl+A"], "Z"), Step::None);
    assert_eq!(press(&keys, &["Z"], "V"), Step::None);
    // The start of a sequence is no shortcut of its own.
    assert_eq!(action_for(&keys, &ch("a"), CTRL), None);
    assert_eq!(
        keys.label(Action::SplitRight).as_deref(),
        Some("Ctrl+A W V")
    );
    assert_eq!(keys.shortcuts(Action::SplitRight).len(), 2);
}

#[test]
fn a_key_of_a_sequence_uses_the_layout_fallbacks() {
    let keys = with(&[("Ctrl+A V", "split_right")]);
    let pending = [Shortcut::parse("Ctrl+A").unwrap()];
    // Cyrillic layout: the physical V key.
    assert_eq!(
        keys.step(&pending, &ch("м"), PhysicalKey::Code(KeyCode::KeyV), NONE),
        run(Action::SplitRight)
    );
}

#[test]
fn a_conflicting_prefix_refuses_the_longer_entry() {
    for list in [
        // A default shortcut that would become a prefix.
        vec![("Ctrl+Shift+T X", "close_tab")],
        // Two entries of the file, in both orders of the keys.
        vec![("Ctrl+A", "copy"), ("Ctrl+A V", "paste")],
        vec![("Ctrl+A V W", "paste"), ("Ctrl+A V", "copy")],
    ] {
        let (_, rejected) =
            Keybindings::build_for(Platform::Linux, &entries(&list), &ModeTables::new());
        assert_eq!(rejected.len(), 1, "{list:?}");
        assert!(
            matches!(rejected[0].reason, ValueError::SequencePrefix(_)),
            "{list:?}"
        );
    }
    let (keys, rejected) = Keybindings::build_for(
        Platform::Linux,
        &entries(&[("Ctrl+Shift+T", "none"), ("Ctrl+Shift+T X", "close_tab")]),
        &ModeTables::new(),
    );
    assert!(rejected.is_empty());
    assert_eq!(
        keys.label(Action::CloseTab).as_deref(),
        Some("Ctrl+Shift+T X")
    );
}

#[test]
fn switch_mode_and_exit_mode_are_commands() {
    let (keys, rejected) = Keybindings::build(
        &entries(&[
            ("Ctrl+A R", "switch_mode:resize"),
            ("F7", "switch_mode:git"),
            ("F8", "exit_mode"),
            ("F9", "switch_mode:nope"),
        ]),
        &modes_of(&[(
            "git",
            &[("R", "switch_mode:resize"), ("S", "split_down, exit")],
        )]),
    );
    assert_eq!(
        reasons(&rejected),
        vec![(
            "keybindings/F9".to_owned(),
            ValueError::UnknownMode("nope".to_owned())
        )]
    );
    let resize = keys.mode_id("resize").unwrap();
    let git = keys.mode_id("git").unwrap();
    assert_eq!(
        press(&keys, &["Ctrl+A"], "R"),
        Step::Run(Command::SwitchMode(resize))
    );
    assert_eq!(press(&keys, &[], "F7"), Step::Run(Command::SwitchMode(git)));
    assert_eq!(press(&keys, &[], "F8"), Step::Run(Command::ExitMode));
    let binding = keys.mode_step(git, &ch("s"), UNIDENTIFIED, NONE).unwrap();
    assert_eq!(binding.command, Command::Binding(Action::SplitDown.into()));
    assert!(binding.exit);
    let binding = keys.mode_step(git, &ch("r"), UNIDENTIFIED, NONE).unwrap();
    assert_eq!(binding.command, Command::SwitchMode(resize));
    assert!(!binding.exit);
}

#[test]
fn the_shipped_modes_are_modified_entry_by_entry() {
    let (keys, rejected) = Keybindings::build(
        &BTreeMap::new(),
        &modes_of(&[("resize", &[("H", "none"), ("Q", "exit_mode")])]),
    );
    assert!(rejected.is_empty());
    let resize = keys.mode_id("resize").unwrap();
    let step = |key: &str| keys.mode_step(resize, &ch(key), UNIDENTIFIED, NONE);
    assert_eq!(step("h"), None);
    assert_eq!(
        step("q").map(|b| b.command.clone()),
        Some(Command::ExitMode)
    );
    assert!(step("l").is_some());
    let names: Vec<_> = keys
        .modes()
        .map(|(_, mode)| (mode.name.as_str(), mode.builtin))
        .collect();
    assert_eq!(
        names,
        [
            ("resize", true),
            ("panes", true),
            ("tabs", true),
            ("scroll", true),
            ("copy", true)
        ]
    );
}

#[test]
fn every_shipped_mode_is_valid_and_keeps_its_order() {
    let (keys, rejected) = Keybindings::build(&BTreeMap::new(), &ModeTables::new());
    assert!(rejected.is_empty(), "{:?}", reasons(&rejected));
    for ((_, mode), (name, _)) in keys.modes().zip(DEFAULT_MODES) {
        assert_eq!(mode.name, *name);
        let listed: Vec<String> = mode.bindings().map(|(key, _)| key.label()).collect();
        let expected: Vec<String> = default_mode_entries(Platform::current(), name)
            .map(|(key, _)| key.to_owned())
            .collect();
        assert_eq!(listed, expected, "{name}");
    }
}

#[test]
fn a_digit_of_a_mode_is_found_on_an_azerty_digit_row() {
    let keys = defaults();
    let tabs = keys.mode_id("tabs").unwrap();
    let binding = keys.mode_step(tabs, &ch("&"), PhysicalKey::Code(KeyCode::Digit1), NONE);
    assert_eq!(
        binding.map(|b| b.command.clone()),
        Some(Command::Binding(Action::GoToTab(1).into()))
    );
}

#[test]
fn invalid_mode_entries_are_refused() {
    let (_, rejected) = Keybindings::build(
        &BTreeMap::new(),
        &modes_of(&[
            ("Bad Name", &[("A", "copy")]),
            ("git", &[("A B", "copy"), ("Escape", "copy"), ("C", "nope")]),
        ]),
    );
    let found = reasons(&rejected);
    assert_eq!(
        found,
        vec![
            ("modes/Bad Name".to_owned(), ValueError::ModeName),
            ("modes/git/A B".to_owned(), ValueError::SequenceInMode),
            (
                "modes/git/C".to_owned(),
                ValueError::UnknownAction("nope".to_owned())
            ),
            ("modes/git/Escape".to_owned(), ValueError::EscapeReserved),
        ]
    );
}

const SUPER: ModifiersState = ModifiersState::SUPER;

fn mac() -> Keybindings {
    table(Platform::Mac, &[])
}

/// A digit key typing `typed`, as on an AZERTY keyboard.
fn digit_key_press(
    bindings: &Keybindings,
    typed: &str,
    digit: u8,
    mods: ModifiersState,
) -> Option<Action> {
    bindings.action(&ch(typed), PhysicalKey::Code(digit_code(digit)), mods)
}

#[test]
fn both_tables_bind_the_same_actions() {
    let actions = |platform| {
        let mut ids: Vec<String> = super::defaults(platform)
            .map(|(_, action)| action.id())
            .collect();
        ids.sort();
        ids.dedup();
        ids
    };
    assert_eq!(actions(Platform::Mac), actions(Platform::Linux));
}

#[test]
fn mac_defaults_release_the_ctrl_shortcuts_to_the_program() {
    let bindings = mac();
    for label in [
        "Ctrl+Shift+C",
        "Ctrl+Shift+V",
        "Ctrl+Shift+T",
        "Ctrl+Shift+W",
        "Ctrl+,",
        "Ctrl+0",
        "Ctrl+PageDown",
        "Alt+1",
    ] {
        let (key, physical, mods) = event(label);
        assert_eq!(bindings.action(&key, physical, mods), None, "{label}");
    }
    // `Ctrl` stays only where iTerm2 and the Mac tabs use it.
    for (label, _) in MAC_DEFAULTS {
        if label.starts_with("Ctrl+") {
            assert!(label.contains("Cmd+") || label.ends_with("Tab"), "{label}");
        }
    }
}

#[test]
fn linux_defaults_do_not_answer_cmd() {
    let bindings = defaults();
    for label in ["Cmd+C", "Cmd+T", "Cmd+W", "Cmd+Q", "Cmd+1"] {
        let (key, physical, mods) = event(label);
        assert_eq!(bindings.action(&key, physical, mods), None, "{label}");
    }
}

#[test]
fn cmd_digits_are_read_on_the_digit_row() {
    let bindings = mac();
    assert_eq!(
        digit_key_press(&bindings, "&", 1, SUPER),
        Some(Action::GoToTab(1))
    );
    assert_eq!(
        digit_key_press(&bindings, "à", 0, SUPER),
        Some(Action::FontSizeReset)
    );
    assert_eq!(
        digit_key_press(&bindings, "0", 0, SUPER | SHIFT),
        Some(Action::FontSizeResetAll)
    );
}

#[test]
fn cmd_braces_change_tab_and_brackets_change_pane() {
    let bindings = mac();
    for (typed, mods, action) in [
        ("}", SUPER | SHIFT, Action::NextTab),
        ("{", SUPER | SHIFT, Action::PreviousTab),
        ("]", SUPER, Action::NextPane),
        ("[", SUPER, Action::PreviousPane),
    ] {
        assert_eq!(
            action_for(&bindings, &ch(typed), mods),
            Some(action),
            "{typed}"
        );
    }
}

#[test]
fn an_option_shortcut_matches_the_unmodified_key() {
    let bindings = mac();
    let (composed, plain) = (ch("ç"), ch("c"));
    let mods = SUPER | ALT;
    // The position alone would assume a US keyboard: the unmodified key comes first.
    let key = Platform::Mac.shortcut_key(&composed, &plain, mods);
    assert_eq!(
        bindings.action(key, PhysicalKey::Code(KeyCode::KeyC), mods),
        Some(Action::CopyCommand)
    );
}

#[test]
fn cmd_is_an_alias_of_super_on_every_platform() {
    for label in ["Cmd+Shift+T", "cmd+shift+t", "Super+Shift+T"] {
        assert_eq!(
            Shortcut::parse(label),
            Shortcut::parse("Super+Shift+T"),
            "{label}"
        );
    }
}

#[test]
fn super_is_written_cmd_on_mac() {
    let shortcut = Shortcut::parse("Super+Shift+Alt+Ctrl+T").unwrap();
    assert_eq!(shortcut.label_on(Platform::Mac), "Ctrl+Cmd+Shift+Alt+T");
    assert_eq!(shortcut.label_on(Platform::Linux), "Ctrl+Shift+Alt+Super+T");
    assert_eq!(
        Shortcut::parse(&shortcut.label_on(Platform::Mac)),
        Ok(shortcut)
    );
}

#[test]
fn the_user_can_put_ctrl_shortcuts_back_on_mac() {
    let bindings = table(
        Platform::Mac,
        &[("Ctrl+Shift+C", "copy"), ("Cmd+T", "none")],
    );
    assert_eq!(action_for(&bindings, &ch("C"), cs()), Some(Action::Copy));
    assert_eq!(action_for(&bindings, &ch("t"), SUPER), None);
}

#[test]
fn the_default_of_a_shortcut_depends_on_the_platform() {
    let copy = Shortcut::parse("Cmd+C").unwrap();
    assert_eq!(default_action(Platform::Mac, copy), Some(Action::Copy));
    assert_eq!(default_action(Platform::Linux, copy), None);
}

#[test]
fn a_shortcut_shows_mac_symbols_in_the_order_of_apple_and_its_file_form_off_mac() {
    let shown = |text: &str| Shortcut::parse(text).expect(text).display_on(Platform::Mac);
    assert_eq!(shown("Cmd+Shift+T"), "⇧⌘T");
    assert_eq!(shown("Cmd+Shift+Alt+Ctrl+K"), "⌃⌥⇧⌘K");
    assert_eq!(shown("Cmd+Alt+Left"), "⌥⌘←");
    assert_eq!(shown("Ctrl+Right"), "⌃→");
    assert_eq!(shown("Cmd+Shift+Up"), "⇧⌘↑");
    assert_eq!(shown("Cmd+Down"), "⌘↓");
    assert_eq!(shown("Cmd++"), "⌘+");
    assert_eq!(shown("Cmd+,"), "⌘,");
    assert_eq!(shown("Cmd+1"), "⌘1");
    assert_eq!(shown("Shift+PageUp"), "⇧PageUp");
    assert_eq!(shown("Ctrl+Tab"), "⌃Tab");
    assert_eq!(shown("F1"), "F1");
    for text in ["Ctrl+Shift+T", "Super+Left", "Alt+1", "Ctrl++"] {
        let shortcut = Shortcut::parse(text).expect(text);
        assert_eq!(shortcut.display_on(Platform::Linux), text);
    }
    // Each key of a sequence is shown.
    let sequence = KeySequence::parse("Cmd+K Shift+Left").unwrap();
    assert_eq!(sequence.display_on(Platform::Mac), "⌘K ⇧←");
    assert_eq!(sequence.display_on(Platform::Linux), "Super+K Shift+Left");
}

#[test]
fn the_mac_table_shows_symbols_to_the_palette_the_hints_and_the_menus() {
    let config = [("Cmd+K V".to_owned(), "paste".to_owned())].into();
    let keys = Keybindings::for_platform(Platform::Mac, &config, &Default::default());
    assert_eq!(keys.label(Action::NewTab).as_deref(), Some("⌘T"));
    let prefix = [Shortcut::parse("Cmd+K").unwrap()];
    let next: Vec<String> = keys
        .continuations(&prefix)
        .into_iter()
        .map(|(key, _)| key)
        .collect();
    assert_eq!(next, ["V"]);
}

#[test]
fn copy_mode_has_its_shortcut_on_each_platform() {
    for (platform, label) in [
        (Platform::Linux, "Ctrl+Shift+Y"),
        (Platform::Mac, "Cmd+Shift+Y"),
    ] {
        let shortcuts = table(platform, &[]).shortcuts(Action::CopyMode);
        let labels: Vec<String> = shortcuts.iter().map(|s| s.label_on(platform)).collect();
        assert_eq!(labels, [label]);
    }
}

#[test]
fn the_keys_of_the_copy_mode_move_its_cursor() {
    use crate::terminal::copy_mode::CopyMotion;
    let bindings = defaults();
    let mode = bindings.mode_id(COPY_MODE).expect("built in");
    let motion = |key: Key, mods| {
        let binding = bindings.mode_step(mode, &key, UNIDENTIFIED, mods)?;
        match binding.command {
            Command::Binding(Binding::Action(Action::CopyMove(motion))) => Some(motion),
            _ => None,
        }
    };
    for (key, expected) in [
        ("h", CopyMotion::Left),
        ("j", CopyMotion::Down),
        ("k", CopyMotion::Up),
        ("l", CopyMotion::Right),
        ("w", CopyMotion::WordNext),
        ("b", CopyMotion::WordPrevious),
        ("e", CopyMotion::WordEnd),
        ("0", CopyMotion::LineStart),
        ("g", CopyMotion::BlockStart),
    ] {
        assert_eq!(motion(ch(key), NONE), Some(expected), "{key}");
    }
    assert_eq!(motion(ch("G"), SHIFT), Some(CopyMotion::BlockEnd));
    assert_eq!(motion(ch("$"), SHIFT), Some(CopyMotion::LineEnd));
    assert_eq!(motion(ch("^"), SHIFT), Some(CopyMotion::FirstNonBlank));
    for (key, expected) in [
        (NamedKey::ArrowLeft, CopyMotion::Left),
        (NamedKey::ArrowRight, CopyMotion::Right),
        (NamedKey::ArrowUp, CopyMotion::Up),
        (NamedKey::ArrowDown, CopyMotion::Down),
        (NamedKey::Home, CopyMotion::LineStart),
        (NamedKey::End, CopyMotion::LineEnd),
        (NamedKey::PageUp, CopyMotion::PageUp),
        (NamedKey::PageDown, CopyMotion::PageDown),
    ] {
        assert_eq!(motion(named(key), NONE), Some(expected), "{key:?}");
    }
}

#[test]
fn the_keys_of_the_copy_mode_select_and_copy() {
    use crate::terminal::copy_mode::{CopyArrow, CopySelect};
    let bindings = defaults();
    let mode = bindings.mode_id(COPY_MODE).expect("built in");
    let bound = |key: Key, mods| {
        bindings
            .mode_step(mode, &key, UNIDENTIFIED, mods)
            .map(|binding| (binding.command.clone(), binding.exit))
    };
    let stays = |action| Some((Command::Binding(Binding::Action(action)), false));
    for (key, mods, kind) in [
        ("v", NONE, CopySelect::Chars),
        ("V", SHIFT, CopySelect::Lines),
        ("v", CTRL, CopySelect::Block),
    ] {
        assert_eq!(bound(ch(key), mods), stays(Action::CopySelect(kind)));
    }
    for (key, arrow) in [
        (NamedKey::ArrowLeft, CopyArrow::Left),
        (NamedKey::ArrowRight, CopyArrow::Right),
        (NamedKey::ArrowUp, CopyArrow::Up),
        (NamedKey::ArrowDown, CopyArrow::Down),
    ] {
        assert_eq!(bound(named(key), SHIFT), stays(Action::CopyExtend(arrow)));
    }
    for (key, action) in [
        ("[", Action::PreviousBlock),
        ("]", Action::NextBlock),
        ("z", Action::ToggleFold),
    ] {
        assert_eq!(bound(ch(key), NONE), stays(action), "{key}");
    }
    let copies = Some((Command::Binding(Binding::Action(Action::Copy)), true));
    assert_eq!(bound(ch("y"), NONE), copies);
    assert_eq!(bound(named(NamedKey::Enter), NONE), copies);
}

#[test]
fn the_copy_mode_opens_the_search_with_slash_and_the_search_shortcut() {
    for (platform, mac) in [(Platform::Linux, false), (Platform::Mac, true)] {
        let bindings = table(platform, &[]);
        let mode = bindings.mode_id(COPY_MODE).expect("built in");
        let opens = |key: &str, mods| {
            bindings
                .mode_step(mode, &ch(key), UNIDENTIFIED, mods)
                .is_some_and(|binding| {
                    !binding.exit
                        && binding.command == Command::Binding(Binding::Action(Action::OpenSearch))
                })
        };
        assert!(opens("/", NONE));
        // Some layouts type it with `Shift`.
        assert!(opens("/", SHIFT));
        assert!(opens("F", CTRL.union(SHIFT)));
        assert_eq!(opens("f", ModifiersState::SUPER), mac);
    }
}
