//! Byte encoding of mouse, focus and alternate scroll events sent to the application
//! (xterm `ctlseqs`), and the routing of the mouse between the application and
//! Graphene. No window, clipboard or `Term` access.

use alacritty_terminal::term::TermMode;
use winit::keyboard::ModifiersState;
use winit::window::CursorIcon;

use crate::terminal::layout::Hit;
use crate::timeline::BlockId;
use crate::timeline::view::{RowSource, ScrollTarget};
use crate::workspace::tree::Axis;

/// Highest 1-based coordinate the X10 encoding can carry (`32 + 223 = 255`).
const X10_MAX_COORDINATE: usize = 223;

/// Mouse button reported to the application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Left,
    Middle,
    Right,
}

/// Mouse event reported to the application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseEvent {
    Press(Button),
    Release(Button),
    /// Motion with the held button, if any.
    Motion(Option<Button>),
    /// One wheel step: `true` = up.
    Wheel(bool),
}

impl Button {
    fn code(self) -> u8 {
        match self {
            Button::Left => 0,
            Button::Middle => 1,
            Button::Right => 2,
        }
    }
}

/// Bytes for `event` at viewport cell (`column`, `line`), 0-based. `None` when the
/// current mode does not report this event, or when X10 cannot encode the cell.
pub fn encode(
    event: MouseEvent,
    column: usize,
    line: usize,
    mods: ModifiersState,
    mode: TermMode,
) -> Option<Vec<u8>> {
    let reported = match event {
        MouseEvent::Press(_) | MouseEvent::Release(_) | MouseEvent::Wheel(_) => {
            mode.intersects(TermMode::MOUSE_MODE)
        }
        MouseEvent::Motion(Some(_)) => {
            mode.intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION)
        }
        MouseEvent::Motion(None) => mode.contains(TermMode::MOUSE_MOTION),
    };
    if !reported {
        return None;
    }

    let mut code = match event {
        MouseEvent::Press(button) | MouseEvent::Release(button) => button.code(),
        MouseEvent::Motion(Some(button)) => button.code() + 32,
        MouseEvent::Motion(None) => 3 + 32,
        MouseEvent::Wheel(true) => 64,
        MouseEvent::Wheel(false) => 65,
    };
    // Shift (+4) is never set: a Shift event never reaches the application.
    if mods.alt_key() {
        code += 8;
    }
    if mods.control_key() {
        code += 16;
    }

    let x = column + 1;
    let y = line + 1;
    let release = matches!(event, MouseEvent::Release(_));

    if mode.contains(TermMode::SGR_MOUSE) {
        let last = if release { 'm' } else { 'M' };
        return Some(format!("\x1b[<{code};{x};{y}{last}").into_bytes());
    }

    if x > X10_MAX_COORDINATE || y > X10_MAX_COORDINATE {
        return None;
    }
    // X10 cannot tell which button was released: release is always 3, modifiers kept.
    if release {
        code = (code & !0b11) | 3;
    }
    Some(vec![
        0x1b,
        b'[',
        b'M',
        32 + code,
        32 + x as u8,
        32 + y as u8,
    ])
}

/// Mouse button of a winit event, `None` for the extra buttons (back, forward...).
pub fn button_from(button: winit::event::MouseButton) -> Option<Button> {
    match button {
        winit::event::MouseButton::Left => Some(Button::Left),
        winit::event::MouseButton::Middle => Some(Button::Middle),
        winit::event::MouseButton::Right => Some(Button::Right),
        _ => None,
    }
}

/// Gesture owned by the application: the button pressed while mouse reporting was
/// reserved, kept until its release, and the last cell reported so motion is only sent
/// when the cell changes. The owner is fixed at press: `Shift` held mid-drag changes
/// nothing.
#[derive(Debug, Default)]
pub struct Reporter {
    button: Option<Button>,
    last_cell: Option<(usize, usize)>,
}

impl Reporter {
    /// Whether the application owns the gesture of `button`.
    pub fn owns(&self, button: Button) -> bool {
        self.button == Some(button)
    }

    /// Whether an application gesture is in progress.
    pub fn active(&self) -> bool {
        self.button.is_some()
    }

    /// Starts an application gesture at viewport cell `cell` (column, line).
    pub fn press(
        &mut self,
        button: Button,
        cell: (usize, usize),
        mods: ModifiersState,
        mode: TermMode,
    ) -> Option<Vec<u8>> {
        self.button = Some(button);
        self.last_cell = Some(cell);
        encode(MouseEvent::Press(button), cell.0, cell.1, mods, mode)
    }

    /// Ends the application gesture. Dropped by `encode` if the application left mouse
    /// mode meanwhile.
    pub fn release(
        &mut self,
        button: Button,
        cell: (usize, usize),
        mods: ModifiersState,
        mode: TermMode,
    ) -> Option<Vec<u8>> {
        self.button = None;
        self.last_cell = Some(cell);
        encode(MouseEvent::Release(button), cell.0, cell.1, mods, mode)
    }

    /// Motion to `cell`, with the held application button if any. Nothing when the cell
    /// did not change.
    pub fn motion(
        &mut self,
        cell: (usize, usize),
        mods: ModifiersState,
        mode: TermMode,
    ) -> Option<Vec<u8>> {
        if self.last_cell == Some(cell) {
            return None;
        }
        self.last_cell = Some(cell);
        encode(MouseEvent::Motion(self.button), cell.0, cell.1, mods, mode)
    }
}

/// `CSI I` / `CSI O` when `FOCUS_IN_OUT` is set.
pub fn focus_report(focused: bool, mode: TermMode) -> Option<&'static [u8]> {
    if !mode.contains(TermMode::FOCUS_IN_OUT) {
        return None;
    }
    Some(if focused { b"\x1b[I" } else { b"\x1b[O" })
}

/// Arrow keys sent for `lines` wheel steps in alternate scroll: up when positive.
pub fn alternate_scroll_bytes(lines: i32, mode: TermMode) -> Vec<u8> {
    let arrow: &[u8] = match (lines > 0, mode.contains(TermMode::APP_CURSOR)) {
        (true, true) => b"\x1bOA",
        (true, false) => b"\x1b[A",
        (false, true) => b"\x1bOB",
        (false, false) => b"\x1b[B",
    };
    arrow.repeat(lines.unsigned_abs() as usize)
}

/// Bytes sent to the application for `lines` wheel steps (up when positive) at viewport
/// cell (`column`, `line`), 0-based. `None` when the wheel must scroll the history instead.
///
/// In order: mouse mode without `Shift` reports one wheel event per line; the alternate
/// screen with `ALTERNATE_SCROLL` and no mouse mode gets arrow keys; anything else
/// (including `Shift` + wheel in mouse mode) scrolls the history.
pub fn wheel_bytes(
    lines: i32,
    column: usize,
    line: usize,
    mods: ModifiersState,
    mode: TermMode,
) -> Option<Vec<u8>> {
    if mode.intersects(TermMode::MOUSE_MODE) {
        if mods.shift_key() {
            return None;
        }
        let step = encode(MouseEvent::Wheel(lines > 0), column, line, mods, mode)?;
        return Some(step.repeat(lines.unsigned_abs() as usize));
    }
    if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
        return Some(alternate_scroll_bytes(lines, mode));
    }
    None
}

/// Whether a mouse event over `hit` goes to the application when it captures the
/// mouse: over the live grid's rows only, where the application draws (the whole window
/// on the alternate screen). Everywhere else the mouse is Graphene's.
pub fn reports_at(hit: &Hit, alternate: bool) -> bool {
    alternate
        || matches!(
            hit,
            Hit::Cell {
                source: RowSource::Live,
                ..
            }
        )
}

/// What a wheel step over `hit` scrolls, when the application does not take it: the
/// output of the block under the pointer when it can scroll (`scrollable`), otherwise
/// (short block, gap, margin, chevron, blank space) the timeline.
pub fn wheel_target(hit: &Hit, scrollable: impl Fn(BlockId) -> bool) -> ScrollTarget {
    match hit {
        Hit::Cell {
            block: Some(id), ..
        }
        | Hit::Checkbox { block: id, .. }
            if scrollable(*id) =>
        {
            ScrollTarget::Block(*id)
        }
        _ => ScrollTarget::Timeline,
    }
}

/// Pointer shape over a divider between panes split along `axis`, or while dragging
/// it: the arrows across the divider.
pub fn divider_icon(axis: Axis) -> CursorIcon {
    match axis {
        Axis::Horizontal => CursorIcon::ColResize,
        Axis::Vertical => CursorIcon::RowResize,
    }
}

/// Pointer shape: the hand over something Graphene opens on a click (`clickable`: a
/// fold chevron or an active link, even while the application captures the mouse), the
/// arrow while the application captures the mouse, the I-beam (text selection)
/// otherwise.
pub fn pointer_icon(mode: TermMode, clickable: bool) -> CursorIcon {
    if clickable {
        CursorIcon::Pointer
    } else if mode.intersects(TermMode::MOUSE_MODE) {
        CursorIcon::Default
    } else {
        CursorIcon::Text
    }
}

#[cfg(test)]
mod tests;
