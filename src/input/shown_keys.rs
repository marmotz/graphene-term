//! The keys shown on screen in presentation mode: shortcuts and special keys only, never
//! the typed text, so that a password cannot appear.

use std::time::{Duration, Instant};

use winit::keyboard::{Key, ModifiersState, NamedKey, PhysicalKey};

use crate::input::keybindings::Shortcut;
use crate::input::platform::Platform;

/// Most keys shown at once.
const CAPACITY: usize = 4;
/// How long a key stays after its last press.
const DURATION: Duration = Duration::from_secs(2);

/// A key cap drawn as a symbol rather than a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Symbol {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Tab,
    Backspace,
    Delete,
    Escape,
    PageUp,
    PageDown,
    Home,
    End,
    Space,
    Shift,
    /// The macOS `Control` key; elsewhere the cap reads `Ctrl`.
    Control,
    /// The macOS `Option` key.
    Option,
    /// The macOS `Command` key.
    Command,
}

/// What is written on one key cap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Legend {
    Text(String),
    Symbol(Symbol),
}

/// The keys of one press, each in its cap, and how many times in a row it was made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyGroup {
    /// The modifiers, then the key.
    pub legends: Vec<Legend>,
    pub count: u32,
}

/// One key press, as the choice of what to show reads it.
#[derive(Debug, Clone, Copy)]
pub struct KeyStroke<'a> {
    /// The key the shortcuts are looked up with, which names it.
    pub key: &'a Key,
    /// What the key types, its modifiers applied.
    pub typed: &'a Key,
    pub physical: PhysicalKey,
    pub mods: ModifiersState,
    /// A shortcut, a sequence or a mode took the key: it did not reach the program.
    pub consumed: bool,
}

/// What is shown of `stroke`, `None` when it may be typed text.
///
/// A key taken by a shortcut, a sequence or a mode is always shown. Otherwise only the
/// special keys and the combinations with `Ctrl` (without `Alt`), `Super`, or `Alt` off
/// macOS are: `Ctrl+Alt` is `AltGr` on Windows and `Option` composes characters on
/// macOS.
pub fn legends(stroke: KeyStroke<'_>, platform: Platform) -> Option<Vec<Legend>> {
    let KeyStroke {
        key,
        typed,
        physical,
        mods,
        consumed,
    } = stroke;
    if !consumed {
        let chord = mods.super_key()
            || (mods.control_key() && !mods.alt_key())
            || (mods.alt_key() && !mods.control_key() && platform != Platform::Mac);
        match typed {
            Key::Character(_) | Key::Named(NamedKey::Space) if !chord => return None,
            Key::Character(_) | Key::Named(_) => {}
            // A dead key, or one nothing tells about.
            _ => return None,
        }
    }
    // No name for a modifier alone.
    Shortcut::from_event(key, physical, mods).map(|shortcut| shortcut.legends_on(platform))
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    group: KeyGroup,
    /// When the key was last pressed.
    at: Instant,
}

impl Entry {
    fn until(&self) -> Instant {
        self.at + DURATION
    }
}

/// The last keys pressed, oldest first.
#[derive(Debug, Default)]
pub struct ShownKeys {
    entries: Vec<Entry>,
}

impl ShownKeys {
    /// Adds the press of `legends` at `now`, counted with the previous one when it is
    /// the same.
    pub fn press(&mut self, legends: Vec<Legend>, now: Instant) {
        self.expire(now);
        if let Some(last) = self.entries.last_mut()
            && last.group.legends == legends
        {
            last.group.count = last.group.count.saturating_add(1);
            last.at = now;
            return;
        }
        if self.entries.len() == CAPACITY {
            self.entries.remove(0);
        }
        self.entries.push(Entry {
            group: KeyGroup { legends, count: 1 },
            at: now,
        });
    }

    /// Drops the keys whose time is up at `now`: returns whether it dropped any.
    pub fn expire(&mut self, now: Instant) -> bool {
        let count = self.entries.len();
        self.entries.retain(|entry| entry.until() > now);
        self.entries.len() != count
    }

    /// When the next key is due to disappear.
    pub fn deadline(&self) -> Option<Instant> {
        self.entries.iter().map(Entry::until).min()
    }

    /// The presses shown, oldest first.
    pub fn groups(&self) -> Vec<KeyGroup> {
        self.entries
            .iter()
            .map(|entry| entry.group.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests;
