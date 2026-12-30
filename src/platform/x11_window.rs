//! X11 window state set before the window is mapped, the X11 ID of a window, and the
//! position of the mouse cursor.
//!
//! The terminal window is created hidden and shown once it can draw. winit asks for the
//! maximized state with a client message, which window managers ignore before the
//! window is mapped, so a hidden window would open at its configured size. Writing the
//! `_NET_WM_STATE` property instead makes the window manager map it maximized at once.
//! The quick terminal sets its own states the same way, and is given the keyboard focus
//! by hand: it is a dock window, which window managers do not focus.
//!
//! The work area of each screen, the part the desktop panels leave, is read from the
//! root window properties set by the window manager and the panels.

use anyhow::Context;
use wgpu::rwh::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ClientMessageEvent, ConfigureWindowAux, ConnectionExt, CreateWindowAux,
    EventMask, InputFocus, KeyButMask, MapState, PropMode, StackMode, Window as XWindow,
    WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use crate::quick_terminal::{self, PixelRect, Strut};

/// Atoms of the maximized state, both directions.
pub const MAXIMIZED: [&str; 2] = [
    "_NET_WM_STATE_MAXIMIZED_VERT",
    "_NET_WM_STATE_MAXIMIZED_HORZ",
];

/// Atom of the full screen state.
pub const FULLSCREEN: &str = "_NET_WM_STATE_FULLSCREEN";

/// Atoms of the quick terminal: out of the taskbar and the pager, above the other
/// windows, on every desktop.
pub const QUICK: [&str; 4] = [
    "_NET_WM_STATE_SKIP_TASKBAR",
    "_NET_WM_STATE_SKIP_PAGER",
    "_NET_WM_STATE_ABOVE",
    "_NET_WM_STATE_STICKY",
];

/// Gives the hidden `window` the `_NET_WM_STATE` atoms `states` for its first mapping.
/// `Ok(false)` means the window is not an X11 window.
pub fn preset_states(window: &Window, states: &[&str]) -> anyhow::Result<bool> {
    let Some(id) = window_id(window)? else {
        return Ok(false);
    };
    let (connection, _) = x11rb::connect(None)?;
    preset_states_on(&connection, id, states)?;
    Ok(true)
}

/// Gives the mapped `window` the keyboard focus. `Ok(false)` means the window is not
/// an X11 window.
pub fn focus(window: &Window) -> anyhow::Result<bool> {
    let Some(id) = window_id(window)? else {
        return Ok(false);
    };
    let (connection, _) = x11rb::connect(None)?;
    focus_on(&connection, id)?;
    Ok(true)
}

/// Source of a `_NET_ACTIVE_WINDOW` request made for the user, which window managers
/// honor where they would only flag the window of an application asking by itself.
const ACTIVATE_FOR_USER: u32 = 2;

/// Brings the mapped `window` to the front, on a request the user made from another
/// process. `Ok(false)` means it is not an X11 window.
pub fn activate(window: &Window) -> anyhow::Result<bool> {
    let Some(id) = window_id(window)? else {
        return Ok(false);
    };
    let (connection, screen) = x11rb::connect(None)?;
    let root = connection.setup().roots[screen].root;
    let message = connection
        .intern_atom(false, b"_NET_ACTIVE_WINDOW")?
        .reply()?
        .atom;
    let data = [ACTIVATE_FOR_USER, x11rb::CURRENT_TIME, 0, 0, 0];
    connection.send_event(
        false,
        root,
        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
        ClientMessageEvent::new(32, id, message, data),
    )?;
    connection.flush()?;
    Ok(true)
}

/// Gives `window` the keyboard focus through `connection`; fails while the window is not
/// viewable.
fn focus_on(connection: &impl Connection, window: u32) -> anyhow::Result<()> {
    connection
        .set_input_focus(InputFocus::PARENT, window, x11rb::CURRENT_TIME)?
        .check()?;
    Ok(())
}

/// `_NET_WM_MOVERESIZE` direction that ends the move or resize in progress.
const MOVERESIZE_CANCEL: u32 = 11;

/// Where to put a window of `width` pixels for the cursor at `pointer` to hold it by its
/// title bar, a quarter of the way along.
fn held_position((x, y): (i32, i32), width: u32) -> (i32, i32) {
    (x - i32::try_from(width / 4).unwrap_or(0), y - 12)
}

/// Hands the new `window` of a dragged tab to the window manager, which moves it with
/// the cursor and places it where it is dropped, snapping included. Already dropped, it
/// only goes to the cursor. Does nothing outside X11.
pub fn follow_pointer(window: &Window) -> anyhow::Result<()> {
    if window_id(window)?.is_none() {
        return Ok(());
    }
    let (connection, screen) = x11rb::connect(None)?;
    let root = connection.setup().roots[screen].root;
    let pointer = connection.query_pointer(root)?.reply()?;
    let cursor = (pointer.root_x.into(), pointer.root_y.into());
    let (x, y) = held_position(cursor, window.inner_size().width);
    window.set_outer_position(winit::dpi::PhysicalPosition::new(x, y));
    if pointer.mask.contains(KeyButMask::BUTTON1) {
        window.drag_window()?;
    }
    Ok(())
}

/// Takes the pointer away from `window`, whose button is held, for another window to
/// follow it: only a window move releases the grab of winit, so one is started then
/// cancelled, `window` staying where it is. `Ok(false)` means it is not an X11 window.
pub fn release_pointer(window: &Window) -> anyhow::Result<bool> {
    let Some(id) = window_id(window)? else {
        return Ok(false);
    };
    let origin = window.outer_position()?;
    window.drag_window()?;
    let (connection, screen) = x11rb::connect(None)?;
    let root = connection.setup().roots[screen].root;
    let message = connection
        .intern_atom(false, b"_NET_WM_MOVERESIZE")?
        .reply()?
        .atom;
    let data = [0, 0, MOVERESIZE_CANCEL, 0, 1];
    connection.send_event(
        false,
        root,
        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
        ClientMessageEvent::new(32, id, message, data),
    )?;
    connection.flush()?;
    window.set_outer_position(origin);
    Ok(true)
}

/// Property of a window that takes dragged tabs: the server it is attached to, its window
/// there, and its tab bar as `x y width height` in the window, one per line.
const TAB_BAR: &[u8] = b"_GRAPHENE_TAB_BAR";

/// A rectangle as `x`, `y`, `width`, `height`, in physical pixels.
pub type Area = [i32; 4];

/// The tab bar a window publishes: its area in the window, then along it where the first
/// tab starts, the size of a tab and their number.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PublishedBar {
    pub area: Area,
    pub start: f32,
    pub step: f32,
    pub count: usize,
    pub vertical: bool,
}

/// The window that takes a tab dropped where the cursor is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    /// Its window on the server.
    pub id: u64,
    /// Its top left corner on the screen.
    pub origin: (i32, i32),
    pub bar: PublishedBar,
    /// The cursor, from `origin`.
    pub cursor: (i32, i32),
}

/// A window as seen by a drop: its area on the screen and, when it takes tabs, its window on
/// the server and its tab bar.
type Seen = (Area, Option<(u64, PublishedBar)>);

fn holds([x, y, width, height]: Area, (px, py): (i32, i32)) -> bool {
    px >= x && px < x + width && py >= y && py < y + height
}

fn tab_bar_value(server: &str, id: u64, bar: PublishedBar) -> String {
    let [x, y, width, height] = bar.area;
    let PublishedBar {
        start,
        step,
        count,
        vertical,
        ..
    } = bar;
    let vertical = u8::from(vertical);
    format!("{server}\n{id}\n{x} {y} {width} {height}\n{start} {step} {count} {vertical}")
}

/// The window and the tab bar of a [`TAB_BAR`] value, when it is one of `server`.
fn parse_tab_bar(value: &str, server: &str) -> Option<(u64, PublishedBar)> {
    let mut lines = value.lines();
    if lines.next()? != server {
        return None;
    }
    let id = lines.next()?.parse().ok()?;
    let mut numbers = lines.next()?.split(' ').map(str::parse);
    let mut next = || numbers.next()?.ok();
    let area = [next()?, next()?, next()?, next()?];
    let mut slots = lines.next()?.split(' ');
    Some((
        id,
        PublishedBar {
            area,
            start: slots.next()?.parse().ok()?,
            step: slots.next()?.parse().ok()?,
            count: slots.next()?.parse().ok()?,
            vertical: slots.next()? == "1",
        },
    ))
}

/// The window taking a tab dropped at `pointer`: the topmost one there, when the pointer
/// is over its tab bar. `windows` go from the topmost down.
fn drop_target(pointer: (i32, i32), windows: impl Iterator<Item = Seen>) -> Option<Target> {
    let (area, takes) = windows
        .into_iter()
        .find(|&(area, _)| holds(area, pointer))?;
    let (id, bar) = takes?;
    let [x, y, width, height] = bar.area;
    holds([area[0] + x, area[1] + y, width, height], pointer).then(|| Target {
        id,
        origin: (area[0], area[1]),
        bar,
        cursor: (pointer.0 - area[0], pointer.1 - area[1]),
    })
}

/// Tells the other windows where the tab bar of `window` is, for them to drop tabs on:
/// `id` is its window on `server`. Does nothing outside X11.
pub fn publish_tab_bar(
    window: &Window,
    server: &str,
    id: u64,
    bar: PublishedBar,
) -> anyhow::Result<()> {
    let Some(window) = window_id(window)? else {
        return Ok(());
    };
    let (connection, _) = x11rb::connect(None)?;
    let property = connection.intern_atom(false, TAB_BAR)?.reply()?.atom;
    connection.change_property8(
        PropMode::REPLACE,
        window,
        property,
        AtomEnum::STRING,
        tab_bar_value(server, id, bar).as_bytes(),
    )?;
    connection.flush()?;
    Ok(())
}

/// Watches the window the window manager drags, to know where it is dropped.
pub struct DropWatch {
    connection: RustConnection,
    root: XWindow,
    own: XWindow,
    server: String,
    /// The mark showing where the tab goes, once created.
    mark: Option<XWindow>,
}

impl DropWatch {
    /// Watches the drag of `window`, attached to `server`. `Ok(None)` means it is not an
    /// X11 window.
    pub fn new(window: &Window, server: String) -> anyhow::Result<Option<Self>> {
        let Some(own) = window_id(window)? else {
            return Ok(None);
        };
        let (connection, screen) = x11rb::connect(None)?;
        let root = connection.setup().roots[screen].root;
        Ok(Some(Self {
            connection,
            root,
            own,
            server,
            mark: None,
        }))
    }

    /// Whether the button is still held, and the window on the server that would take
    /// the tab dropped here.
    pub fn poll(&self) -> anyhow::Result<(bool, Option<Target>)> {
        let pointer = self.connection.query_pointer(self.root)?.reply()?;
        let held = pointer.mask.contains(KeyButMask::BUTTON1);
        let cursor = (pointer.root_x.into(), pointer.root_y.into());
        let stacking = self.atom(b"_NET_CLIENT_LIST_STACKING")?;
        let windows: Vec<XWindow> = self
            .connection
            .get_property(false, self.root, stacking, AtomEnum::WINDOW, 0, u32::MAX)?
            .reply()?
            .value32()
            .map(Iterator::collect)
            .unwrap_or_default();
        let property = self.atom(TAB_BAR)?;
        let below = windows
            .into_iter()
            .rev()
            .filter(|&window| window != self.own)
            // A window closed meanwhile is skipped.
            .filter_map(|window| self.describe(window, property).ok().flatten());
        Ok((held, drop_target(cursor, below)))
    }

    /// The area of `window` on the screen and what it takes, `None` when not shown.
    fn describe(&self, window: XWindow, property: Atom) -> anyhow::Result<Option<Seen>> {
        let attributes = self.connection.get_window_attributes(window)?.reply()?;
        if attributes.map_state != MapState::VIEWABLE {
            return Ok(None);
        }
        let size = self.connection.get_geometry(window)?.reply()?;
        let origin = self
            .connection
            .translate_coordinates(window, self.root, 0, 0)?
            .reply()?;
        let value = self
            .connection
            .get_property(false, window, property, AtomEnum::STRING, 0, 1024)?
            .reply()?
            .value;
        let area = [
            origin.dst_x.into(),
            origin.dst_y.into(),
            size.width.into(),
            size.height.into(),
        ];
        let takes = parse_tab_bar(&String::from_utf8_lossy(&value), &self.server);
        Ok(Some((area, takes)))
    }

    /// Lets what is under the dragged window show through, or not.
    pub fn set_faded(&self, faded: bool) -> anyhow::Result<()> {
        let opacity = self.atom(b"_NET_WM_WINDOW_OPACITY")?;
        if faded {
            self.connection.change_property32(
                PropMode::REPLACE,
                self.own,
                opacity,
                AtomEnum::CARDINAL,
                &[u32::MAX / 2],
            )?;
        } else {
            self.connection.delete_property(self.own, opacity)?;
        }
        self.connection.flush()?;
        Ok(())
    }

    /// Shows the mark of where the tab goes over `area` of the screen, filled with
    /// `color` (`0xRRGGBB`), or hides it.
    pub fn mark(&mut self, area: Option<Area>, color: u32) -> anyhow::Result<()> {
        let Some([x, y, width, height]) = area else {
            if let Some(mark) = self.mark {
                self.connection.unmap_window(mark)?;
                self.connection.flush()?;
            }
            return Ok(());
        };
        let mark = match self.mark {
            Some(mark) => mark,
            None => {
                let mark = self.connection.generate_id()?;
                // Neither decorated nor focused, nor listed with the windows.
                self.connection.create_window(
                    x11rb::COPY_DEPTH_FROM_PARENT,
                    mark,
                    self.root,
                    0,
                    0,
                    1,
                    1,
                    0,
                    WindowClass::INPUT_OUTPUT,
                    x11rb::COPY_FROM_PARENT,
                    &CreateWindowAux::new()
                        .background_pixel(color)
                        .override_redirect(1),
                )?;
                *self.mark.insert(mark)
            }
        };
        let place = ConfigureWindowAux::new()
            .x(x)
            .y(y)
            .width(width.unsigned_abs())
            .height(height.unsigned_abs())
            .stack_mode(StackMode::ABOVE);
        self.connection.configure_window(mark, &place)?;
        self.connection.map_window(mark)?;
        self.connection.flush()?;
        Ok(())
    }

    fn atom(&self, name: &[u8]) -> anyhow::Result<Atom> {
        Ok(self.connection.intern_atom(false, name)?.reply()?.atom)
    }
}

/// Position of the mouse cursor on the X11 root window, in physical pixels.
pub fn cursor_position() -> anyhow::Result<(i32, i32)> {
    let (connection, screen) = x11rb::connect(None)?;
    let root = connection.setup().roots[screen].root;
    let pointer = connection.query_pointer(root)?.reply()?;
    Ok((pointer.root_x.into(), pointer.root_y.into()))
}

/// The work area of each of `monitors` (physical pixels), in the same order: the
/// per-screen areas of `_GTK_WORKAREAS_D<n>` (Mutter, Muffin) when published, else the
/// screen without the struts of the client windows (`_NET_WM_STRUT_PARTIAL`, else
/// `_NET_WM_STRUT`), else the screen itself.
pub fn work_areas(monitors: &[PixelRect]) -> anyhow::Result<Vec<PixelRect>> {
    let (connection, screen) = x11rb::connect(None)?;
    let screen = &connection.setup().roots[screen];
    let root = (
        screen.root,
        (
            u32::from(screen.width_in_pixels),
            u32::from(screen.height_in_pixels),
        ),
    );
    work_areas_on(&connection, root, monitors)
}

/// [`work_areas`] through `connection`, `root` being the root window and its size.
fn work_areas_on(
    connection: &impl Connection,
    (root, root_size): (XWindow, (u32, u32)),
    monitors: &[PixelRect],
) -> anyhow::Result<Vec<PixelRect>> {
    let gtk = quick_terminal::rects_from_cardinals(&gtk_work_areas(connection, root)?);
    if !gtk.is_empty() {
        return Ok(monitors
            .iter()
            .map(|&monitor| quick_terminal::gtk_work_area(monitor, &gtk).unwrap_or(monitor))
            .collect());
    }
    let struts = struts(connection, root, root_size)?;
    Ok(monitors
        .iter()
        .map(|&monitor| monitor.inset(quick_terminal::strut_insets(monitor, root_size, &struts)))
        .collect())
}

/// The cardinals of `_GTK_WORKAREAS_D<n>` for the current desktop `<n>`, empty when the
/// window manager does not publish them.
fn gtk_work_areas(connection: &impl Connection, root: XWindow) -> anyhow::Result<Vec<u32>> {
    let current = existing_atom(connection, "_NET_CURRENT_DESKTOP")?
        .map(|atom| cardinals(connection, root, atom, AtomEnum::CARDINAL))
        .transpose()?
        .and_then(|values| values.first().copied())
        .unwrap_or(0);
    match existing_atom(connection, &format!("_GTK_WORKAREAS_D{current}"))? {
        Some(atom) => cardinals(connection, root, atom, AtomEnum::CARDINAL),
        None => Ok(Vec::new()),
    }
}

/// The struts of the windows of `_NET_CLIENT_LIST`; a window gone since the list was read
/// is skipped.
fn struts(
    connection: &impl Connection,
    root: XWindow,
    root_size: (u32, u32),
) -> anyhow::Result<Vec<Strut>> {
    let Some(client_list) = existing_atom(connection, "_NET_CLIENT_LIST")? else {
        return Ok(Vec::new());
    };
    let windows = cardinals(connection, root, client_list, AtomEnum::WINDOW)?;
    let partial = existing_atom(connection, "_NET_WM_STRUT_PARTIAL")?;
    let full = existing_atom(connection, "_NET_WM_STRUT")?;
    let mut struts = Vec::new();
    for window in windows {
        let read = |atom: Option<Atom>| -> Vec<u32> {
            atom.and_then(|atom| cardinals(connection, window, atom, AtomEnum::CARDINAL).ok())
                .unwrap_or_default()
        };
        if let Ok(values) = <[u32; 12]>::try_from(read(partial).as_slice()) {
            struts.push(Strut::from_partial(&values));
        } else if let Ok(values) = <[u32; 4]>::try_from(read(full).as_slice()) {
            struts.push(Strut::from_full(&values, root_size));
        }
    }
    Ok(struts)
}

/// The atom named `name`, `None` when no client created it: no window can carry it.
fn existing_atom(connection: &impl Connection, name: &str) -> anyhow::Result<Option<Atom>> {
    let atom = connection.intern_atom(true, name.as_bytes())?.reply()?.atom;
    Ok((atom != x11rb::NONE).then_some(atom))
}

/// The 32-bit values of the property `atom` of `window`, of type `kind`; empty when the
/// window does not have it.
fn cardinals(
    connection: &impl Connection,
    window: XWindow,
    atom: Atom,
    kind: AtomEnum,
) -> anyhow::Result<Vec<u32>> {
    let reply = connection
        .get_property(false, window, atom, kind, 0, u32::MAX / 4)?
        .reply()?;
    Ok(reply.value32().map(Iterator::collect).unwrap_or_default())
}

/// The X11 ID of `window`, `None` when it is not an X11 window.
pub fn window_id(window: &Window) -> anyhow::Result<Option<u32>> {
    let id = match window.window_handle()?.as_raw() {
        RawWindowHandle::Xlib(handle) => {
            u32::try_from(handle.window).context("X11 window ID overflow")?
        }
        RawWindowHandle::Xcb(handle) => handle.window.get(),
        _ => return Ok(None),
    };
    Ok(Some(id))
}

/// Writes the `_NET_WM_STATE` atoms `states` of `window` through `connection`, and
/// waits until the server has applied them: winit maps the window through its own
/// connection.
fn preset_states_on(
    connection: &impl Connection,
    window: u32,
    states: &[&str],
) -> anyhow::Result<()> {
    let state = connection
        .intern_atom(false, b"_NET_WM_STATE")?
        .reply()?
        .atom;
    let atoms = states
        .iter()
        .map(|name| {
            Ok(connection
                .intern_atom(false, name.as_bytes())?
                .reply()?
                .atom)
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    connection.change_property32(PropMode::REPLACE, window, state, AtomEnum::ATOM, &atoms)?;
    connection.sync()?;
    Ok(())
}

#[cfg(test)]
mod tests;
