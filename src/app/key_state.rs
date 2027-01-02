//! The sequence being typed or the mode being active, and where each key press goes.

use std::time::{Duration, Instant};

use winit::keyboard::{Key, ModifiersState, NamedKey, PhysicalKey};

use crate::input::keybindings::{Command, Keybindings, ModeId, Shortcut, Step};

use super::keyboard::closes_hold;

/// What the next key press is read as.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct KeyState {
    phase: Phase,
    /// The last key taken without reaching the program: its repeats are taken too.
    swallowed: Option<PhysicalKey>,
    /// Whether the list of the next keys is shown.
    hints: bool,
}

/// What the interface shows of the state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum View<'a> {
    /// The keys of the sequence typed so far.
    Pending(&'a [Shortcut]),
    Mode(ModeId),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Normal,
    /// The first keys of a sequence, the last of them typed at `since`.
    Pending { keys: Vec<Shortcut>, since: Instant },
    /// The mode `id`, entered at `since`.
    Mode { id: ModeId, since: Instant },
}

/// Where a key press goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Routed {
    /// The usual path: single shortcuts, the editor, the program.
    Pass,
    /// Nowhere: nothing is written and no release is owed.
    Swallow,
    /// The command of a sequence or of the mode, the key going no further.
    Run(Command),
}

impl KeyState {
    /// Whether no sequence is being typed and no mode is active.
    pub(super) fn is_normal(&self) -> bool {
        self.phase == Phase::Normal
    }

    /// The active mode.
    pub(super) fn mode(&self) -> Option<ModeId> {
        match self.phase {
            Phase::Mode { id, .. } => Some(id),
            _ => None,
        }
    }

    /// The sequence or the mode to show, if any.
    pub(super) fn view(&self) -> Option<View<'_>> {
        match &self.phase {
            Phase::Normal => None,
            Phase::Pending { keys, .. } => Some(View::Pending(keys)),
            Phase::Mode { id, .. } => Some(View::Mode(*id)),
        }
    }

    /// Whether the list of the next keys is to be shown.
    pub(super) fn hints_shown(&self) -> bool {
        self.hints && !self.is_normal()
    }

    /// Whether a sequence got a key since `before`: its first one or one more.
    pub(super) fn went_on_from(&self, before: &KeyState) -> bool {
        let typed = |state: &KeyState| match &state.phase {
            Phase::Pending { keys, .. } => keys.len(),
            _ => 0,
        };
        typed(self) > typed(before)
    }

    /// Enters the mode `id`, in place of the sequence or the mode.
    pub(super) fn enter(&mut self, id: ModeId, now: Instant) {
        self.hints = false;
        self.phase = Phase::Mode { id, since: now };
    }

    /// Back to the usual keys.
    pub(super) fn reset(&mut self) {
        self.hints = false;
        self.phase = Phase::Normal;
    }

    /// Moves the state along a key press.
    pub(super) fn route(
        &mut self,
        keybindings: &Keybindings,
        key: &Key,
        physical: PhysicalKey,
        mods: ModifiersState,
        repeat: bool,
        now: Instant,
    ) -> Routed {
        // A modifier alone is part of the next combination.
        if !closes_hold(key) {
            return if self.is_normal() {
                Routed::Pass
            } else {
                Routed::Swallow
            };
        }
        // A held key must neither break the sequence it started nor reach the program
        // once it ran its command. In a mode, a held key runs again.
        if repeat && self.swallowed == Some(physical) && !matches!(self.phase, Phase::Mode { .. }) {
            return Routed::Swallow;
        }
        let routed = self.step(keybindings, key, physical, mods, now);
        self.swallowed = (routed != Routed::Pass).then_some(physical);
        routed
    }

    fn step(
        &mut self,
        keybindings: &Keybindings,
        key: &Key,
        physical: PhysicalKey,
        mods: ModifiersState,
        now: Instant,
    ) -> Routed {
        let escape = *key == Key::Named(NamedKey::Escape);
        match &mut self.phase {
            Phase::Normal => match keybindings.step(&[], key, physical, mods) {
                Step::Pending(shortcut) => {
                    self.hints = false;
                    self.phase = Phase::Pending {
                        keys: vec![shortcut],
                        since: now,
                    };
                    Routed::Swallow
                }
                // A single shortcut keeps its usual path.
                Step::Run(Command::Binding(_)) | Step::None => Routed::Pass,
                Step::Run(command) => Routed::Run(command),
            },
            Phase::Pending { keys, since } => {
                let step = if escape {
                    Step::None
                } else {
                    keybindings.step(keys, key, physical, mods)
                };
                match step {
                    Step::Pending(shortcut) => {
                        keys.push(shortcut);
                        *since = now;
                        self.hints = false;
                        Routed::Swallow
                    }
                    Step::Run(command) => {
                        self.phase = Phase::Normal;
                        Routed::Run(command)
                    }
                    Step::None => {
                        self.phase = Phase::Normal;
                        Routed::Swallow
                    }
                }
            }
            Phase::Mode { id, .. } => {
                if escape {
                    self.phase = Phase::Normal;
                    return Routed::Swallow;
                }
                let Some(binding) = keybindings.mode_step(*id, key, physical, mods) else {
                    return Routed::Swallow;
                };
                if binding.exit {
                    self.phase = Phase::Normal;
                }
                Routed::Run(binding.command.clone())
            }
        }
    }

    /// Gives up a sequence whose next key did not come within `timeout_ms` (never if
    /// 0). Returns when to call again.
    pub(super) fn expire(&mut self, now: Instant, timeout_ms: u32) -> Option<Instant> {
        let Phase::Pending { since, .. } = self.phase else {
            return None;
        };
        if timeout_ms == 0 {
            return None;
        }
        let deadline = since + Duration::from_millis(u64::from(timeout_ms));
        if now < deadline {
            return Some(deadline);
        }
        self.phase = Phase::Normal;
        None
    }

    /// Shows the list of the next keys `delay_ms` after the sequence or the mode got
    /// its last key or was entered (at once if 0). Returns when to call again.
    pub(super) fn show_hints(&mut self, now: Instant, delay_ms: u32) -> Option<Instant> {
        let since = match self.phase {
            Phase::Normal => return None,
            Phase::Pending { since, .. } | Phase::Mode { since, .. } => since,
        };
        if self.hints {
            return None;
        }
        let deadline = since + Duration::from_millis(u64::from(delay_ms));
        if now < deadline {
            return Some(deadline);
        }
        self.hints = true;
        None
    }

    /// Follows a reload of the table from `old` to `new`: the sequence is dropped, the
    /// mode stays if its name still exists. Returns whether the state changed.
    pub(super) fn reload(&mut self, old: &Keybindings, new: &Keybindings) -> bool {
        let before = self.phase.clone();
        self.phase = match self.phase {
            Phase::Mode { id, since } => old
                .modes()
                .find(|&(other, _)| other == id)
                .and_then(|(_, mode)| new.mode_id(&mode.name))
                .map_or(Phase::Normal, |id| Phase::Mode { id, since }),
            _ => Phase::Normal,
        };
        self.phase != before
    }
}

#[cfg(test)]
mod tests;
