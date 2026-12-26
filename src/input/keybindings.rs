//! Keyboard shortcuts of the application actions: the default table, the
//! `[keybindings]` section of the configuration on top of it, the lookup of a key event
//! and the label of a shortcut.
//!
//! A shortcut is written as modifiers (`Ctrl`, `Shift`, `Alt`, `Super`) joined with `+`,
//! then a key: a winit `NamedKey` name (`PageUp`, `F5`, `Insert`...) or one character.
//! Letters are matched case-insensitively. For other characters `Shift` is ignored,
//! because the layout already used it to produce the character (`Ctrl++`). Digits bound
//! with `Alt` or with `Ctrl+Shift` are matched on the physical digit row, so `Alt+1` and
//! `Ctrl+Shift+0` work on AZERTY; with `Ctrl+Shift` the keypad digits count too. A `Ctrl` digit not typed by its key (AZERTY) falls
//! back to that physical key, so `Ctrl+0` stays apart from `Ctrl+Shift+0` there too.

use std::collections::{BTreeMap, HashMap};

use winit::keyboard::{
    Key, KeyCode, KeyLocation, ModifiersState, NamedKey, NativeKeyCode, PhysicalKey,
};

use crate::config::Config;
use crate::i18n::{self, ConfigMsg, Direction, Lang, Msg, UiText, ValueError};
use crate::input::Action;
use crate::input::keyboard_protocol::{KeyEventKind, KeyInput};

/// Action name that removes a shortcut, so its key goes to the shell.
pub const NONE_ACTION: &str = "none";

/// The key part of a shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum KeyId {
    /// A character, lowercased when it is a letter.
    Char(char),
    Named(NamedKey),
    /// A key of the digit row, matched on its physical key (with `Alt`).
    Digit(u8),
}

/// A key and the modifiers held with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shortcut {
    key: KeyId,
    mods: ModifiersState,
}

/// Names of the named keys a shortcut may use, compared case-insensitively. The first
/// name of a key is the one its label shows.
const NAMED_KEYS: &[(&str, NamedKey)] = &[
    ("Left", NamedKey::ArrowLeft),
    ("Right", NamedKey::ArrowRight),
    ("Up", NamedKey::ArrowUp),
    ("Down", NamedKey::ArrowDown),
    ("ArrowLeft", NamedKey::ArrowLeft),
    ("ArrowRight", NamedKey::ArrowRight),
    ("ArrowUp", NamedKey::ArrowUp),
    ("ArrowDown", NamedKey::ArrowDown),
    ("PageUp", NamedKey::PageUp),
    ("PageDown", NamedKey::PageDown),
    ("Home", NamedKey::Home),
    ("End", NamedKey::End),
    ("Insert", NamedKey::Insert),
    ("Delete", NamedKey::Delete),
    ("Backspace", NamedKey::Backspace),
    ("Tab", NamedKey::Tab),
    ("Enter", NamedKey::Enter),
    ("Escape", NamedKey::Escape),
    ("Space", NamedKey::Space),
    ("Copy", NamedKey::Copy),
    ("Paste", NamedKey::Paste),
    ("Cut", NamedKey::Cut),
    ("ContextMenu", NamedKey::ContextMenu),
    ("PrintScreen", NamedKey::PrintScreen),
    ("Pause", NamedKey::Pause),
    ("ScrollLock", NamedKey::ScrollLock),
    ("F1", NamedKey::F1),
    ("F2", NamedKey::F2),
    ("F3", NamedKey::F3),
    ("F4", NamedKey::F4),
    ("F5", NamedKey::F5),
    ("F6", NamedKey::F6),
    ("F7", NamedKey::F7),
    ("F8", NamedKey::F8),
    ("F9", NamedKey::F9),
    ("F10", NamedKey::F10),
    ("F11", NamedKey::F11),
    ("F12", NamedKey::F12),
    ("F13", NamedKey::F13),
    ("F14", NamedKey::F14),
    ("F15", NamedKey::F15),
    ("F16", NamedKey::F16),
    ("F17", NamedKey::F17),
    ("F18", NamedKey::F18),
    ("F19", NamedKey::F19),
    ("F20", NamedKey::F20),
    ("F21", NamedKey::F21),
    ("F22", NamedKey::F22),
    ("F23", NamedKey::F23),
    ("F24", NamedKey::F24),
];

/// The built-in shortcuts. For an action with several, the first is the one the
/// command palette shows.
const DEFAULTS: &[(&str, Action)] = &[
    ("Ctrl+Shift+C", Action::Copy),
    ("Copy", Action::Copy),
    ("Ctrl+Shift+V", Action::Paste),
    ("Shift+Insert", Action::Paste),
    ("Paste", Action::Paste),
    ("Shift+PageUp", Action::ScrollPageUp),
    ("Shift+PageDown", Action::ScrollPageDown),
    ("Shift+Home", Action::ScrollToTop),
    ("Shift+End", Action::ScrollToBottom),
    ("Ctrl+=", Action::FontSizeIncrease),
    ("Ctrl++", Action::FontSizeIncrease),
    ("Ctrl+-", Action::FontSizeDecrease),
    ("Ctrl+_", Action::FontSizeDecrease),
    ("Ctrl+0", Action::FontSizeReset),
    ("Ctrl+Shift+0", Action::FontSizeResetAll),
    ("Ctrl+Shift+PageUp", Action::PreviousBlock),
    ("Ctrl+Shift+PageDown", Action::NextBlock),
    ("Ctrl+Shift+Alt+C", Action::CopyCommand),
    ("Ctrl+Shift+Alt+O", Action::CopyOutput),
    // `Ctrl+Shift+S` alone inserts a snippet.
    ("Ctrl+Shift+Alt+S", Action::ExportBlock),
    ("Ctrl+Shift+Z", Action::ToggleFold),
    ("Ctrl+Shift+Alt+Z", Action::ToggleFoldAll),
    ("Ctrl+Shift+M", Action::ToggleBookmark),
    ("Ctrl+Shift+J", Action::ToggleStructuredView),
    ("Ctrl+Alt+PageUp", Action::PreviousBookmark),
    ("Ctrl+Alt+PageDown", Action::NextBookmark),
    ("Ctrl+Alt+B", Action::ListBookmarks),
    ("Ctrl+Shift+F", Action::OpenSearch),
    ("Ctrl+Shift+Space", Action::Hints),
    ("Ctrl+Shift+E", Action::SplitRight),
    ("Ctrl+Shift+O", Action::SplitDown),
    ("Ctrl+Shift+W", Action::ClosePane),
    ("Ctrl+Shift+Left", Action::FocusPane(Direction::Left)),
    ("Ctrl+Shift+Right", Action::FocusPane(Direction::Right)),
    ("Ctrl+Shift+Up", Action::FocusPane(Direction::Up)),
    ("Ctrl+Shift+Down", Action::FocusPane(Direction::Down)),
    ("Ctrl+Shift+Alt+Left", Action::ResizePane(Direction::Left)),
    ("Ctrl+Shift+Alt+Right", Action::ResizePane(Direction::Right)),
    // Cinnamon reserves Ctrl+Shift+Alt+Up/Down to move a window between workspaces.
    ("Ctrl+Shift+Alt+PageUp", Action::ResizePane(Direction::Up)),
    (
        "Ctrl+Shift+Alt+PageDown",
        Action::ResizePane(Direction::Down),
    ),
    ("Ctrl+Shift+Alt+Up", Action::ResizePane(Direction::Up)),
    ("Ctrl+Shift+Alt+Down", Action::ResizePane(Direction::Down)),
    ("Ctrl+Tab", Action::NextPane),
    ("Ctrl+Shift+Tab", Action::PreviousPane),
    ("Ctrl+Shift+X", Action::ToggleZoom),
    ("Ctrl+Shift+B", Action::ToggleBroadcastAll),
    ("Ctrl+Shift+T", Action::NewTab),
    ("Ctrl+Alt+W", Action::CloseTab),
    ("Ctrl+PageDown", Action::NextTab),
    ("Ctrl+PageUp", Action::PreviousTab),
    ("Alt+1", Action::GoToTab(1)),
    ("Alt+2", Action::GoToTab(2)),
    ("Alt+3", Action::GoToTab(3)),
    ("Alt+4", Action::GoToTab(4)),
    ("Alt+5", Action::GoToTab(5)),
    ("Alt+6", Action::GoToTab(6)),
    ("Alt+7", Action::GoToTab(7)),
    ("Alt+8", Action::GoToTab(8)),
    ("Alt+9", Action::GoToTab(9)),
    ("Ctrl+Shift+P", Action::CommandPalette),
    ("Ctrl+Shift+S", Action::Snippets),
    // Not `Ctrl+Shift+,`: Shift is dropped for a symbol (see `Shortcut::character`).
    ("Ctrl+,", Action::OpenSettings),
    // Not `F1` alone: a shortcut comes before the program, and htop or Midnight
    // Commander use it.
    ("Ctrl+Shift+F1", Action::ToggleHelp),
    ("Ctrl+Shift+A", Action::ToggleAssistant),
    // `Ctrl+Shift+?` as typed: Shift is dropped for a symbol, so the key typing `?`
    // with `Ctrl` (`Shift+/` in QWERTY, `Shift+,` in AZERTY).
    ("Ctrl+?", Action::ShowShortcuts),
    ("Ctrl+Shift+Q", Action::Quit),
];

/// Built-in key/action pairs, in the order shown in the default configuration.
pub(crate) fn defaults() -> impl Iterator<Item = (&'static str, Action)> + Clone {
    DEFAULTS.iter().copied()
}

impl Shortcut {
    /// The key of the shortcut, translated by the global hotkey of the quick terminal.
    pub(crate) fn key(&self) -> KeyId {
        self.key
    }

    /// The modifiers held with the key.
    pub(crate) fn mods(&self) -> ModifiersState {
        self.mods
    }

    pub(crate) fn is_escape(&self) -> bool {
        self.key == KeyId::Named(NamedKey::Escape)
    }

    /// Parses a shortcut written as in the configuration file (`Ctrl+Shift+C`).
    pub fn parse(text: &str) -> Result<Shortcut, ValueError> {
        // `+` is both the separator and a key: `Ctrl++`, `+`.
        let (mods_text, key_text) = if text == "+" {
            ("", "+")
        } else if let Some(mods) = text.strip_suffix("++") {
            (mods, "+")
        } else {
            text.rsplit_once('+').unwrap_or(("", text))
        };
        let mut mods = ModifiersState::empty();
        if !mods_text.is_empty() {
            for part in mods_text.split('+') {
                mods |= match part.to_ascii_lowercase().as_str() {
                    "ctrl" | "control" => ModifiersState::CONTROL,
                    "shift" => ModifiersState::SHIFT,
                    "alt" => ModifiersState::ALT,
                    "super" => ModifiersState::SUPER,
                    _ => {
                        return Err(ValueError::UnknownModifier {
                            modifier: part.to_owned(),
                            shortcut: text.to_owned(),
                        });
                    }
                };
            }
        }
        let mut chars = key_text.chars();
        let key = match (chars.next(), chars.next()) {
            (None, _) => return Err(ValueError::MissingKey(text.to_owned())),
            (Some(' '), None) => KeyId::Named(NamedKey::Space),
            (Some(c), None) => return Ok(Shortcut::character(c, mods)),
            _ => NAMED_KEYS
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(key_text))
                .map(|&(_, key)| KeyId::Named(key))
                .ok_or_else(|| ValueError::UnknownKeyName {
                    key: key_text.to_owned(),
                    shortcut: text.to_owned(),
                })?,
        };
        Ok(Shortcut { key, mods })
    }

    /// The shortcut of a character key: a letter lowercased, a digit with `Alt` or
    /// `Ctrl+Shift` on its physical key, any other character without `Shift`.
    fn character(c: char, mods: ModifiersState) -> Shortcut {
        if c.is_alphabetic() {
            let lower = c.to_lowercase().next().unwrap_or(c);
            return Shortcut {
                key: KeyId::Char(lower),
                mods,
            };
        }
        if by_physical_digit(mods)
            && let Some(digit) = c.to_digit(10)
        {
            return Shortcut {
                key: KeyId::Digit(digit as u8),
                mods,
            };
        }
        Shortcut {
            key: KeyId::Char(c),
            mods: mods - ModifiersState::SHIFT,
        }
    }

    /// The press of the shortcut, as if typed on a keyboard: `Shift` applied to a letter,
    /// without a physical key.
    pub(crate) fn press(self) -> KeyInput {
        let character = match self.key {
            KeyId::Named(named) => {
                let text = (named == NamedKey::Space).then(|| " ".to_owned());
                return self.press_of(Key::Named(named), Key::Named(named), text);
            }
            KeyId::Char(c) => c.to_string(),
            KeyId::Digit(digit) => digit.to_string(),
        };
        let typed = if self.mods.shift_key() {
            character.to_uppercase()
        } else {
            character.clone()
        };
        self.press_of(
            Key::Character(typed.as_str().into()),
            Key::Character(character.into()),
            Some(typed),
        )
    }

    fn press_of(self, key: Key, unmodified: Key, text: Option<String>) -> KeyInput {
        KeyInput {
            key,
            unmodified,
            physical: PhysicalKey::Unidentified(NativeKeyCode::Unidentified),
            location: KeyLocation::Standard,
            text,
            mods: self.mods,
            caps_lock: false,
            num_lock: false,
            kind: KeyEventKind::Press,
        }
    }

    /// The shortcut a key event triggers, the inverse of [`Keybindings::action`]: a
    /// digit with `Alt` by its physical key, a named key by its logical value, a Latin
    /// letter or another character by the character typed, any other letter (and a key
    /// typing no single character) by its physical letter key. `None` for a key a
    /// shortcut cannot name: a modifier alone, an unnamed key. `Ctrl+Shift` counts as
    /// `Alt` for the digits.
    pub fn from_event(key: &Key, physical: PhysicalKey, mods: ModifiersState) -> Option<Shortcut> {
        if let Some(digit) = digit_key(physical, mods) {
            return Some(Shortcut {
                key: KeyId::Digit(digit),
                mods,
            });
        }
        let by_physical_letter = || {
            physical_letter(physical).map(|letter| Shortcut {
                key: KeyId::Char(letter),
                mods,
            })
        };
        match key {
            Key::Named(named) => NAMED_KEYS
                .iter()
                .any(|&(_, known)| known == *named)
                .then_some(Shortcut {
                    key: KeyId::Named(*named),
                    mods,
                }),
            Key::Character(text) => {
                let mut chars = text.chars();
                let (Some(c), None) = (chars.next(), chars.next()) else {
                    return by_physical_letter();
                };
                if c.is_alphabetic() && !c.is_ascii_alphabetic() {
                    // A letter of a non-Latin layout: the physical key, as matched.
                    if let Some(shortcut) = by_physical_letter() {
                        return Some(shortcut);
                    }
                }
                let shortcut = Shortcut::character(c, mods);
                // A digit with `Alt` off the digit row (keypad) is never matched.
                (!matches!(shortcut.key, KeyId::Digit(_))).then_some(shortcut)
            }
            _ => None,
        }
    }

    /// The shortcut as the command palette shows it (`Ctrl+Shift+C`).
    pub fn label(self) -> String {
        let mut label = String::new();
        for (flag, name) in [
            (ModifiersState::CONTROL, "Ctrl"),
            (ModifiersState::SHIFT, "Shift"),
            (ModifiersState::ALT, "Alt"),
            (ModifiersState::SUPER, "Super"),
        ] {
            if self.mods.contains(flag) {
                label.push_str(name);
                label.push('+');
            }
        }
        match self.key {
            KeyId::Char(c) => label.extend(c.to_uppercase()),
            KeyId::Digit(digit) => label.push_str(&digit.to_string()),
            KeyId::Named(key) => {
                let name = NAMED_KEYS
                    .iter()
                    .find(|&&(_, named)| named == key)
                    .map_or("?", |&(name, _)| name);
                label.push_str(name);
            }
        }
        label
    }
}

/// One or several shortcuts typed one after the other (`Ctrl+A V`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct KeySequence(Vec<Shortcut>);

impl KeySequence {
    /// Parses the keys of a `keybindings.toml` entry: shortcuts separated by spaces.
    pub fn parse(text: &str) -> Result<Self, ValueError> {
        // A single shortcut first: `Ctrl+ ` names the space character.
        let single = Shortcut::parse(text);
        if let Ok(shortcut) = single {
            return Ok(Self(vec![shortcut]));
        }
        let parts: Vec<&str> = text.split_whitespace().collect();
        if parts.len() < 2 {
            return single.map(Self::from);
        }
        let keys = parts
            .into_iter()
            .map(Shortcut::parse)
            .collect::<Result<Vec<_>, _>>()?;
        if keys.iter().any(|key| key.is_escape()) {
            return Err(ValueError::EscapeReserved);
        }
        Ok(Self(keys))
    }

    /// The sequence of `keys`, `None` when there is none.
    pub fn from_keys(keys: Vec<Shortcut>) -> Option<Self> {
        (!keys.is_empty()).then_some(Self(keys))
    }

    /// The shortcuts, in typing order: never empty.
    pub fn keys(&self) -> &[Shortcut] {
        &self.0
    }

    /// The sequence as the file writes it and the palette shows it (`Ctrl+A V`).
    pub fn label(&self) -> String {
        let labels: Vec<String> = self.0.iter().map(|key| key.label()).collect();
        labels.join(" ")
    }
}

impl From<Shortcut> for KeySequence {
    fn from(shortcut: Shortcut) -> Self {
        Self(vec![shortcut])
    }
}

/// Value of a `keybindings.toml` entry that enters a mode, followed by its name.
pub(crate) const SWITCH_MODE_PREFIX: &str = "switch_mode:";
/// Value of a `keybindings.toml` entry that leaves the mode.
const EXIT_MODE: &str = "exit_mode";
/// Suffix, after a comma, of a mode entry that leaves the mode once run.
const EXIT_SUFFIX: &str = "exit";

/// The position of a mode in the table: see [`Keybindings::modes`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ModeId(usize);

/// What a key or a sequence of the table runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Binding(Binding),
    SwitchMode(ModeId),
    ExitMode,
}

/// A key of a mode: what it runs, and whether the mode is left afterwards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModeBinding {
    pub command: Command,
    pub exit: bool,
}

/// A mode: a set of single keys that replace the shortcuts while it is active.
#[derive(Debug, Clone)]
pub struct Mode {
    pub name: String,
    /// Shipped with Graphene (see [`DEFAULT_MODES`]), possibly modified by the file.
    pub builtin: bool,
    keys: HashMap<Shortcut, ModeBinding>,
    /// The keys in the order they were declared.
    order: Vec<Shortcut>,
}

/// The key and value pairs of a mode table.
type ModeEntries = &'static [(&'static str, &'static str)];

/// The modes shipped with Graphene, written as in the file. None has a key to enter it.
pub(crate) const DEFAULT_MODES: &[(&str, ModeEntries)] = &[
    (
        "resize",
        &[
            ("Left", "resize_pane_left"),
            ("Right", "resize_pane_right"),
            ("Up", "resize_pane_up"),
            ("Down", "resize_pane_down"),
            ("H", "resize_pane_left"),
            ("J", "resize_pane_down"),
            ("K", "resize_pane_up"),
            ("L", "resize_pane_right"),
            ("=", "equalise_panes"),
            ("Enter", "exit_mode"),
        ],
    ),
    (
        "panes",
        &[
            ("Left", "focus_pane_left"),
            ("Right", "focus_pane_right"),
            ("Up", "focus_pane_up"),
            ("Down", "focus_pane_down"),
            ("H", "focus_pane_left"),
            ("J", "focus_pane_down"),
            ("K", "focus_pane_up"),
            ("L", "focus_pane_right"),
            ("V", "split_right"),
            ("S", "split_down"),
            ("X", "close_pane"),
            ("Z", "toggle_zoom"),
            ("Tab", "next_pane"),
            ("R", "switch_mode:resize"),
            ("Enter", "exit_mode"),
        ],
    ),
    (
        "tabs",
        &[
            ("Left", "previous_tab"),
            ("Right", "next_tab"),
            ("H", "previous_tab"),
            ("L", "next_tab"),
            ("Shift+Left", "move_tab_left"),
            ("Shift+Right", "move_tab_right"),
            ("T", "new_tab"),
            ("W", "close_tab"),
            ("N", "rename_tab, exit"),
            ("1", "go_to_tab_1, exit"),
            ("2", "go_to_tab_2, exit"),
            ("3", "go_to_tab_3, exit"),
            ("4", "go_to_tab_4, exit"),
            ("5", "go_to_tab_5, exit"),
            ("6", "go_to_tab_6, exit"),
            ("7", "go_to_tab_7, exit"),
            ("8", "go_to_tab_8, exit"),
            ("9", "go_to_tab_9, exit"),
            ("Enter", "exit_mode"),
        ],
    ),
    (
        "scroll",
        &[
            ("Up", "scroll_line_up"),
            ("Down", "scroll_line_down"),
            ("K", "scroll_line_up"),
            ("J", "scroll_line_down"),
            ("PageUp", "scroll_page_up"),
            ("PageDown", "scroll_page_down"),
            ("Home", "scroll_to_top"),
            ("End", "scroll_to_bottom"),
            ("[", "previous_block"),
            ("]", "next_block"),
            ("Enter", "exit_mode"),
        ],
    ),
];

/// Whether `name` can name a mode.
pub fn is_mode_name(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Something to open a shortcut or a palette entry asks for, named after a file of the
/// configuration directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Launch {
    /// The layout of this name, in new tabs.
    OpenLayout(String),
    /// A tab running the profile of this name.
    NewTab(String),
    /// A pane on the right running this profile.
    SplitRight(String),
    /// A pane below running this profile.
    SplitDown(String),
    /// Saves the window as a layout.
    SaveLayout,
}

impl Launch {
    /// The id of `SaveLayout`.
    const SAVE_LAYOUT: &str = "save_layout";

    /// The name of this launch in `keybindings.toml` and in the palette's recent file.
    pub fn id(&self) -> String {
        match self {
            Self::OpenLayout(name) => format!("open_layout:{name}"),
            Self::NewTab(name) => format!("new_tab_profile:{name}"),
            Self::SplitRight(name) => format!("split_right_profile:{name}"),
            Self::SplitDown(name) => format!("split_down_profile:{name}"),
            Self::SaveLayout => Self::SAVE_LAYOUT.to_owned(),
        }
    }

    /// The launch `id` names; its name is not checked against the files, which may
    /// come later.
    pub fn from_id(id: &str) -> Option<Self> {
        if id == Self::SAVE_LAYOUT {
            return Some(Self::SaveLayout);
        }
        let (kind, name) = id.split_once(':')?;
        let make = match kind {
            "open_layout" => Self::OpenLayout,
            "new_tab_profile" => Self::NewTab,
            "split_right_profile" => Self::SplitRight,
            "split_down_profile" => Self::SplitDown,
            _ => return None,
        };
        (!name.is_empty()).then(|| make(name.to_owned()))
    }

    /// Every launch of `profiles` and `layouts`, the layouts first, then saving one.
    pub fn all(profiles: &[String], layouts: &[String]) -> Vec<Self> {
        let layouts = layouts.iter().cloned().map(Self::OpenLayout);
        let profiles = profiles.iter().flat_map(|name| {
            [Self::NewTab, Self::SplitRight, Self::SplitDown].map(|make| make(name.clone()))
        });
        layouts.chain(profiles).chain([Self::SaveLayout]).collect()
    }
}

/// What a shortcut runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Binding {
    Action(Action),
    Launch(Launch),
}

impl Binding {
    pub fn id(&self) -> String {
        match self {
            Self::Action(action) => action.id().to_string(),
            Self::Launch(launch) => launch.id(),
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Action::from_id(id)
            .map(Self::Action)
            .or_else(|| Launch::from_id(id).map(Self::Launch))
    }

    /// The name of what it runs, as the palette and the settings show it.
    pub fn label(&self) -> Msg {
        match self {
            Self::Action(action) => action.label(),
            Self::Launch(Launch::SaveLayout) => Msg::SaveAsLayout,
            Self::Launch(launch) => Msg::Launch(launch.clone()),
        }
    }
}

impl From<Action> for Binding {
    fn from(action: Action) -> Self {
        Self::Action(action)
    }
}

impl From<Launch> for Binding {
    fn from(launch: Launch) -> Self {
        Self::Launch(launch)
    }
}

/// The action `shortcut` is bound to by default, if any.
pub fn default_action(shortcut: Shortcut) -> Option<Action> {
    DEFAULTS
        .iter()
        .find(|(keys, _)| Shortcut::parse(keys).ok() == Some(shortcut))
        .map(|&(_, action)| action)
}

/// The value of an entry, before the mode names are resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Binding(Binding),
    SwitchMode(String),
    ExitMode,
}

impl Target {
    /// The value of the file naming this target.
    pub fn id(&self) -> String {
        match self {
            Self::Binding(binding) => binding.id(),
            Self::SwitchMode(name) => format!("{SWITCH_MODE_PREFIX}{name}"),
            Self::ExitMode => EXIT_MODE.to_owned(),
        }
    }

    fn parse(value: &str) -> Result<Self, ValueError> {
        if value == EXIT_MODE {
            return Ok(Self::ExitMode);
        }
        if let Some(name) = value.strip_prefix(SWITCH_MODE_PREFIX) {
            return Ok(Self::SwitchMode(name.to_owned()));
        }
        Binding::from_id(value)
            .map(Self::Binding)
            .ok_or_else(|| ValueError::UnknownAction(value.to_owned()))
    }
}

/// Parses one `"keys" = "value"` entry of `[keybindings]`; `None` for `"none"`. The
/// rules involving other entries are checked by [`Keybindings::build`].
pub fn parse_binding(keys: &str, value: &str) -> Result<(KeySequence, Option<Target>), ValueError> {
    let sequence = KeySequence::parse(keys)?;
    if value == NONE_ACTION {
        return Ok((sequence, None));
    }
    Ok((sequence, Some(Target::parse(value)?)))
}

/// The value of a mode entry running `target`, leaving the mode afterwards with `exit`.
pub fn mode_value(target: &Target, exit: bool) -> String {
    if exit {
        format!("{}, {EXIT_SUFFIX}", target.id())
    } else {
        target.id()
    }
}

/// What `shortcut` runs in the shipped mode `name`, and whether it leaves it.
pub fn default_mode_binding(name: &str, shortcut: Shortcut) -> Option<(Target, bool)> {
    let (_, entries) = DEFAULT_MODES.iter().find(|(mode, _)| *mode == name)?;
    entries.iter().find_map(|&(keys, value)| {
        let (key, binding) = parse_mode_binding(keys, value).ok()?;
        binding.filter(|_| key == shortcut)
    })
}

/// Parses one entry of a `[modes.<name>]` table; `None` for `"none"`. The boolean tells
/// whether the mode is left once it ran.
pub fn parse_mode_binding(
    keys: &str,
    value: &str,
) -> Result<(Shortcut, Option<(Target, bool)>), ValueError> {
    let sequence = KeySequence::parse(keys)?;
    let &[shortcut] = sequence.keys() else {
        return Err(ValueError::SequenceInMode);
    };
    if shortcut.is_escape() {
        return Err(ValueError::EscapeReserved);
    }
    if value == NONE_ACTION {
        return Ok((shortcut, None));
    }
    let (value, exit) = match value.split_once(',') {
        Some((head, tail)) if tail.trim() == EXIT_SUFFIX => (head.trim_end(), true),
        _ => (value, false),
    };
    Ok((shortcut, Some((Target::parse(value)?, exit))))
}

/// An entry of the file the table refuses, with its path (`["keybindings", keys]` or
/// `["modes", name, keys]`; `["modes", name]` for a whole table).
#[derive(Debug)]
pub struct Rejected {
    pub path: Vec<String>,
    pub reason: ValueError,
}

/// A node of the tree of the sequences.
#[derive(Debug, Clone)]
enum Node {
    Leaf(Command),
    Branch(HashMap<Shortcut, Node>),
}

/// Removes from `tree` the shortcuts and sequences running an action of the assistant.
fn unbind_assistant(tree: &mut HashMap<Shortcut, Node>) {
    tree.retain(|_, node| match node {
        Node::Leaf(Command::Binding(Binding::Action(action))) => !action.is_assistant(),
        Node::Leaf(_) => true,
        Node::Branch(branch) => {
            unbind_assistant(branch);
            !branch.is_empty()
        }
    });
}

/// Binds `keys` in `tree`; `Err` with the sequence that is both a shortcut and the
/// start of another one.
fn insert(
    tree: &mut HashMap<Shortcut, Node>,
    keys: &[Shortcut],
    command: Command,
) -> Result<(), KeySequence> {
    let mut level = tree;
    let mut typed = Vec::new();
    let Some((&last, prefix)) = keys.split_last() else {
        return Ok(());
    };
    for &key in prefix {
        typed.push(key);
        level = match level
            .entry(key)
            .or_insert_with(|| Node::Branch(HashMap::new()))
        {
            Node::Branch(next) => next,
            Node::Leaf(_) => return Err(KeySequence(typed)),
        };
    }
    if matches!(level.get(&last), Some(Node::Branch(_))) {
        typed.push(last);
        return Err(KeySequence(typed));
    }
    level.insert(last, Node::Leaf(command));
    Ok(())
}

/// Unbinds exactly `keys`, dropping the branches left empty.
fn remove(tree: &mut HashMap<Shortcut, Node>, keys: &[Shortcut]) {
    match keys {
        [] => {}
        [key] => {
            if matches!(tree.get(key), Some(Node::Leaf(_))) {
                tree.remove(key);
            }
        }
        [key, rest @ ..] => {
            if let Some(Node::Branch(next)) = tree.get_mut(key) {
                remove(next, rest);
                if next.is_empty() {
                    tree.remove(key);
                }
            }
        }
    }
}

/// What a key press does in the sequences.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Run(Command),
    /// The key continues a sequence.
    Pending(Shortcut),
    None,
}

/// The shortcut table and the modes: the defaults, then the configuration on top.
#[derive(Debug, Clone)]
pub struct Keybindings {
    tree: HashMap<Shortcut, Node>,
    /// Every sequence ever bound, the configured ones first: the label of an action is
    /// the first of them still bound to it.
    order: Vec<KeySequence>,
    modes: Vec<Mode>,
    /// The assistant is off: see [`Self::without_assistant`].
    no_assistant: bool,
}

impl Default for Keybindings {
    fn default() -> Self {
        Self::new(&BTreeMap::new())
    }
}

/// The tables of the modes of the file: name, then keys and values.
pub type ModeTables = BTreeMap<String, BTreeMap<String, String>>;

impl Keybindings {
    /// The defaults with the `[keybindings]` entries of the configuration applied.
    pub fn new(config: &BTreeMap<String, String>) -> Self {
        Self::with_modes(config, &ModeTables::new())
    }

    /// The keys of a window: those of `config`, without the assistant while it is off.
    pub fn for_window(config: &Config) -> Self {
        let keys = Self::with_modes(&config.keybindings, &config.modes);
        if config.ai.enabled {
            keys
        } else {
            keys.without_assistant()
        }
    }

    /// Unbinds the actions of the assistant, so that their keys reach the program, and
    /// leaves them out of [`Self::rows`].
    fn without_assistant(mut self) -> Self {
        unbind_assistant(&mut self.tree);
        self.no_assistant = true;
        self
    }

    /// [`Self::new`] with the `[modes.*]` tables. An invalid entry (already reported by
    /// the configuration) is skipped.
    pub fn with_modes(config: &BTreeMap<String, String>, modes: &ModeTables) -> Self {
        let (keybindings, rejected) = Self::build(config, modes);
        for Rejected { path, reason } in rejected {
            let segments: Vec<&str> = path.iter().map(String::as_str).collect();
            log::warn!(
                "keybinding skipped: {}",
                i18n::text(
                    Lang::EnUs,
                    &Msg::Config(ConfigMsg::InvalidValue {
                        path: crate::config::key_path(&segments),
                        reason,
                    })
                )
            );
        }
        keybindings
    }

    /// The table of the configuration, and the entries it refuses.
    pub fn build(config: &BTreeMap<String, String>, modes: &ModeTables) -> (Self, Vec<Rejected>) {
        let mut rejected = Vec::new();
        let mut table = Self {
            tree: HashMap::new(),
            order: Vec::new(),
            modes: DEFAULT_MODES
                .iter()
                .map(|&(name, _)| Mode::new(name, true))
                .collect(),
            no_assistant: false,
        };
        for name in modes.keys() {
            if !is_mode_name(name) {
                rejected.push(Rejected {
                    path: vec!["modes".to_owned(), name.clone()],
                    reason: ValueError::ModeName,
                });
            } else if table.mode_id(name).is_none() {
                table.modes.push(Mode::new(name, false));
            }
        }

        let mut defaults = Vec::new();
        for &(keys, action) in DEFAULTS {
            #[expect(
                clippy::expect_used,
                reason = "the default shortcuts are constants, all parsed by the tests"
            )]
            let shortcut = Shortcut::parse(keys).expect("valid default shortcut");
            let command = Command::Binding(Binding::Action(action));
            table.tree.insert(shortcut, Node::Leaf(command));
            defaults.push(KeySequence::from(shortcut));
        }

        let mut entries = Vec::new();
        for (keys, value) in config {
            let path = || vec!["keybindings".to_owned(), keys.clone()];
            match parse_binding(keys, value) {
                Ok((sequence, target)) => entries.push((path(), sequence, target)),
                Err(reason) => rejected.push(Rejected {
                    path: path(),
                    reason,
                }),
            }
        }
        // Stable: the shortest first, so the longer of two conflicting entries is the
        // one refused, and `"none"` frees a key before a sequence starts with it.
        entries.sort_by_key(|(_, sequence, _)| sequence.keys().len());
        let mut configured = Vec::new();
        for (path, sequence, target) in entries {
            let Some(target) = target else {
                remove(&mut table.tree, sequence.keys());
                continue;
            };
            let result = table.command(target).and_then(|command| {
                insert(&mut table.tree, sequence.keys(), command)
                    .map_err(|prefix| ValueError::SequencePrefix(prefix.label()))
            });
            match result {
                Ok(()) => configured.push(sequence),
                Err(reason) => rejected.push(Rejected { path, reason }),
            }
        }
        configured.append(&mut defaults);
        table.order = configured;

        for &(name, keys) in DEFAULT_MODES {
            let entries = keys
                .iter()
                .map(|&(key, value)| (key.to_owned(), value.to_owned()));
            table.fill_mode(name, entries, &mut rejected);
        }
        for (name, keys) in modes {
            if is_mode_name(name) {
                let entries = keys.iter().map(|(k, v)| (k.clone(), v.clone()));
                table.fill_mode(name, entries, &mut rejected);
            }
        }
        (table, rejected)
    }

    /// Applies the entries of the mode `name`, which exists.
    fn fill_mode(
        &mut self,
        name: &str,
        entries: impl Iterator<Item = (String, String)>,
        rejected: &mut Vec<Rejected>,
    ) {
        let Some(id) = self.mode_id(name) else {
            return;
        };
        for (keys, value) in entries {
            let result = parse_mode_binding(&keys, &value).and_then(|(shortcut, entry)| {
                let entry = match entry {
                    Some((target, exit)) => Some(ModeBinding {
                        command: self.command(target)?,
                        exit,
                    }),
                    None => None,
                };
                Ok((shortcut, entry))
            });
            match result {
                Ok((shortcut, entry)) => {
                    if let Some(mode) = self.modes.get_mut(id.0) {
                        mode.set(shortcut, entry);
                    }
                }
                Err(reason) => rejected.push(Rejected {
                    path: vec!["modes".to_owned(), name.to_owned(), keys],
                    reason,
                }),
            }
        }
    }

    fn command(&self, target: Target) -> Result<Command, ValueError> {
        Ok(match target {
            Target::Binding(binding) => Command::Binding(binding),
            Target::ExitMode => Command::ExitMode,
            Target::SwitchMode(name) => match self.mode_id(&name) {
                Some(id) => Command::SwitchMode(id),
                None => return Err(ValueError::UnknownMode(name)),
            },
        })
    }

    /// `command` as the file names it, before the mode names are resolved.
    pub fn target(&self, command: &Command) -> Target {
        match command {
            Command::Binding(binding) => Target::Binding(binding.clone()),
            Command::SwitchMode(id) => Target::SwitchMode(
                self.mode(*id)
                    .map(|mode| mode.name.clone())
                    .unwrap_or_default(),
            ),
            Command::ExitMode => Target::ExitMode,
        }
    }

    /// The mode named `name`.
    pub fn mode_id(&self, name: &str) -> Option<ModeId> {
        self.modes
            .iter()
            .position(|mode| mode.name == name)
            .map(ModeId)
    }

    /// Every mode with its id: the shipped ones, then those of the file.
    pub fn modes(&self) -> impl Iterator<Item = (ModeId, &Mode)> {
        self.modes
            .iter()
            .enumerate()
            .map(|(index, mode)| (ModeId(index), mode))
    }

    /// The node of the first candidate shortcut of a key event found in `level`.
    fn find<'a, V>(
        level: &'a HashMap<Shortcut, V>,
        key: &Key,
        physical: PhysicalKey,
        mods: ModifiersState,
    ) -> Option<(Shortcut, &'a V)> {
        candidates(key, physical, mods)
            .find_map(|shortcut| level.get(&shortcut).map(|value| (shortcut, value)))
    }

    /// What a key press does once the keys of `pending` are typed.
    pub fn step(
        &self,
        pending: &[Shortcut],
        key: &Key,
        physical: PhysicalKey,
        mods: ModifiersState,
    ) -> Step {
        let mut level = &self.tree;
        for shortcut in pending {
            match level.get(shortcut) {
                Some(Node::Branch(next)) => level = next,
                _ => return Step::None,
            }
        }
        match Self::find(level, key, physical, mods) {
            Some((_, Node::Leaf(command))) => Step::Run(command.clone()),
            Some((shortcut, Node::Branch(_))) => Step::Pending(shortcut),
            None => Step::None,
        }
    }

    /// Every sequence starting with `pending` and what it runs, the keys left to type
    /// written as the file writes them, the configured ones first.
    pub fn continuations(&self, pending: &[Shortcut]) -> Vec<(String, &Command)> {
        let mut seen: Vec<&[Shortcut]> = Vec::new();
        self.order
            .iter()
            .filter_map(|sequence| {
                let rest = sequence.keys().strip_prefix(pending)?;
                if rest.is_empty() || seen.contains(&rest) {
                    return None;
                }
                let mut level = &self.tree;
                let (last, prefix) = sequence.keys().split_last()?;
                for shortcut in prefix {
                    match level.get(shortcut) {
                        Some(Node::Branch(next)) => level = next,
                        _ => return None,
                    }
                }
                let Some(Node::Leaf(command)) = level.get(last) else {
                    return None;
                };
                seen.push(rest);
                let keys: Vec<String> = rest.iter().map(|key| key.label()).collect();
                Some((keys.join(" "), command))
            })
            .collect()
    }

    /// The mode `id`.
    pub fn mode(&self, id: ModeId) -> Option<&Mode> {
        self.modes.get(id.0)
    }

    /// What a key press does in the mode `mode`.
    pub fn mode_step(
        &self,
        mode: ModeId,
        key: &Key,
        physical: PhysicalKey,
        mods: ModifiersState,
    ) -> Option<&ModeBinding> {
        let keys = &self.modes.get(mode.0)?.keys;
        if let Some((_, binding)) = Self::find(keys, key, physical, mods) {
            return Some(binding);
        }
        // AZERTY: the digit row types a symbol without `Shift`.
        if !mods.is_empty() {
            return None;
        }
        let digit = char::from(b'0' + physical_digit(physical)?);
        keys.get(&Shortcut {
            key: KeyId::Char(digit),
            mods,
        })
    }

    /// The action bound to a key event, if any: see [`Self::binding`].
    pub fn action(&self, key: &Key, physical: PhysicalKey, mods: ModifiersState) -> Option<Action> {
        match self.binding(key, physical, mods)? {
            Binding::Action(action) => Some(*action),
            Binding::Launch(_) => None,
        }
    }

    /// What a single shortcut is bound to for a key event, if anything. Letters are
    /// matched by the character they type, else by their physical key, so shortcuts
    /// still work on layouts without Latin letters; named keys by their logical value.
    pub fn binding(
        &self,
        key: &Key,
        physical: PhysicalKey,
        mods: ModifiersState,
    ) -> Option<&Binding> {
        match Self::find(&self.tree, key, physical, mods)?.1 {
            Node::Leaf(Command::Binding(binding)) => Some(binding),
            _ => None,
        }
    }

    /// What `sequence` runs, `None` when unbound or only the start of longer ones.
    fn leaf(&self, sequence: &KeySequence) -> Option<&Binding> {
        match self.bound_command(sequence)? {
            Command::Binding(binding) => Some(binding),
            Command::SwitchMode(_) | Command::ExitMode => None,
        }
    }

    fn bound_command(&self, sequence: &KeySequence) -> Option<&Command> {
        let (last, prefix) = sequence.keys().split_last()?;
        let mut level = &self.tree;
        for shortcut in prefix {
            match level.get(shortcut) {
                Some(Node::Branch(next)) => level = next,
                _ => return None,
            }
        }
        match level.get(last) {
            Some(Node::Leaf(command)) => Some(command),
            _ => None,
        }
    }

    /// The first sequence entering the mode `id`, as the command palette shows it.
    pub fn mode_label(&self, id: ModeId) -> Option<String> {
        let target = Command::SwitchMode(id);
        self.order
            .iter()
            .find(|sequence| self.bound_command(sequence) == Some(&target))
            .map(KeySequence::label)
    }

    /// The sequences bound to `action`, each once: its defaults still bound, then the
    /// configured ones, so a shortcut added to the file comes last.
    pub fn shortcuts(&self, binding: impl Into<Binding>) -> Vec<KeySequence> {
        let binding = binding.into();
        let default = |sequence: &KeySequence| match sequence.keys() {
            &[shortcut] => {
                default_action(shortcut).is_some_and(|action| Binding::Action(action) == binding)
            }
            _ => false,
        };
        let mut shortcuts: Vec<KeySequence> = Vec::new();
        for sequence in &self.order {
            if self.leaf(sequence) == Some(&binding) && !shortcuts.contains(sequence) {
                shortcuts.push(sequence.clone());
            }
        }
        // Stable: the defaults keep their order, the configured ones the file's.
        shortcuts.sort_by_key(|sequence| !default(sequence));
        shortcuts
    }

    /// Every action a list of the shortcuts shows, with its shortcuts, in one order
    /// for the settings and the help: the palette's actions, the palette, its
    /// snippets, the first nine tabs, then any other action a shortcut is bound to (`go_to_tab_12`).
    pub fn rows(&self) -> Vec<(Action, Vec<KeySequence>)> {
        let mut actions: Vec<Action> = Action::ALL
            .into_iter()
            .chain([Action::CommandPalette, Action::Snippets])
            .chain((1..=9).map(Action::GoToTab))
            .filter(|action| !(self.no_assistant && action.is_assistant()))
            .collect();
        for sequence in &self.order {
            if let Some(&Binding::Action(action)) = self.leaf(sequence)
                && !actions.contains(&action)
            {
                actions.push(action);
            }
        }
        actions
            .into_iter()
            .map(|action| (action, self.shortcuts(action)))
            .collect()
    }

    /// Every launch of `profiles` and `layouts` with its shortcuts, then those a
    /// shortcut names that no file gives, so they can still be removed.
    pub fn launch_rows(
        &self,
        profiles: &[String],
        layouts: &[String],
    ) -> Vec<(Launch, Vec<KeySequence>)> {
        let mut launches = Launch::all(profiles, layouts);
        for sequence in &self.order {
            if let Some(Binding::Launch(launch)) = self.leaf(sequence)
                && !launches.contains(launch)
            {
                launches.push(launch.clone());
            }
        }
        launches
            .into_iter()
            .map(|launch| {
                let shortcuts = self.shortcuts(launch.clone());
                (launch, shortcuts)
            })
            .collect()
    }

    /// What is bound to `sequence`, if anything.
    pub fn bound(&self, sequence: &KeySequence) -> Option<Binding> {
        self.leaf(sequence).cloned()
    }

    /// The mode entered by `sequence`, when it enters one.
    pub fn mode_bound(&self, sequence: &KeySequence) -> Option<ModeId> {
        match self.bound_command(sequence)? {
            &Command::SwitchMode(id) => Some(id),
            Command::Binding(_) | Command::ExitMode => None,
        }
    }

    /// The shortcuts and sequences entering the mode `id`, in declaration order.
    pub fn mode_shortcuts(&self, id: ModeId) -> Vec<KeySequence> {
        self.order
            .iter()
            .filter(|sequence| self.mode_bound(sequence) == Some(id))
            .cloned()
            .collect()
    }

    /// A bound sequence that `sequence` cannot coexist with: the one it starts with,
    /// or one that starts with it.
    pub fn prefix_conflict(&self, sequence: &KeySequence) -> Option<KeySequence> {
        let keys = sequence.keys();
        let shorter = (1..keys.len())
            .filter_map(|length| keys.get(..length))
            .filter_map(|start| KeySequence::from_keys(start.to_vec()))
            .find(|start| self.bound_command(start).is_some());
        shorter.or_else(|| {
            self.order
                .iter()
                .find(|other| {
                    other.keys().len() > keys.len()
                        && other.keys().starts_with(keys)
                        && self.bound_command(other).is_some()
                })
                .cloned()
        })
    }

    /// The shortcut of `action` as the command palette shows it, `None` when no key is
    /// bound to it.
    pub fn label(&self, binding: impl Into<Binding>) -> Option<String> {
        let binding = binding.into();
        self.order
            .iter()
            .find(|sequence| self.leaf(sequence) == Some(&binding))
            .map(KeySequence::label)
    }
}

impl Mode {
    /// The keys of the mode and what they run, in the order they were declared.
    pub fn bindings(&self) -> impl Iterator<Item = (Shortcut, &ModeBinding)> {
        self.order
            .iter()
            .filter_map(|&key| Some((key, self.keys.get(&key)?)))
    }

    /// The name shown to the user: translated for a mode shipped with Graphene.
    pub fn title(&self, lang: Lang) -> UiText {
        let msg = match self.name.as_str() {
            "resize" if self.builtin => Msg::ModeResize,
            "panes" if self.builtin => Msg::ModePanes,
            "tabs" if self.builtin => Msg::ModeTabs,
            "scroll" if self.builtin => Msg::ModeScroll,
            _ => return UiText::user(&self.name),
        };
        i18n::text(lang, &msg)
    }

    fn new(name: &str, builtin: bool) -> Self {
        Self {
            name: name.to_owned(),
            builtin,
            keys: HashMap::new(),
            order: Vec::new(),
        }
    }

    /// Binds or (with `None`) removes a key.
    fn set(&mut self, shortcut: Shortcut, binding: Option<ModeBinding>) {
        match binding {
            Some(binding) => {
                if self.keys.insert(shortcut, binding).is_none() {
                    self.order.push(shortcut);
                }
            }
            None => {
                self.keys.remove(&shortcut);
                self.order.retain(|key| *key != shortcut);
            }
        }
    }
}

/// The shortcuts a key event may stand for, the most specific first.
fn candidates(
    key: &Key,
    physical: PhysicalKey,
    mods: ModifiersState,
) -> impl Iterator<Item = Shortcut> {
    let mut found = Vec::new();
    if let Some(digit) = digit_key(physical, mods) {
        found.push(Shortcut {
            key: KeyId::Digit(digit),
            mods,
        });
    }
    match key {
        Key::Named(named) => found.push(Shortcut {
            key: KeyId::Named(*named),
            mods,
        }),
        Key::Character(text) => {
            let mut chars = text.chars();
            let typed = match (chars.next(), chars.next()) {
                (Some(c), None) => Some(c),
                _ => None,
            };
            if let Some(c) = typed {
                let shortcut = Shortcut::character(c, mods);
                // A digit with `Alt` is only matched on the physical key, above.
                if !matches!(shortcut.key, KeyId::Digit(_)) {
                    found.push(shortcut);
                }
            }
            // A digit key typing another character (AZERTY): its digit with `Ctrl`.
            if mods.control_key()
                && !typed.is_some_and(|c| c.is_ascii_digit())
                && let Some(digit) = physical_digit(physical)
            {
                found.push(Shortcut {
                    key: KeyId::Char(char::from(b'0' + digit)),
                    mods: mods - ModifiersState::SHIFT,
                });
            }
            if !typed.is_some_and(|c| c.is_ascii_alphabetic())
                && let Some(letter) = physical_letter(physical)
            {
                found.push(Shortcut {
                    key: KeyId::Char(letter),
                    mods,
                });
            }
        }
        _ => {}
    }
    found.into_iter()
}

/// The letter of a physical letter key.
fn physical_letter(physical: PhysicalKey) -> Option<char> {
    let PhysicalKey::Code(code) = physical else {
        return None;
    };
    let letter = match code {
        KeyCode::KeyA => 'a',
        KeyCode::KeyB => 'b',
        KeyCode::KeyC => 'c',
        KeyCode::KeyD => 'd',
        KeyCode::KeyE => 'e',
        KeyCode::KeyF => 'f',
        KeyCode::KeyG => 'g',
        KeyCode::KeyH => 'h',
        KeyCode::KeyI => 'i',
        KeyCode::KeyJ => 'j',
        KeyCode::KeyK => 'k',
        KeyCode::KeyL => 'l',
        KeyCode::KeyM => 'm',
        KeyCode::KeyN => 'n',
        KeyCode::KeyO => 'o',
        KeyCode::KeyP => 'p',
        KeyCode::KeyQ => 'q',
        KeyCode::KeyR => 'r',
        KeyCode::KeyS => 's',
        KeyCode::KeyT => 't',
        KeyCode::KeyU => 'u',
        KeyCode::KeyV => 'v',
        KeyCode::KeyW => 'w',
        KeyCode::KeyX => 'x',
        KeyCode::KeyY => 'y',
        KeyCode::KeyZ => 'z',
        _ => return None,
    };
    Some(letter)
}

/// Digits are matched by their physical key with these modifiers: `Alt`, or `Ctrl` and
/// `Shift` together, whose character depends on the layout.
fn by_physical_digit(mods: ModifiersState) -> bool {
    mods.alt_key() || (mods.control_key() && mods.shift_key())
}

/// The digit a key event names as a [`KeyId::Digit`]: with `Alt`, a key of the digit
/// row; with `Ctrl+Shift`, a key of the digit row or of the keypad, whose `Shift` level
/// depends on the layout and on Num Lock alike.
fn digit_key(physical: PhysicalKey, mods: ModifiersState) -> Option<u8> {
    if mods.alt_key() {
        return physical_digit(physical);
    }
    if !by_physical_digit(mods) {
        return None;
    }
    physical_digit(physical).or_else(|| keypad_digit(physical))
}

/// The digit of a physical key of the keypad.
fn keypad_digit(physical: PhysicalKey) -> Option<u8> {
    let PhysicalKey::Code(code) = physical else {
        return None;
    };
    let digit = match code {
        KeyCode::Numpad0 => 0,
        KeyCode::Numpad1 => 1,
        KeyCode::Numpad2 => 2,
        KeyCode::Numpad3 => 3,
        KeyCode::Numpad4 => 4,
        KeyCode::Numpad5 => 5,
        KeyCode::Numpad6 => 6,
        KeyCode::Numpad7 => 7,
        KeyCode::Numpad8 => 8,
        KeyCode::Numpad9 => 9,
        _ => return None,
    };
    Some(digit)
}

/// The digit of a physical key of the digit row.
fn physical_digit(physical: PhysicalKey) -> Option<u8> {
    let PhysicalKey::Code(code) = physical else {
        return None;
    };
    let digit = match code {
        KeyCode::Digit0 => 0,
        KeyCode::Digit1 => 1,
        KeyCode::Digit2 => 2,
        KeyCode::Digit3 => 3,
        KeyCode::Digit4 => 4,
        KeyCode::Digit5 => 5,
        KeyCode::Digit6 => 6,
        KeyCode::Digit7 => 7,
        KeyCode::Digit8 => 8,
        KeyCode::Digit9 => 9,
        _ => return None,
    };
    Some(digit)
}

#[cfg(test)]
mod tests {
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
        Keybindings::default()
    }

    fn with(entries: &[(&str, &str)]) -> Keybindings {
        Keybindings::new(
            &entries
                .iter()
                .map(|&(k, a)| (k.to_owned(), a.to_owned()))
                .collect(),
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
        let bindings = defaults();
        for &(label, action) in DEFAULTS {
            let (key, physical, mods) = event(label);
            assert_eq!(
                bindings.action(&key, physical, mods),
                Some(action),
                "{label}"
            );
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
                            | Action::DetachPane
                            | Action::RenameTab
                            | Action::NameBookmark
                            | Action::ListBookmarks
                            | Action::AssistantExplain
                            | Action::AssistantFix
                            | Action::AssistantSuggest
                            | Action::CreateTrigger
                            | Action::ShowWelcome
                            | Action::Changelog
                            | Action::QuitQuickTerminal
                            | Action::Restart
                            | Action::ScrollLineUp
                            | Action::ScrollLineDown
                            | Action::MoveTabLeft
                            | Action::MoveTabRight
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
        let labels: Vec<String> = copy.iter().map(|shortcut| shortcut.label()).collect();
        assert_eq!(labels, ["Ctrl+Shift+C", "Copy", "Ctrl+Alt+C"]);
    }

    #[test]
    fn close_tab_and_quit_have_their_default_shortcuts() {
        assert_eq!(
            DEFAULTS
                .iter()
                .find(|(_, action)| *action == Action::CloseTab),
            Some(&("Ctrl+Alt+W", Action::CloseTab))
        );
        assert_eq!(
            DEFAULTS.iter().find(|(_, action)| *action == Action::Quit),
            Some(&("Ctrl+Shift+Q", Action::Quit))
        );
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
        for letter in ["D", "G", "N"] {
            assert_eq!(action_for(&bindings, &ch(letter), cs()), None, "{letter}");
        }
    }

    #[test]
    fn the_assistant_keys_stay_with_the_shell_while_it_is_off() {
        let mut config = Config::default();
        let off = Keybindings::for_window(&config);
        assert_eq!(action_for(&off, &ch("A"), cs()), None);
        assert!(off.rows().iter().all(|(action, _)| !action.is_assistant()));
        config.ai.enabled = true;
        let on = Keybindings::for_window(&config);
        assert_eq!(
            action_for(&on, &ch("A"), cs()),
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
        let parse = |text| Shortcut::parse(text).map(|s| s.label());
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
                .map(|s| s.label())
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
        assert_eq!(default_action(shortcut("Copy")), Some(Action::Copy));
        assert_eq!(default_action(shortcut("Ctrl+Alt+C")), None);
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
        let keys = Keybindings::new(&config);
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
        assert_eq!(sequence.label(), "Ctrl+A V");
        assert_eq!(KeySequence::parse(" ").unwrap().label(), "Space");
        assert_eq!(KeySequence::parse("Ctrl+ ").unwrap().label(), "Ctrl+Space");
        assert_eq!(KeySequence::parse("Escape").unwrap().label(), "Escape");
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
            let (_, rejected) = Keybindings::build(&entries(&list), &ModeTables::new());
            assert_eq!(rejected.len(), 1, "{list:?}");
            assert!(
                matches!(rejected[0].reason, ValueError::SequencePrefix(_)),
                "{list:?}"
            );
        }
        let (keys, rejected) = Keybindings::build(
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
                ("scroll", true)
            ]
        );
    }

    #[test]
    fn every_shipped_mode_is_valid_and_keeps_its_order() {
        let (keys, rejected) = Keybindings::build(&BTreeMap::new(), &ModeTables::new());
        assert!(rejected.is_empty(), "{:?}", reasons(&rejected));
        for ((_, mode), (name, table)) in keys.modes().zip(DEFAULT_MODES) {
            assert_eq!(mode.name, *name);
            let listed: Vec<String> = mode.bindings().map(|(key, _)| key.label()).collect();
            let expected: Vec<String> = table.iter().map(|&(key, _)| key.to_owned()).collect();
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
}
