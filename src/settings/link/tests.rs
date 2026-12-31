#![allow(clippy::unwrap_used)]

use super::*;
use crate::help::guide::{self, GuideLang};
use crate::theme;

#[test]
fn what_is_pending_is_sent_once() {
    let mut outbound = Outbound {
        hold_colors: false,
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
    assert!(!first.hold_colors);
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

#[test]
fn the_sections_linked_to_are_in_the_guide() {
    for (page, anchor) in GUIDE_SECTIONS {
        let (_, markdown) = GuideLang::En.page(page).unwrap();
        assert!(
            guide::with_anchors(markdown).contains(&format!("{{#{anchor}}}")),
            "{page}#{anchor}"
        );
    }
}
