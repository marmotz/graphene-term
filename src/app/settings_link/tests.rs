use std::time::{Duration, SystemTime};

use super::*;
use crate::app::quick::QuickState;
use crate::i18n::SettingsSection;
use crate::settings::HelpMessage;

fn colors() -> LinkIncoming {
    LinkIncoming::Message(ToTerminal::Colors {
        palette: Box::new(Palette::blank()),
        held: false,
    })
}

#[test]
fn held_colors_stay_until_others_are_sent_or_the_settings_leave() {
    let mut link = SettingsLink::default();
    let held = || {
        sent(ToTerminal::Colors {
            palette: Box::new(Palette::blank()),
            held: true,
        })
    };
    assert_eq!(link.held_colors(), None);

    link.take(held());
    assert_eq!(link.held_colors(), Some(&Palette::blank()));
    link.take(colors());
    assert_eq!(link.held_colors(), None);

    link.take(held());
    assert_eq!(link.take(LinkIncoming::Closed), left(true, false));
    assert_eq!(link.held_colors(), None);
}

#[test]
fn the_colors_sent_are_shown_until_the_settings_leave() {
    let mut link = SettingsLink::default();
    assert_eq!(link.take(LinkIncoming::Closed), left(false, false));

    assert_eq!(
        link.take(colors()),
        LinkAction::Show(Box::new(Palette::blank()))
    );
    assert_eq!(link.take(LinkIncoming::Closed), left(true, false));
    assert_eq!(link.take(LinkIncoming::Closed), left(false, false));
}

fn left(restore: bool, unfocused: bool) -> LinkAction {
    LinkAction::Left { restore, unfocused }
}

fn sent(message: ToTerminal) -> LinkIncoming {
    LinkIncoming::Message(message)
}

#[test]
fn the_requests_of_the_settings_are_carried_out() {
    let mut link = SettingsLink::default();
    let query = TriggerQuery {
        pattern: "err".to_owned(),
        ..TriggerQuery::default()
    };
    let name = "work".to_owned();

    assert_eq!(
        link.take(sent(ToTerminal::PreviewTriggers {
            query: query.clone()
        })),
        LinkAction::Search(query)
    );
    assert_eq!(
        link.take(sent(ToTerminal::SaveLayout { name: name.clone() })),
        LinkAction::SaveLayout(name)
    );
    let help = HelpMessage {
        changelog: true,
        ..HelpMessage::default()
    };
    assert_eq!(
        link.take(sent(ToTerminal::OpenHelp(help))),
        LinkAction::Help(HelpRequest {
            changelog: true,
            ..HelpRequest::default()
        })
    );
    assert_eq!(
        link.take(sent(ToTerminal::ThemePicked)),
        LinkAction::PickTheme
    );
    assert_eq!(link.take(LinkIncoming::Connected), LinkAction::Nothing);
}

#[test]
fn the_focus_of_the_settings_is_dropped_when_they_leave() {
    let mut link = SettingsLink::default();

    let focus = link.take(sent(ToTerminal::SettingsFocus { focused: true }));
    assert_eq!(focus, LinkAction::SettingsFocus(true));
    assert!(link.settings_focused());

    assert_eq!(link.take(LinkIncoming::Closed), left(false, true));
    assert!(!link.settings_focused());
}

#[test]
fn only_a_hidden_quick_terminal_is_not_visible() {
    let mut link = SettingsLink::default();
    link.focused(SystemTime::UNIX_EPOCH + Duration::from_millis(1234));

    let normal = link.state(&WindowMode::Normal);
    assert!(normal.visible);
    assert_eq!(normal.focused_at, 1234);

    let mut quick = QuickState::new(true);
    assert!(!link.state(&WindowMode::Quick(quick)).visible);
    quick.shown = true;
    assert!(link.state(&WindowMode::Quick(quick)).visible);
}

#[test]
fn a_request_waits_for_its_activation_token() {
    let mut link = SettingsLink::default();
    assert_eq!(link.take_opening("early".to_owned()), None);

    link.await_token(OpenRequest::default());
    // The latest one is the one wanted.
    link.await_token(OpenRequest::section(SettingsSection::Keyboard));

    let request = link.take_opening("token".to_owned()).unwrap_or_default();
    assert_eq!(request.token.as_deref(), Some("token"));
    assert_eq!(
        request.section,
        OpenRequest::section(SettingsSection::Keyboard).section
    );
    assert_eq!(link.take_opening("again".to_owned()), None);
}
