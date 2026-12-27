//! The platform whose keyboard conventions apply: passed as a value to what depends on
//! it (default shortcuts, labels, key lookup), so that both behaviours are tested on any
//! system.

use winit::event::KeyEvent;
use winit::keyboard::{Key, ModifiersState};
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;

/// The keyboard conventions of a system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Linux,
    /// macOS: the shortcuts use `Cmd` (the `Super` modifier of winit).
    Mac,
}

impl Platform {
    /// The platform Graphene was built for.
    pub const fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::Mac
        } else {
            Self::Linux
        }
    }

    /// The key a shortcut is looked up with, `logical` being the key with its modifiers
    /// applied and `unmodified` without them: `Option` composes another character on
    /// macOS (`Option+C` types `ç`), so the unmodified key is the one a shortcut names.
    pub fn shortcut_key<'a>(
        self,
        logical: &'a Key,
        unmodified: &'a Key,
        mods: ModifiersState,
    ) -> &'a Key {
        if self == Self::Mac && mods.alt_key() {
            unmodified
        } else {
            logical
        }
    }

    /// Whether the modifier of the mouse commands is held (`Ctrl`, `Cmd` on macOS): open
    /// a link of an application that captures the mouse, zoom with the wheel, toggle the
    /// broadcast of a pane or the selection of a block.
    pub fn mouse_command(self, mods: ModifiersState) -> bool {
        match self {
            Self::Linux => mods.control_key(),
            Self::Mac => mods.super_key(),
        }
    }

    /// Whether the modifier that makes a drag select a rectangle is held: `Ctrl`,
    /// `Option` on macOS.
    pub fn block_select(self, mods: ModifiersState) -> bool {
        match self {
            Self::Linux => mods.control_key(),
            Self::Mac => mods.alt_key(),
        }
    }
}

/// The key the shortcuts are looked up with for `event` on this platform: see
/// [`Platform::shortcut_key`]. What the key types still comes from its logical value.
pub fn event_shortcut_key(event: &KeyEvent, mods: ModifiersState) -> Key {
    let unmodified = event.key_without_modifiers();
    Platform::current()
        .shortcut_key(&event.logical_key, &unmodified, mods)
        .clone()
}

#[cfg(test)]
mod tests;
