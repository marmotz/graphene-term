use super::*;

#[test]
fn each_pane_has_its_own_identifier() {
    assert_eq!(identifier(PaneId(7)), "pane-7");
    assert_eq!(pane_of(&identifier(PaneId(7))), Some(PaneId(7)));
    assert_eq!(
        pane_of(&identifier(PaneId(u64::MAX))),
        Some(PaneId(u64::MAX))
    );
}

#[test]
fn foreign_identifiers_belong_to_no_pane() {
    for foreign in [
        "", "pane-", "pane-x", "pane--1", "pane-+1", "pane-1a", "other-1",
    ] {
        assert_eq!(pane_of(foreign), None, "{foreign:?}");
    }
}

#[test]
fn the_badge_is_hidden_at_zero() {
    assert_eq!(badge_label(0), None);
    assert_eq!(badge_label(5).as_deref(), Some("5"));
    assert_eq!(badge_label(120).as_deref(), Some("120"));
}

fn pending(pane: u64, body: &str) -> Pending {
    Pending {
        pane: PaneId(pane),
        title: "title".into(),
        body: body.into(),
    }
}

#[test]
fn authorization_is_asked_at_the_first_notification_only() {
    let mut gate = Gate::default();
    assert_eq!(gate.show(PaneId(1), "title", "a"), Shown::Ask);
    assert_eq!(gate.show(PaneId(2), "title", "b"), Shown::Wait);
    assert_eq!(gate.answered(true), vec![pending(1, "a"), pending(2, "b")]);
    assert_eq!(gate.show(PaneId(1), "title", "c"), Shown::Post);
}

#[test]
fn a_waiting_notification_is_replaced_or_closed() {
    let mut gate = Gate::default();
    gate.show(PaneId(1), "title", "a");
    gate.show(PaneId(2), "title", "b");
    gate.show(PaneId(1), "title", "c");
    gate.close(PaneId(2));
    assert_eq!(gate.answered(true), vec![pending(1, "c")]);
}

#[test]
fn a_refusal_drops_the_notifications_for_good() {
    let mut gate = Gate::default();
    gate.show(PaneId(1), "title", "a");
    assert_eq!(gate.answered(false), Vec::new());
    assert_eq!(gate.show(PaneId(1), "title", "b"), Shown::Drop);
    assert_eq!(gate, Gate::Denied);
}

#[test]
fn closing_without_a_waiting_notification_changes_nothing() {
    let mut gate = Gate::Granted;
    gate.close(PaneId(1));
    assert_eq!(gate, Gate::Granted);
}
