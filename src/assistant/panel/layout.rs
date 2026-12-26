//! Where the assistant and help panels go, both on the right of the window: side by
//! side (terminal, assistant, help), or in one area with a tab for each when the window
//! is too narrow for both. Pure, computed from the width of the window: nothing is kept
//! from one layout to the next.

use crate::help::{self, MIN_WIDTH};
use crate::terminal::layout::Rect;

/// Most of the window the assistant takes alone.
const MAX_SHARE: f32 = 0.5;
/// Height of the strip of tabs shared by the two panels, in logical points.
pub const TAB_HEIGHT: f32 = 34.0;
/// Columns the terminal keeps for the two panels to go side by side: with fewer, they
/// share one area. A panel alone leaves it [`help::MIN_COLUMNS`] only.
pub const BESIDE_COLUMNS: u16 = 60;

/// One of the two panels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Side {
    #[default]
    Assistant,
    Help,
}

/// The window below the banner, split between the terminal and the panels.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Sides {
    /// The tab bar and the panes.
    pub terminal: Rect,
    pub assistant: Option<Rect>,
    pub help: Option<Rect>,
    /// The strip of tabs, when the two panels share one area.
    pub tabs: Option<Rect>,
}

/// Splits `area` for the panels open, each with the width wanted in logical points, on a
/// screen of `scale`. The terminal keeps `reserved` pixels beside one area, and
/// `beside` pixels beside two. `front` is the panel shown when the two share one area.
pub fn split(
    area: Rect,
    scale: f32,
    reserved: f32,
    beside: f32,
    assistant: Option<f32>,
    help: Option<f32>,
    front: Side,
) -> Sides {
    let width = |side: Side, wanted: f32| match side {
        Side::Assistant => alone(wanted, scale, area.width, reserved),
        Side::Help => help::panel_width(wanted, scale, area.width, reserved),
    };
    match (assistant, help) {
        (None, None) => Sides {
            terminal: area,
            ..Sides::default()
        },
        (Some(wanted), None) => {
            let (terminal, panel) = help::beside_panel(area, width(Side::Assistant, wanted));
            Sides {
                terminal,
                assistant: Some(panel),
                ..Sides::default()
            }
        }
        (None, Some(wanted)) => {
            let (terminal, panel) = help::beside_panel(area, width(Side::Help, wanted));
            Sides {
                terminal,
                help: Some(panel),
                ..Sides::default()
            }
        }
        (Some(assistant), Some(help_wanted)) => {
            let min = MIN_WIDTH * scale;
            let room = area.width - beside;
            if room >= 2.0 * min {
                let (assistant, help_width) = shared(
                    width(Side::Assistant, assistant).max(min),
                    width(Side::Help, help_wanted).max(min),
                    min,
                    room,
                );
                let (rest, help_panel) = help::beside_panel(area, help_width);
                let (terminal, assistant_panel) = help::beside_panel(rest, assistant);
                Sides {
                    terminal,
                    assistant: Some(assistant_panel),
                    help: Some(help_panel),
                    tabs: None,
                }
            } else {
                let wanted = match front {
                    Side::Assistant => assistant,
                    Side::Help => help_wanted,
                };
                let (terminal, panel) = help::beside_panel(area, width(front, wanted));
                let height = (TAB_HEIGHT * scale).round().min(panel.height);
                let tabs = Rect { height, ..panel };
                let content = Rect {
                    y: panel.y + height,
                    height: panel.height - height,
                    ..panel
                };
                Sides {
                    terminal,
                    assistant: (front == Side::Assistant).then_some(content),
                    help: (front == Side::Help).then_some(content),
                    tabs: Some(tabs),
                }
            }
        }
    }
}

/// Width of the assistant alone: what is wanted, at least [`MIN_WIDTH`], at most half of
/// the window and never over what the terminal keeps.
fn alone(wanted: f32, scale: f32, window: f32, reserved: f32) -> f32 {
    let wanted = wanted.max(MIN_WIDTH) * scale;
    let most = (window * MAX_SHARE).min(window - reserved).max(0.0);
    wanted.min(most).floor()
}

/// The widths of two panels wanting `a` and `b` in `room` pixels: both narrowed in
/// proportion, neither under `min`. `room` holds twice `min`.
fn shared(a: f32, b: f32, min: f32, room: f32) -> (f32, f32) {
    if a + b <= room {
        return (a.floor(), b.floor());
    }
    let first = (room * a / (a + b)).clamp(min, room - min).floor();
    (first, (room - first).floor())
}

#[cfg(test)]
mod tests;
