//! The icon on Linux: a `StatusNotifierItem` with its `com.canonical.dbusmenu` menu,
//! served over the session bus with `zbus`, without GTK. A host (the panel of KDE,
//! GNOME with the AppIndicator extension, and most others) shows it; the host is found
//! with the `IsStatusNotifierHostRegistered` property of `org.kde.StatusNotifierWatcher`.
//! Without host, each window detached raises an `org.freedesktop.Notifications`
//! notification whose action reopens Graphene.
//!
//! The icon has a bus connection of its own, made when it shows: dropping it is how the
//! icon hides, since the watcher forgets an item whose bus name is gone.
//!
//! The thread `mux-tray` waits for the counts of the server loop and runs each D-Bus
//! call in its own `zbus::block_on`; a second thread, `mux-tray-signals`, waits for the
//! clicks on the notification. Both run under `catch_unwind`.

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use zbus::object_server::SignalEmitter;
use zbus::{OwnedObjectPath, OwnedVariant, Type, Variant};

use super::{ActionSender, Effect, MenuEntry, Presenter, action_of, lang, menu, summary};
use crate::i18n::Lang;
use crate::platform::notifications::linux::{
    APP_ICON, APP_NAME, DEFAULT_ACTION, DESKTOP_ENTRY, NotifyArgs, SERVER, SERVER_PATH,
};

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
const ITEM_PATH: &str = "/StatusNotifierItem";
const MENU_PATH: &str = "/MenuBar";
/// Action of the notification that reopens Graphene, next to its default action.
const REOPEN_ACTION: &str = "reopen";
/// The notification closes after the delay of the notification server.
const SERVER_TIMEOUT: i32 = -1;
/// Side of the icon sent as pixels, for the hosts that do not find it by name.
const PIXMAP_SIDE: u32 = 64;
/// The icon of the application, as installed by `packaging/`.
const ICON_PNG: &[u8] = include_bytes!("../../../../packaging/graphene.png");

/// An icon in pixels: width, height, then ARGB32 in network byte order.
type Pixmap = (i32, i32, Vec<u8>);

/// Starts the threads of the icon. Returns where the server loop sends the counts of
/// detached windows, or `None` when the thread cannot start.
pub fn spawn(actions: ActionSender) -> Option<Sender<usize>> {
    let (updates, counts) = mpsc::channel();
    let spawned = thread::Builder::new()
        .name("mux-tray".into())
        .spawn(move || {
            if catch_unwind(AssertUnwindSafe(|| run(&counts, &actions))).is_err() {
                log::warn!("the icon of the windows kept in the background stopped");
            }
        });
    match spawned {
        Ok(_) => Some(updates),
        Err(error) => {
            log::warn!("cannot start the icon of the windows kept in the background: {error}");
            None
        }
    }
}

fn run(counts: &Receiver<usize>, actions: &ActionSender) {
    let connection = match zbus::block_on(zbus::Connection::session()) {
        Ok(connection) => connection,
        Err(error) => {
            log::info!("no session bus for the icon ({error})");
            return;
        }
    };
    let mut desktop = Desktop {
        connection,
        actions: actions.clone(),
        icon: None,
        notifications: None,
        notification: Arc::new(AtomicU32::new(0)),
        lang: Lang::default(),
    };
    let mut presenter = Presenter::default();
    // Waits for each count outside `block_on`, so the connections keep running.
    for detached in counts {
        let host = presenter.icon_shown() || (detached > 0 && desktop.host_registered());
        if detached > 0 && !presenter.icon_shown() {
            desktop.lang = lang();
        }
        let mut effects = presenter.update(detached, host);
        while let Some(effect) = effects.first().copied() {
            effects.remove(0);
            if !desktop.apply(effect) {
                effects = presenter.icon_failed();
            }
        }
    }
}

/// The session bus and what Graphene shows on it.
struct Desktop {
    connection: zbus::Connection,
    actions: ActionSender,
    /// The connection that serves the icon, while it shows.
    icon: Option<zbus::Connection>,
    /// The notification server, once reached.
    notifications: Option<zbus::Proxy<'static>>,
    /// The id of the notification shown, `0` for none.
    notification: Arc<AtomicU32>,
    lang: Lang,
}

impl Desktop {
    /// Whether a host shows the items of the watcher.
    fn host_registered(&self) -> bool {
        let registered = zbus::block_on(async {
            let watcher =
                zbus::Proxy::new(&self.connection, WATCHER, WATCHER_PATH, WATCHER).await?;
            watcher
                .get_property::<bool>("IsStatusNotifierHostRegistered")
                .await
        });
        match registered {
            Ok(registered) => registered,
            Err(error) => {
                log::debug!("no status notifier watcher: {error}");
                false
            }
        }
    }

    /// Makes the change `effect`. `false` when the icon could not be shown.
    fn apply(&mut self, effect: Effect) -> bool {
        match effect {
            Effect::ShowIcon(detached) => match zbus::block_on(self.show_icon(detached)) {
                Ok(icon) => {
                    self.icon = Some(icon);
                    return true;
                }
                Err(error) => {
                    log::warn!(
                        "cannot show the icon of the windows kept in the background: {error}"
                    );
                    return false;
                }
            },
            Effect::UpdateIcon(detached) => {
                if let Some(icon) = &self.icon
                    && let Err(error) = zbus::block_on(update_icon(icon, self.lang, detached))
                {
                    log::warn!("cannot update the icon: {error}");
                }
            }
            // The watcher forgets the item once its connection is gone.
            Effect::HideIcon => self.icon = None,
            Effect::Notify(detached) => {
                if let Err(error) = zbus::block_on(self.notify(detached)) {
                    log::warn!("cannot notify the windows kept in the background: {error}");
                }
            }
            Effect::CloseNotification => {
                let id = self.notification.swap(0, Ordering::SeqCst);
                if id != 0
                    && let Some(server) = &self.notifications
                    && let Err(error) =
                        zbus::block_on(server.call_method("CloseNotification", &(id,)))
                {
                    log::warn!("cannot close a notification: {error}");
                }
            }
        }
        true
    }

    /// Serves the item and its menu on a connection of their own, and registers it with
    /// the watcher.
    async fn show_icon(&self, detached: usize) -> zbus::Result<zbus::Connection> {
        let item = Item {
            tooltip: summary(self.lang, detached),
            pixmap: icon_pixmap(),
            actions: self.actions.clone(),
        };
        let menu = Menu {
            entries: menu(self.lang),
            actions: self.actions.clone(),
        };
        let icon = zbus::connection::Builder::session()
            .serve_at(ITEM_PATH, item)
            .serve_at(MENU_PATH, menu)
            .build()
            .await?;
        let name = icon
            .unique_name()
            .ok_or_else(|| zbus::Error::Failure("no unique name on the bus".into()))?
            .to_string();
        let watcher = zbus::Proxy::new(&icon, WATCHER, WATCHER_PATH, WATCHER).await?;
        watcher
            .call_method("RegisterStatusNotifierItem", &(name,))
            .await?;
        Ok(icon)
    }

    /// Shows the notification of `detached` windows in place of the previous one.
    async fn notify(&mut self, detached: usize) -> zbus::Result<()> {
        if self.notifications.is_none() {
            let server = zbus::Proxy::new(&self.connection, SERVER, SERVER_PATH, SERVER).await?;
            let invoked = server.receive_signal("ActionInvoked").await?;
            listen(
                invoked,
                Arc::clone(&self.notification),
                self.actions.clone(),
            );
            self.notifications = Some(server);
        }
        let Some(server) = &self.notifications else {
            return Ok(());
        };
        let body = summary(self.lang, detached);
        let reopen = menu(self.lang)
            .into_iter()
            .find(|entry| entry.id == super::REOPEN_ID)
            .map(|entry| entry.label)
            .unwrap_or_default();
        let replaces = self.notification.load(Ordering::SeqCst);
        let id: u32 = server
            .call("Notify", &notify_args(replaces, &body, &reopen))
            .await?;
        self.notification.store(id, Ordering::SeqCst);
        Ok(())
    }
}

/// Arguments of `org.freedesktop.Notifications.Notify` for the windows kept in the
/// background: a click on the notification or on its button reopens Graphene.
fn notify_args<'a>(replaces: u32, body: &'a str, reopen: &'a str) -> NotifyArgs<'a> {
    let hints = HashMap::from([("desktop-entry", Variant::from(DESKTOP_ENTRY))]);
    (
        APP_NAME,
        replaces,
        APP_ICON,
        APP_NAME,
        body,
        vec![DEFAULT_ACTION, reopen, REOPEN_ACTION, reopen],
        hints,
        SERVER_TIMEOUT,
    )
}

/// Whether `action` invoked on the notification reopens Graphene.
fn reopens(action: &str) -> bool {
    action == DEFAULT_ACTION || action == REOPEN_ACTION
}

/// Starts the thread that turns a click on the notification `shown` into
/// [`super::Action::Reopen`].
fn listen(
    mut invoked: impl futures_util::Stream<Item = zbus::Message> + Send + Unpin + 'static,
    shown: Arc<AtomicU32>,
    actions: ActionSender,
) {
    let spawned = thread::Builder::new()
        .name("mux-tray-signals".into())
        .spawn(move || {
            let listened = catch_unwind(AssertUnwindSafe(|| {
                zbus::block_on(async {
                    while let Some(message) = invoked.next().await {
                        match message.body().deserialize::<(u32, String)>() {
                            Ok((id, action)) => {
                                if id != 0 && id == shown.load(Ordering::SeqCst) && reopens(&action)
                                {
                                    actions.send(super::Action::Reopen);
                                }
                            }
                            Err(error) => log::warn!("unreadable notification click: {error}"),
                        }
                    }
                });
            }));
            if listened.is_err() {
                log::warn!("the clicks on the notification are no longer watched");
            }
        });
    if let Err(error) = spawned {
        log::warn!("cannot watch the clicks on the notification: {error}");
    }
}

/// Changes the tooltip of the icon served on `icon`.
async fn update_icon(icon: &zbus::Connection, lang: Lang, detached: usize) -> zbus::Result<()> {
    let item = icon.object_server().interface::<_, Item>(ITEM_PATH).await?;
    item.get_mut().await.tooltip = summary(lang, detached);
    Item::new_tool_tip(item.signal_emitter()).await
}

/// The icon of the application in pixels, [`PIXMAP_SIDE`] wide, or none when it cannot
/// be decoded.
fn icon_pixmap() -> Vec<Pixmap> {
    match decode_icon(ICON_PNG, PIXMAP_SIDE) {
        Some(pixmap) => vec![pixmap],
        None => {
            log::warn!("cannot decode the icon of the application");
            Vec::new()
        }
    }
}

/// Decodes the RGBA `png` and scales it down to `side` pixels, averaging each square
/// of pixels, in ARGB32 network byte order.
fn decode_icon(png: &[u8], side: u32) -> Option<Pixmap> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut rgba = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut rgba).ok()?;
    if info.color_type != png::ColorType::Rgba
        || info.width != info.height
        || info.width < side
        || !info.width.is_multiple_of(side)
    {
        return None;
    }
    let source = info.width as usize;
    let side = side as usize;
    let step = source / side;
    let mut argb = Vec::with_capacity(side * side * 4);
    for y in 0..side {
        for x in 0..side {
            let mut sum = [0u32; 4];
            for dy in 0..step {
                for dx in 0..step {
                    let at = ((y * step + dy) * source + x * step + dx) * 4;
                    let alpha = u32::from(rgba[at + 3]);
                    // Colors weighted by their alpha, so that transparent pixels add no
                    // color to the edges.
                    for channel in 0..3 {
                        sum[channel] += u32::from(rgba[at + channel]) * alpha;
                    }
                    sum[3] += alpha;
                }
            }
            let alpha = sum[3] / (step * step) as u32;
            let color = |channel: usize| sum[channel].checked_div(sum[3]).unwrap_or(0) as u8;
            argb.extend([alpha as u8, color(0), color(1), color(2)]);
        }
    }
    Some((side as i32, side as i32, argb))
}

/// The `org.kde.StatusNotifierItem` object of the icon.
struct Item {
    tooltip: String,
    pixmap: Vec<Pixmap>,
    actions: ActionSender,
}

#[zbus::interface(interface = "org.kde.StatusNotifierItem")]
impl Item {
    #[zbus(property)]
    fn category(&self) -> String {
        "ApplicationStatus".into()
    }

    #[zbus(property)]
    fn id(&self) -> String {
        "graphene".into()
    }

    #[zbus(property)]
    fn title(&self) -> String {
        APP_NAME.into()
    }

    #[zbus(property)]
    fn status(&self) -> String {
        "Active".into()
    }

    #[zbus(property)]
    fn window_id(&self) -> i32 {
        0
    }

    #[zbus(property)]
    fn icon_name(&self) -> String {
        APP_ICON.into()
    }

    #[zbus(property)]
    fn icon_pixmap(&self) -> Vec<Pixmap> {
        self.pixmap.clone()
    }

    #[zbus(property)]
    fn overlay_icon_name(&self) -> String {
        String::new()
    }

    #[zbus(property)]
    fn attention_icon_name(&self) -> String {
        String::new()
    }

    #[zbus(property)]
    fn tool_tip(&self) -> (String, Vec<Pixmap>, String, String) {
        (
            APP_ICON.into(),
            Vec::new(),
            APP_NAME.into(),
            self.tooltip.clone(),
        )
    }

    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn menu(&self) -> OwnedObjectPath {
        #[expect(clippy::expect_used, reason = "`MENU_PATH` is a valid constant path")]
        let path = OwnedObjectPath::try_from(MENU_PATH).expect("valid object path");
        path
    }

    /// A click on the icon reopens Graphene.
    fn activate(&self, _x: i32, _y: i32) {
        self.actions.send(super::Action::Reopen);
    }

    fn secondary_activate(&self, _x: i32, _y: i32) {}

    /// The host shows the menu itself, from [`MENU_PATH`].
    fn context_menu(&self, _x: i32, _y: i32) {}

    fn scroll(&self, _delta: i32, _orientation: String) {}

    #[zbus(signal)]
    async fn new_tool_tip(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}

/// A node of a `com.canonical.dbusmenu` layout: its id, its properties and its
/// children, each a node in a variant.
#[derive(Debug, Serialize, Deserialize, Type)]
struct Node {
    id: i32,
    properties: HashMap<String, OwnedVariant>,
    children: Vec<OwnedVariant>,
}

/// Version of the `com.canonical.dbusmenu` interface served.
const MENU_VERSION: u32 = 3;
/// The layout never changes while the icon shows.
const MENU_REVISION: u32 = 1;

/// The properties of `entry` in the menu, among `names` (all when empty).
fn entry_properties(entry: &MenuEntry, names: &[String]) -> HashMap<String, OwnedVariant> {
    let all = [
        ("label", Variant::from(entry.label.as_str())),
        ("enabled", Variant::from(true)),
        ("visible", Variant::from(true)),
    ];
    all.into_iter()
        .filter(|(name, _)| names.is_empty() || names.iter().any(|wanted| wanted == name))
        .filter_map(|(name, value)| {
            let value = OwnedVariant::try_from(value)
                .inspect_err(|error| log::debug!("menu property {name} left out: {error}"))
                .ok()?;
            Some((name.to_owned(), value))
        })
        .collect()
}

/// The properties of the root of the menu.
#[expect(
    clippy::expect_used,
    reason = "only a file descriptor can fail to convert, and this is a string"
)]
fn root_properties() -> HashMap<String, OwnedVariant> {
    HashMap::from([(
        "children-display".to_owned(),
        OwnedVariant::try_from(Variant::from("submenu")).expect("a string has no descriptor"),
    )])
}

/// The node `id` of the menu `entries` with its children down `depth` levels (`-1` for
/// all), its properties among `names`. `None` for an unknown id.
fn layout(entries: &[MenuEntry], id: i32, depth: i32, names: &[String]) -> Option<Node> {
    if id == 0 {
        let children = if depth == 0 {
            Vec::new()
        } else {
            entries
                .iter()
                .filter_map(|entry| {
                    let node = Node {
                        id: entry.id,
                        properties: entry_properties(entry, names),
                        children: Vec::new(),
                    };
                    node_variant(node)
                })
                .collect()
        };
        return Some(Node {
            id: 0,
            properties: root_properties(),
            children,
        });
    }
    entries
        .iter()
        .find(|entry| entry.id == id)
        .map(|entry| Node {
            id,
            properties: entry_properties(entry, names),
            children: Vec::new(),
        })
}

/// `node` in a variant, as the children of a layout hold it.
fn node_variant(node: Node) -> Option<OwnedVariant> {
    let id = node.id;
    let structure = zbus::wire::StructureBuilder::new()
        .add_field(node.id)
        .add_field(node.properties)
        .add_field(node.children)
        .build()
        .inspect_err(|error| log::debug!("menu entry {id} left out: {error}"))
        .ok()?;
    OwnedVariant::try_from(Variant::from(structure))
        .inspect_err(|error| log::debug!("menu entry {id} left out: {error}"))
        .ok()
}

/// The `com.canonical.dbusmenu` object of the menu of the icon.
struct Menu {
    entries: Vec<MenuEntry>,
    actions: ActionSender,
}

impl Menu {
    /// Runs the entry `id` when the host reports a click on it.
    fn event_of(&self, id: i32, event: &str) -> bool {
        if !self.entries.iter().any(|entry| entry.id == id) {
            return false;
        }
        if event == "clicked"
            && let Some(action) = action_of(id)
        {
            self.actions.send(action);
        }
        true
    }
}

#[zbus::interface(interface = "com.canonical.dbusmenu")]
impl Menu {
    fn get_layout(
        &self,
        parent_id: i32,
        recursion_depth: i32,
        property_names: Vec<String>,
    ) -> zbus::fdo::Result<(u32, Node)> {
        layout(&self.entries, parent_id, recursion_depth, &property_names)
            .map(|node| (MENU_REVISION, node))
            .ok_or_else(|| zbus::fdo::Error::InvalidArgs(format!("no menu entry {parent_id}")))
    }

    fn get_group_properties(
        &self,
        ids: Vec<i32>,
        property_names: Vec<String>,
    ) -> Vec<(i32, HashMap<String, OwnedVariant>)> {
        ids.into_iter()
            .filter_map(|id| {
                let properties = if id == 0 {
                    root_properties()
                } else {
                    entry_properties(
                        self.entries.iter().find(|entry| entry.id == id)?,
                        &property_names,
                    )
                };
                Some((id, properties))
            })
            .collect()
    }

    fn get_property(&self, id: i32, name: String) -> zbus::fdo::Result<OwnedVariant> {
        let properties = if id == 0 {
            root_properties()
        } else {
            self.entries
                .iter()
                .find(|entry| entry.id == id)
                .map(|entry| entry_properties(entry, &[]))
                .unwrap_or_default()
        };
        properties
            .into_iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value)
            .ok_or_else(|| zbus::fdo::Error::InvalidArgs(format!("no property {name} on {id}")))
    }

    fn event(
        &self,
        id: i32,
        event_id: String,
        _data: OwnedVariant,
        _timestamp: u32,
    ) -> zbus::fdo::Result<()> {
        if self.event_of(id, &event_id) || id == 0 {
            Ok(())
        } else {
            Err(zbus::fdo::Error::InvalidArgs(format!("no menu entry {id}")))
        }
    }

    fn event_group(&self, events: Vec<(i32, String, OwnedVariant, u32)>) -> Vec<i32> {
        events
            .into_iter()
            .filter(|(id, event, _, _)| *id != 0 && !self.event_of(*id, event))
            .map(|(id, _, _, _)| id)
            .collect()
    }

    fn about_to_show(&self, _id: i32) -> bool {
        false
    }

    fn about_to_show_group(&self, _ids: Vec<i32>) -> (Vec<i32>, Vec<i32>) {
        (Vec::new(), Vec::new())
    }

    #[zbus(property)]
    fn version(&self) -> u32 {
        MENU_VERSION
    }

    #[zbus(property)]
    fn text_direction(&self) -> String {
        "ltr".into()
    }

    #[zbus(property)]
    fn status(&self) -> String {
        "normal".into()
    }

    #[zbus(property)]
    fn icon_theme_path(&self) -> Vec<String> {
        Vec::new()
    }

    #[zbus(signal)]
    async fn layout_updated(
        emitter: &SignalEmitter<'_>,
        revision: u32,
        parent: i32,
    ) -> zbus::Result<()>;
}

#[cfg(test)]
mod tests {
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
}
