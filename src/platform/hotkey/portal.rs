//! Wayland side of the global hotkey: the XDG `GlobalShortcuts` portal, over D-Bus.
//!
//! An X11 grab made through XWayland does not see the keys typed in Wayland windows, so
//! the desktop itself is asked to watch the shortcut. It asks the user to confirm it and
//! may give it another key. Each hotkey has a portal session, a connection and a thread
//! of its own: a session binds its shortcuts only once, so another hotkey starts another
//! one and drops the previous [`Session`].

use std::collections::HashMap;
use std::pin::pin;
use std::sync::atomic::{AtomicU32, Ordering};

use futures_channel::oneshot;
use futures_util::future::{Either, select};
use futures_util::stream::{self, StreamExt};
use serde::Serialize;
use zbus::wire::{DynamicType, OwnedObjectPath, OwnedVariant};
use zbus::{Connection, MatchRule, Message, MessageStream, Variant, fdo};

use super::{HotkeyError, OnPress};
use crate::platform::app_id::APP_ID;

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const REGISTRY: &str = "org.freedesktop.host.portal.Registry";
const SHORTCUTS: &str = "org.freedesktop.portal.GlobalShortcuts";
const REQUEST: &str = "org.freedesktop.portal.Request";
const SESSION: &str = "org.freedesktop.portal.Session";

/// Identifier of the one shortcut of a session: the desktop remembers its key by it.
const SHORTCUT_ID: &str = "quick-terminal";

/// Distinguishes the request and session handles of this process.
static TOKEN: AtomicU32 = AtomicU32::new(0);

type Results = HashMap<String, OwnedVariant>;

/// The shortcut asked to the desktop.
pub struct Binding {
    /// The configured hotkey, as written, to name it in errors.
    pub hotkey: String,
    /// The same as the shortcuts specification writes it (`CTRL+ALT+Return`).
    pub trigger: String,
    /// What the shortcut does, shown by the desktop.
    pub description: String,
}

/// The portal session of a hotkey, ended when dropped.
pub struct Session {
    _stop: oneshot::Sender<()>,
}

/// Asks the desktop for `binding` in a thread, which calls `on_press` at each activation
/// and `on_error`, once, when the shortcut cannot be or stops being watched.
pub fn start(
    binding: Binding,
    on_press: OnPress,
    on_error: impl FnOnce(HotkeyError) + Send + 'static,
) -> std::io::Result<Session> {
    let (stop, stopped) = oneshot::channel();
    std::thread::Builder::new()
        .name("quick-terminal-hotkey".into())
        .spawn(move || {
            let error = zbus::block_on(async {
                match Connection::session().await {
                    Ok(connection) => serve(connection, &binding, &on_press, stopped).await,
                    Err(error) => Some(HotkeyError::Failed(error.to_string())),
                }
            });
            if let Some(error) = error {
                on_error(error);
            }
        })?;
    Ok(Session { _stop: stop })
}

/// Watches `binding` on `connection` until `stopped` resolves, then closes the
/// connection, which ends the session. Returns the failure that ended it, if any.
async fn serve(
    connection: Connection,
    binding: &Binding,
    on_press: &OnPress,
    stopped: oneshot::Receiver<()>,
) -> Option<HotkeyError> {
    let error = match select(pin!(watch(&connection, binding, on_press)), stopped).await {
        Either::Left((error, _)) => Some(error),
        Either::Right(_) => None,
    };
    if let Err(close) = connection.close().await {
        log::debug!("cannot close the portal connection: {close}");
    }
    error
}

/// Binds the shortcut, then runs `on_press` at each of its activations. Returns only on
/// failure.
async fn watch(connection: &Connection, binding: &Binding, on_press: &OnPress) -> HotkeyError {
    match run(connection, binding, on_press).await {
        Ok(()) => HotkeyError::Failed("the desktop closed the global shortcut".into()),
        Err(error) => error,
    }
}

async fn run(
    connection: &Connection,
    binding: &Binding,
    on_press: &OnPress,
) -> Result<(), HotkeyError> {
    // Before any other portal call: a program outside a sandbox says which application
    // it is. Portals older than this interface find out by themselves.
    let registered = connection
        .call_method(
            Some(PORTAL),
            PORTAL_PATH,
            Some(REGISTRY),
            "Register",
            &(APP_ID, HashMap::<&str, Variant<'_>>::new()),
        )
        .await;
    if let Err(error) = registered {
        log::debug!("cannot register with the portal: {error}");
    }

    // Subscribed before the calls, so that no signal is missed.
    let mut responses = signals(connection, REQUEST, "Response").await?;
    let activated = signals(connection, SHORTCUTS, "Activated").await?;
    let closed = signals(connection, SESSION, "Closed").await?;

    let token = token();
    let session_token = self::token();
    let options = HashMap::from([
        ("handle_token", Variant::from(token.as_str())),
        (
            "session_handle_token",
            Variant::from(session_token.as_str()),
        ),
    ]);
    let results = request(
        connection,
        &mut responses,
        binding,
        "CreateSession",
        &(options,),
    )
    .await?;
    let session = session_path(&results)?;

    let shortcut = HashMap::from([
        ("description", Variant::from(binding.description.as_str())),
        ("preferred_trigger", Variant::from(binding.trigger.as_str())),
    ]);
    let token = self::token();
    let options = HashMap::from([("handle_token", Variant::from(token.as_str()))]);
    // No parent window: the quick terminal is hidden at this time.
    let results = request(
        connection,
        &mut responses,
        binding,
        "BindShortcuts",
        &(&session, vec![(SHORTCUT_ID, shortcut)], "", options),
    )
    .await?;
    if !bound(results) {
        return Err(HotkeyError::Refused(binding.hotkey.clone()));
    }

    let mut signals = stream::select(activated, closed);
    while let Some(message) = signals.next().await {
        let message = message.map_err(failed)?;
        let header = message.header();
        match header.member().map(|member| member.as_str()) {
            Some("Activated") if activates(&message, &session) => {
                log::debug!("global hotkey activated");
                on_press();
            }
            Some("Closed") if header.path().map(|path| path.as_str()) == Some(&session) => break,
            _ => {}
        }
    }
    Ok(())
}

fn token() -> String {
    format!(
        "graphene_{}_{}",
        std::process::id(),
        TOKEN.fetch_add(1, Ordering::Relaxed)
    )
}

fn failed(error: zbus::Error) -> HotkeyError {
    HotkeyError::Failed(error.to_string())
}

async fn signals(
    connection: &Connection,
    interface: &'static str,
    member: &'static str,
) -> Result<MessageStream, HotkeyError> {
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface(interface)
        .member(member)
        .build()
        .map_err(failed)?;
    MessageStream::for_match_rule(rule, connection, None)
        .await
        .map_err(failed)
}

/// Calls `method` of the shortcuts portal, and returns the results of the `Response` of
/// its request.
async fn request<B>(
    connection: &Connection,
    responses: &mut MessageStream,
    binding: &Binding,
    method: &str,
    body: &B,
) -> Result<Results, HotkeyError>
where
    B: Serialize + DynamicType,
{
    let reply = connection
        .call_method(Some(PORTAL), PORTAL_PATH, Some(SHORTCUTS), method, body)
        .await
        .map_err(|error| call_error(error, &binding.hotkey))?;
    let handle: OwnedObjectPath = reply.body().deserialize().map_err(failed)?;
    while let Some(message) = responses.next().await {
        let message = message.map_err(failed)?;
        if message.header().path().map(|path| path.as_str()) != Some(handle.as_str()) {
            continue;
        }
        let (code, results): (u32, Results) = message.body().deserialize().map_err(failed)?;
        // 1: cancelled by the user; 2: ended in some other way.
        return match code {
            0 => Ok(results),
            _ => Err(HotkeyError::Refused(binding.hotkey.clone())),
        };
    }
    Err(HotkeyError::Failed("the portal did not answer".into()))
}

/// The error of a portal call that failed.
fn call_error(error: zbus::Error, hotkey: &str) -> HotkeyError {
    let missing = match &error {
        zbus::Error::InterfaceNotFound => true,
        zbus::Error::FDO(error) => matches!(
            **error,
            fdo::Error::ServiceUnknown(_)
                | fdo::Error::UnknownObject(_)
                | fdo::Error::UnknownInterface(_)
                | fdo::Error::UnknownMethod(_)
        ),
        _ => false,
    };
    if missing {
        HotkeyError::NoPortal(hotkey.to_owned())
    } else {
        failed(error)
    }
}

/// The `session_handle` of the results of `CreateSession`, an object path typed as a
/// string by the portal.
fn session_path(results: &Results) -> Result<OwnedObjectPath, HotkeyError> {
    results
        .get("session_handle")
        .and_then(|value| <&str>::try_from(value).ok())
        .and_then(|path| OwnedObjectPath::try_from(path).ok())
        .ok_or_else(|| HotkeyError::Failed("the portal opened no session".into()))
}

/// Whether the results of `BindShortcuts` hold the shortcut: a desktop may leave out the
/// ones the user refused.
fn bound(mut results: Results) -> bool {
    results
        .remove("shortcuts")
        .and_then(|value| Vec::<(String, Results)>::try_from(value).ok())
        .is_some_and(|shortcuts| shortcuts.iter().any(|(id, _)| id == SHORTCUT_ID))
}

/// Whether `message`, an `Activated` signal, is of the shortcut of `session`.
fn activates(message: &Message, session: &OwnedObjectPath) -> bool {
    message
        .body()
        .deserialize::<(OwnedObjectPath, String, u64, Results)>()
        .is_ok_and(|(of, id, ..)| of == *session && id == SHORTCUT_ID)
}

#[cfg(test)]
mod tests;
