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
    Atom, AtomEnum, ConfigureWindowAux, ConnectionExt, CreateWindowAux, InputFocus, PropMode,
    StackMode, Window as XWindow, WindowClass,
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

/// Gives `window` the keyboard focus through `connection`; fails while the window is not
/// viewable.
fn focus_on(connection: &impl Connection, window: u32) -> anyhow::Result<()> {
    connection
        .set_input_focus(InputFocus::PARENT, window, x11rb::CURRENT_TIME)?
        .check()?;
    Ok(())
}

/// Opacity of the [`DragGhost`].
const GHOST_OPACITY: f32 = 0.35;

/// Position and size of the [`DragGhost`] of a window of size `window` with the cursor at
/// `pointer`, on the root window: half the window, hanging under the cursor.
fn ghost_rect((x, y): (i32, i32), (width, height): (u32, u32)) -> (i32, i32, u32, u32) {
    let (width, height) = ((width / 2).max(1), (height / 2).max(1));
    let left = x - i32::try_from(width / 4).unwrap_or(0);
    (left, y - 12, width, height)
}

/// The outline of the window a tab dragged out would open: a translucent rectangle
/// following the cursor, that the window manager neither decorates nor focuses. It is
/// gone once dropped, along with its connection.
pub struct DragGhost {
    connection: RustConnection,
    root: XWindow,
    id: XWindow,
    size: (u32, u32),
}

impl DragGhost {
    /// The ghost of `window`, filled with `color` (`0xRRGGBB`), shown by
    /// [`DragGhost::follow`]. `Ok(None)` means `window` is not an X11 window.
    pub fn new(window: &Window, color: u32) -> anyhow::Result<Option<Self>> {
        if window_id(window)?.is_none() {
            return Ok(None);
        }
        let size = window.inner_size();
        let (connection, screen) = x11rb::connect(None)?;
        let root = connection.setup().roots[screen].root;
        let id = connection.generate_id()?;
        let (_, _, width, height) = ghost_rect((0, 0), (size.width, size.height));
        connection.create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            id,
            root,
            0,
            0,
            u16::try_from(width).unwrap_or(u16::MAX),
            u16::try_from(height).unwrap_or(u16::MAX),
            0,
            WindowClass::INPUT_OUTPUT,
            x11rb::COPY_FROM_PARENT,
            &CreateWindowAux::new()
                .background_pixel(color)
                .override_redirect(1),
        )?;
        let opacity = connection
            .intern_atom(false, b"_NET_WM_WINDOW_OPACITY")?
            .reply()?
            .atom;
        connection.change_property32(
            PropMode::REPLACE,
            id,
            opacity,
            AtomEnum::CARDINAL,
            &[(f64::from(GHOST_OPACITY) * f64::from(u32::MAX)) as u32],
        )?;
        Ok(Some(Self {
            connection,
            root,
            id,
            size: (size.width, size.height),
        }))
    }

    /// Shows the ghost under the cursor, above every window.
    pub fn follow(&self) -> anyhow::Result<()> {
        let pointer = self.connection.query_pointer(self.root)?.reply()?;
        let cursor = (pointer.root_x.into(), pointer.root_y.into());
        let (x, y, _, _) = ghost_rect(cursor, self.size);
        let place = ConfigureWindowAux::new()
            .x(x)
            .y(y)
            .stack_mode(StackMode::ABOVE);
        self.connection.configure_window(self.id, &place)?;
        self.connection.map_window(self.id)?;
        self.connection.flush()?;
        Ok(())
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
