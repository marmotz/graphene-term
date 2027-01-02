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
pub fn label(stroke: KeyStroke<'_>, platform: Platform) -> Option<String> {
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
    Shortcut::from_event(key, physical, mods).map(|shortcut| shortcut.display_on(platform))
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    label: String,
    count: u32,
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
    /// Adds the key `label` pressed at `now`, counted with the previous one when it is
    /// the same key.
    pub fn press(&mut self, label: String, now: Instant) {
        self.expire(now);
        if let Some(last) = self.entries.last_mut()
            && last.label == label
        {
            last.count = last.count.saturating_add(1);
            last.at = now;
            return;
        }
        if self.entries.len() == CAPACITY {
            self.entries.remove(0);
        }
        self.entries.push(Entry {
            label,
            count: 1,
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

    /// The text of each key, oldest first, a repeated one with its count (`Tab ×3`).
    pub fn labels(&self) -> Vec<String> {
        self.entries
            .iter()
            .map(|entry| match entry.count {
                1 => entry.label.clone(),
                count => format!("{} ×{count}", entry.label),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
