use super::{Presentation, mutes_notifications, shown_keys, text_enlargement, toggle};
use crate::config::PresentationConfig;

#[test]
fn toggling_twice_leaves_the_mode() {
    let mut presentation = None;

    assert!(toggle(&mut presentation));
    assert!(presentation.is_some());
    assert!(!toggle(&mut presentation));
    assert!(presentation.is_none());
}

#[test]
fn the_text_is_enlarged_by_the_configured_percentage_while_on() {
    let config = PresentationConfig {
        text_size: 200,
        ..PresentationConfig::default()
    };
    let on = Presentation::default();

    assert_eq!(text_enlargement(Some(&on), config), 2.0);
    assert_eq!(text_enlargement(None, config), 1.0);
    assert_eq!(
        text_enlargement(Some(&on), PresentationConfig::default()),
        1.5
    );
    assert_eq!(
        text_enlargement(
            Some(&on),
            PresentationConfig {
                text_size: 100,
                ..PresentationConfig::default()
            }
        ),
        1.0
    );
}

#[test]
fn notifications_are_muted_while_on_unless_switched_off() {
    let config = PresentationConfig::default();
    let on = Presentation::default();
    let unmuted = PresentationConfig {
        mute_notifications: false,
        ..config
    };

    assert!(mutes_notifications(Some(&on), config));
    assert!(!mutes_notifications(None, config));
    assert!(!mutes_notifications(Some(&on), unmuted));
}

#[test]
fn keys_are_kept_while_on_unless_switched_off() {
    let config = PresentationConfig::default();
    let mut on = Presentation::default();
    let hidden = PresentationConfig {
        show_keys: false,
        ..config
    };

    assert!(shown_keys(Some(&mut on), config).is_some());
    assert!(shown_keys(Some(&mut on), hidden).is_none());
    assert!(shown_keys(None, config).is_none());
}
