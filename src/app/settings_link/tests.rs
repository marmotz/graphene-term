use std::time::{Duration, SystemTime};

use super::*;
use crate::app::quick::QuickState;

fn colors() -> LinkIncoming {
    LinkIncoming::Message(ToTerminal::Colors {
        palette: Box::new(Palette::blank()),
    })
}

#[test]
fn the_colors_sent_are_shown_until_the_settings_leave() {
    let mut link = SettingsLink::default();
    assert_eq!(link.take(LinkIncoming::Closed), LinkAction::Nothing);

    assert_eq!(
        link.take(colors()),
        LinkAction::Show(Box::new(Palette::blank()))
    );
    assert_eq!(link.take(LinkIncoming::Closed), LinkAction::Restore);
    assert_eq!(link.take(LinkIncoming::Closed), LinkAction::Nothing);
}

#[test]
fn a_picked_theme_is_taken() {
    let mut link = SettingsLink::default();
    let picked = LinkIncoming::Message(ToTerminal::ThemePicked);

    assert_eq!(link.take(picked), LinkAction::PickTheme);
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
