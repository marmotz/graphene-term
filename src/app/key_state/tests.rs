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

#[test]
fn the_copy_mode_keeps_the_keys_until_escape() {
    let mut keys = Keys::new();
    let copy = keys.table.mode_id("copy").expect("built in");
    keys.state.enter(copy, keys.now);

    assert_eq!(
        keys.letter("j", KeyCode::KeyJ),
        Routed::Run(Command::Binding(Binding::Action(Action::CopyMove(
            crate::terminal::copy_mode::CopyMotion::Down
        ))))
    );
    assert_eq!(keys.letter("q", KeyCode::KeyQ), Routed::Swallow);
    assert_eq!(keys.state.mode(), Some(copy));

    assert_eq!(
        keys.named(NamedKey::Escape, KeyCode::Escape),
        Routed::Swallow
    );
    assert!(keys.state.is_normal());
}

#[test]
fn only_a_key_added_to_a_sequence_goes_on_with_it() {
    let mut keys = Keys::new();
    let start = keys.state.clone();
    keys.prefix();
    let pending = keys.state.clone();
    assert!(pending.went_on_from(&start));
    keys.letter("g", KeyCode::KeyG);
    assert!(keys.state.went_on_from(&pending));

    // A key the sequence does not know drops it: it may be typed text.
    let longer = keys.state.clone();
    assert_eq!(keys.letter("z", KeyCode::KeyZ), Routed::Swallow);
    assert!(!keys.state.went_on_from(&longer));
}
