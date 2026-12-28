use super::*;

fn id(id: u128) -> Uuid {
    Uuid::from_u128(id)
}

fn shape(tabs: &[(u128, &[u128])], focus: Option<(u128, u128)>) -> Shape {
    Shape {
        tabs: tabs
            .iter()
            .map(|(tab, panes)| (id(*tab), panes.iter().map(|pane| id(*pane)).collect()))
            .collect(),
        focus: focus.map(|(tab, pane)| (id(tab), id(pane))),
    }
}

#[test]
fn a_new_tab_opens_with_its_pane_and_closes_after_it() {
    let one = shape(&[(1, &[11])], Some((1, 11)));
    let two = shape(&[(1, &[11]), (2, &[21])], Some((2, 21)));
    assert_eq!(
        changes(&one, &two),
        [
            Change::TabOpened { tab: id(2) },
            Change::PaneOpened {
                tab: id(2),
                pane: id(21)
            },
            Change::FocusChanged {
                tab: id(2),
                pane: id(21)
            },
        ]
    );
    assert_eq!(
        changes(&two, &one),
        [
            Change::PaneClosed {
                tab: id(2),
                pane: id(21)
            },
            Change::TabClosed { tab: id(2) },
            Change::FocusChanged {
                tab: id(1),
                pane: id(11)
            },
        ]
    );
    assert_eq!(changes(&two, &two), []);
}

#[test]
fn a_pane_moved_to_a_new_tab_only_opens_the_tab() {
    let split = shape(&[(1, &[11, 12])], Some((1, 12)));
    let moved = shape(&[(1, &[11]), (2, &[12])], Some((2, 12)));
    assert_eq!(
        changes(&split, &moved),
        [Change::TabOpened { tab: id(2) }],
        "neither the pane nor the focus changed"
    );
    assert_eq!(changes(&moved, &split), [Change::TabClosed { tab: id(2) }]);
}

#[test]
fn the_focus_is_told_when_it_comes_not_when_it_leaves() {
    let away = shape(&[(1, &[11])], None);
    let here = shape(&[(1, &[11])], Some((1, 11)));
    assert_eq!(changes(&here, &away), []);
    assert_eq!(
        changes(&away, &here),
        [Change::FocusChanged {
            tab: id(1),
            pane: id(11)
        }]
    );
    // The active pane of a window without the focus has not got it either.
    assert_eq!(changes(&away, &shape(&[(1, &[11])], None)), []);
}

#[test]
fn the_events_have_the_names_of_the_command_line_in_json() {
    for kind in EventKind::ALL {
        assert_eq!(EventKind::parse(kind.name()), Some(kind));
        assert_eq!(serde_json::to_value(kind).unwrap(), kind.name());
    }
    assert_eq!(EventKind::parse("tab"), None);
    let changes = [
        Change::WindowOpened,
        Change::WindowDetached,
        Change::WindowClosed,
        Change::TabOpened { tab: id(1) },
        Change::TabClosed { tab: id(1) },
        Change::PaneOpened {
            tab: id(1),
            pane: id(2),
        },
        Change::PaneClosed {
            tab: id(1),
            pane: id(2),
        },
        Change::PaneExited {
            pane: id(2),
            exit_code: Some(3),
        },
        Change::CommandFinished {
            tab: id(1),
            pane: id(2),
            command: "make".into(),
            exit_code: None,
            duration_ms: 1500,
        },
        Change::FocusChanged {
            tab: id(1),
            pane: id(2),
        },
    ];
    assert_eq!(changes.len(), EventKind::ALL.len());
    for (change, kind) in changes.into_iter().zip(EventKind::ALL) {
        assert_eq!(change.kind(), Some(kind));
        let event = Event {
            change,
            window: id(9),
        };
        let json = serde_json::to_value(&event).unwrap();
        assert_eq!(json["type"], kind.name());
        assert_eq!(json["window"], id(9).to_string());
        assert_eq!(serde_json::from_value::<Event>(json).unwrap(), event);
    }
}

#[test]
fn an_event_of_a_newer_version_is_read_and_told_to_nobody() {
    let event: Event = serde_json::from_str(r#"{ "type": "pane-moved", "pane": "x" }"#).unwrap();
    assert_eq!(event.change, Change::Unknown);
    assert_eq!(event.change.kind(), None);
    assert!(!event.change.is_of_window());
}
