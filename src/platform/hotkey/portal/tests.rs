//! The portal client against a fake portal on a private socket: the session bus of the
//! machine is never touched.

use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use zbus::conn::Builder;
use zbus::object_server::SignalEmitter;
use zbus::wire::ObjectPath;
use zbus::{Guid, interface};

use super::*;

const TIMEOUT: Duration = Duration::from_secs(10);

/// What the fake portal answers.
#[derive(Debug, Clone, Copy, Default)]
struct Script {
    /// Response code of `BindShortcuts`.
    bind_code: u32,
    /// Leaves the shortcut out of the answer of `BindShortcuts`.
    unbound: bool,
}

/// What the fake portal was asked.
#[derive(Debug, Default)]
struct Calls {
    methods: Vec<String>,
    app_id: String,
    shortcut: (String, String, String),
    session: String,
}

#[derive(Clone, Default)]
struct Portal {
    script: Script,
    calls: Arc<Mutex<Calls>>,
}

struct Registry(Portal);

#[interface(name = "org.freedesktop.host.portal.Registry")]
impl Registry {
    fn register(&self, app_id: String, _options: HashMap<String, OwnedVariant>) {
        let mut calls = self.0.calls.lock().unwrap();
        calls.methods.push("Register".into());
        calls.app_id = app_id;
    }
}

fn text(options: &HashMap<String, OwnedVariant>, key: &str) -> String {
    <&str>::try_from(&options[key]).unwrap().to_owned()
}

async fn respond(
    connection: &Connection,
    handle: &str,
    code: u32,
    results: HashMap<&str, Variant<'_>>,
) {
    connection
        .emit_signal(None::<&str>, handle, REQUEST, "Response", &(code, results))
        .await
        .unwrap();
}

#[interface(name = "org.freedesktop.portal.GlobalShortcuts")]
impl Portal {
    async fn create_session(
        &self,
        options: HashMap<String, OwnedVariant>,
        #[zbus(connection)] connection: &Connection,
    ) -> fdo::Result<OwnedObjectPath> {
        let handle = format!("{PORTAL_PATH}/request/{}", text(&options, "handle_token"));
        let session = format!(
            "{PORTAL_PATH}/session/{}",
            text(&options, "session_handle_token")
        );
        {
            let mut calls = self.calls.lock().unwrap();
            calls.methods.push("CreateSession".into());
            calls.session.clone_from(&session);
        }
        // Sent before the reply: the client must already listen.
        let results = HashMap::from([("session_handle", Variant::from(session.as_str()))]);
        respond(connection, &handle, 0, results).await;
        Ok(OwnedObjectPath::try_from(handle.as_str()).unwrap())
    }

    async fn bind_shortcuts(
        &self,
        session: OwnedObjectPath,
        shortcuts: Vec<(String, HashMap<String, OwnedVariant>)>,
        _parent_window: String,
        options: HashMap<String, OwnedVariant>,
        #[zbus(connection)] connection: &Connection,
    ) -> fdo::Result<OwnedObjectPath> {
        let handle = format!("{PORTAL_PATH}/request/{}", text(&options, "handle_token"));
        let (id, properties) = &shortcuts[0];
        {
            let mut calls = self.calls.lock().unwrap();
            calls.methods.push("BindShortcuts".into());
            assert_eq!(session.as_str(), calls.session);
            calls.shortcut = (
                id.clone(),
                text(properties, "description"),
                text(properties, "preferred_trigger"),
            );
        }
        let bound: Vec<(&str, HashMap<&str, Variant<'_>>)> = if self.script.unbound {
            Vec::new()
        } else {
            vec![(id.as_str(), HashMap::new())]
        };
        let results = HashMap::from([("shortcuts", Variant::from(bound))]);
        respond(connection, &handle, self.script.bind_code, results).await;
        Ok(OwnedObjectPath::try_from(handle.as_str()).unwrap())
    }

    #[zbus(signal)]
    async fn activated(
        emitter: &SignalEmitter<'_>,
        session: ObjectPath<'_>,
        id: &str,
        timestamp: u64,
        options: HashMap<&str, Variant<'_>>,
    ) -> zbus::Result<()>;
}

/// The two ends of a peer to peer connection: the client, and a fake portal serving
/// `shortcuts`, or a portal without the global shortcuts interface.
async fn connect(shortcuts: Option<Portal>) -> (Connection, Connection) {
    let (client, server) = UnixStream::pair().unwrap();
    let registry = Registry(shortcuts.clone().unwrap_or_default());
    let mut server = Builder::unix_stream(server)
        .server(Guid::generate())
        .p2p()
        .serve_at(PORTAL_PATH, registry);
    if let Some(portal) = shortcuts {
        server = server.serve_at(PORTAL_PATH, portal);
    }
    let client = Builder::unix_stream(client).p2p();
    let (server, client) = futures_util::future::join(server.build(), client.build()).await;
    (client.unwrap(), server.unwrap())
}

fn binding() -> Binding {
    Binding {
        hotkey: "Ctrl+Alt+Enter".into(),
        trigger: "CTRL+ALT+Return".into(),
        description: "Show or hide".into(),
    }
}

/// The failure of a session against `portal`.
fn failure(portal: Option<Portal>) -> HotkeyError {
    zbus::block_on(async {
        let (client, _server) = connect(portal).await;
        let on_press: OnPress = Arc::new(|| {});
        let (_stop, stopped) = oneshot::channel();
        serve(client, &binding(), &on_press, stopped)
            .await
            .expect("a failure")
    })
}

#[test]
fn the_shortcut_is_bound_and_its_activations_are_presses() {
    let portal = Portal::default();
    let calls = portal.calls.clone();
    let (pressed, presses) = mpsc::channel();
    let on_press: OnPress = Arc::new(move || pressed.send(()).unwrap());
    let (stop, stopped) = oneshot::channel::<()>();
    let (client, server) = zbus::block_on(connect(Some(portal)));
    let watcher =
        std::thread::spawn(move || zbus::block_on(serve(client, &binding(), &on_press, stopped)));

    // Activations until the client listens to them, then one of another shortcut.
    let emit = |id: &str| {
        let session = calls.lock().unwrap().session.clone();
        zbus::block_on(server.emit_signal(
            None::<&str>,
            PORTAL_PATH,
            SHORTCUTS,
            "Activated",
            &(
                ObjectPath::try_from(session.as_str()).unwrap(),
                id,
                0u64,
                HashMap::<&str, Variant<'_>>::new(),
            ),
        ))
        .unwrap();
    };
    let start = std::time::Instant::now();
    while calls.lock().unwrap().methods.len() < 3 {
        assert!(start.elapsed() < TIMEOUT, "the shortcut was not bound");
        std::thread::sleep(Duration::from_millis(5));
    }
    emit(SHORTCUT_ID);
    presses.recv_timeout(TIMEOUT).unwrap();
    emit("other");
    emit(SHORTCUT_ID);
    presses.recv_timeout(TIMEOUT).unwrap();
    assert!(presses.try_recv().is_err());

    drop(stop);
    assert_eq!(watcher.join().unwrap(), None);
    let calls = calls.lock().unwrap();
    assert_eq!(
        calls.methods,
        ["Register", "CreateSession", "BindShortcuts"]
    );
    assert_eq!(calls.app_id, APP_ID);
    assert_eq!(
        calls.shortcut,
        (
            SHORTCUT_ID.to_owned(),
            "Show or hide".to_owned(),
            "CTRL+ALT+Return".to_owned()
        )
    );
}

#[test]
fn a_cancelled_or_empty_binding_is_a_refusal() {
    let refused = HotkeyError::Refused("Ctrl+Alt+Enter".into());
    for script in [
        Script {
            bind_code: 1,
            unbound: false,
        },
        Script {
            bind_code: 0,
            unbound: true,
        },
    ] {
        let portal = Portal {
            script,
            ..Portal::default()
        };
        assert_eq!(failure(Some(portal)), refused, "{script:?}");
    }
}

#[test]
fn a_desktop_without_the_portal_is_reported() {
    assert_eq!(
        failure(None),
        HotkeyError::NoPortal("Ctrl+Alt+Enter".into())
    );
}

#[test]
fn other_call_errors_keep_the_detail_of_the_system() {
    assert!(matches!(
        call_error(zbus::Error::Unsupported, "F12"),
        HotkeyError::Failed(_)
    ));
}
