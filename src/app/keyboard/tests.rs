use super::*;
use crate::input::platform::Platform;
use crate::input::{self, Delivery};
use alacritty_terminal::term::TermMode;
use winit::keyboard::{KeyCode, ModifiersState};

const EVENTS: TermMode = TermMode::DISAMBIGUATE_ESC_CODES.union(TermMode::REPORT_EVENT_TYPES);
const ESCAPE: PhysicalKey = PhysicalKey::Code(KeyCode::Escape);

#[test]
fn a_field_op_tells_whether_the_field_changed_and_returns_what_it_copied() {
    let mut field = LineEdit::default();

    let (changed, copied) = run_field_op(FieldKey::Paste, Some("grep"), |edit| edit(&mut field));
    assert!(changed);
    assert_eq!(copied, None);
    assert_eq!(field.text(), "grep");

    run_field_op(FieldKey::SelectAll, None, |edit| edit(&mut field));
    let (changed, copied) = run_field_op(FieldKey::Copy, None, |edit| edit(&mut field));
    assert!(!changed);
    assert_eq!(copied.as_deref(), Some("grep"));
    assert_eq!(field.text(), "grep");
}

#[test]
fn the_filter_keeps_the_keys_until_escape_or_enter() {
    for bar in [BarKey::Close, BarKey::Older, BarKey::Newer] {
        assert_eq!(filter_command(bar), FilterCommand::Blur);
    }
    assert_eq!(filter_command(BarKey::Edit), FilterCommand::Edit);
    assert_eq!(
        filter_command(BarKey::Field(FieldKey::Paste)),
        FilterCommand::Field(FieldKey::Paste)
    );
    assert_eq!(
        filter_command(BarKey::SelectAll),
        FilterCommand::Run(Action::OpenSearch)
    );
    assert_eq!(
        filter_command(BarKey::Shortcut(Action::ToggleStructuredView)),
        FilterCommand::CloseView
    );
    assert_eq!(
        filter_command(BarKey::Shortcut(Action::NewTab)),
        FilterCommand::Run(Action::NewTab)
    );
}

/// What `deliver_key` notes for the press `delivery`: the key when it was written.
fn note(sent: &mut SentKeys, delivery: &Delivery, replaced: bool) {
    if delivery.written(replaced).is_some() {
        sent.press(ESCAPE, EVENTS);
    }
}

#[test]
fn a_press_taken_by_a_shortcut_or_the_editor_owes_no_release() {
    let mut press = KeyInput::new(Key::Named(NamedKey::Escape), None, ModifiersState::empty());
    press.physical = ESCAPE;
    let shortcut = input::resolve_key(&press, false, EVENTS, 0, true, Platform::Linux);
    assert_eq!(shortcut, Delivery::Shortcut);
    let mut sent = SentKeys::default();
    note(&mut sent, &shortcut, false);
    assert!(release_targets([(PaneId(1), &sent)], ESCAPE).is_empty());
    // The same key typed reaches the program, and owes it its release.
    let typed = input::resolve_key(&press, false, EVENTS, 0, false, Platform::Linux);
    note(&mut sent, &typed, false);
    assert_eq!(
        release_targets([(PaneId(1), &sent)], ESCAPE),
        vec![PaneId(1)]
    );
    // Typed over an input selection, it never reaches the program.
    let mut replaced = SentKeys::default();
    note(&mut replaced, &typed, true);
    assert!(replaced.is_empty());
}

#[test]
fn a_release_goes_to_the_pane_that_got_the_press() {
    // The press went to pane 1; the focus then moved to pane 2.
    let mut first = SentKeys::default();
    first.press(ESCAPE, EVENTS);
    let second = SentKeys::default();
    let panes = [(PaneId(1), &first), (PaneId(2), &second)];
    assert_eq!(release_targets(panes, ESCAPE), vec![PaneId(1)]);
    // A broadcast press owes its release to every pane that typed it.
    let mut both = SentKeys::default();
    both.press(ESCAPE, EVENTS);
    let panes = [(PaneId(1), &first), (PaneId(2), &both)];
    assert_eq!(release_targets(panes, ESCAPE), vec![PaneId(1), PaneId(2)]);
    // Losing the focus owes no release.
    first.clear();
    assert!(release_targets([(PaneId(1), &first)], ESCAPE).is_empty());
}

#[test]
fn any_key_but_a_modifier_alone_closes_a_waiting_pane() {
    for key in [
        Key::Character("a".into()),
        Key::Character("C".into()),
        Key::Named(NamedKey::Enter),
        Key::Named(NamedKey::Escape),
        Key::Named(NamedKey::Space),
        Key::Named(NamedKey::F5),
    ] {
        assert!(closes_hold(&key), "{key:?}");
    }
    for key in [
        NamedKey::Shift,
        NamedKey::Control,
        NamedKey::Alt,
        NamedKey::Super,
        NamedKey::CapsLock,
    ] {
        assert!(!closes_hold(&Key::Named(key)), "{key:?}");
    }
}

#[test]
fn keys_in_the_filter_of_an_output_add_steps_and_close_it() {
    assert_eq!(text_filter_command(BarKey::Close), TextFilterCommand::Blur);
    assert_eq!(
        text_filter_command(BarKey::Older),
        TextFilterCommand::AddStep
    );
    assert_eq!(
        text_filter_command(BarKey::Shortcut(Action::ToggleFilter)),
        TextFilterCommand::Close
    );
    assert_eq!(
        text_filter_command(BarKey::SelectAll),
        TextFilterCommand::Run(Action::OpenSearch)
    );
    assert_eq!(
        text_filter_command(BarKey::Shortcut(Action::NewTab)),
        TextFilterCommand::Run(Action::NewTab)
    );
    assert_eq!(
        text_filter_command(BarKey::Field(FieldKey::Paste)),
        TextFilterCommand::Field(FieldKey::Paste)
    );
    assert_eq!(text_filter_command(BarKey::Edit), TextFilterCommand::Edit);
}
