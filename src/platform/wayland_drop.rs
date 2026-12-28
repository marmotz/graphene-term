//! Files dropped on the window under Wayland, which winit 0.30 does not report: a thread
//! with its own event queue on the connection of winit, one `wl_data_device` per seat.
//! The paths reach the event loop as `UserEvent::FilesDropped`.

use std::ffi::OsString;
use std::io::{self, Read};
use std::os::fd::{AsFd, AsRawFd};
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyhow::Context as _;
use percent_encoding::percent_decode_str;
use polling::{Event, Events, Poller};
use wayland_backend::client::Backend;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_data_device::{self, WlDataDevice};
use wayland_client::protocol::wl_data_device_manager::{DndAction, WlDataDeviceManager};
use wayland_client::protocol::wl_data_offer::{self, WlDataOffer};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_seat::{self, WlSeat};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, event_created_child};
use winit::event_loop::EventLoopProxy;
use winit::raw_window_handle::{
    HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle,
};
use winit::window::Window;

use crate::terminal::UserEvent;

/// The only format asked to the source of a drag.
const URI_LIST: &str = "text/uri-list";
/// First version with drag and drop actions, which `finish` needs.
const MANAGER_VERSION: u32 = 3;
/// Highest version of `wl_seat` used: the one with `release`.
const SEAT_VERSION: u32 = 5;
/// The longest list read from a source.
const LIST_LIMIT: usize = 1 << 20;
/// How long a source may take to write its list.
const LIST_TIMEOUT: Duration = Duration::from_secs(2);

/// The thread receiving the drops, stopped and joined when dropped: it must be before the
/// connection of the window closes.
pub struct WaylandDrop {
    /// Pointer of the `wl_surface` of the window.
    surface: usize,
    stop: Arc<AtomicBool>,
    poller: Arc<Poller>,
    thread: Option<JoinHandle<()>>,
}

impl WaylandDrop {
    /// Starts receiving the files dropped on `window`. `None` when the window is not a
    /// Wayland one, or, logged, when the thread cannot start.
    ///
    /// The result must be dropped while the event loop which made `window` still lives.
    pub fn spawn(window: &Window, events: EventLoopProxy<UserEvent>) -> Option<Self> {
        let RawDisplayHandle::Wayland(display) = window.display_handle().ok()?.as_raw() else {
            return None;
        };
        let RawWindowHandle::Wayland(surface) = window.window_handle().ok()?.as_raw() else {
            return None;
        };
        // SAFETY: the pointer is the `wl_display` of the event loop, which outlives this
        // value as required above, and `drop` joins the thread using it.
        let backend = unsafe { Backend::from_foreign_display(display.display.as_ptr().cast()) };
        let connection = Connection::from_backend(backend);
        let stop = Arc::new(AtomicBool::new(false));
        let poller = match Poller::new() {
            Ok(poller) => Arc::new(poller),
            Err(error) => {
                log::warn!("no drag and drop under Wayland: {error}");
                return None;
            }
        };
        let (thread_stop, thread_poller) = (stop.clone(), poller.clone());
        let thread = std::thread::Builder::new()
            .name("wayland-drop".into())
            .spawn(move || {
                if let Err(error) = run(&connection, &thread_poller, &thread_stop, events) {
                    log::debug!("no drag and drop under Wayland: {error:#}");
                }
            });
        match thread {
            Ok(thread) => Some(Self {
                surface: surface.surface.as_ptr() as usize,
                stop,
                poller,
                thread: Some(thread),
            }),
            Err(error) => {
                log::warn!("no drag and drop under Wayland: {error}");
                None
            }
        }
    }

    /// Whether `surface`, from `UserEvent::FilesDropped`, is the one of the window, not
    /// for instance a border of its decorations.
    pub fn is_window(&self, surface: usize) -> bool {
        self.surface == surface
    }
}

impl Drop for WaylandDrop {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Err(error) = self.poller.notify() {
            // Joining a thread which cannot be woken up would hang the exit.
            log::warn!("cannot stop the drag and drop thread: {error}");
            return;
        }
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            log::warn!("the drag and drop thread panicked");
        }
    }
}

/// Dispatches the events of the drag and drop until `stop`.
fn run(
    connection: &Connection,
    poller: &Poller,
    stop: &AtomicBool,
    events: EventLoopProxy<UserEvent>,
) -> anyhow::Result<()> {
    let (globals, mut queue) = registry_queue_init::<State>(connection)?;
    let handle = queue.handle();
    let manager: WlDataDeviceManager = globals
        .bind(&handle, MANAGER_VERSION..=MANAGER_VERSION, ())
        .context("wl_data_device_manager")?;
    let mut state = State {
        manager,
        seats: Vec::new(),
        drag: None,
        events,
    };
    for global in globals.contents().clone_list() {
        if global.interface == WlSeat::interface().name {
            state.add_seat(globals.registry(), &handle, global.name, global.version);
        }
    }

    let backend = connection.backend();
    let fd = backend.poll_fd();
    let key = 0;
    // SAFETY: the descriptor is deleted from the poller below, while `backend` lives.
    unsafe { poller.add(fd.as_raw_fd(), Event::none(key))? };
    let mut ready = Events::new();
    let result = (|| -> anyhow::Result<()> {
        loop {
            queue.dispatch_pending(&mut state)?;
            // A full socket is flushed again on the next turn.
            if let Err(error) = queue.flush() {
                log::debug!("cannot flush the Wayland connection: {error}");
            }
            let Some(guard) = queue.prepare_read() else {
                continue;
            };
            poller.modify(fd, Event::readable(key))?;
            ready.clear();
            match poller.wait(&mut ready, None) {
                Err(error) if error.kind() != io::ErrorKind::Interrupted => {
                    return Err(error.into());
                }
                _ => {}
            }
            if stop.load(Ordering::Acquire) {
                return Ok(());
            }
            if !ready.is_empty()
                && let Err(error) = guard.read()
                && !matches!(&error, wayland_client::backend::WaylandError::Io(io) if io.kind() == io::ErrorKind::WouldBlock)
            {
                return Err(error.into());
            }
        }
    })();
    if let Err(error) = poller.delete(fd) {
        log::debug!("cannot remove the Wayland connection from the poller: {error}");
    }
    result
}

/// The formats a source offers, and the action the compositor picked.
#[derive(Default)]
struct OfferData(Mutex<Offered>);

#[derive(Default)]
struct Offered {
    uri_list: bool,
    copy: bool,
}

/// The drag over one of our surfaces.
struct Drag {
    offer: WlDataOffer,
    /// Pointer of the `wl_surface` under the drag.
    surface: usize,
}

struct State {
    manager: WlDataDeviceManager,
    /// Each seat with the name of its global and its data device.
    seats: Vec<(u32, WlSeat, WlDataDevice)>,
    drag: Option<Drag>,
    events: EventLoopProxy<UserEvent>,
}

impl State {
    fn add_seat(
        &mut self,
        registry: &WlRegistry,
        handle: &QueueHandle<Self>,
        name: u32,
        version: u32,
    ) {
        let seat: WlSeat = registry.bind(name, version.min(SEAT_VERSION), handle, ());
        let device = self.manager.get_data_device(&seat, handle, ());
        self.seats.push((name, seat, device));
    }

    fn remove_seat(&mut self, name: u32) {
        let Some(index) = self.seats.iter().position(|(seat, ..)| *seat == name) else {
            return;
        };
        let (_, seat, device) = self.seats.swap_remove(index);
        device.release();
        if seat.version() >= SEAT_VERSION {
            seat.release();
        }
    }

    /// Reads the list of the dropped offer and hands its paths to the event loop.
    fn receive(&self, connection: &Connection, drag: &Drag) {
        let offered = drag.offer.data::<OfferData>().and_then(|data| {
            data.0
                .lock()
                .ok()
                .map(|offered| (offered.uri_list, offered.copy))
        });
        // `finish` is a protocol error without an accepted format and action.
        if offered != Some((true, true)) {
            return;
        }
        let list = io::pipe().and_then(|(reader, writer)| {
            drag.offer.receive(URI_LIST.into(), writer.as_fd());
            connection.flush().map_err(io::Error::other)?;
            // Ours must be closed for the end of the list to be seen.
            drop(writer);
            read_list(reader, LIST_TIMEOUT)
        });
        let list = match list {
            Ok(list) => list,
            Err(error) => {
                log::warn!("cannot read the dropped files: {error}");
                return;
            }
        };
        drag.offer.finish();
        let paths = parse_uri_list(&list, crate::platform::opener::hostname().as_deref());
        if paths.is_empty() {
            return;
        }
        #[expect(
            clippy::let_underscore_must_use,
            reason = "the event loop may already be closed during shutdown"
        )]
        let _ = self.events.send_event(UserEvent::FilesDropped {
            surface: drag.surface,
            paths,
        });
    }
}

/// Reads `source` to its end, which must come within `timeout` and [`LIST_LIMIT`] bytes.
fn read_list(mut source: impl Read + AsFd, timeout: Duration) -> io::Result<Vec<u8>> {
    let poller = Poller::new()?;
    let fd = source.as_fd().as_raw_fd();
    // SAFETY: the descriptor is the one of `source`, which outlives `poller`.
    unsafe { poller.add(fd, Event::none(0))? };
    let deadline = Instant::now() + timeout;
    let mut ready = Events::new();
    let mut list = Vec::new();
    let mut chunk = [0; 4096];
    loop {
        poller.modify(source.as_fd(), Event::readable(0))?;
        ready.clear();
        poller.wait(
            &mut ready,
            Some(deadline.saturating_duration_since(Instant::now())),
        )?;
        if ready.is_empty() {
            if Instant::now() >= deadline {
                return Err(io::ErrorKind::TimedOut.into());
            }
            continue;
        }
        match source.read(&mut chunk)? {
            0 => return Ok(list),
            read if list.len() + read > LIST_LIMIT => {
                return Err(io::Error::other("the list is too long"));
            }
            read => list.extend_from_slice(&chunk[..read]),
        }
    }
}

/// The local paths of a `text/uri-list`: its `file` URIs without a host, or with
/// `localhost` or `hostname`. The other lines are ignored.
fn parse_uri_list(list: &[u8], hostname: Option<&str>) -> Vec<PathBuf> {
    list.split(|&byte| byte == b'\n')
        .filter_map(|line| {
            let line = std::str::from_utf8(line)
                .ok()?
                .trim_end_matches(['\r', '\0']);
            let rest = line.strip_prefix("file://")?;
            let (host, path) = rest.split_at(rest.find('/')?);
            let local = host.is_empty()
                || host.eq_ignore_ascii_case("localhost")
                || hostname.is_some_and(|name| host.eq_ignore_ascii_case(name));
            local.then(|| PathBuf::from(OsString::from_vec(percent_decode_str(path).collect())))
        })
        .collect()
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        state: &mut Self,
        registry: &WlRegistry,
        event: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } if interface == WlSeat::interface().name => {
                state.add_seat(registry, handle, name, version);
            }
            wl_registry::Event::GlobalRemove { name } => state.remove_seat(name),
            _ => {}
        }
    }
}

impl Dispatch<WlDataDeviceManager, ()> for State {
    fn event(
        _: &mut Self,
        _: &WlDataDeviceManager,
        _: <WlDataDeviceManager as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlSeat, ()> for State {
    fn event(
        _: &mut Self,
        _: &WlSeat,
        _: wl_seat::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlDataDevice, ()> for State {
    fn event(
        state: &mut Self,
        _: &WlDataDevice,
        event: wl_data_device::Event,
        _: &(),
        connection: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_data_device::Event::Enter {
                serial,
                surface,
                id: Some(offer),
                ..
            } => {
                let uri_list = offer
                    .data::<OfferData>()
                    .and_then(|data| data.0.lock().ok().map(|offered| offered.uri_list))
                    .unwrap_or(false);
                offer.accept(serial, uri_list.then(|| URI_LIST.to_owned()));
                if uri_list {
                    offer.set_actions(DndAction::Copy, DndAction::Copy);
                }
                if let Some(old) = state.drag.replace(Drag {
                    offer,
                    surface: surface.id().as_ptr() as usize,
                }) {
                    old.offer.destroy();
                }
            }
            wl_data_device::Event::Leave => {
                if let Some(drag) = state.drag.take() {
                    drag.offer.destroy();
                }
            }
            wl_data_device::Event::Drop => {
                if let Some(drag) = state.drag.take() {
                    state.receive(connection, &drag);
                    drag.offer.destroy();
                }
            }
            // The clipboard, handled elsewhere.
            wl_data_device::Event::Selection { id: Some(offer) } => offer.destroy(),
            _ => {}
        }
    }

    event_created_child!(State, WlDataDevice, [
        wl_data_device::EVT_DATA_OFFER_OPCODE => (WlDataOffer, OfferData::default()),
    ]);
}

impl Dispatch<WlDataOffer, OfferData> for State {
    fn event(
        _: &mut Self,
        _: &WlDataOffer,
        event: wl_data_offer::Event,
        data: &OfferData,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Ok(mut offered) = data.0.lock() else {
            return;
        };
        match event {
            wl_data_offer::Event::Offer { mime_type } => offered.uri_list |= mime_type == URI_LIST,
            wl_data_offer::Event::Action { dnd_action } => {
                offered.copy = dnd_action
                    .into_result()
                    .is_ok_and(|action| action.contains(DndAction::Copy));
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
