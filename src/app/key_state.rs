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
    #[cfg(test)]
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
mod tests {
    use std::collections::BTreeMap;

    use winit::keyboard::{KeyCode, SmolStr};

    use super::*;
    use crate::i18n::Direction;
    use crate::input::Action;
    use crate::input::keybindings::{Binding, ModeTables};

    fn table(shortcuts: &[(&str, &str)], modes: &[(&str, &str, &str)]) -> Keybindings {
        let shortcuts: BTreeMap<String, String> = shortcuts
            .iter()
            .map(|&(k, v)| (k.to_owned(), v.to_owned()))
            .collect();
        let mut tables = ModeTables::new();
        for &(mode, key, value) in modes {
            tables
                .entry(mode.to_owned())
                .or_default()
                .insert(key.to_owned(), value.to_owned());
        }
        Keybindings::with_modes(&shortcuts, &tables)
    }

    fn default_table() -> Keybindings {
        table(
            &[
                ("Ctrl+A V", "split_right"),
                ("Ctrl+A G C", "new_tab"),
                ("Ctrl+A R", "switch_mode:resize"),
                ("F6", "switch_mode:resize"),
            ],
            &[
                ("resize", "T", "new_tab, exit"),
                ("resize", "P", "switch_mode:panes"),
            ],
        )
    }

    struct Keys {
        table: Keybindings,
        state: KeyState,
        now: Instant,
    }

    impl Keys {
        fn new() -> Self {
            Self {
                table: default_table(),
                state: KeyState::default(),
                now: Instant::now(),
            }
        }

        fn send(&mut self, key: Key, code: KeyCode, mods: ModifiersState, repeat: bool) -> Routed {
            self.state.route(
                &self.table,
                &key,
                PhysicalKey::Code(code),
                mods,
                repeat,
                self.now,
            )
        }

        fn letter(&mut self, letter: &str, code: KeyCode) -> Routed {
            let key = Key::Character(SmolStr::new(letter));
            self.send(key, code, ModifiersState::empty(), false)
        }

        fn prefix(&mut self) -> Routed {
            let key = Key::Character(SmolStr::new("a"));
            self.send(key, KeyCode::KeyA, ModifiersState::CONTROL, false)
        }

        fn named(&mut self, key: NamedKey, code: KeyCode) -> Routed {
            self.send(Key::Named(key), code, ModifiersState::empty(), false)
        }
    }

    fn run(action: Action) -> Routed {
        Routed::Run(Command::Binding(Binding::Action(action)))
    }

    #[test]
    fn a_sequence_swallows_its_keys_then_runs() {
        let mut keys = Keys::new();
        assert_eq!(keys.prefix(), Routed::Swallow);
        assert!(!keys.state.is_normal());
        assert_eq!(keys.letter("g", KeyCode::KeyG), Routed::Swallow);
        assert_eq!(keys.letter("c", KeyCode::KeyC), run(Action::NewTab));
        assert!(keys.state.is_normal());
        assert_eq!(keys.letter("c", KeyCode::KeyC), Routed::Pass);
    }

    #[test]
    fn single_shortcuts_and_other_keys_take_the_usual_path() {
        let mut keys = Keys::new();
        assert_eq!(keys.letter("v", KeyCode::KeyV), Routed::Pass);
        let ctrl_shift = ModifiersState::CONTROL | ModifiersState::SHIFT;
        let t = Key::Character(SmolStr::new("T"));
        assert_eq!(keys.send(t, KeyCode::KeyT, ctrl_shift, false), Routed::Pass);
        let escape = keys.named(NamedKey::Escape, KeyCode::Escape);
        assert_eq!(escape, Routed::Pass);
    }

    #[test]
    fn an_unbound_key_or_escape_cancels_the_sequence() {
        let mut keys = Keys::new();
        keys.prefix();
        assert_eq!(keys.letter("q", KeyCode::KeyQ), Routed::Swallow);
        assert!(keys.state.is_normal());
        keys.prefix();
        let escape = keys.named(NamedKey::Escape, KeyCode::Escape);
        assert_eq!(escape, Routed::Swallow);
        assert!(keys.state.is_normal());
    }

    #[test]
    fn a_modifier_alone_changes_nothing() {
        let mut keys = Keys::new();
        let shift = |keys: &mut Keys| keys.named(NamedKey::Shift, KeyCode::ShiftLeft);
        assert_eq!(shift(&mut keys), Routed::Pass);
        keys.prefix();
        let before = keys.state.clone();
        assert_eq!(shift(&mut keys), Routed::Swallow);
        assert_eq!(keys.state, before);
    }

    #[test]
    fn a_held_key_neither_breaks_the_sequence_nor_reaches_the_program() {
        let mut keys = Keys::new();
        keys.prefix();
        let a = Key::Character(SmolStr::new("a"));
        let repeat = keys.send(a, KeyCode::KeyA, ModifiersState::CONTROL, true);
        assert_eq!(repeat, Routed::Swallow);
        assert!(!keys.state.is_normal());
        assert_eq!(keys.letter("v", KeyCode::KeyV), run(Action::SplitRight));
        let v = Key::Character(SmolStr::new("v"));
        let repeat = keys.send(v, KeyCode::KeyV, ModifiersState::empty(), true);
        assert_eq!(repeat, Routed::Swallow);
    }

    #[test]
    fn a_mode_runs_its_keys_and_swallows_the_others() {
        let mut keys = Keys::new();
        let resize = keys.table.mode_id("resize").expect("mode");
        keys.prefix();
        let entered = keys.letter("r", KeyCode::KeyR);
        assert_eq!(entered, Routed::Run(Command::SwitchMode(resize)));
        keys.state.enter(resize, keys.now);

        let left = run(Action::ResizePane(Direction::Left));
        assert_eq!(keys.named(NamedKey::ArrowLeft, KeyCode::ArrowLeft), left);
        let again = keys.send(
            Key::Named(NamedKey::ArrowLeft),
            KeyCode::ArrowLeft,
            ModifiersState::empty(),
            true,
        );
        assert_eq!(again, left);
        assert_eq!(keys.letter("q", KeyCode::KeyQ), Routed::Swallow);
        assert_eq!(keys.state.mode(), Some(resize));
        let escape = keys.named(NamedKey::Escape, KeyCode::Escape);
        assert_eq!(escape, Routed::Swallow);
        assert!(keys.state.is_normal());
    }

    #[test]
    fn a_single_shortcut_enters_a_mode_which_exit_leaves() {
        let mut keys = Keys::new();
        let resize = keys.table.mode_id("resize").expect("mode");
        let panes = keys.table.mode_id("panes").expect("mode");
        let entered = keys.named(NamedKey::F6, KeyCode::F6);
        assert_eq!(entered, Routed::Run(Command::SwitchMode(resize)));
        keys.state.enter(resize, keys.now);
        let switched = keys.letter("p", KeyCode::KeyP);
        assert_eq!(switched, Routed::Run(Command::SwitchMode(panes)));
        assert_eq!(keys.letter("t", KeyCode::KeyT), run(Action::NewTab));
        assert!(keys.state.is_normal());
        keys.state.enter(resize, keys.now);
        let enter = keys.named(NamedKey::Enter, KeyCode::Enter);
        assert_eq!(enter, Routed::Run(Command::ExitMode));
    }

    #[test]
    fn a_sequence_is_given_up_after_the_timeout() {
        let mut keys = Keys::new();
        let start = keys.now;
        assert_eq!(keys.state.expire(start, 1000), None);
        keys.prefix();
        let deadline = start + Duration::from_millis(1000);
        assert_eq!(keys.state.expire(start, 1000), Some(deadline));
        assert_eq!(keys.state.expire(deadline, 0), None);
        assert!(!keys.state.is_normal());
        assert_eq!(keys.state.expire(deadline, 1000), None);
        assert!(keys.state.is_normal());
    }

    #[test]
    fn the_hints_show_after_the_delay() {
        let mut keys = Keys::new();
        let start = keys.now;
        assert_eq!(keys.state.show_hints(start, 500), None);
        keys.prefix();
        let deadline = start + Duration::from_millis(500);
        assert_eq!(keys.state.show_hints(start, 500), Some(deadline));
        assert!(!keys.state.hints_shown());
        assert_eq!(keys.state.show_hints(deadline, 500), None);
        assert!(keys.state.hints_shown());
        // The next key of the sequence hides them again.
        keys.now = deadline;
        assert_eq!(keys.letter("g", KeyCode::KeyG), Routed::Swallow);
        assert!(!keys.state.hints_shown());
        assert_eq!(keys.state.show_hints(deadline, 0), None);
        assert!(keys.state.hints_shown());
        keys.state.reset();
        assert!(!keys.state.hints_shown());
        assert_eq!(keys.state.view(), None);
    }

    #[test]
    fn a_reload_keeps_the_mode_by_name() {
        let old = table(&[], &[("git", "S", "new_tab")]);
        let new = table(&[], &[("aaa", "S", "new_tab"), ("git", "S", "new_tab")]);
        let mut state = KeyState::default();
        state.enter(old.mode_id("git").expect("mode"), Instant::now());
        assert!(state.reload(&old, &new));
        assert_eq!(state.mode(), new.mode_id("git"));
        assert!(state.reload(&new, &table(&[], &[])));
        assert!(state.is_normal());
    }
}
