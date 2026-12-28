use super::*;
use crate::i18n::Direction;
use crate::input::platform::Platform;
use crate::timeline::testing::*;
use crate::timeline::view;
use alacritty_terminal::grid::Dimensions;
use winit::keyboard::KeyCode;

/// Finished blocks echoing `foo`, then a prompt.
fn session() -> Session {
    let mut session = Session::new(100);
    session.command("a", &["foo 1"], 0);
    session.command("b", &["foo 2"], 1);
    session.command("c", &["foo 3"], 0);
    session.feed(&format!("{}$ ", prompt()));
    session
}

fn rows(session: &mut Session) -> Vec<ViewRow> {
    let mut anchor = view::Anchor::default();
    let lines = session.term.screen_lines();
    view::prepare(&mut session.timeline, &session.term, lines, &mut anchor)
}

fn typed(state: &mut SearchState, session: &mut Session, text: &str) {
    state.field.insert(text);
    let rows = rows(session);
    state.requery(&session.timeline, &session.term, &rows, 1);
}

/// [`bar_key`] of a key without physical one, in a tab of one pane.
fn pressed(key: &Key, mods: ModifiersState, action: Option<Action>, selection: bool) -> BarKey {
    let context = BarContext {
        selection,
        single_pane: true,
        platform: Platform::Linux,
    };
    let physical = PhysicalKey::Code(KeyCode::F24);
    bar_key(key, physical, mods, action, context)
}

#[test]
fn keys_of_a_focused_bar_never_reach_the_shell() {
    let none = ModifiersState::empty();
    let shift = ModifiersState::SHIFT;
    let escape = Key::Named(NamedKey::Escape);
    let enter = Key::Named(NamedKey::Enter);
    let f = Key::Character("F".into());
    assert_eq!(pressed(&escape, none, None, false), BarKey::Close);
    assert_eq!(pressed(&enter, none, None, false), BarKey::Older);
    assert_eq!(pressed(&enter, shift, None, false), BarKey::Newer);
    // Bound keys first ask the search and paste shortcuts, then run as usual.
    let cs = ModifiersState::CONTROL | ModifiersState::SHIFT;
    assert_eq!(
        pressed(&f, cs, Some(Action::OpenSearch), false),
        BarKey::SelectAll
    );
    let v = Key::Character("V".into());
    assert_eq!(
        pressed(&v, cs, Some(Action::Paste), false),
        BarKey::Field(FieldKey::Paste)
    );
    let t = Key::Character("T".into());
    assert_eq!(
        pressed(&t, cs, Some(Action::NewTab), false),
        BarKey::Shortcut(Action::NewTab)
    );
    // `Escape` and `Enter` stay the bar's even when bound.
    assert_eq!(
        pressed(&escape, none, Some(Action::NewTab), false),
        BarKey::Close
    );
    let a = Key::Character("a".into());
    assert_eq!(pressed(&a, none, None, false), BarKey::Edit);
    let backspace = Key::Named(NamedKey::Backspace);
    assert_eq!(
        pressed(&backspace, ModifiersState::CONTROL, None, false),
        BarKey::Edit
    );
}

#[test]
fn copy_cut_paste_and_select_all_act_on_the_field() {
    let ctrl = ModifiersState::CONTROL;
    let cs = ctrl | ModifiersState::SHIFT;
    let c = Key::Character("c".into());
    // The copy shortcut copies the field's selection, without one the terminal's.
    assert_eq!(
        pressed(&c, cs, Some(Action::Copy), true),
        BarKey::Field(FieldKey::Copy)
    );
    assert_eq!(
        pressed(&c, cs, Some(Action::Copy), false),
        BarKey::Shortcut(Action::Copy)
    );
    for selection in [false, true] {
        for (letter, op) in [
            ("c", FieldKey::Copy),
            ("x", FieldKey::Cut),
            ("v", FieldKey::Paste),
            ("a", FieldKey::SelectAll),
        ] {
            let key = Key::Character(letter.into());
            assert_eq!(pressed(&key, ctrl, None, selection), BarKey::Field(op));
        }
    }
    // Another action bound to one of these keys wins.
    assert_eq!(
        pressed(&c, ctrl, Some(Action::NewTab), true),
        BarKey::Shortcut(Action::NewTab)
    );
}

#[test]
fn the_pane_focus_keys_select_words_when_there_is_one_pane() {
    let cs = ModifiersState::CONTROL | ModifiersState::SHIFT;
    let left = Key::Named(NamedKey::ArrowLeft);
    let focus = Action::FocusPane(Direction::Left);
    assert_eq!(pressed(&left, cs, Some(focus), false), BarKey::Edit);
    let split = BarContext {
        selection: false,
        single_pane: false,
        platform: Platform::Linux,
    };
    let physical = PhysicalKey::Code(KeyCode::ArrowLeft);
    assert_eq!(
        bar_key(&left, physical, cs, Some(focus), split),
        BarKey::Shortcut(focus)
    );
}

#[test]
fn a_new_bar_has_the_keyboard_and_finds_nothing() {
    let state = SearchState::new();
    assert!(state.focused);
    assert_eq!(state.counter(), Counter::Empty);
    assert_eq!(state.current_match(), None);
}

#[test]
fn typing_makes_the_most_recent_match_in_the_view_current() {
    let mut session = session();
    let mut state = SearchState::new();
    typed(&mut state, &mut session, "foo");
    assert_eq!(
        state.counter(),
        Counter::Count {
            current: Some(1),
            total: 3,
            capped: false
        }
    );
    let current = state.current_match().expect("a current match");
    assert_eq!(current.block, session.timeline.blocks()[2].id);
}

#[test]
fn the_initial_match_is_above_the_bottom_of_the_view() {
    let session = session();
    let mut state = SearchState::new();
    state.field.insert("foo");
    // The view scrolled up: its last row is the header of the second block.
    let second = session.timeline.blocks()[1].id;
    let rows = [ViewRow {
        source: RowSource::Header(second),
        block: Some(second),
        line: Line(0),
        hidden: 0,
        top: 0,
        gap_before: false,
    }];
    state.requery(&session.timeline, &session.term, &rows, 1);
    assert_eq!(
        state.current_match().map(|m| m.block),
        Some(session.timeline.blocks()[0].id)
    );
    // Without row of a block, the most recent match.
    state.requery(&session.timeline, &session.term, &[], 1);
    assert_eq!(state.current, Some(2));
}

#[test]
fn steps_go_to_the_oldest_then_wrap() {
    let mut session = session();
    let mut state = SearchState::new();
    typed(&mut state, &mut session, "foo");
    let number = |state: &SearchState| match state.counter() {
        Counter::Count { current, .. } => current,
        other => panic!("{other:?}"),
    };
    let revision = state.revision();
    assert!(state.step(true).is_some());
    assert_eq!(number(&state), Some(2));
    assert!(state.revision() > revision);
    state.step(true);
    state.step(true);
    assert_eq!(number(&state), Some(1), "wrapped to the most recent");
    state.step(false);
    assert_eq!(number(&state), Some(3), "wrapped to the oldest");
}

#[test]
fn an_invalid_regex_is_shown_and_finds_nothing() {
    let mut session = session();
    let mut state = SearchState::new();
    state.regex = true;
    typed(&mut state, &mut session, "foo(");
    assert_eq!(state.counter(), Counter::Invalid);
    assert!(state.matches().list.is_empty());
    assert!(state.step(true).is_none());
}

#[test]
fn a_refresh_searches_once_per_revision_and_keeps_the_current_match() {
    let mut session = session();
    let mut state = SearchState::new();
    typed(&mut state, &mut session, "foo");
    state.step(true);
    let current = state.current_match().cloned();
    assert!(
        !state.refresh(&session.timeline, &session.term, 1),
        "same revision"
    );

    session.feed("x\r\n");
    session.command("d", &["foo 4"], 0);
    assert!(state.refresh(&session.timeline, &session.term, 2));
    assert_eq!(state.matches().list.len(), 4);
    assert_eq!(state.current_match().cloned(), current);
}

#[test]
fn the_view_shows_the_counter_and_the_selector_labels() {
    let mut session = session();
    let mut state = SearchState::new();
    let view = state.view(true, Lang::EnUs);
    assert_eq!(
        (view.counter.as_str(), view.placeholder.as_str()),
        ("", "Search")
    );
    assert_eq!((view.zone.as_str(), view.status.as_str()), ("All", "Any"));
    assert!(!view.zone_active && !view.status_active);

    typed(&mut state, &mut session, "foo");
    state.step(true);
    assert_eq!(state.view(true, Lang::EnUs).counter, "2/3");
    state.next_zone();
    state.next_status();
    let view = state.view(false, Lang::Fr);
    assert_eq!(
        (view.zone.as_str(), view.status.as_str()),
        ("Commandes", "Succès")
    );
    assert!(view.zone_active && view.status_active && !view.filters);

    typed(&mut state, &mut session, "zzz");
    assert_eq!(state.view(true, Lang::EnUs).counter, "0/0");
    state.regex = true;
    typed(&mut state, &mut session, "(");
    let view = state.view(true, Lang::Fr);
    assert_eq!(view.counter, "Regex invalide");
    assert!(view.invalid);
}

#[test]
fn toggles_and_selectors_change_the_query() {
    let mut state = SearchState::new();
    state.field.insert("x");
    state.case_sensitive = true;
    state.next_zone();
    state.next_status();
    state.next_status();
    let query = state.query();
    assert_eq!(query.text, "x");
    assert!(query.case_sensitive);
    assert_eq!(query.zone, Zone::Command);
    assert_eq!(query.status, StatusFilter::Failure);
    state.next_zone();
    state.next_zone();
    state.next_status();
    assert_eq!((state.zone, state.status), (Zone::Both, StatusFilter::All));
}

#[test]
fn on_mac_the_bar_edits_with_cmd_and_keeps_pane_focus_out_of_the_field() {
    let cmd = ModifiersState::SUPER;
    let physical = PhysicalKey::Code(KeyCode::F24);
    let context = BarContext {
        selection: false,
        single_pane: true,
        platform: Platform::Mac,
    };
    let x = Key::Character("x".into());
    assert_eq!(
        bar_key(&x, physical, cmd, None, context),
        BarKey::Field(FieldKey::Cut)
    );
    assert_eq!(
        bar_key(&x, physical, ModifiersState::CONTROL, None, context),
        BarKey::Edit
    );
    let left = Key::Named(NamedKey::ArrowLeft);
    let focus = Action::FocusPane(Direction::Left);
    assert_eq!(
        bar_key(&left, physical, cmd, Some(focus), context),
        BarKey::Shortcut(focus)
    );
}
