//! Keyboard shortcuts of the application actions: the default table, the
//! `[keybindings]` section of the configuration on top of it, the lookup of a key event
//! and the label of a shortcut.
//!
//! A shortcut is written as modifiers (`Ctrl`, `Shift`, `Alt`, `Super` or its alias
//! `Cmd`) joined with `+`,
//! then a key: a winit `NamedKey` name (`PageUp`, `F5`, `Insert`...) or one character.
//! Letters are matched case-insensitively. For other characters `Shift` is ignored,
//! because the layout already used it to produce the character (`Ctrl++`). Digits bound
//! with `Alt`, `Super` or `Ctrl+Shift` are matched on the physical digit row, so `Alt+1` and
//! `Ctrl+Shift+0` work on AZERTY; with `Ctrl+Shift` the keypad digits count too. A `Ctrl` digit not typed by its key (AZERTY) falls
//! back to that physical key, so `Ctrl+0` stays apart from `Ctrl+Shift+0` there too.
//!
//! The default table depends on the [`Platform`]: `Ctrl` on Linux, `Cmd` on macOS.

use crate::i18n::ActionMsg;
use std::collections::{BTreeMap, HashMap};

use winit::keyboard::{
    Key, KeyCode, KeyLocation, ModifiersState, NamedKey, NativeKeyCode, PhysicalKey,
};

use super::shown_keys::{Legend, Symbol};
use crate::config::Config;
use crate::i18n::{self, ConfigMsg, Direction, ErrorMsg, Lang, Msg, UiText, ValueError};
use crate::input::Action;
use crate::input::keyboard_protocol::{KeyEventKind, KeyInput};
use crate::input::physical_keys::physical_letter;
use crate::input::platform::Platform;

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

/// The built-in shortcuts of Linux. For an action with several, the first is the one the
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
    ("Ctrl+Shift+L", Action::ToggleFilter),
    ("Ctrl+Alt+PageUp", Action::PreviousBookmark),
    ("Ctrl+Alt+PageDown", Action::NextBookmark),
    ("Ctrl+Alt+B", Action::ListBookmarks),
    ("Ctrl+Shift+F", Action::OpenSearch),
    ("Ctrl+Alt+F", Action::OpenHistory),
    ("Ctrl+Alt+P", Action::TogglePanePrivate),
    ("Ctrl+Shift+Alt+P", Action::ToggleTabPrivate),
    ("Ctrl+Shift+Space", Action::Hints),
    ("Ctrl+Shift+Y", Action::CopyMode),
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
    ("Ctrl+Shift+N", Action::NewWindow),
    ("F11", Action::ToggleFullscreen),
    ("Ctrl+Alt+U", Action::ReopenClosed),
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

/// The built-in shortcuts of macOS, ordered as [`DEFAULTS`].
const MAC_DEFAULTS: &[(&str, Action)] = &[
    ("Cmd+C", Action::Copy),
    ("Copy", Action::Copy),
    ("Cmd+V", Action::Paste),
    ("Shift+Insert", Action::Paste),
    ("Paste", Action::Paste),
    ("Shift+PageUp", Action::ScrollPageUp),
    ("Shift+PageDown", Action::ScrollPageDown),
    ("Shift+Home", Action::ScrollToTop),
    ("Shift+End", Action::ScrollToBottom),
    ("Cmd+=", Action::FontSizeIncrease),
    ("Cmd++", Action::FontSizeIncrease),
    ("Cmd+-", Action::FontSizeDecrease),
    ("Cmd+_", Action::FontSizeDecrease),
    ("Cmd+0", Action::FontSizeReset),
    ("Cmd+Shift+0", Action::FontSizeResetAll),
    ("Cmd+Shift+Up", Action::PreviousBlock),
    ("Cmd+Shift+Down", Action::NextBlock),
    ("Cmd+Alt+C", Action::CopyCommand),
    ("Cmd+Alt+O", Action::CopyOutput),
    ("Cmd+Alt+S", Action::ExportBlock),
    ("Cmd+Shift+Z", Action::ToggleFold),
    ("Cmd+Alt+Z", Action::ToggleFoldAll),
    ("Cmd+Shift+M", Action::ToggleBookmark),
    ("Cmd+Shift+J", Action::ToggleStructuredView),
    ("Cmd+Shift+L", Action::ToggleFilter),
    ("Cmd+Shift+Alt+Up", Action::PreviousBookmark),
    ("Cmd+Shift+Alt+Down", Action::NextBookmark),
    ("Cmd+Alt+B", Action::ListBookmarks),
    ("Cmd+F", Action::OpenSearch),
    ("Cmd+Alt+F", Action::OpenHistory),
    ("Cmd+Alt+P", Action::TogglePanePrivate),
    ("Cmd+Shift+Alt+P", Action::ToggleTabPrivate),
    ("Cmd+Shift+Space", Action::Hints),
    ("Cmd+Shift+Y", Action::CopyMode),
    ("Cmd+D", Action::SplitRight),
    ("Cmd+Shift+D", Action::SplitDown),
    ("Cmd+W", Action::ClosePane),
    ("Cmd+Alt+Left", Action::FocusPane(Direction::Left)),
    ("Cmd+Alt+Right", Action::FocusPane(Direction::Right)),
    ("Cmd+Alt+Up", Action::FocusPane(Direction::Up)),
    ("Cmd+Alt+Down", Action::FocusPane(Direction::Down)),
    // `Ctrl+Cmd` arrows and `Ctrl+Tab` follow iTerm2 and the Mac tabs.
    ("Ctrl+Cmd+Left", Action::ResizePane(Direction::Left)),
    ("Ctrl+Cmd+Right", Action::ResizePane(Direction::Right)),
    ("Ctrl+Cmd+Up", Action::ResizePane(Direction::Up)),
    ("Ctrl+Cmd+Down", Action::ResizePane(Direction::Down)),
    ("Cmd+]", Action::NextPane),
    ("Cmd+[", Action::PreviousPane),
    ("Cmd+Shift+Enter", Action::ToggleZoom),
    ("Cmd+Alt+I", Action::ToggleBroadcastAll),
    ("Cmd+N", Action::NewWindow),
    ("Ctrl+Cmd+F", Action::ToggleFullscreen),
    ("Cmd+Shift+T", Action::ReopenClosed),
    ("Cmd+T", Action::NewTab),
    ("Cmd+Alt+W", Action::CloseTab),
    // `Cmd+Shift+]` and `Cmd+Shift+[`, as typed: Shift is dropped for a symbol.
    ("Cmd+}", Action::NextTab),
    ("Ctrl+Tab", Action::NextTab),
    ("Cmd+{", Action::PreviousTab),
    ("Ctrl+Shift+Tab", Action::PreviousTab),
    ("Cmd+1", Action::GoToTab(1)),
    ("Cmd+2", Action::GoToTab(2)),
    ("Cmd+3", Action::GoToTab(3)),
    ("Cmd+4", Action::GoToTab(4)),
    ("Cmd+5", Action::GoToTab(5)),
    ("Cmd+6", Action::GoToTab(6)),
    ("Cmd+7", Action::GoToTab(7)),
    ("Cmd+8", Action::GoToTab(8)),
    ("Cmd+9", Action::GoToTab(9)),
    ("Cmd+Shift+P", Action::CommandPalette),
    ("Cmd+Shift+S", Action::Snippets),
    ("Cmd+,", Action::OpenSettings),
    ("Cmd+Shift+F1", Action::ToggleHelp),
    ("Cmd+Shift+A", Action::ToggleAssistant),
    ("Cmd+?", Action::ShowShortcuts),
    ("Cmd+Q", Action::Quit),
];

/// The symbols of the modifiers on macOS, in the order Apple writes them.
pub(crate) const MAC_MODIFIER_SYMBOLS: [(ModifiersState, char); 4] = [
    (ModifiersState::CONTROL, '⌃'),
    (ModifiersState::ALT, '⌥'),
    (ModifiersState::SHIFT, '⇧'),
    (ModifiersState::SUPER, '⌘'),
];

/// The built-in table of `platform`.
fn default_table(platform: Platform) -> &'static [(&'static str, Action)] {
    match platform {
        Platform::Linux => DEFAULTS,
        Platform::Mac => MAC_DEFAULTS,
    }
}

/// Built-in key/action pairs of `platform`, in the order shown in the default
/// configuration.
pub(crate) fn defaults(platform: Platform) -> impl Iterator<Item = (&'static str, Action)> + Clone {
    default_table(platform).iter().copied()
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
                    "super" | "cmd" => ModifiersState::SUPER,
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

    /// The shortcut of a character key: a letter lowercased, a digit with `Alt`, `Super`
    /// or `Ctrl+Shift` on its physical key, any other character without `Shift`.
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

    /// The shortcut as the interface shows it on `platform`: on macOS the modifier
    /// symbols in the order Apple writes them, without separator, and the arrows
    /// (`⇧⌘T`, `⌥⌘←`); elsewhere the file form ([`Self::label_on`]). The file is never
    /// written with this form.
    pub fn display_on(self, platform: Platform) -> String {
        if platform != Platform::Mac {
            return self.label_on(platform);
        }
        let mut shown: String = MAC_MODIFIER_SYMBOLS
            .iter()
            .filter(|&&(flag, _)| self.mods.contains(flag))
            .map(|&(_, symbol)| symbol)
            .collect();
        match self.key {
            KeyId::Named(NamedKey::ArrowLeft) => shown.push('←'),
            KeyId::Named(NamedKey::ArrowRight) => shown.push('→'),
            KeyId::Named(NamedKey::ArrowUp) => shown.push('↑'),
            KeyId::Named(NamedKey::ArrowDown) => shown.push('↓'),
            _ => self.push_key_name(&mut shown),
        }
        shown
    }

    /// The key caps of the shortcut on `platform`: one per modifier, in the order of
    /// [`Self::display_on`], then the key, as symbols where keyboards print one.
    pub(super) fn legends_on(self, platform: Platform) -> Vec<Legend> {
        let text = |name: &str| Legend::Text(name.to_owned());
        let symbol = Legend::Symbol;
        let modifiers = match platform {
            Platform::Linux => [
                (ModifiersState::CONTROL, text("Ctrl")),
                (ModifiersState::SHIFT, symbol(Symbol::Shift)),
                (ModifiersState::ALT, text("Alt")),
                (ModifiersState::SUPER, text("Super")),
            ],
            Platform::Mac => [
                (ModifiersState::CONTROL, symbol(Symbol::Control)),
                (ModifiersState::ALT, symbol(Symbol::Option)),
                (ModifiersState::SHIFT, symbol(Symbol::Shift)),
                (ModifiersState::SUPER, symbol(Symbol::Command)),
            ],
        };
        let mut legends: Vec<Legend> = modifiers
            .into_iter()
            .filter(|&(flag, _)| self.mods.contains(flag))
            .map(|(_, legend)| legend)
            .collect();
        let drawn = match self.key {
            KeyId::Named(named) => match named {
                NamedKey::ArrowUp => Some(Symbol::Up),
                NamedKey::ArrowDown => Some(Symbol::Down),
                NamedKey::ArrowLeft => Some(Symbol::Left),
                NamedKey::ArrowRight => Some(Symbol::Right),
                NamedKey::Enter => Some(Symbol::Enter),
                NamedKey::Tab => Some(Symbol::Tab),
                NamedKey::Backspace => Some(Symbol::Backspace),
                NamedKey::Delete => Some(Symbol::Delete),
                NamedKey::PageUp => Some(Symbol::PageUp),
                NamedKey::PageDown => Some(Symbol::PageDown),
                NamedKey::Home => Some(Symbol::Home),
                NamedKey::End => Some(Symbol::End),
                NamedKey::Space => Some(Symbol::Space),
                _ => None,
            },
            KeyId::Char(_) | KeyId::Digit(_) => None,
        };
        legends.push(drawn.map_or_else(
            || {
                // Shorter than the name of the file, and what keyboards print.
                if self.key == KeyId::Named(NamedKey::Escape) {
                    return text("Esc");
                }
                let mut name = String::new();
                self.push_key_name(&mut name);
                Legend::Text(name)
            },
            symbol,
        ));
        legends
    }

    /// Appends the name of the key, without its modifiers, to `label`.
    fn push_key_name(self, label: &mut String) {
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
    }

    /// The shortcut as the file writes it on this platform (`Ctrl+Shift+C`).
    pub fn label(self) -> String {
        self.label_on(Platform::current())
    }

    /// The shortcut as the file writes it on `platform`: the `Super` modifier is `Cmd`,
    /// written first, on macOS.
    pub fn label_on(self, platform: Platform) -> String {
        let ctrl = (ModifiersState::CONTROL, "Ctrl");
        let shift = (ModifiersState::SHIFT, "Shift");
        let alt = (ModifiersState::ALT, "Alt");
        let names = match platform {
            Platform::Linux => [ctrl, shift, alt, (ModifiersState::SUPER, "Super")],
            Platform::Mac => [ctrl, (ModifiersState::SUPER, "Cmd"), shift, alt],
        };
        let mut label = String::new();
        for (flag, name) in names {
            if self.mods.contains(flag) {
                label.push_str(name);
                label.push('+');
            }
        }
        self.push_key_name(&mut label);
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

    /// [`Shortcut::display_on`] each key of the sequence.
    pub fn display_on(&self, platform: Platform) -> String {
        let shown: Vec<String> = self.0.iter().map(|key| key.display_on(platform)).collect();
        shown.join(" ")
    }

    /// The sequence as the file writes it on `platform` (`Ctrl+A V`).
    pub fn label_on(&self, platform: Platform) -> String {
        let labels: Vec<String> = self.0.iter().map(|key| key.label_on(platform)).collect();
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

/// The name of the built-in copy mode.
pub const COPY_MODE: &str = "copy";

/// The modes shipped with Graphene, written as in the file. Only [`COPY_MODE`] has a key
/// to enter it, through its action.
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
    (
        COPY_MODE,
        &[
            ("Left", "copy_left"),
            ("Right", "copy_right"),
            ("Up", "copy_up"),
            ("Down", "copy_down"),
            ("H", "copy_left"),
            ("J", "copy_down"),
            ("K", "copy_up"),
            ("L", "copy_right"),
            ("W", "copy_word_next"),
            ("B", "copy_word_previous"),
            ("E", "copy_word_end"),
            ("0", "copy_line_start"),
            ("$", "copy_line_end"),
            ("^", "copy_first_non_blank"),
            ("Home", "copy_line_start"),
            ("End", "copy_line_end"),
            ("PageUp", "copy_page_up"),
            ("PageDown", "copy_page_down"),
            ("G", "copy_block_start"),
            ("Shift+G", "copy_block_end"),
            ("[", "previous_block"),
            ("]", "next_block"),
            ("Z", "toggle_fold"),
            ("Shift+Left", "copy_extend_left"),
            ("Shift+Right", "copy_extend_right"),
            ("Shift+Up", "copy_extend_up"),
            ("Shift+Down", "copy_extend_down"),
            ("V", "copy_select"),
            ("Shift+V", "copy_select_lines"),
            ("Ctrl+V", "copy_select_block"),
            ("/", "open_search"),
            ("Ctrl+Shift+F", "open_search"),
            ("Y", "copy, exit"),
            ("Enter", "copy, exit"),
        ],
    ),
];

/// The keys the copy mode also has on macOS, where the search shortcut is another one.
const MAC_COPY_MODE: ModeEntries = &[("Cmd+F", "open_search")];

/// The shipped keys of the mode `name` on `platform`, none for a mode of the user.
pub(crate) fn default_mode_entries(
    platform: Platform,
    name: &str,
) -> impl Iterator<Item = (&'static str, &'static str)> {
    let entries = DEFAULT_MODES
        .iter()
        .find(|(mode, _)| *mode == name)
        .map_or(&[][..], |(_, entries)| *entries);
    let extra = match platform {
        Platform::Mac if name == COPY_MODE => MAC_COPY_MODE,
        _ => &[],
    };
    entries.iter().chain(extra).copied()
}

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
            Self::Launch(Launch::SaveLayout) => Msg::Action(ActionMsg::SaveAsLayout),
            Self::Launch(launch) => Msg::Action(ActionMsg::Launch(launch.clone())),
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

/// The action `shortcut` is bound to by default on `platform`, if any.
pub fn default_action(platform: Platform, shortcut: Shortcut) -> Option<Action> {
    default_table(platform)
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

/// What `shortcut` runs in the shipped mode `name` on `platform`, and whether it leaves
/// it.
pub fn default_mode_binding(
    platform: Platform,
    name: &str,
    shortcut: Shortcut,
) -> Option<(Target, bool)> {
    default_mode_entries(platform, name).find_map(|(keys, value)| {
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
    /// Whose defaults the table starts from, and whose names its labels use.
    platform: Platform,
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
        Self::for_platform(Platform::current(), config, modes)
    }

    /// [`Self::with_modes`] over the defaults of `platform`.
    pub fn for_platform(
        platform: Platform,
        config: &BTreeMap<String, String>,
        modes: &ModeTables,
    ) -> Self {
        let (keybindings, rejected) = Self::build_for(platform, config, modes);
        for Rejected { path, reason } in rejected {
            let segments: Vec<&str> = path.iter().map(String::as_str).collect();
            log::warn!(
                "keybinding skipped: {}",
                i18n::text(
                    Lang::EnUs,
                    &Msg::Error(ErrorMsg::Config(ConfigMsg::InvalidValue {
                        path: crate::config::key_path(&segments),
                        reason,
                    }))
                )
            );
        }
        keybindings
    }

    /// The platform whose defaults the table holds.
    pub fn platform(&self) -> Platform {
        self.platform
    }

    /// The table of the configuration, and the entries it refuses.
    pub fn build(config: &BTreeMap<String, String>, modes: &ModeTables) -> (Self, Vec<Rejected>) {
        Self::build_for(Platform::current(), config, modes)
    }

    /// [`Self::build`] over the defaults of `platform`.
    fn build_for(
        platform: Platform,
        config: &BTreeMap<String, String>,
        modes: &ModeTables,
    ) -> (Self, Vec<Rejected>) {
        let mut rejected = Vec::new();
        let mut table = Self {
            tree: HashMap::new(),
            order: Vec::new(),
            modes: DEFAULT_MODES
                .iter()
                .map(|&(name, _)| Mode::new(name, true))
                .collect(),
            no_assistant: false,
            platform,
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
        for &(keys, action) in default_table(platform) {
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
                    .map_err(|prefix| ValueError::SequencePrefix(prefix.label_on(platform)))
            });
            match result {
                Ok(()) => configured.push(sequence),
                Err(reason) => rejected.push(Rejected { path, reason }),
            }
        }
        configured.append(&mut defaults);
        table.order = configured;

        for &(name, _) in DEFAULT_MODES {
            let entries = default_mode_entries(platform, name)
                .map(|(key, value)| (key.to_owned(), value.to_owned()));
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
                let keys: Vec<String> = rest
                    .iter()
                    .map(|key| key.display_on(self.platform))
                    .collect();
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
            .map(|sequence| sequence.display_on(self.platform))
    }

    /// The sequences bound to `action`, each once: its defaults still bound, then the
    /// configured ones, so a shortcut added to the file comes last.
    pub fn shortcuts(&self, binding: impl Into<Binding>) -> Vec<KeySequence> {
        let binding = binding.into();
        let default = |sequence: &KeySequence| match sequence.keys() {
            &[shortcut] => default_action(self.platform, shortcut)
                .is_some_and(|action| Binding::Action(action) == binding),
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
            .map(|sequence| sequence.display_on(self.platform))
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
            "resize" if self.builtin => Msg::Action(ActionMsg::ModeResize),
            "panes" if self.builtin => Msg::Action(ActionMsg::ModePanes),
            "tabs" if self.builtin => Msg::Action(ActionMsg::ModeTabs),
            "scroll" if self.builtin => Msg::Action(ActionMsg::ModeScroll),
            COPY_MODE if self.builtin => Msg::Action(ActionMsg::ModeCopy),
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

/// Digits are matched by their physical key with these modifiers: `Alt`, `Super` (`Cmd`),
/// or `Ctrl` and `Shift` together, whose character depends on the layout.
fn by_physical_digit(mods: ModifiersState) -> bool {
    mods.alt_key() || mods.super_key() || (mods.control_key() && mods.shift_key())
}

/// The digit a key event names as a [`KeyId::Digit`]: with `Alt`, a key of the digit
/// row; with `Super` or `Ctrl+Shift`, a key of the digit row or of the keypad, whose `Shift` level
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
mod tests;
