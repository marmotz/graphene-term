use super::*;
use crate::theme;

#[test]
fn what_is_pending_is_sent_once() {
    let mut outbound = Outbound {
        theme_picked: true,
        save_layout: Some("work".to_owned()),
        help: HelpRequest {
            changelog: true,
            ..HelpRequest::default()
        },
    };
    let palette = theme::default_palette().clone();
    let query = TriggerQuery {
        pattern: "err".to_owned(),
        regex: false,
        case_sensitive: true,
    };

    let mut first = Requests::default();
    outbound.send(Some(palette.clone()), Some(query.clone()), &mut first);
    assert_eq!(first.colors, Some(palette));
    assert!(first.theme_picked);
    assert_eq!(first.save_layout.as_deref(), Some("work"));
    assert!(first.help.changelog);
    assert_eq!(first.trigger_query, Some(query));

    let mut second = Requests::default();
    outbound.send(None, None, &mut second);
    assert_eq!(second.colors, None);
    assert!(!second.theme_picked);
    assert_eq!(second.save_layout, None);
    assert_eq!(second.help, HelpRequest::default());
    assert_eq!(second.trigger_query, None);
}
