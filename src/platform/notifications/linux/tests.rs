use super::*;

#[test]
fn a_pane_replaces_the_notification_it_still_shows() {
    let mut shown = Shown::default();
    assert_eq!(shown.replaces(PaneId(1)), 0);
    shown.show(PaneId(1), 7);
    assert_eq!(shown.replaces(PaneId(1)), 7);
    assert_eq!(shown.replaces(PaneId(2)), 0);
    shown.show(PaneId(1), 9);
    assert_eq!(shown.replaces(PaneId(1)), 9);
    assert_eq!(shown.pane_of(7), None);
}

#[test]
fn an_id_belongs_to_one_pane_only() {
    let mut shown = Shown::default();
    shown.show(PaneId(1), 7);
    shown.show(PaneId(2), 7);
    assert_eq!(shown.pane_of(7), Some(PaneId(2)));
    assert_eq!(shown.replaces(PaneId(1)), 0);
}

#[test]
fn closing_forgets_the_notification() {
    let mut shown = Shown::default();
    shown.show(PaneId(1), 7);
    shown.show(PaneId(2), 8);
    assert_eq!(shown.take(PaneId(1)), Some(7));
    assert_eq!(shown.take(PaneId(1)), None);
    shown.closed(8);
    assert_eq!(shown.pane_of(8), None);
    assert_eq!(shown.replaces(PaneId(2)), 0);
}

#[test]
fn only_the_default_action_of_a_known_notification_is_a_click() {
    let mut shown = Shown::default();
    shown.show(PaneId(3), 5);
    assert_eq!(shown.clicked(5, "default"), Some(PaneId(3)));
    assert_eq!(shown.clicked(5, "other"), None);
    assert_eq!(shown.clicked(6, "default"), None);
}

#[test]
fn notify_arguments() {
    let (app, replaces, icon, title, body, actions, hints, timeout) =
        notify_args(4, "vim", "Command finished", "Show pane");
    assert_eq!(app, "Graphene");
    assert_eq!(replaces, 4);
    assert_eq!(icon, "graphene");
    assert_eq!(title, "vim");
    assert_eq!(body, "Command finished");
    assert_eq!(actions, ["default", "Show pane"]);
    assert_eq!(hints.len(), 1);
    assert_eq!(hints["desktop-entry"], Variant::from("graphene"));
    assert_eq!(timeout, -1);
}

#[test]
fn badge_arguments_hide_a_zero_count() {
    let (app, properties) = badge_args(3);
    assert_eq!(app, "application://graphene.desktop");
    assert_eq!(properties["count"], Variant::I64(3));
    assert_eq!(properties["count-visible"], Variant::Bool(true));
    let (_, properties) = badge_args(0);
    assert_eq!(properties["count"], Variant::I64(0));
    assert_eq!(properties["count-visible"], Variant::Bool(false));
}

#[test]
fn the_arguments_have_the_dbus_signatures() {
    use zbus::DynamicType;
    let notify = notify_args(0, "t", "b", "a");
    assert_eq!(notify.signature().to_string(), "(susssasa{sv}i)");
    assert_eq!(badge_args(1).signature().to_string(), "(sa{sv})");
}

/// Needs a session bus with a notification server:
/// `cargo test -- --ignored notification_server`. Shows, replaces then closes a
/// notification, and sends a badge.
#[test]
#[ignore = "needs a desktop notification server"]
fn notification_server_shows_replaces_and_closes() {
    zbus::block_on(async {
        let connection = zbus::Connection::session().await.expect("no session bus");
        let (server, _signals) = connect_server(&connection)
            .await
            .expect("no notification server");
        let first: u32 = server
            .call("Notify", &notify_args(0, "Graphene", "first", "Show pane"))
            .await
            .expect("Notify failed");
        let second: u32 = server
            .call(
                "Notify",
                &notify_args(first, "Graphene", "second", "Show pane"),
            )
            .await
            .expect("Notify with replaces_id failed");
        eprintln!("notification ids: {first} then {second}");
        server
            .call_method("CloseNotification", &(second,))
            .await
            .expect("CloseNotification failed");
        connection
            .emit_signal(
                None::<&str>,
                LAUNCHER_PATH,
                LAUNCHER_ENTRY,
                "Update",
                &badge_args(0),
            )
            .await
            .expect("badge signal failed");
    });
}
