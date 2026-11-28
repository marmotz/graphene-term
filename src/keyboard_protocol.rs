//! Encoding of key events into the bytes written to the PTY: the kitty keyboard
//! protocol, xterm's modifyOtherKeys, and the legacy xterm encoding.
//!
//! Written from the kitty specification
//! (<https://sw.kovidgoyal.net/kitty/keyboard-protocol/>) and the xterm control
//! sequences. [`encode`] picks the encoding from the pane's state: an active kitty
//! flag first, then the modifyOtherKeys level, then the legacy encoding.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use alacritty_terminal::term::TermMode;
use winit::event::{ElementState, KeyEvent};
use winit::keyboard::{
    Key, KeyCode, KeyLocation, ModifiersState, NamedKey, NativeKeyCode, PhysicalKey,
};
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;

/// What happened to the key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyEventKind {
    Press,
    Repeat,
    Release,
}

impl KeyEventKind {
    /// The kind of a winit key event: a release, a held key repeating, or a press.
    pub fn of(state: ElementState, repeat: bool) -> Self {
        match (state, repeat) {
            (ElementState::Released, _) => KeyEventKind::Release,
            (ElementState::Pressed, true) => KeyEventKind::Repeat,
            (ElementState::Pressed, false) => KeyEventKind::Press,
        }
    }

    /// Event type number of the kitty protocol.
    fn number(self) -> u8 {
        match self {
            KeyEventKind::Press => 1,
            KeyEventKind::Repeat => 2,
            KeyEventKind::Release => 3,
        }
    }
}

/// A key event with everything the encodings need, apart from the terminal state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyInput {
    /// The key as the layout gives it, Shift applied (`A` for Shift+a).
    pub key: Key,
    /// The key with no modifier applied (`a` for Shift+a): the kitty key code.
    pub unmodified: Key,
    /// The physical key: the base layout key of the kitty protocol.
    pub physical: PhysicalKey,
    pub location: KeyLocation,
    /// The text the key types, if any.
    pub text: Option<String>,
    pub mods: ModifiersState,
    /// Lock states, reported by the kitty protocol. winit 0.30 does not give them, so
    /// [`KeyInput::from_event`] leaves them off.
    pub caps_lock: bool,
    pub num_lock: bool,
    pub kind: KeyEventKind,
}

impl KeyInput {
    /// A press of `key` typing `text`, with no physical key: what the tests know of a
    /// key.
    #[cfg(test)]
    pub fn new(key: Key, text: Option<&str>, mods: ModifiersState) -> Self {
        let unmodified = match &key {
            Key::Character(c) => Key::Character(c.to_lowercase().into()),
            other => other.clone(),
        };
        KeyInput {
            key,
            unmodified,
            physical: PhysicalKey::Unidentified(winit::keyboard::NativeKeyCode::Unidentified),
            location: KeyLocation::Standard,
            text: text.map(str::to_owned),
            mods,
            caps_lock: false,
            num_lock: false,
            kind: KeyEventKind::Press,
        }
    }

    /// The input of a winit key event, with the modifiers held at that time.
    pub fn from_event(event: &KeyEvent, mods: ModifiersState) -> Self {
        KeyInput {
            key: event.logical_key.clone(),
            unmodified: event.key_without_modifiers(),
            physical: event.physical_key,
            location: event.location,
            text: event.text.as_ref().map(|t| t.to_string()),
            mods,
            caps_lock: false,
            num_lock: false,
            kind: KeyEventKind::of(event.state, event.repeat),
        }
    }
}

/// The modifyOtherKeys level set by the program with `CSI > 4 ; <level> m`, shared by
/// the PTY thread, which sets it, and the keyboard path, which reads it to encode the
/// keys without locking the terminal. Global to the terminal, not per screen, as in
/// xterm; a full reset (`ESC c`) sets it back to 0.
#[derive(Debug, Clone, Default)]
pub struct ModifyOtherKeys(Arc<AtomicU8>);

impl ModifyOtherKeys {
    /// The current level: 0 (off), 1 or 2.
    pub fn level(&self) -> u8 {
        self.0.load(Ordering::Relaxed)
    }

    pub fn set(&self, level: u8) {
        self.0.store(level, Ordering::Relaxed);
    }

    /// The reply to `CSI ? 4 m`: `CSI > 4 ; <level> m`.
    pub fn report(&self) -> Vec<u8> {
        format!("\x1b[>4;{}m", self.level()).into_bytes()
    }
}

/// The physical keys of a pane whose press was written to its program, so their release
/// is sent there and only there, whichever pane has the focus when the key comes up.
/// A key taken by a shortcut or the editor never enters it: the program never saw it
/// go down. Releases only exist in a kitty mode with `REPORT_EVENT_TYPES`: outside it
/// nothing is kept, and the keys kept are forgotten, so a program that left the mode
/// and enters it again gets no stale release.
#[derive(Debug, Default)]
pub struct SentKeys(HashSet<PhysicalKey>);

impl SentKeys {
    /// Notes that the press (or repeat) of `physical` was written to the program in
    /// `mode`. A key winit cannot identify is not kept: its release could not be told
    /// apart from another's.
    pub fn press(&mut self, physical: PhysicalKey, mode: TermMode) {
        if !mode.contains(TermMode::REPORT_EVENT_TYPES) {
            self.0.clear();
        } else if physical != PhysicalKey::Unidentified(NativeKeyCode::Unidentified) {
            self.0.insert(physical);
        }
    }

    /// Whether the release of `physical` is owed to the program.
    pub fn owes(&self, physical: PhysicalKey) -> bool {
        self.0.contains(&physical)
    }

    /// The bytes of the release `input` for the program in `mode`, with the
    /// modifyOtherKeys level `modify_other_keys`; `None` when its press was not sent or
    /// the mode reports no event types. The key is forgotten either way.
    pub fn release(
        &mut self,
        input: &KeyInput,
        mode: TermMode,
        modify_other_keys: u8,
    ) -> Option<Vec<u8>> {
        if !mode.contains(TermMode::REPORT_EVENT_TYPES) {
            self.0.clear();
            return None;
        }
        if !self.0.remove(&input.physical) {
            return None;
        }
        encode(input, mode, modify_other_keys)
    }

    /// Forgets every key, as when the window loses the focus: no key stays down for the
    /// program.
    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Converts a key event into the bytes to write to the PTY, given the terminal mode
/// and the modifyOtherKeys level (0, 1 or 2) set by the program. `None` sends nothing.
pub fn encode(input: &KeyInput, mode: TermMode, modify_other_keys: u8) -> Option<Vec<u8>> {
    if mode.intersects(TermMode::KITTY_KEYBOARD_PROTOCOL) {
        return kitty(input, mode);
    }
    // The legacy encodings have no release, and a repeat is a press again.
    if input.kind == KeyEventKind::Release {
        return None;
    }
    if modify_other_keys > 0
        && let Some(bytes) = modify_other_key(input, modify_other_keys)
    {
        return Some(bytes);
    }
    key_to_bytes(&input.key, input.text.as_deref(), input.mods, mode)
}

// Kitty keyboard protocol.

const KITTY_SHIFT: u8 = 1;
const KITTY_ALT: u8 = 2;
const KITTY_CTRL: u8 = 4;
const KITTY_SUPER: u8 = 8;
const KITTY_CAPS_LOCK: u8 = 64;
const KITTY_NUM_LOCK: u8 = 128;

/// How the kitty protocol treats a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    /// A key typing text: sent as text unless a modifier other than Shift is held.
    Text,
    /// Enter, Tab, Backspace: their legacy byte when unmodified, so `reset` can still
    /// be typed after a program left the mode on.
    Control,
    /// A key with no text: always an escape sequence.
    Functional,
    /// A modifier or lock key, carrying its own kitty modifier bit (0 for the locks):
    /// only reported with "all keys as escape codes".
    Modifier(u8),
}

/// The kitty number of a key, the final byte of its sequence and its class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct KittyKey {
    number: u32,
    /// `u`, `~`, or the letter of the `CSI 1;mods X` form.
    terminator: u8,
    class: Class,
}

impl KittyKey {
    fn new(number: u32, terminator: u8, class: Class) -> Self {
        KittyKey {
            number,
            terminator,
            class,
        }
    }

    fn functional(number: u32) -> Self {
        KittyKey::new(number, b'u', Class::Functional)
    }
}

fn kitty(input: &KeyInput, mode: TermMode) -> Option<Vec<u8>> {
    let all_keys = mode.contains(TermMode::REPORT_ALL_KEYS_AS_ESC);
    let events = mode.contains(TermMode::REPORT_EVENT_TYPES);
    let kind = match input.kind {
        KeyEventKind::Release if !events => return None,
        KeyEventKind::Repeat if !events => KeyEventKind::Press,
        other => other,
    };
    let key = kitty_key(input)?;
    let mut mods = kitty_mods(input);
    if let Class::Modifier(bit) = key.class {
        // The bit of the modifier key itself follows this event.
        if kind == KeyEventKind::Release {
            mods &= !bit;
        } else {
            mods |= bit;
        }
    }

    if !all_keys {
        let locks = KITTY_CAPS_LOCK | KITTY_NUM_LOCK;
        match key.class {
            Class::Modifier(_) => return None,
            Class::Control => {
                if kind == KeyEventKind::Release {
                    return None;
                }
                if mods & !locks == 0 {
                    return Some(vec![key.number as u8]);
                }
            }
            Class::Text => {
                // The locks are not reported for text keys, to keep them usable.
                mods &= !locks;
                if mods & !KITTY_SHIFT == 0 {
                    if kind == KeyEventKind::Release {
                        return None;
                    }
                    let text = input.text.as_deref().filter(|t| is_reportable_text(t))?;
                    return Some(text.as_bytes().to_vec());
                }
            }
            Class::Functional => {}
        }
    }

    let alternates = if mode.contains(TermMode::REPORT_ALTERNATE_KEYS) && key.class == Class::Text {
        alternate_keys(input, key.number)
    } else {
        (None, None)
    };
    let text = if all_keys
        && mode.contains(TermMode::REPORT_ASSOCIATED_TEXT)
        && kind != KeyEventKind::Release
        && !input.mods.control_key()
        && !input.mods.super_key()
    {
        input.text.as_deref().filter(|t| is_reportable_text(t))
    } else {
        None
    };
    Some(kitty_sequence(key, alternates, mods, kind, text))
}

/// Writes `CSI number[:shifted[:base]] ; mods[:event] [; text] terminator`, or the
/// `CSI 1;mods X` form of the letter keys, leaving out the default fields.
fn kitty_sequence(
    key: KittyKey,
    (shifted, base): (Option<u32>, Option<u32>),
    mods: u8,
    kind: KeyEventKind,
    text: Option<&str>,
) -> Vec<u8> {
    let mut mods_field = String::new();
    if mods != 0 || kind != KeyEventKind::Press {
        mods_field = (u32::from(mods) + 1).to_string();
        if kind != KeyEventKind::Press {
            mods_field.push_str(&format!(":{}", kind.number()));
        }
    }
    let terminator = char::from(key.terminator);
    if terminator.is_ascii_uppercase() {
        return if mods_field.is_empty() {
            format!("\x1b[{terminator}")
        } else {
            format!("\x1b[1;{mods_field}{terminator}")
        }
        .into_bytes();
    }

    let mut sequence = format!("\x1b[{}", key.number);
    match (shifted, base) {
        (Some(shifted), Some(base)) => sequence.push_str(&format!(":{shifted}:{base}")),
        (Some(shifted), None) => sequence.push_str(&format!(":{shifted}")),
        (None, Some(base)) => sequence.push_str(&format!("::{base}")),
        (None, None) => {}
    }
    if !mods_field.is_empty() || text.is_some() {
        sequence.push(';');
        sequence.push_str(&mods_field);
    }
    if let Some(text) = text {
        let codes: Vec<String> = text.chars().map(|c| u32::from(c).to_string()).collect();
        sequence.push(';');
        sequence.push_str(&codes.join(":"));
    }
    sequence.push(terminator);
    sequence.into_bytes()
}

/// Text the kitty protocol may send or embed: no control code (C0, DEL or C1).
fn is_reportable_text(text: &str) -> bool {
    !text.is_empty() && !text.chars().any(char::is_control)
}

/// The kitty modifier bits held, the locks included.
fn kitty_mods(input: &KeyInput) -> u8 {
    let mods = input.mods;
    let mut bits = 0;
    for (held, bit) in [
        (mods.shift_key(), KITTY_SHIFT),
        (mods.alt_key(), KITTY_ALT),
        (mods.control_key(), KITTY_CTRL),
        (mods.super_key(), KITTY_SUPER),
        (input.caps_lock, KITTY_CAPS_LOCK),
        (input.num_lock, KITTY_NUM_LOCK),
    ] {
        if held {
            bits |= bit;
        }
    }
    bits
}

/// The shifted key (only with Shift held) and the base layout key of a text key,
/// each left out when it is the key code itself.
fn alternate_keys(input: &KeyInput, code: u32) -> (Option<u32>, Option<u32>) {
    let shifted = match &input.key {
        Key::Character(c) if input.mods.shift_key() => single_char(c).map(u32::from),
        _ => None,
    }
    .filter(|&shifted| shifted != code);
    let base = base_layout_char(input.physical)
        .map(u32::from)
        .filter(|&base| base != code);
    (shifted, base)
}

fn single_char(text: &str) -> Option<char> {
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => Some(c),
        _ => None,
    }
}

/// The kitty number and class of a key, `None` for a key with no kitty number.
fn kitty_key(input: &KeyInput) -> Option<KittyKey> {
    if input.location == KeyLocation::Numpad
        && let Some(key) = keypad_key(input)
    {
        return Some(key);
    }
    match &input.key {
        Key::Named(named) => named_key(*named, input.location),
        _ => {
            let code = match &input.unmodified {
                Key::Character(c) => single_char(c).map(lowercase).map_or(0, u32::from),
                Key::Named(NamedKey::Space) => u32::from(' '),
                _ => 0,
            };
            // A key with no code still reports its text, as key 0.
            if code == 0 && input.text.as_deref().is_none_or(|t| !is_reportable_text(t)) {
                return None;
            }
            Some(KittyKey::new(code, b'u', Class::Text))
        }
    }
}

fn lowercase(c: char) -> char {
    let mut lower = c.to_lowercase();
    match (lower.next(), lower.next()) {
        (Some(l), None) => l,
        _ => c,
    }
}

/// The dedicated numbers of the keypad keys (kitty `KP_*`).
fn keypad_key(input: &KeyInput) -> Option<KittyKey> {
    let navigation = |number| Some(KittyKey::functional(number));
    if let Key::Named(named) = &input.key {
        return match named {
            NamedKey::Enter => navigation(57414),
            NamedKey::ArrowLeft => navigation(57417),
            NamedKey::ArrowRight => navigation(57418),
            NamedKey::ArrowUp => navigation(57419),
            NamedKey::ArrowDown => navigation(57420),
            NamedKey::PageUp => navigation(57421),
            NamedKey::PageDown => navigation(57422),
            NamedKey::Home => navigation(57423),
            NamedKey::End => navigation(57424),
            NamedKey::Insert => navigation(57425),
            NamedKey::Delete => navigation(57426),
            // The middle key with Num Lock off.
            NamedKey::Clear => navigation(57427),
            _ => None,
        };
    }
    let number = match input.physical {
        PhysicalKey::Code(code) => match code {
            KeyCode::Numpad0 => 57399,
            KeyCode::Numpad1 => 57400,
            KeyCode::Numpad2 => 57401,
            KeyCode::Numpad3 => 57402,
            KeyCode::Numpad4 => 57403,
            KeyCode::Numpad5 => 57404,
            KeyCode::Numpad6 => 57405,
            KeyCode::Numpad7 => 57406,
            KeyCode::Numpad8 => 57407,
            KeyCode::Numpad9 => 57408,
            KeyCode::NumpadDecimal => 57409,
            KeyCode::NumpadDivide => 57410,
            KeyCode::NumpadMultiply => 57411,
            KeyCode::NumpadSubtract => 57412,
            KeyCode::NumpadAdd => 57413,
            KeyCode::NumpadEqual => 57415,
            KeyCode::NumpadComma => 57416,
            _ => return None,
        },
        // No physical key: tell the keypad key by what it types.
        PhysicalKey::Unidentified(_) => match &input.key {
            Key::Character(c) => match single_char(c)? {
                digit @ '0'..='9' => 57399 + (u32::from(digit) - u32::from('0')),
                '.' => 57409,
                '/' => 57410,
                '*' => 57411,
                '-' => 57412,
                '+' => 57413,
                '=' => 57415,
                ',' => 57416,
                _ => return None,
            },
            _ => return None,
        },
    };
    Some(KittyKey::new(number, b'u', Class::Text))
}

fn named_key(named: NamedKey, location: KeyLocation) -> Option<KittyKey> {
    let right = location == KeyLocation::Right;
    let side = |left: u32, bit: u8| {
        let number = if right { left + 6 } else { left };
        Some(KittyKey::new(number, b'u', Class::Modifier(bit)))
    };
    let letter = |letter: u8| Some(KittyKey::new(1, letter, Class::Functional));
    let tilde = |number: u32| Some(KittyKey::new(number, b'~', Class::Functional));
    let u = |number: u32| Some(KittyKey::functional(number));
    let lock = |number: u32| Some(KittyKey::new(number, b'u', Class::Modifier(0)));
    match named {
        NamedKey::Escape => u(27),
        NamedKey::Enter => Some(KittyKey::new(13, b'u', Class::Control)),
        NamedKey::Tab => Some(KittyKey::new(9, b'u', Class::Control)),
        NamedKey::Backspace => Some(KittyKey::new(127, b'u', Class::Control)),
        NamedKey::Space => Some(KittyKey::new(32, b'u', Class::Text)),
        NamedKey::Insert => tilde(2),
        NamedKey::Delete => tilde(3),
        NamedKey::ArrowLeft => letter(b'D'),
        NamedKey::ArrowRight => letter(b'C'),
        NamedKey::ArrowUp => letter(b'A'),
        NamedKey::ArrowDown => letter(b'B'),
        NamedKey::PageUp => tilde(5),
        NamedKey::PageDown => tilde(6),
        NamedKey::Home => letter(b'H'),
        NamedKey::End => letter(b'F'),
        NamedKey::CapsLock => lock(57358),
        NamedKey::ScrollLock => lock(57359),
        NamedKey::NumLock => lock(57360),
        NamedKey::PrintScreen => u(57361),
        NamedKey::Pause => u(57362),
        NamedKey::ContextMenu => u(57363),
        NamedKey::F1 => letter(b'P'),
        NamedKey::F2 => letter(b'Q'),
        // `CSI R` is the cursor position report.
        NamedKey::F3 => tilde(13),
        NamedKey::F4 => letter(b'S'),
        NamedKey::F5 => tilde(15),
        NamedKey::F6 => tilde(17),
        NamedKey::F7 => tilde(18),
        NamedKey::F8 => tilde(19),
        NamedKey::F9 => tilde(20),
        NamedKey::F10 => tilde(21),
        NamedKey::F11 => tilde(23),
        NamedKey::F12 => tilde(24),
        NamedKey::F13 => u(57376),
        NamedKey::F14 => u(57377),
        NamedKey::F15 => u(57378),
        NamedKey::F16 => u(57379),
        NamedKey::F17 => u(57380),
        NamedKey::F18 => u(57381),
        NamedKey::F19 => u(57382),
        NamedKey::F20 => u(57383),
        NamedKey::F21 => u(57384),
        NamedKey::F22 => u(57385),
        NamedKey::F23 => u(57386),
        NamedKey::F24 => u(57387),
        NamedKey::F25 => u(57388),
        NamedKey::F26 => u(57389),
        NamedKey::F27 => u(57390),
        NamedKey::F28 => u(57391),
        NamedKey::F29 => u(57392),
        NamedKey::F30 => u(57393),
        NamedKey::F31 => u(57394),
        NamedKey::F32 => u(57395),
        NamedKey::F33 => u(57396),
        NamedKey::F34 => u(57397),
        NamedKey::F35 => u(57398),
        NamedKey::MediaPlay => u(57428),
        NamedKey::MediaPause => u(57429),
        NamedKey::MediaPlayPause => u(57430),
        NamedKey::MediaStop => u(57432),
        NamedKey::MediaFastForward => u(57433),
        NamedKey::MediaRewind => u(57434),
        NamedKey::MediaTrackNext => u(57435),
        NamedKey::MediaTrackPrevious => u(57436),
        NamedKey::MediaRecord => u(57437),
        NamedKey::AudioVolumeDown => u(57438),
        NamedKey::AudioVolumeUp => u(57439),
        NamedKey::AudioVolumeMute => u(57440),
        NamedKey::Shift => side(57441, KITTY_SHIFT),
        NamedKey::Control => side(57442, KITTY_CTRL),
        NamedKey::Alt => side(57443, KITTY_ALT),
        NamedKey::Super => side(57444, KITTY_SUPER),
        // Hyper and Meta have no bit here: winit does not report them as held.
        NamedKey::Hyper => side(57445, 0),
        NamedKey::Meta => side(57446, 0),
        NamedKey::AltGraph => Some(KittyKey::new(57453, b'u', Class::Modifier(0))),
        _ => None,
    }
}

/// The character of a physical key in the US (PC-101) layout.
fn base_layout_char(physical: PhysicalKey) -> Option<char> {
    let PhysicalKey::Code(code) = physical else {
        return None;
    };
    let c = match code {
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
        KeyCode::Digit0 => '0',
        KeyCode::Digit1 => '1',
        KeyCode::Digit2 => '2',
        KeyCode::Digit3 => '3',
        KeyCode::Digit4 => '4',
        KeyCode::Digit5 => '5',
        KeyCode::Digit6 => '6',
        KeyCode::Digit7 => '7',
        KeyCode::Digit8 => '8',
        KeyCode::Digit9 => '9',
        KeyCode::Minus => '-',
        KeyCode::Equal => '=',
        KeyCode::BracketLeft => '[',
        KeyCode::BracketRight => ']',
        KeyCode::Backslash => '\\',
        KeyCode::Semicolon => ';',
        KeyCode::Quote => '\'',
        KeyCode::Backquote => '`',
        KeyCode::Comma => ',',
        KeyCode::Period => '.',
        KeyCode::Slash => '/',
        KeyCode::Space => ' ',
        _ => return None,
    };
    Some(c)
}

// xterm modifyOtherKeys.

/// `CSI 27 ; mods ; code ~` for the combinations the level covers, `None` to fall
/// back to the legacy encoding. Level 1 only covers what the legacy encoding cannot
/// tell apart (Ctrl+Shift+letter, Ctrl with a key that has no control code); level 2
/// covers every key typing text or Enter, Tab, Backspace, Escape, Space with Ctrl or
/// Alt, and those five keys with Shift too (Shift+Tab keeps its `CSI Z`).
fn modify_other_key(input: &KeyInput, level: u8) -> Option<Vec<u8>> {
    let mods = input.mods;
    if !has_mods(mods) {
        return None;
    }
    let (code, character) = match &input.key {
        Key::Character(c) => (single_char(c)?, true),
        Key::Named(NamedKey::Enter) => ('\r', false),
        Key::Named(NamedKey::Tab) => ('\t', false),
        Key::Named(NamedKey::Backspace) => ('\x7f', false),
        Key::Named(NamedKey::Escape) => ('\x1b', false),
        Key::Named(NamedKey::Space) => (' ', false),
        _ => return None,
    };
    let covered = match level {
        1 => {
            character
                && mods.control_key()
                && (control_code(code).is_none() || (mods.shift_key() && code.is_alphabetic()))
        }
        _ => {
            let shift_only = !mods.control_key() && !mods.alt_key();
            if character {
                !shift_only
            } else {
                !(shift_only && code == '\t')
            }
        }
    };
    covered.then(|| format!("\x1b[27;{};{}~", modifier_param(mods), u32::from(code)).into_bytes())
}

// Legacy xterm encoding.

/// xterm modifier parameter: 1 + shift(1) + alt(2) + ctrl(4).
fn modifier_param(mods: ModifiersState) -> u8 {
    1 + mods.shift_key() as u8 + 2 * mods.alt_key() as u8 + 4 * mods.control_key() as u8
}

fn has_mods(mods: ModifiersState) -> bool {
    mods.shift_key() || mods.alt_key() || mods.control_key()
}

/// Sequence for cursor-style keys (arrows, Home, End): `CSI 1;m X` or `SS3 X` / `CSI X`.
fn cursor_key(letter: char, mods: ModifiersState, mode: TermMode) -> Vec<u8> {
    if has_mods(mods) {
        format!("\x1b[1;{}{letter}", modifier_param(mods)).into_bytes()
    } else if mode.contains(TermMode::APP_CURSOR) {
        format!("\x1bO{letter}").into_bytes()
    } else {
        format!("\x1b[{letter}").into_bytes()
    }
}

/// Sequence for tilde-style keys (PageUp, Delete, F5...): `CSI n ~` or `CSI n;m ~`.
fn tilde_key(code: u8, mods: ModifiersState) -> Vec<u8> {
    if has_mods(mods) {
        format!("\x1b[{code};{}~", modifier_param(mods)).into_bytes()
    } else {
        format!("\x1b[{code}~").into_bytes()
    }
}

/// Sequence for F1-F4: `SS3 X` or `CSI 1;m X`.
fn ss3_key(letter: char, mods: ModifiersState) -> Vec<u8> {
    if has_mods(mods) {
        format!("\x1b[1;{}{letter}", modifier_param(mods)).into_bytes()
    } else {
        format!("\x1bO{letter}").into_bytes()
    }
}

fn with_alt(mut bytes: Vec<u8>, mods: ModifiersState) -> Vec<u8> {
    if mods.alt_key() {
        bytes.insert(0, 0x1b);
    }
    bytes
}

/// Control code produced by Ctrl+<char>, following xterm conventions.
fn control_code(c: char) -> Option<u8> {
    match c.to_ascii_lowercase() {
        c @ 'a'..='z' => Some(c as u8 - b'a' + 1),
        '@' | ' ' | '2' => Some(0x00),
        '[' | '3' => Some(0x1b),
        '\\' | '4' => Some(0x1c),
        ']' | '5' => Some(0x1d),
        '^' | '6' => Some(0x1e),
        '_' | '7' | '/' => Some(0x1f),
        '8' | '?' => Some(0x7f),
        _ => None,
    }
}

/// Converts a key press into the bytes to write to the PTY, in the legacy xterm
/// encoding.
///
/// `text` is the text produced by the key according to the keyboard layout.
pub fn key_to_bytes(
    key: &Key,
    text: Option<&str>,
    mods: ModifiersState,
    mode: TermMode,
) -> Option<Vec<u8>> {
    if let Key::Named(named) = key {
        let bytes = match named {
            NamedKey::Enter => with_alt(b"\r".to_vec(), mods),
            NamedKey::Tab if mods.shift_key() => b"\x1b[Z".to_vec(),
            NamedKey::Tab => with_alt(b"\t".to_vec(), mods),
            NamedKey::Backspace if mods.control_key() => with_alt(vec![0x08], mods),
            NamedKey::Backspace => with_alt(vec![0x7f], mods),
            NamedKey::Escape => with_alt(vec![0x1b], mods),
            NamedKey::Space if mods.control_key() => with_alt(vec![0x00], mods),
            NamedKey::Space => with_alt(b" ".to_vec(), mods),
            NamedKey::ArrowUp => cursor_key('A', mods, mode),
            NamedKey::ArrowDown => cursor_key('B', mods, mode),
            NamedKey::ArrowRight => cursor_key('C', mods, mode),
            NamedKey::ArrowLeft => cursor_key('D', mods, mode),
            NamedKey::Home => cursor_key('H', mods, mode),
            NamedKey::End => cursor_key('F', mods, mode),
            NamedKey::Insert => tilde_key(2, mods),
            NamedKey::Delete => tilde_key(3, mods),
            NamedKey::PageUp => tilde_key(5, mods),
            NamedKey::PageDown => tilde_key(6, mods),
            NamedKey::F1 => ss3_key('P', mods),
            NamedKey::F2 => ss3_key('Q', mods),
            NamedKey::F3 => ss3_key('R', mods),
            NamedKey::F4 => ss3_key('S', mods),
            NamedKey::F5 => tilde_key(15, mods),
            NamedKey::F6 => tilde_key(17, mods),
            NamedKey::F7 => tilde_key(18, mods),
            NamedKey::F8 => tilde_key(19, mods),
            NamedKey::F9 => tilde_key(20, mods),
            NamedKey::F10 => tilde_key(21, mods),
            NamedKey::F11 => tilde_key(23, mods),
            NamedKey::F12 => tilde_key(24, mods),
            _ => return None,
        };
        return Some(bytes);
    }

    if let Key::Character(c) = key
        && mods.control_key()
        && let mut chars = c.chars()
        && let (Some(ch), None) = (chars.next(), chars.next())
        && let Some(code) = control_code(ch)
    {
        return Some(with_alt(vec![code], mods));
    }

    let text = text.filter(|t| !t.is_empty())?;
    // Drop control characters the platform may have generated: handled above.
    if text.chars().all(|c| c.is_control()) {
        return None;
    }
    Some(with_alt(text.as_bytes().to_vec(), mods))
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
    const SHIFT: ModifiersState = ModifiersState::SHIFT;
    const CTRL: ModifiersState = ModifiersState::CONTROL;
    const ALT: ModifiersState = ModifiersState::ALT;
    const SUPER: ModifiersState = ModifiersState::SUPER;

    const D: TermMode = TermMode::DISAMBIGUATE_ESC_CODES;
    const E: TermMode = TermMode::REPORT_EVENT_TYPES;
    const A: TermMode = TermMode::REPORT_ALTERNATE_KEYS;
    const K: TermMode = TermMode::REPORT_ALL_KEYS_AS_ESC;
    const T: TermMode = TermMode::REPORT_ASSOCIATED_TEXT;

    /// A press of a character key typing `text`.
    fn text_key(key: &str, text: &str, mods: ModifiersState) -> KeyInput {
        let mut input = KeyInput::new(ch(key), Some(text), mods);
        input.unmodified = ch(&key.to_lowercase());
        input
    }

    /// A press of a character key typing no text (Ctrl held).
    fn ctrl_key(key: &str, mods: ModifiersState) -> KeyInput {
        KeyInput::new(ch(key), None, mods)
    }

    fn named_input(k: NamedKey, mods: ModifiersState) -> KeyInput {
        KeyInput::new(named(k), None, mods)
    }

    fn kind(mut input: KeyInput, kind: KeyEventKind) -> KeyInput {
        input.kind = kind;
        input
    }

    fn at(mut input: KeyInput, location: KeyLocation) -> KeyInput {
        input.location = location;
        input
    }

    fn physical(mut input: KeyInput, code: KeyCode) -> KeyInput {
        input.physical = PhysicalKey::Code(code);
        input
    }

    /// Checks each `(input, expected bytes)` row in `mode`.
    fn check(mode: TermMode, modify_other_keys: u8, rows: &[(KeyInput, Option<&str>)]) {
        for (input, expected) in rows {
            let got = encode(input, mode, modify_other_keys);
            assert_eq!(
                got.as_deref().map(String::from_utf8_lossy),
                expected.map(Into::into),
                "{input:?} in {mode:?}, modifyOtherKeys {modify_other_keys}"
            );
        }
    }

    #[test]
    fn event_kinds_follow_the_winit_state() {
        assert_eq!(
            KeyEventKind::of(ElementState::Pressed, false),
            KeyEventKind::Press
        );
        assert_eq!(
            KeyEventKind::of(ElementState::Pressed, true),
            KeyEventKind::Repeat
        );
        assert_eq!(
            KeyEventKind::of(ElementState::Released, false),
            KeyEventKind::Release
        );
    }

    #[test]
    fn disambiguate_escape_codes() {
        let caps = |mut input: KeyInput| {
            input.caps_lock = true;
            input
        };
        check(
            D,
            0,
            &[
                (text_key("a", "a", NONE), Some("a")),
                (text_key("A", "A", SHIFT), Some("A")),
                (ctrl_key("a", CTRL), Some("\x1b[97;5u")),
                (text_key("a", "a", ALT), Some("\x1b[97;3u")),
                (ctrl_key("a", CTRL | ALT), Some("\x1b[97;7u")),
                (text_key("A", "A", SHIFT | ALT), Some("\x1b[97;4u")),
                (ctrl_key("A", CTRL | SHIFT), Some("\x1b[97;6u")),
                (text_key("a", "a", SUPER), Some("\x1b[97;9u")),
                (named_input(NamedKey::Escape, NONE), Some("\x1b[27u")),
                (named_input(NamedKey::Escape, SHIFT), Some("\x1b[27;2u")),
                (named_input(NamedKey::Enter, NONE), Some("\r")),
                (named_input(NamedKey::Tab, NONE), Some("\t")),
                (named_input(NamedKey::Backspace, NONE), Some("\x7f")),
                (named_input(NamedKey::Enter, SHIFT), Some("\x1b[13;2u")),
                (named_input(NamedKey::Tab, SHIFT), Some("\x1b[9;2u")),
                (named_input(NamedKey::Backspace, CTRL), Some("\x1b[127;5u")),
                (named_input(NamedKey::Space, CTRL), Some("\x1b[32;5u")),
                (named_input(NamedKey::ArrowUp, NONE), Some("\x1b[A")),
                (named_input(NamedKey::ArrowUp, CTRL), Some("\x1b[1;5A")),
                (named_input(NamedKey::Home, NONE), Some("\x1b[H")),
                (named_input(NamedKey::End, SHIFT), Some("\x1b[1;2F")),
                (named_input(NamedKey::F1, NONE), Some("\x1b[P")),
                (named_input(NamedKey::F3, NONE), Some("\x1b[13~")),
                (named_input(NamedKey::F3, SHIFT), Some("\x1b[13;2~")),
                (named_input(NamedKey::F5, NONE), Some("\x1b[15~")),
                (named_input(NamedKey::Delete, NONE), Some("\x1b[3~")),
                (named_input(NamedKey::F13, NONE), Some("\x1b[57376u")),
                (named_input(NamedKey::F35, NONE), Some("\x1b[57398u")),
                (
                    named_input(NamedKey::ContextMenu, NONE),
                    Some("\x1b[57363u"),
                ),
                (named_input(NamedKey::MediaPlay, NONE), Some("\x1b[57428u")),
                (
                    named_input(NamedKey::AudioVolumeUp, NONE),
                    Some("\x1b[57439u"),
                ),
                // Modifier keys alone are only reported with all keys.
                (named_input(NamedKey::Shift, SHIFT), None),
                (named_input(NamedKey::CapsLock, NONE), None),
                // No release without event types, a repeat is a press.
                (kind(text_key("a", "a", NONE), KeyEventKind::Release), None),
                (
                    kind(text_key("a", "a", NONE), KeyEventKind::Repeat),
                    Some("a"),
                ),
                (
                    kind(named_input(NamedKey::Escape, NONE), KeyEventKind::Release),
                    None,
                ),
                // The locks are reported for functional keys only.
                (caps(text_key("A", "A", NONE)), Some("A")),
                (caps(ctrl_key("a", CTRL)), Some("\x1b[97;5u")),
                (
                    caps(named_input(NamedKey::ArrowUp, NONE)),
                    Some("\x1b[1;65A"),
                ),
            ],
        );
    }

    #[test]
    fn cursor_keys_ignore_the_application_mode() {
        check(
            D | TermMode::APP_CURSOR,
            0,
            &[
                (named_input(NamedKey::ArrowUp, NONE), Some("\x1b[A")),
                (named_input(NamedKey::F1, NONE), Some("\x1b[P")),
            ],
        );
    }

    #[test]
    fn keypad_keys_have_their_own_numbers() {
        let kp = |input| at(input, KeyLocation::Numpad);
        check(
            D,
            0,
            &[
                (kp(text_key("1", "1", NONE)), Some("1")),
                (kp(ctrl_key("1", CTRL)), Some("\x1b[57400;5u")),
                (
                    kp(physical(ctrl_key("0", CTRL), KeyCode::Numpad0)),
                    Some("\x1b[57399;5u"),
                ),
                (
                    kp(physical(text_key("+", "+", ALT), KeyCode::NumpadAdd)),
                    Some("\x1b[57413;3u"),
                ),
                (kp(named_input(NamedKey::Enter, NONE)), Some("\x1b[57414u")),
                (
                    kp(named_input(NamedKey::ArrowLeft, NONE)),
                    Some("\x1b[57417u"),
                ),
                (kp(named_input(NamedKey::Delete, NONE)), Some("\x1b[57426u")),
                (kp(named_input(NamedKey::Clear, NONE)), Some("\x1b[57427u")),
            ],
        );
    }

    #[test]
    fn report_event_types() {
        let release = KeyEventKind::Release;
        let repeat = KeyEventKind::Repeat;
        check(
            D | E,
            0,
            &[
                (named_input(NamedKey::Escape, NONE), Some("\x1b[27u")),
                (
                    kind(named_input(NamedKey::Escape, NONE), repeat),
                    Some("\x1b[27;1:2u"),
                ),
                (
                    kind(named_input(NamedKey::Escape, NONE), release),
                    Some("\x1b[27;1:3u"),
                ),
                (kind(ctrl_key("a", CTRL), release), Some("\x1b[97;5:3u")),
                (
                    kind(named_input(NamedKey::ArrowUp, NONE), release),
                    Some("\x1b[1;1:3A"),
                ),
                (
                    kind(named_input(NamedKey::F5, SHIFT), repeat),
                    Some("\x1b[15;2:2~"),
                ),
                // Text keys stay text; Enter, Tab and Backspace have no release.
                (kind(text_key("a", "a", NONE), release), None),
                (kind(text_key("a", "a", NONE), repeat), Some("a")),
                (kind(named_input(NamedKey::Enter, NONE), release), None),
                (kind(named_input(NamedKey::Enter, SHIFT), release), None),
                (kind(named_input(NamedKey::Shift, NONE), release), None),
            ],
        );
    }

    #[test]
    fn report_alternate_keys() {
        let mut cyrillic = KeyInput::new(ch("с"), None, CTRL);
        cyrillic.physical = PhysicalKey::Code(KeyCode::KeyC);
        let mut ctrl_shift_a = ctrl_key("A", CTRL | SHIFT);
        ctrl_shift_a.physical = PhysicalKey::Code(KeyCode::KeyA);
        check(
            D | A,
            0,
            &[
                (ctrl_shift_a, Some("\x1b[97:65;6u")),
                (cyrillic, Some("\x1b[1089::99;5u")),
                (
                    physical(ctrl_key("a", CTRL), KeyCode::KeyA),
                    Some("\x1b[97;5u"),
                ),
                // The shifted key needs Shift; plain text stays text.
                (
                    physical(ctrl_key("a", CTRL), KeyCode::KeyQ),
                    Some("\x1b[97::113;5u"),
                ),
                (physical(text_key("a", "a", NONE), KeyCode::KeyQ), Some("a")),
                (named_input(NamedKey::ArrowUp, SHIFT), Some("\x1b[1;2A")),
            ],
        );
    }

    #[test]
    fn report_all_keys_as_escape_codes() {
        let release = KeyEventKind::Release;
        let mut caps_a = text_key("A", "A", NONE);
        caps_a.caps_lock = true;
        check(
            K,
            0,
            &[
                (text_key("a", "a", NONE), Some("\x1b[97u")),
                (text_key("A", "A", SHIFT), Some("\x1b[97;2u")),
                (named_input(NamedKey::Enter, NONE), Some("\x1b[13u")),
                (named_input(NamedKey::Tab, NONE), Some("\x1b[9u")),
                (named_input(NamedKey::Backspace, NONE), Some("\x1b[127u")),
                (named_input(NamedKey::Space, NONE), Some("\x1b[32u")),
                (caps_a, Some("\x1b[97;65u")),
                (
                    at(text_key("1", "1", NONE), KeyLocation::Numpad),
                    Some("\x1b[57400u"),
                ),
                // The modifier's own bit follows the event, whatever winit reports.
                (
                    at(named_input(NamedKey::Shift, NONE), KeyLocation::Left),
                    Some("\x1b[57441;2u"),
                ),
                (
                    at(named_input(NamedKey::Control, NONE), KeyLocation::Right),
                    Some("\x1b[57448;5u"),
                ),
                (
                    at(named_input(NamedKey::Alt, ALT), KeyLocation::Left),
                    Some("\x1b[57443;3u"),
                ),
                (
                    at(named_input(NamedKey::Super, NONE), KeyLocation::Right),
                    Some("\x1b[57450;9u"),
                ),
                (named_input(NamedKey::CapsLock, NONE), Some("\x1b[57358u")),
                (named_input(NamedKey::AltGraph, NONE), Some("\x1b[57453u")),
                (kind(text_key("a", "a", NONE), release), None),
            ],
        );
        check(
            K | TermMode::APP_CURSOR,
            0,
            &[(named_input(NamedKey::ArrowUp, NONE), Some("\x1b[A"))],
        );
        check(
            K | E,
            0,
            &[
                (
                    kind(text_key("a", "a", NONE), release),
                    Some("\x1b[97;1:3u"),
                ),
                (
                    kind(named_input(NamedKey::Enter, NONE), release),
                    Some("\x1b[13;1:3u"),
                ),
                (
                    kind(
                        at(named_input(NamedKey::Shift, SHIFT), KeyLocation::Left),
                        release,
                    ),
                    Some("\x1b[57441;1:3u"),
                ),
            ],
        );
    }

    #[test]
    fn report_associated_text() {
        let release = KeyEventKind::Release;
        let mut no_key = KeyInput::new(
            Key::Unidentified(winit::keyboard::NativeKey::Unidentified),
            Some("å"),
            NONE,
        );
        no_key.unmodified = no_key.key.clone();
        check(
            K | T,
            0,
            &[
                (text_key("a", "a", NONE), Some("\x1b[97;;97u")),
                (text_key("A", "A", SHIFT), Some("\x1b[97;2;65u")),
                (KeyInput::new(ch("a"), Some("a"), CTRL), Some("\x1b[97;5u")),
                (named_input(NamedKey::Enter, NONE), Some("\x1b[13u")),
                (
                    KeyInput::new(named(NamedKey::Enter), Some("\r"), NONE),
                    Some("\x1b[13u"),
                ),
                (no_key, Some("\x1b[0;;229u")),
            ],
        );
        check(
            K | E | T,
            0,
            &[
                (
                    kind(text_key("a", "a", NONE), release),
                    Some("\x1b[97;1:3u"),
                ),
                (
                    kind(text_key("a", "a", NONE), KeyEventKind::Repeat),
                    Some("\x1b[97;1:2;97u"),
                ),
            ],
        );
    }

    #[test]
    fn a_key_with_no_code_and_no_text_sends_nothing() {
        let input = KeyInput::new(
            Key::Unidentified(winit::keyboard::NativeKey::Unidentified),
            None,
            NONE,
        );
        check(K, 0, &[(input, None)]);
    }

    #[test]
    fn modify_other_keys_level_1() {
        check(
            TermMode::empty(),
            1,
            &[
                (ctrl_key("a", CTRL), Some("\x01")),
                (ctrl_key("A", CTRL | SHIFT), Some("\x1b[27;6;65~")),
                (ctrl_key(";", CTRL), Some("\x1b[27;5;59~")),
                (ctrl_key("1", CTRL), Some("\x1b[27;5;49~")),
                (ctrl_key("[", CTRL), Some("\x1b")),
                (text_key("a", "a", ALT), Some("\x1ba")),
                (text_key("A", "A", SHIFT), Some("A")),
                (named_input(NamedKey::Enter, CTRL), Some("\r")),
                (named_input(NamedKey::ArrowUp, CTRL), Some("\x1b[1;5A")),
            ],
        );
    }

    #[test]
    fn modify_other_keys_level_2() {
        check(
            TermMode::empty(),
            2,
            &[
                (ctrl_key("a", CTRL), Some("\x1b[27;5;97~")),
                (text_key("a", "a", ALT), Some("\x1b[27;3;97~")),
                (ctrl_key("A", CTRL | SHIFT), Some("\x1b[27;6;65~")),
                (text_key("A", "A", SHIFT), Some("A")),
                (text_key("a", "a", NONE), Some("a")),
                (named_input(NamedKey::Enter, CTRL), Some("\x1b[27;5;13~")),
                (named_input(NamedKey::Enter, SHIFT), Some("\x1b[27;2;13~")),
                (named_input(NamedKey::Tab, CTRL), Some("\x1b[27;5;9~")),
                (named_input(NamedKey::Tab, SHIFT), Some("\x1b[Z")),
                (named_input(NamedKey::Escape, ALT), Some("\x1b[27;3;27~")),
                (named_input(NamedKey::Enter, NONE), Some("\r")),
                (named_input(NamedKey::ArrowUp, CTRL), Some("\x1b[1;5A")),
                (named_input(NamedKey::F5, SHIFT), Some("\x1b[15;2~")),
                (kind(ctrl_key("a", CTRL), KeyEventKind::Release), None),
            ],
        );
    }

    #[test]
    fn a_kitty_flag_wins_over_modify_other_keys() {
        check(D, 2, &[(ctrl_key("a", CTRL), Some("\x1b[97;5u"))]);
    }

    #[test]
    fn legacy_ignores_releases_and_repeats_presses() {
        check(
            TermMode::empty(),
            0,
            &[
                (kind(text_key("a", "a", NONE), KeyEventKind::Release), None),
                (
                    kind(named_input(NamedKey::ArrowUp, NONE), KeyEventKind::Repeat),
                    Some("\x1b[A"),
                ),
                (ctrl_key("c", CTRL), Some("\x03")),
                (named_input(NamedKey::Escape, NONE), Some("\x1b")),
            ],
        );
    }

    // The legacy encoding, unchanged from `input::key_to_bytes`.

    #[test]
    fn plain_text_is_forwarded() {
        let b = key_to_bytes(&ch("é"), Some("é"), NONE, TermMode::empty());
        assert_eq!(b, Some("é".as_bytes().to_vec()));
    }

    #[test]
    fn ctrl_letters_produce_control_codes() {
        let b = key_to_bytes(&ch("c"), None, ModifiersState::CONTROL, TermMode::empty());
        assert_eq!(b, Some(vec![0x03]));
        let b = key_to_bytes(&ch("["), None, ModifiersState::CONTROL, TermMode::empty());
        assert_eq!(b, Some(vec![0x1b]));
    }

    #[test]
    fn alt_prefixes_escape() {
        let b = key_to_bytes(&ch("b"), Some("b"), ModifiersState::ALT, TermMode::empty());
        assert_eq!(b, Some(b"\x1bb".to_vec()));
    }

    #[test]
    fn arrows_follow_cursor_mode() {
        let up = named(NamedKey::ArrowUp);
        assert_eq!(
            key_to_bytes(&up, None, NONE, TermMode::empty()),
            Some(b"\x1b[A".to_vec())
        );
        assert_eq!(
            key_to_bytes(&up, None, NONE, TermMode::APP_CURSOR),
            Some(b"\x1bOA".to_vec())
        );
        assert_eq!(
            key_to_bytes(&up, None, ModifiersState::CONTROL, TermMode::empty()),
            Some(b"\x1b[1;5A".to_vec())
        );
    }

    #[test]
    fn special_keys() {
        let m = TermMode::empty();
        assert_eq!(
            key_to_bytes(&named(NamedKey::Enter), None, NONE, m),
            Some(b"\r".to_vec())
        );
        assert_eq!(
            key_to_bytes(&named(NamedKey::Backspace), None, NONE, m),
            Some(vec![0x7f])
        );
        assert_eq!(
            key_to_bytes(&named(NamedKey::Tab), None, NONE, m),
            Some(b"\t".to_vec())
        );
        assert_eq!(
            key_to_bytes(&named(NamedKey::Tab), None, ModifiersState::SHIFT, m),
            Some(b"\x1b[Z".to_vec())
        );
        assert_eq!(
            key_to_bytes(&named(NamedKey::Delete), None, NONE, m),
            Some(b"\x1b[3~".to_vec())
        );
        assert_eq!(
            key_to_bytes(&named(NamedKey::F1), None, NONE, m),
            Some(b"\x1bOP".to_vec())
        );
        assert_eq!(
            key_to_bytes(&named(NamedKey::F5), None, ModifiersState::SHIFT, m),
            Some(b"\x1b[15;2~".to_vec())
        );
    }

    #[test]
    fn unknown_named_key_is_ignored() {
        let b = key_to_bytes(&named(NamedKey::Shift), None, NONE, TermMode::empty());
        assert_eq!(b, None);
    }

    #[test]
    fn ctrl_shift_letters_produce_control_codes() {
        let cs = ModifiersState::CONTROL | ModifiersState::SHIFT;
        let b = key_to_bytes(&ch("X"), None, cs, TermMode::empty());
        assert_eq!(b, Some(vec![0x18]));
    }

    /// The input of the physical key `code`, as a release or a press.
    fn on_key(code: KeyCode, kind_: KeyEventKind) -> KeyInput {
        let mut input = kind(named_input(NamedKey::Escape, NONE), kind_);
        input.physical = PhysicalKey::Code(code);
        input
    }

    #[test]
    fn a_sent_press_owes_one_release() {
        let mut sent = SentKeys::default();
        sent.press(PhysicalKey::Code(KeyCode::Escape), D | E);
        assert!(sent.owes(PhysicalKey::Code(KeyCode::Escape)));
        let release = on_key(KeyCode::Escape, KeyEventKind::Release);
        assert_eq!(
            sent.release(&release, D | E, 0),
            Some(b"\x1b[27;1:3u".to_vec())
        );
        // Released once: a second release is not sent.
        assert_eq!(sent.release(&release, D | E, 0), None);
        assert!(sent.is_empty());
    }

    #[test]
    fn a_key_never_sent_owes_no_release() {
        let mut sent = SentKeys::default();
        sent.press(PhysicalKey::Code(KeyCode::KeyA), D | E);
        let other = on_key(KeyCode::Escape, KeyEventKind::Release);
        assert_eq!(sent.release(&other, D | E, 0), None);
        assert!(sent.owes(PhysicalKey::Code(KeyCode::KeyA)));
    }

    #[test]
    fn a_release_without_event_types_sends_nothing() {
        let release = on_key(KeyCode::Escape, KeyEventKind::Release);
        for mode in [TermMode::empty(), D, D | K] {
            let mut sent = SentKeys::default();
            sent.press(PhysicalKey::Code(KeyCode::Escape), mode);
            assert!(sent.is_empty(), "{mode:?}");
            assert_eq!(sent.release(&release, mode, 0), None, "{mode:?}");
            assert_eq!(sent.release(&release, mode, 2), None, "{mode:?}");
        }
    }

    #[test]
    fn leaving_the_event_mode_forgets_the_sent_keys() {
        let escape = PhysicalKey::Code(KeyCode::Escape);
        let release = on_key(KeyCode::Escape, KeyEventKind::Release);
        // A release that comes once the program left the mode empties the set.
        let mut sent = SentKeys::default();
        sent.press(escape, D | E);
        assert_eq!(sent.release(&release, D, 0), None);
        assert!(sent.is_empty());
        // So does a press: the program back in the mode gets no stale release.
        let mut sent = SentKeys::default();
        sent.press(escape, D | E);
        sent.press(PhysicalKey::Code(KeyCode::KeyA), D);
        assert!(sent.is_empty());
        assert_eq!(sent.release(&release, D | E, 0), None);
    }

    #[test]
    fn clearing_forgets_every_sent_key() {
        let mut sent = SentKeys::default();
        sent.press(PhysicalKey::Code(KeyCode::Escape), D | E);
        sent.press(PhysicalKey::Code(KeyCode::KeyA), D | E);
        sent.clear();
        assert!(sent.is_empty());
        let release = on_key(KeyCode::Escape, KeyEventKind::Release);
        assert_eq!(sent.release(&release, D | E, 0), None);
    }

    #[test]
    fn an_unidentified_key_is_not_kept() {
        let mut sent = SentKeys::default();
        sent.press(
            PhysicalKey::Unidentified(NativeKeyCode::Unidentified),
            D | E,
        );
        assert!(sent.is_empty());
    }
}
