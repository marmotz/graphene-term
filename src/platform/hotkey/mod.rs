//! Global hotkey of the quick terminal: the `quick_terminal.hotkey` shortcut, written
//! as in `keybindings.toml`, registered with the system so that it toggles the quick
//! terminal from any application.
//!
//! - This module: the translation of a [`Shortcut`] into native key codes, tested on
//!   every platform, and [`Hotkey`], the registration of the running platform.
//! - `x11`: a key grab on the root window, in a thread of its own, outside Wayland.
//! - `portal`: under Wayland, where that grab misses the keys of Wayland windows, the
//!   XDG `GlobalShortcuts` portal, in a thread of its own.
//! - `macos`: a Carbon hot key, on the main thread.
//!
//! A key the platform cannot name is an error, as is a shortcut another application
//! already holds: both are reported and leave the process running without a hotkey.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "linux")]
mod portal;
#[cfg(target_os = "linux")]
mod x11;

use std::ffi::OsStr;
use std::fmt;
use std::sync::Arc;

use winit::keyboard::{ModifiersState, NamedKey};

use crate::i18n::{self, ConfigMsg, ErrorMsg, Lang, Msg, ValueError};
use crate::input::keybindings::{KeyId, Shortcut};

/// What a press of the hotkey runs. It is called from the hotkey thread on Linux.
pub type OnPress = Arc<dyn Fn() + Send + Sync>;

/// What a failure that comes after [`Hotkey::set`] returned runs, from the hotkey
/// thread: only the portal fails that way. It gives the generation and the error to
/// pass to [`Hotkey::failed`].
pub type OnFailure = Arc<dyn Fn(u64, HotkeyError) + Send + Sync>;

/// Why the hotkey cannot be registered.
#[derive(Debug, Clone, PartialEq)]
pub enum HotkeyError {
    /// The key has no code on this platform or keyboard.
    NoEquivalent(String),
    /// Another application already holds the shortcut.
    Taken(String),
    /// The shortcut does not parse.
    Invalid(ValueError),
    /// The Wayland desktop has no global shortcuts portal.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    NoPortal(String),
    /// The desktop, or its user, did not grant the shortcut.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Refused(String),
    /// Any other failure, described by the system.
    Failed(String),
}

impl HotkeyError {
    /// The configuration error of `quick_terminal.hotkey` it is reported as.
    pub fn detail(&self) -> ConfigMsg {
        match self {
            Self::NoEquivalent(hotkey) => ConfigMsg::HotkeyNoKey(hotkey.clone()),
            Self::Taken(hotkey) => ConfigMsg::HotkeyTaken(hotkey.clone()),
            Self::Invalid(reason) => ConfigMsg::InvalidValue {
                path: "quick_terminal.hotkey".to_owned(),
                reason: reason.clone(),
            },
            Self::Failed(detail) => ConfigMsg::HotkeyFailed(detail.clone()),
            Self::NoPortal(hotkey) => ConfigMsg::HotkeyNoPortal(hotkey.clone()),
            Self::Refused(hotkey) => ConfigMsg::HotkeyRefused(hotkey.clone()),
        }
    }
}

/// In English, for the logs.
impl fmt::Display for HotkeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&i18n::text(
            Lang::EnUs,
            &Msg::Error(ErrorMsg::Config(self.detail())),
        ))
    }
}

/// The registered global hotkey of the process.
pub struct Hotkey {
    /// The shortcut registered, or asked to the portal, as written; empty when there
    /// is none.
    current: String,
    /// Why the portal does not watch `current`.
    failure: Option<HotkeyError>,
    /// Number of the last portal session: the failures of the previous ones are stale.
    generation: u64,
    #[cfg(target_os = "linux")]
    grabber: Option<x11::Grabber>,
    /// Whether the session is a Wayland one: the portal is used, never both.
    #[cfg(target_os = "linux")]
    wayland: bool,
    #[cfg(target_os = "linux")]
    session: Option<portal::Session>,
    #[cfg(target_os = "linux")]
    on_failure: OnFailure,
    /// What the hotkey does, shown by the desktop under Wayland.
    #[cfg(target_os = "linux")]
    description: String,
    #[cfg(target_os = "macos")]
    registration: macos::Registration,
    #[cfg(not(target_os = "macos"))]
    on_press: OnPress,
}

impl Hotkey {
    /// No hotkey yet; `on_press` runs at each press of the one [`Hotkey::set`]
    /// registers, and `on_failure` when the portal fails; `description` says what the
    /// hotkey does. On macOS, called on the main thread.
    pub fn new(on_press: OnPress, on_failure: OnFailure, description: String) -> Self {
        #[cfg(not(target_os = "linux"))]
        let _ = (on_failure, description);
        Self {
            current: String::new(),
            failure: None,
            generation: 0,
            #[cfg(target_os = "linux")]
            grabber: None,
            #[cfg(target_os = "linux")]
            wayland: uses_portal(std::env::var_os("WAYLAND_DISPLAY").as_deref()),
            #[cfg(target_os = "linux")]
            session: None,
            #[cfg(target_os = "linux")]
            on_failure,
            #[cfg(target_os = "linux")]
            description,
            #[cfg(target_os = "macos")]
            registration: macos::Registration::new(on_press),
            #[cfg(not(target_os = "macos"))]
            on_press,
        }
    }

    /// Registers `text` in place of the current hotkey, or none when it is empty. A
    /// text equal to the registered one changes nothing, and returns the failure the
    /// portal reported for it since. On error, no hotkey is left.
    ///
    /// Under Wayland the desktop answers later: a refusal reaches `on_failure`.
    pub fn set(&mut self, text: &str) -> Result<(), HotkeyError> {
        if text == self.current {
            return self.failure.clone().map_or(Ok(()), Err);
        }
        self.clear();
        if text.is_empty() {
            return Ok(());
        }
        let shortcut = Shortcut::parse(text).map_err(HotkeyError::Invalid)?;
        self.register(text, shortcut)?;
        self.current = text.to_owned();
        Ok(())
    }

    /// Records that the portal session `generation` failed with `error`, which
    /// [`Hotkey::set`] then returns. `false` for a session replaced since.
    pub fn failed(&mut self, generation: u64, error: HotkeyError) -> bool {
        let applies = generation == self.generation && !self.current.is_empty();
        if applies {
            self.failure = Some(error);
        }
        applies
    }

    /// Asks the portal for the shortcut: its answer comes later.
    #[cfg(target_os = "linux")]
    fn register_portal(&mut self, text: &str, shortcut: Shortcut) -> Result<(), HotkeyError> {
        let trigger =
            portal_trigger(shortcut).ok_or_else(|| HotkeyError::NoEquivalent(text.to_owned()))?;
        let binding = portal::Binding {
            hotkey: text.to_owned(),
            trigger,
            description: self.description.clone(),
        };
        self.generation += 1;
        let generation = self.generation;
        let on_failure = self.on_failure.clone();
        let session = portal::start(binding, self.on_press.clone(), move |error| {
            on_failure(generation, error);
        })
        .map_err(|error| HotkeyError::Failed(error.to_string()))?;
        self.session = Some(session);
        Ok(())
    }

    #[cfg(target_os = "linux")]
    fn register(&mut self, text: &str, shortcut: Shortcut) -> Result<(), HotkeyError> {
        if self.wayland {
            return self.register_portal(text, shortcut);
        }
        let key =
            x11_key(shortcut.key()).ok_or_else(|| HotkeyError::NoEquivalent(text.to_owned()))?;
        if self.grabber.is_none() {
            let grabber = x11::Grabber::start(self.on_press.clone())
                .map_err(|error| HotkeyError::Failed(format!("{error:#}")))?;
            self.grabber = Some(grabber);
        }
        let Some(grabber) = self.grabber.as_mut() else {
            return Err(HotkeyError::Failed("no X11 connection".into()));
        };
        grabber.grab(text, key, x11_modifiers(shortcut.mods()))
    }

    #[cfg(target_os = "macos")]
    fn register(&mut self, text: &str, shortcut: Shortcut) -> Result<(), HotkeyError> {
        let code = macos_key_code(shortcut.key())
            .ok_or_else(|| HotkeyError::NoEquivalent(text.to_owned()))?;
        self.registration
            .register(text, code, carbon_modifiers(shortcut.mods()))
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    fn register(&mut self, _text: &str, _shortcut: Shortcut) -> Result<(), HotkeyError> {
        let _ = &self.on_press;
        Err(HotkeyError::Failed("unsupported platform".into()))
    }

    /// Releases the registered hotkey.
    fn clear(&mut self) {
        if self.current.is_empty() {
            return;
        }
        #[cfg(target_os = "linux")]
        if let Some(grabber) = self.grabber.as_mut() {
            grabber.ungrab();
        }
        #[cfg(target_os = "linux")]
        {
            self.session = None;
        }
        #[cfg(target_os = "macos")]
        self.registration.unregister();
        self.current.clear();
        self.failure = None;
    }
}

/// Whether the hotkey goes through the portal: under Wayland, `wayland_display` being
/// the value of `WAYLAND_DISPLAY`. The environment tells, not the event loop: the quick
/// terminal process runs on XWayland there.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn uses_portal(wayland_display: Option<&OsStr>) -> bool {
    wayland_display.is_some_and(|display| !display.is_empty())
}

/// A key as X11 names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum X11Key {
    /// A keysym, looked up in the keyboard mapping.
    Keysym(u32),
    /// A physical key of the digit row, by its keycode (evdev keycodes plus 8).
    Keycode(u8),
}

/// Keysyms of the named keys a shortcut may use (`<X11/keysymdef.h>` and
/// `<X11/XF86keysym.h>`); the function keys are computed from `F1`.
const X11_NAMED: &[(NamedKey, u32)] = &[
    (NamedKey::ArrowLeft, 0xff51),
    (NamedKey::ArrowUp, 0xff52),
    (NamedKey::ArrowRight, 0xff53),
    (NamedKey::ArrowDown, 0xff54),
    (NamedKey::PageUp, 0xff55),
    (NamedKey::PageDown, 0xff56),
    (NamedKey::Home, 0xff50),
    (NamedKey::End, 0xff57),
    (NamedKey::Insert, 0xff63),
    (NamedKey::Delete, 0xffff),
    (NamedKey::Backspace, 0xff08),
    (NamedKey::Tab, 0xff09),
    (NamedKey::Enter, 0xff0d),
    (NamedKey::Escape, 0xff1b),
    (NamedKey::Space, 0x0020),
    (NamedKey::ContextMenu, 0xff67),
    (NamedKey::PrintScreen, 0xff61),
    (NamedKey::Pause, 0xff13),
    (NamedKey::ScrollLock, 0xff14),
    (NamedKey::Copy, 0x1008_ff57),
    (NamedKey::Cut, 0x1008_ff58),
    (NamedKey::Paste, 0x1008_ff6d),
];

/// Keysym of `F1`; `F2` to `F24` follow it.
const X11_F1: u32 = 0xffbe;

/// The function keys, in order.
const FUNCTION_KEYS: [NamedKey; 24] = [
    NamedKey::F1,
    NamedKey::F2,
    NamedKey::F3,
    NamedKey::F4,
    NamedKey::F5,
    NamedKey::F6,
    NamedKey::F7,
    NamedKey::F8,
    NamedKey::F9,
    NamedKey::F10,
    NamedKey::F11,
    NamedKey::F12,
    NamedKey::F13,
    NamedKey::F14,
    NamedKey::F15,
    NamedKey::F16,
    NamedKey::F17,
    NamedKey::F18,
    NamedKey::F19,
    NamedKey::F20,
    NamedKey::F21,
    NamedKey::F22,
    NamedKey::F23,
    NamedKey::F24,
];

/// The X11 name of `key`: its keysym, a Latin-1 character being its own keysym, or the
/// keycode of a digit matched on its physical key. `None` for a key X11 cannot name.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn x11_key(key: KeyId) -> Option<X11Key> {
    match key {
        KeyId::Char(c) => {
            let code = u32::from(c);
            ((0x20..=0x7e).contains(&code) || (0xa0..=0xff).contains(&code))
                .then_some(X11Key::Keysym(code))
        }
        // `KEY_1` is evdev 2 and `KEY_0` evdev 11; X11 adds 8.
        KeyId::Digit(0) => Some(X11Key::Keycode(19)),
        KeyId::Digit(digit @ 1..=9) => Some(X11Key::Keycode(9 + digit)),
        KeyId::Digit(_) => None,
        KeyId::Named(named) => {
            if let Some(index) = FUNCTION_KEYS.iter().position(|&f| f == named) {
                return Some(X11Key::Keysym(X11_F1 + index as u32));
            }
            X11_NAMED
                .iter()
                .find(|&&(known, _)| known == named)
                .map(|&(_, keysym)| X11Key::Keysym(keysym))
        }
    }
}

/// xkbcommon names of the ASCII punctuation, by range: from space (0x20) to `/`.
const ASCII_SPACE_TO_SLASH: [&str; 16] = [
    "space",
    "exclam",
    "quotedbl",
    "numbersign",
    "dollar",
    "percent",
    "ampersand",
    "apostrophe",
    "parenleft",
    "parenright",
    "asterisk",
    "plus",
    "comma",
    "minus",
    "period",
    "slash",
];

/// From `:` (0x3a) to `@`.
const ASCII_COLON_TO_AT: [&str; 7] = [
    "colon",
    "semicolon",
    "less",
    "equal",
    "greater",
    "question",
    "at",
];

/// From `[` (0x5b) to the backquote.
const ASCII_BRACKET_TO_GRAVE: [&str; 6] = [
    "bracketleft",
    "backslash",
    "bracketright",
    "asciicircum",
    "underscore",
    "grave",
];

/// From `{` (0x7b) to `~`.
const ASCII_BRACE_TO_TILDE: [&str; 4] = ["braceleft", "bar", "braceright", "asciitilde"];

/// From the no-break space (0xa0) to `ÿ`.
const LATIN1_NAMES: [&str; 96] = [
    "nobreakspace",
    "exclamdown",
    "cent",
    "sterling",
    "currency",
    "yen",
    "brokenbar",
    "section",
    "diaeresis",
    "copyright",
    "ordfeminine",
    "guillemotleft",
    "notsign",
    "hyphen",
    "registered",
    "macron",
    "degree",
    "plusminus",
    "twosuperior",
    "threesuperior",
    "acute",
    "mu",
    "paragraph",
    "periodcentered",
    "cedilla",
    "onesuperior",
    "masculine",
    "guillemotright",
    "onequarter",
    "onehalf",
    "threequarters",
    "questiondown",
    "Agrave",
    "Aacute",
    "Acircumflex",
    "Atilde",
    "Adiaeresis",
    "Aring",
    "AE",
    "Ccedilla",
    "Egrave",
    "Eacute",
    "Ecircumflex",
    "Ediaeresis",
    "Igrave",
    "Iacute",
    "Icircumflex",
    "Idiaeresis",
    "ETH",
    "Ntilde",
    "Ograve",
    "Oacute",
    "Ocircumflex",
    "Otilde",
    "Odiaeresis",
    "multiply",
    "Oslash",
    "Ugrave",
    "Uacute",
    "Ucircumflex",
    "Udiaeresis",
    "Yacute",
    "THORN",
    "ssharp",
    "agrave",
    "aacute",
    "acircumflex",
    "atilde",
    "adiaeresis",
    "aring",
    "ae",
    "ccedilla",
    "egrave",
    "eacute",
    "ecircumflex",
    "ediaeresis",
    "igrave",
    "iacute",
    "icircumflex",
    "idiaeresis",
    "eth",
    "ntilde",
    "ograve",
    "oacute",
    "ocircumflex",
    "otilde",
    "odiaeresis",
    "division",
    "oslash",
    "ugrave",
    "uacute",
    "ucircumflex",
    "udiaeresis",
    "yacute",
    "thorn",
    "ydiaeresis",
];

/// xkbcommon names of the keysyms of [`X11_NAMED`], `space` aside.
const NAMED_KEYSYM_NAMES: [(NamedKey, &str); 21] = [
    (NamedKey::ArrowLeft, "Left"),
    (NamedKey::ArrowUp, "Up"),
    (NamedKey::ArrowRight, "Right"),
    (NamedKey::ArrowDown, "Down"),
    (NamedKey::PageUp, "Page_Up"),
    (NamedKey::PageDown, "Page_Down"),
    (NamedKey::Home, "Home"),
    (NamedKey::End, "End"),
    (NamedKey::Insert, "Insert"),
    (NamedKey::Delete, "Delete"),
    (NamedKey::Backspace, "BackSpace"),
    (NamedKey::Tab, "Tab"),
    (NamedKey::Enter, "Return"),
    (NamedKey::Escape, "Escape"),
    (NamedKey::ContextMenu, "Menu"),
    (NamedKey::PrintScreen, "Print"),
    (NamedKey::Pause, "Pause"),
    (NamedKey::ScrollLock, "Scroll_Lock"),
    (NamedKey::Copy, "XF86Copy"),
    (NamedKey::Cut, "XF86Cut"),
    (NamedKey::Paste, "XF86Paste"),
];

/// The xkbcommon name (`xkbcommon-keysyms.h` without `XKB_KEY_`) of the Latin-1
/// character `c`.
fn character_name(c: char) -> Option<String> {
    let code = u32::from(c);
    let named = |first: u32, names: &[&str]| {
        let index = usize::try_from(code.checked_sub(first)?).ok()?;
        names.get(index).map(|&name| name.to_owned())
    };
    if c.is_ascii_alphanumeric() {
        return Some(c.to_string());
    }
    named(0x20, &ASCII_SPACE_TO_SLASH)
        .or_else(|| named(0x3a, &ASCII_COLON_TO_AT))
        .or_else(|| named(0x5b, &ASCII_BRACKET_TO_GRAVE))
        .or_else(|| named(0x7b, &ASCII_BRACE_TO_TILDE))
        .or_else(|| named(0xa0, &LATIN1_NAMES))
}

/// `shortcut` as the shortcuts specification of freedesktop.org writes it, the
/// `preferred_trigger` of the portal: `CTRL+ALT+Return`. `None` for a key without
/// keysym name.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn portal_trigger(shortcut: Shortcut) -> Option<String> {
    let key = match shortcut.key() {
        KeyId::Char(c) => character_name(c)?,
        KeyId::Digit(digit) => char::from_digit(digit.into(), 10)?.to_string(),
        KeyId::Named(NamedKey::Space) => "space".to_owned(),
        KeyId::Named(named) => match FUNCTION_KEYS.iter().position(|&f| f == named) {
            Some(index) => format!("F{}", index + 1),
            None => NAMED_KEYSYM_NAMES
                .iter()
                .find(|&&(known, _)| known == named)
                .map(|&(_, name)| name.to_owned())?,
        },
    };
    let mods = shortcut.mods();
    let mut trigger: String = [
        (ModifiersState::CONTROL, "CTRL+"),
        (ModifiersState::ALT, "ALT+"),
        (ModifiersState::SHIFT, "SHIFT+"),
        (ModifiersState::SUPER, "LOGO+"),
    ]
    .iter()
    .filter(|(modifier, _)| mods.contains(*modifier))
    .map(|&(_, name)| name)
    .collect();
    trigger.push_str(&key);
    Some(trigger)
}

/// X11 modifier masks: `Shift`, `Control`, `Mod1` (Alt) and `Mod4` (Super).
pub const X11_SHIFT: u16 = 1 << 0;
const X11_CONTROL: u16 = 1 << 2;
const X11_MOD1: u16 = 1 << 3;
const X11_MOD4: u16 = 1 << 6;

/// The X11 modifier mask of `mods`.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn x11_modifiers(mods: ModifiersState) -> u16 {
    [
        (ModifiersState::SHIFT, X11_SHIFT),
        (ModifiersState::CONTROL, X11_CONTROL),
        (ModifiersState::ALT, X11_MOD1),
        (ModifiersState::SUPER, X11_MOD4),
    ]
    .iter()
    .filter(|(modifier, _)| mods.contains(*modifier))
    .fold(0, |mask, (_, bit)| mask | bit)
}

/// The keycodes typing `keysym` in a keyboard mapping (`GetKeyboardMapping` from
/// `min_keycode`, `per_keycode` keysyms per keycode), and whether they take `Shift`.
/// Every key is returned, a keysym being often on several (`F24`); unshifted keys are
/// preferred, and the other groups of the layout are ignored. `None` when no key types
/// it.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn find_keycodes(
    min_keycode: u8,
    per_keycode: u8,
    keysyms: &[u32],
    keysym: u32,
) -> Option<(Vec<u8>, bool)> {
    let per = usize::from(per_keycode).max(1);
    for column in 0..per.min(2) {
        let codes: Vec<u8> = keysyms
            .chunks(per)
            .enumerate()
            .filter(|(_, row)| row.get(column) == Some(&keysym))
            .filter_map(|(index, _)| u8::try_from(usize::from(min_keycode) + index).ok())
            .collect();
        if !codes.is_empty() {
            return Some((codes, column == 1));
        }
    }
    None
}

/// Whether a key press at `time` is an automatic repeat: X11 sends a release and a
/// press of the same time for each repeat of a held key.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn is_repeat(last_release: Option<u32>, time: u32) -> bool {
    last_release == Some(time)
}

/// macOS virtual key codes (`kVK_*` of `HIToolbox/Events.h`) of the characters of the
/// US ANSI layout: a character shortcut is matched on that physical key.
const MACOS_CHARS: &[(char, u32)] = &[
    ('a', 0x00),
    ('s', 0x01),
    ('d', 0x02),
    ('f', 0x03),
    ('h', 0x04),
    ('g', 0x05),
    ('z', 0x06),
    ('x', 0x07),
    ('c', 0x08),
    ('v', 0x09),
    ('b', 0x0b),
    ('q', 0x0c),
    ('w', 0x0d),
    ('e', 0x0e),
    ('r', 0x0f),
    ('y', 0x10),
    ('t', 0x11),
    ('1', 0x12),
    ('2', 0x13),
    ('3', 0x14),
    ('4', 0x15),
    ('6', 0x16),
    ('5', 0x17),
    ('=', 0x18),
    ('9', 0x19),
    ('7', 0x1a),
    ('-', 0x1b),
    ('8', 0x1c),
    ('0', 0x1d),
    (']', 0x1e),
    ('o', 0x1f),
    ('u', 0x20),
    ('[', 0x21),
    ('i', 0x22),
    ('p', 0x23),
    ('l', 0x25),
    ('j', 0x26),
    ('\'', 0x27),
    ('k', 0x28),
    (';', 0x29),
    ('\\', 0x2a),
    (',', 0x2b),
    ('/', 0x2c),
    ('n', 0x2d),
    ('m', 0x2e),
    ('.', 0x2f),
    ('`', 0x32),
];

/// macOS virtual key codes of the named keys. `Insert` is `kVK_Help`, where Mac
/// keyboards have it; `Delete` is `kVK_ForwardDelete`.
const MACOS_NAMED: &[(NamedKey, u32)] = &[
    (NamedKey::Enter, 0x24),
    (NamedKey::Tab, 0x30),
    (NamedKey::Space, 0x31),
    (NamedKey::Backspace, 0x33),
    (NamedKey::Escape, 0x35),
    (NamedKey::Insert, 0x72),
    (NamedKey::Home, 0x73),
    (NamedKey::PageUp, 0x74),
    (NamedKey::Delete, 0x75),
    (NamedKey::End, 0x77),
    (NamedKey::PageDown, 0x79),
    (NamedKey::ArrowLeft, 0x7b),
    (NamedKey::ArrowRight, 0x7c),
    (NamedKey::ArrowDown, 0x7d),
    (NamedKey::ArrowUp, 0x7e),
    (NamedKey::F1, 0x7a),
    (NamedKey::F2, 0x78),
    (NamedKey::F3, 0x63),
    (NamedKey::F4, 0x76),
    (NamedKey::F5, 0x60),
    (NamedKey::F6, 0x61),
    (NamedKey::F7, 0x62),
    (NamedKey::F8, 0x64),
    (NamedKey::F9, 0x65),
    (NamedKey::F10, 0x6d),
    (NamedKey::F11, 0x67),
    (NamedKey::F12, 0x6f),
    (NamedKey::F13, 0x69),
    (NamedKey::F14, 0x6b),
    (NamedKey::F15, 0x71),
    (NamedKey::F16, 0x6a),
    (NamedKey::F17, 0x40),
    (NamedKey::F18, 0x4f),
    (NamedKey::F19, 0x50),
    (NamedKey::F20, 0x5a),
];

/// The macOS virtual key code of `key`. `None` for a key Mac keyboards lack (`F21` and
/// above, `PrintScreen`, `Copy`...) or a character off the US ANSI layout.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn macos_key_code(key: KeyId) -> Option<u32> {
    let char_code = |c: char| {
        MACOS_CHARS
            .iter()
            .find(|&&(known, _)| known == c)
            .map(|&(_, code)| code)
    };
    match key {
        KeyId::Char(c) => char_code(c),
        KeyId::Digit(digit) => char::from_digit(digit.into(), 10).and_then(char_code),
        KeyId::Named(named) => MACOS_NAMED
            .iter()
            .find(|&&(known, _)| known == named)
            .map(|&(_, code)| code),
    }
}

/// Carbon modifier masks (`cmdKey`, `shiftKey`, `optionKey`, `controlKey` of
/// `HIToolbox/Events.h`).
const CARBON_CMD: u32 = 1 << 8;
const CARBON_SHIFT: u32 = 1 << 9;
const CARBON_OPTION: u32 = 1 << 11;
const CARBON_CONTROL: u32 = 1 << 12;

/// The Carbon modifier mask of `mods`: `Super` is the Command key, as winit reports it.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn carbon_modifiers(mods: ModifiersState) -> u32 {
    [
        (ModifiersState::SHIFT, CARBON_SHIFT),
        (ModifiersState::CONTROL, CARBON_CONTROL),
        (ModifiersState::ALT, CARBON_OPTION),
        (ModifiersState::SUPER, CARBON_CMD),
    ]
    .iter()
    .filter(|(modifier, _)| mods.contains(*modifier))
    .fold(0, |mask, (_, bit)| mask | bit)
}

#[cfg(test)]
mod tests;
