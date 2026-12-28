use super::super::{Action, REOPEN_ID, STOP_ALL_ID, Tray};
use super::*;
use zbus::DynamicType;

fn entries() -> Vec<MenuEntry> {
    menu(Lang::EnUs)
}

fn label(properties: &HashMap<String, OwnedVariant>) -> String {
    String::try_from(properties["label"].try_clone().unwrap()).unwrap()
}

#[test]
fn the_layout_lists_the_entries_under_the_root() {
    let root = layout(&entries(), 0, -1, &[]).unwrap();
    assert_eq!(root.id, 0);
    assert!(root.properties.contains_key("children-display"));
    assert_eq!(root.children.len(), 2);
    let first: zbus::Structure = root.children[0].try_clone().unwrap().try_into().unwrap();
    assert_eq!(first.signature().to_string(), "(ia{sv}av)");
    assert_eq!(first.fields()[0], Variant::from(REOPEN_ID));

    assert!(layout(&entries(), 0, 0, &[]).unwrap().children.is_empty());
    let stop = layout(&entries(), STOP_ALL_ID, -1, &[]).unwrap();
    assert_eq!(label(&stop.properties), "Stop all");
    assert!(layout(&entries(), 9, -1, &[]).is_none());
}

#[test]
fn the_properties_asked_for_are_the_only_ones_sent() {
    let entry = &entries()[0];
    let all = entry_properties(entry, &[]);
    assert_eq!(all.len(), 3);
    assert_eq!(label(&all), "Reopen");
    let some = entry_properties(entry, &["label".into(), "unknown".into()]);
    assert_eq!(some.len(), 1);
}

#[test]
fn the_layout_has_the_signature_of_the_interface() {
    let (_, node) = (MENU_REVISION, layout(&entries(), 0, -1, &[]).unwrap());
    assert_eq!(node.signature().to_string(), "(ia{sv}av)");
    assert_eq!(
        notify_args(0, "b", "Reopen").signature().to_string(),
        "(susssasa{sv}i)"
    );
}

#[test]
fn a_click_on_an_entry_sends_its_action() {
    let wake = super::super::super::wake::Wake::new().unwrap();
    let (tray, actions) = Tray::channel(wake.notifier().unwrap());
    let menu = Menu {
        entries: entries(),
        actions,
    };
    assert!(menu.event_of(STOP_ALL_ID, "clicked"));
    assert!(menu.event_of(REOPEN_ID, "hovered"));
    assert!(menu.event_of(REOPEN_ID, "clicked"));
    assert!(!menu.event_of(7, "clicked"));
    assert_eq!(tray.actions(), [Action::StopAll, Action::Reopen]);
    assert!(wake.drain().tray);
}

#[test]
fn the_notification_reopens_graphene() {
    let (app, replaces, icon, title, body, actions, hints, timeout) =
        notify_args(5, "2 windows kept in the background", "Reopen");
    assert_eq!(
        (app, replaces, icon, title),
        ("Graphene", 5, "graphene", "Graphene")
    );
    assert_eq!(body, "2 windows kept in the background");
    assert_eq!(actions, ["default", "Reopen", "reopen", "Reopen"]);
    assert_eq!(hints["desktop-entry"], Variant::from("graphene"));
    assert_eq!(timeout, -1);
    assert!(reopens("default"));
    assert!(reopens("reopen"));
    assert!(!reopens("other"));
}

#[test]
fn the_icon_is_sent_in_argb() {
    let (width, height, argb) = decode_icon(ICON_PNG, PIXMAP_SIDE).unwrap();
    assert_eq!((width, height), (64, 64));
    assert_eq!(argb.len(), 64 * 64 * 4);
    // Some pixels are opaque, and the transparent ones carry no color.
    assert!(argb.chunks(4).any(|pixel| pixel[0] == 255));
    assert!(
        argb.chunks(4)
            .filter(|pixel| pixel[0] == 0)
            .all(|pixel| pixel[1..] == [0, 0, 0])
    );
    assert!(decode_icon(b"not a png", 64).is_none());
    assert!(decode_icon(ICON_PNG, 100).is_none());
}

/// Needs a session bus with a status notifier host, or a notification server:
/// `cargo test -- --ignored tray_shows`. Shows the icon (or the notification) of one
/// detached window for a few seconds, then hides it.
#[test]
#[ignore = "needs a desktop session"]
fn tray_shows_then_hides() {
    let wake = super::super::super::wake::Wake::new().unwrap();
    let (_tray, actions) = Tray::channel(wake.notifier().unwrap());
    let updates = spawn(actions).unwrap();
    updates.send(1).unwrap();
    thread::sleep(std::time::Duration::from_secs(5));
    updates.send(2).unwrap();
    thread::sleep(std::time::Duration::from_secs(5));
    updates.send(0).unwrap();
    thread::sleep(std::time::Duration::from_secs(1));
}
