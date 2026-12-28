//! The quick terminal: a window attached to a screen edge, shown and hidden by
//! `graphene --quick-toggle`, held by a single resident `graphene --quick` process until
//! `graphene --quick-quit`.
//!
//! - [`autostart`]: the session autostart entry that starts the resident process.
//! - [`control`]: single instance lock, command socket and the `--quick-toggle` and
//!   `--quick-quit` clients.
//! - This module: the commands of the socket and the placement of the window, computed
//!   without a window so that it is tested everywhere.

pub mod autostart;
pub mod control;
#[cfg(target_os = "macos")]
pub mod macos;

use std::ffi::OsStr;
use std::time::{Duration, Instant};

use crate::config::{QuickTerminalEdge, QuickTerminalScreen};

/// Time between two positions of a slide.
pub const SLIDE_FRAME: Duration = Duration::from_millis(16);

/// How long after losing the focus the quick terminal hides: it absorbs the brief focus
/// losses at the time it is shown.
pub const BLUR_DELAY: Duration = Duration::from_millis(150);

/// Whether the quick terminal can run, in a session that is `wayland` or not, with an X
/// server (`x_display`) or without. Under Wayland its window goes through XWayland: only
/// an X11 window can be placed against a screen edge.
pub fn supported(wayland: bool, x_display: bool) -> bool {
    !wayland || x_display
}

/// Whether `display`, the value of `DISPLAY`, names an X server.
pub fn names_x_server(display: Option<&OsStr>) -> bool {
    display.is_some_and(|display| !display.is_empty())
}

/// Whether the environment of this process names an X server.
pub fn has_x_server() -> bool {
    names_x_server(std::env::var_os("DISPLAY").as_deref())
}

/// A command of the quick terminal process, one line on its socket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickCommand {
    /// Shows the window when hidden, hides it when shown.
    Toggle,
    Show,
    Hide,
    /// Ends the process, after the close dialog when a program runs.
    Quit,
}

impl QuickCommand {
    /// The line sent on the socket, without its newline.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Toggle => "toggle",
            Self::Show => "show",
            Self::Hide => "hide",
            Self::Quit => "quit",
        }
    }

    /// Reads a line of the socket; surrounding whitespace is ignored.
    pub fn parse(line: &str) -> Option<Self> {
        match line.trim() {
            "toggle" => Some(Self::Toggle),
            "show" => Some(Self::Show),
            "hide" => Some(Self::Hide),
            "quit" => Some(Self::Quit),
            _ => None,
        }
    }
}

/// A rectangle of the desktop, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PixelRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl PixelRect {
    fn contains(self, (x, y): (i32, i32)) -> bool {
        x >= self.x && y >= self.y && i64::from(x) < self.right() && i64::from(y) < self.bottom()
    }

    /// The rectangle without `insets` on its sides, never smaller than one pixel.
    #[cfg_attr(
        not(any(target_os = "linux", target_os = "macos", test)),
        allow(dead_code, reason = "used by the macOS and X11 work areas")
    )]
    pub fn inset(self, insets: Insets) -> Self {
        let width = self.width.saturating_sub(insets.left + insets.right).max(1);
        let height = self
            .height
            .saturating_sub(insets.top + insets.bottom)
            .max(1);
        Self {
            x: self.x.saturating_add_unsigned(insets.left),
            y: self.y.saturating_add_unsigned(insets.top),
            width,
            height,
        }
    }

    fn right(self) -> i64 {
        i64::from(self.x) + i64::from(self.width)
    }

    fn bottom(self) -> i64 {
        i64::from(self.y) + i64::from(self.height)
    }

    /// The part of the desktop both rectangles cover, `None` when they do not overlap.
    #[cfg_attr(
        not(any(target_os = "linux", test)),
        allow(dead_code, reason = "read by the X11 work area")
    )]
    pub fn intersection(self, other: Self) -> Option<Self> {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        (right > i64::from(x) && bottom > i64::from(y)).then(|| Self {
            x,
            y,
            width: (right - i64::from(x)) as u32,
            height: (bottom - i64::from(y)) as u32,
        })
    }

    fn area(self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }
}

/// Space taken on each side of a screen by the desktop (menu bar, Dock, panels), in
/// pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Insets {
    pub top: u32,
    pub bottom: u32,
    pub left: u32,
    pub right: u32,
}

/// A screen as the placement sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Monitor {
    pub name: Option<String>,
    /// The whole screen: the cursor over a panel is still on it.
    pub rect: PixelRect,
    /// The part of the screen the desktop panels leave, where the window goes.
    pub work_area: PixelRect,
}

/// Rectangles from an X11 list of `x, y, width, height` cardinals, such as
/// `_GTK_WORKAREAS_D<n>`; an incomplete trailing group is ignored.
#[cfg_attr(
    not(any(target_os = "linux", test)),
    allow(dead_code, reason = "read by the X11 work area")
)]
pub fn rects_from_cardinals(values: &[u32]) -> Vec<PixelRect> {
    let (groups, _) = values.as_chunks::<4>();
    groups
        .iter()
        .map(|&[x, y, width, height]| PixelRect {
            // X11 coordinates are signed 32-bit values carried as cardinals.
            x: x as i32,
            y: y as i32,
            width,
            height,
        })
        .collect()
}

/// The work area of `monitor` among the per-screen `areas` of `_GTK_WORKAREAS_D<n>`: the
/// one that overlaps it most, clipped to it. `None` when none overlaps it.
#[cfg_attr(
    not(any(target_os = "linux", test)),
    allow(dead_code, reason = "read by the X11 work area")
)]
pub fn gtk_work_area(monitor: PixelRect, areas: &[PixelRect]) -> Option<PixelRect> {
    areas
        .iter()
        .filter_map(|area| monitor.intersection(*area))
        .max_by_key(|clipped| clipped.area())
}

/// Space a window reserves against the edges of the root window (`_NET_WM_STRUT_PARTIAL`):
/// the thickness of each band, and the range it spans along its edge, ends included.
#[cfg_attr(
    not(any(target_os = "linux", test)),
    allow(dead_code, reason = "read by the X11 work area")
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Strut {
    pub left: u32,
    pub right: u32,
    pub top: u32,
    pub bottom: u32,
    pub left_start_y: u32,
    pub left_end_y: u32,
    pub right_start_y: u32,
    pub right_end_y: u32,
    pub top_start_x: u32,
    pub top_end_x: u32,
    pub bottom_start_x: u32,
    pub bottom_end_x: u32,
}

#[cfg_attr(
    not(any(target_os = "linux", test)),
    allow(dead_code, reason = "read by the X11 work area")
)]
impl Strut {
    /// The 12 cardinals of `_NET_WM_STRUT_PARTIAL`, in their order.
    pub fn from_partial(values: &[u32; 12]) -> Self {
        let [
            left,
            right,
            top,
            bottom,
            left_start_y,
            left_end_y,
            right_start_y,
            right_end_y,
            top_start_x,
            top_end_x,
            bottom_start_x,
            bottom_end_x,
        ] = *values;
        Self {
            left,
            right,
            top,
            bottom,
            left_start_y,
            left_end_y,
            right_start_y,
            right_end_y,
            top_start_x,
            top_end_x,
            bottom_start_x,
            bottom_end_x,
        }
    }

    /// The 4 cardinals of `_NET_WM_STRUT`: each band spans the whole edge of the root
    /// window of size `root`.
    pub fn from_full(values: &[u32; 4], (width, height): (u32, u32)) -> Self {
        let [left, right, top, bottom] = *values;
        let last_y = height.saturating_sub(1);
        let last_x = width.saturating_sub(1);
        Self {
            left,
            right,
            top,
            bottom,
            left_start_y: 0,
            left_end_y: last_y,
            right_start_y: 0,
            right_end_y: last_y,
            top_start_x: 0,
            top_end_x: last_x,
            bottom_start_x: 0,
            bottom_end_x: last_x,
        }
    }
}

/// How deep a band reserved against one edge of the root window enters a screen from its
/// matching side. `band` is the band across that axis as `[start, end)`, `screen` the
/// screen as `[start, end)` on the same axis; `range` the band along the edge, ends
/// included, and `along` the screen on that axis. A band that misses the screen, does
/// not reach its matching side, or crosses it whole (the screen lies between the panel
/// and the root edge) gives nothing.
fn band_inset(
    band: (i64, i64),
    screen: (i64, i64),
    range: (u32, u32),
    along: (i64, i64),
    from_start: bool,
) -> u32 {
    let (start, end) = band;
    let overlaps_along = i64::from(range.0) < along.1 && i64::from(range.1) >= along.0;
    if start >= end || !overlaps_along {
        return 0;
    }
    let depth = if from_start {
        if start > screen.0 || end <= screen.0 {
            return 0;
        }
        end - screen.0
    } else {
        if end < screen.1 || start >= screen.1 {
            return 0;
        }
        screen.1 - start
    };
    if depth >= screen.1 - screen.0 {
        return 0;
    }
    depth as u32
}

/// The space the `struts` of the client windows take on `monitor`, the root window being
/// of size `root`: per side, the deepest band that enters the screen from that side.
#[cfg_attr(
    not(any(target_os = "linux", test)),
    allow(dead_code, reason = "read by the X11 work area")
)]
pub fn strut_insets(monitor: PixelRect, root: (u32, u32), struts: &[Strut]) -> Insets {
    let (root_width, root_height) = (i64::from(root.0), i64::from(root.1));
    let xs = (i64::from(monitor.x), monitor.right());
    let ys = (i64::from(monitor.y), monitor.bottom());
    struts
        .iter()
        .fold(Insets::default(), |insets, strut| Insets {
            left: insets.left.max(band_inset(
                (0, i64::from(strut.left)),
                xs,
                (strut.left_start_y, strut.left_end_y),
                ys,
                true,
            )),
            right: insets.right.max(band_inset(
                (root_width - i64::from(strut.right), root_width),
                xs,
                (strut.right_start_y, strut.right_end_y),
                ys,
                false,
            )),
            top: insets.top.max(band_inset(
                (0, i64::from(strut.top)),
                ys,
                (strut.top_start_x, strut.top_end_x),
                xs,
                true,
            )),
            bottom: insets.bottom.max(band_inset(
                (root_height - i64::from(strut.bottom), root_height),
                ys,
                (strut.bottom_start_x, strut.bottom_end_x),
                xs,
                false,
            )),
        })
}

/// Index in `monitors` of the screen `screen` designates. `primary` is the index of the
/// primary screen, `cursor` the mouse position. The active screen is the one under the
/// cursor, else the primary one, else the first; a named screen that is not connected
/// and a primary screen that is unknown fall back to the active one. `None` when there
/// is no screen.
pub fn pick_monitor(
    screen: &QuickTerminalScreen,
    monitors: &[Monitor],
    primary: Option<usize>,
    cursor: Option<(i32, i32)>,
) -> Option<usize> {
    let chosen = match screen {
        QuickTerminalScreen::Active => None,
        QuickTerminalScreen::Primary => primary,
        QuickTerminalScreen::Named(name) => monitors
            .iter()
            .position(|monitor| monitor.name.as_deref() == Some(name.as_str())),
    };
    let active = || {
        cursor
            .and_then(|cursor| {
                monitors
                    .iter()
                    .position(|monitor| monitor.rect.contains(cursor))
            })
            .or(primary)
            .or((!monitors.is_empty()).then_some(0))
    };
    chosen
        .filter(|&index| index < monitors.len())
        .or_else(active)
}

/// The window frame on `monitor` (the work area of a screen): against `edge`,
/// `size_percent` of it across that edge (rounded, at least one pixel), all of it along
/// the edge.
pub fn frame(monitor: PixelRect, edge: QuickTerminalEdge, size_percent: u32) -> PixelRect {
    let share = |length: u32| {
        let part = (u64::from(length) * u64::from(size_percent.min(100)) + 50) / 100;
        (part as u32).clamp(1, length.max(1))
    };
    match edge {
        QuickTerminalEdge::Top => PixelRect {
            height: share(monitor.height),
            ..monitor
        },
        QuickTerminalEdge::Bottom => {
            let height = share(monitor.height);
            PixelRect {
                y: monitor
                    .y
                    .saturating_add_unsigned(monitor.height.saturating_sub(height)),
                height,
                ..monitor
            }
        }
        QuickTerminalEdge::Left => PixelRect {
            width: share(monitor.width),
            ..monitor
        },
        QuickTerminalEdge::Right => {
            let width = share(monitor.width);
            PixelRect {
                x: monitor
                    .x
                    .saturating_add_unsigned(monitor.width.saturating_sub(width)),
                width,
                ..monitor
            }
        }
    }
}

/// A point of the desktop, in physical pixels.
pub type Point = (i32, i32);

/// Where the window of `frame` waits off screen before sliding in from `edge`: just
/// past that edge, so that the window touches the screen without covering it.
pub fn hidden_origin(frame: PixelRect, edge: QuickTerminalEdge) -> Point {
    match edge {
        QuickTerminalEdge::Top => (frame.x, frame.y.saturating_sub_unsigned(frame.height)),
        QuickTerminalEdge::Bottom => (frame.x, frame.y.saturating_add_unsigned(frame.height)),
        QuickTerminalEdge::Left => (frame.x.saturating_sub_unsigned(frame.width), frame.y),
        QuickTerminalEdge::Right => (frame.x.saturating_add_unsigned(frame.width), frame.y),
    }
}

/// Fast start, slow end: `t` from 0 to 1.
fn ease_out_cubic(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// The position of a slide from `from` to `to` lasting `duration`, `elapsed` after its
/// start; `to` once it is over.
pub fn slide_position(from: Point, to: Point, elapsed: Duration, duration: Duration) -> Point {
    if duration.is_zero() || elapsed >= duration {
        return to;
    }
    let eased = ease_out_cubic(elapsed.as_secs_f64() / duration.as_secs_f64());
    let lerp =
        |a: i32, b: i32| (f64::from(a) + (f64::from(b) - f64::from(a)) * eased).round() as i32;
    (lerp(from.0, to.0), lerp(from.1, to.1))
}

fn distance(a: Point, b: Point) -> f64 {
    (f64::from(a.0) - f64::from(b.0)).hypot(f64::from(a.1) - f64::from(b.1))
}

/// A window moving between its hidden origin and its frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slide {
    pub from: Point,
    pub to: Point,
    pub start: Instant,
    pub duration: Duration,
    /// The window hides at the end of the slide.
    pub hiding: bool,
}

impl Slide {
    /// A slide from `from` to `to` starting at `start`. `full` is the duration of the
    /// whole way between `hidden` and `shown`: a slide starting halfway, such as one
    /// reversed by a toggle, takes the share of it left to go.
    pub fn new(
        from: Point,
        to: Point,
        start: Instant,
        full: Duration,
        (hidden, shown): (Point, Point),
        hiding: bool,
    ) -> Self {
        let whole = distance(hidden, shown);
        let share = if whole > 0.0 {
            (distance(from, to) / whole).clamp(0.0, 1.0)
        } else {
            0.0
        };
        Self {
            from,
            to,
            start,
            duration: full.mul_f64(share),
            hiding,
        }
    }

    /// Where the window is at `now`.
    pub fn position(&self, now: Instant) -> Point {
        slide_position(
            self.from,
            self.to,
            now.saturating_duration_since(self.start),
            self.duration,
        )
    }

    /// Whether the window has reached `to` at `now`.
    pub fn is_over(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.start) >= self.duration
    }
}

#[cfg(test)]
mod tests;
