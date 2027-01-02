use super::{
    Presentation, mutes_notifications, screen_mask, shown_keys, sync_masking, text_enlargement,
    toggle,
};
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

const TOKEN: &str = "ghp_0123456789abcdefghijklmnopqrstuvwxyz";

#[test]
fn secrets_are_masked_while_on_unless_switched_off() {
    let config = PresentationConfig::default();
    let mut presentation = None;
    assert!(!sync_masking(&mut presentation, config, false));
    assert_eq!(screen_mask(presentation.as_ref()).text(TOKEN), TOKEN);

    toggle(&mut presentation);
    assert!(sync_masking(&mut presentation, config, false));
    let mask = screen_mask(presentation.as_ref());
    assert_eq!(mask.text(TOKEN), "•".repeat(TOKEN.len()));
    assert_eq!(mask.known(), Some(1));
    assert!(!sync_masking(&mut presentation, config, false));

    let shown = PresentationConfig {
        mask_secrets: false,
        ..config
    };
    assert!(sync_masking(&mut presentation, shown, false));
    assert_eq!(screen_mask(presentation.as_ref()).text(TOKEN), TOKEN);
    assert_eq!(screen_mask(presentation.as_ref()).known(), None);
    assert!(!sync_masking(&mut presentation, shown, true));
}

#[test]
fn changed_secret_rules_start_the_masking_again() {
    let config = PresentationConfig::default();
    let mut presentation = None;
    toggle(&mut presentation);
    sync_masking(&mut presentation, config, false);
    screen_mask(presentation.as_ref()).text(TOKEN);

    assert!(sync_masking(&mut presentation, config, true));
    assert_eq!(screen_mask(presentation.as_ref()).known(), Some(0));
}

#[test]
fn the_secrets_stay_out_of_the_debug_output() {
    let mut presentation = None;
    toggle(&mut presentation);
    sync_masking(&mut presentation, PresentationConfig::default(), false);
    screen_mask(presentation.as_ref()).text(TOKEN);

    assert!(!format!("{presentation:?}").contains("ghp_"));
}
