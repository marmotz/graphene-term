//! The honeycomb shown over the active pane when the Konami code is typed: graphene's
//! hexagons appear in a wave from the center of the pane, stay a moment, then fade
//! out together.

use std::time::{Duration, Instant};

use crate::renderer::RectInstance;
use crate::terminal::layout::Rect;

/// How long the wave takes to reach the farthest hexagons.
const WAVE: Duration = Duration::from_millis(600);
/// How long the hexagons all stay once shown.
const HOLD: Duration = Duration::from_millis(400);
/// How long they take to fade out.
const FADE_OUT: Duration = Duration::from_millis(600);
/// The whole animation.
pub const DURATION: Duration = Duration::from_millis(1600);
/// How long one hexagon takes to appear, within the wave.
const FADE_IN: Duration = Duration::from_millis(200);

/// Side of a hexagon, in logical pixels.
const SIDE: f32 = 24.0;
/// Width of its outline, in logical pixels.
const STROKE: f32 = 1.5;

/// Time between two frames of the animation.
const FRAME: Duration = Duration::from_millis(16);

/// A running honeycomb animation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Honeycomb {
    started: Instant,
    /// Area covered, in physical pixels: the active pane when it started.
    area: Rect,
}

impl Honeycomb {
    pub fn new(started: Instant, area: Rect) -> Self {
        Self { started, area }
    }

    /// The hexagon outlines at `now`, drawn in `color` at the window's `scale`. Pointy
    /// top hexagons pave the area, rows shifted by half a width, the paving centered;
    /// only whole hexagons are kept. Empty once the animation is over.
    pub fn rects(&self, now: Instant, scale: f32, color: [f32; 4]) -> Vec<RectInstance> {
        let elapsed = now.saturating_duration_since(self.started);
        if elapsed >= DURATION {
            return Vec::new();
        }
        let side = SIDE * scale;
        let width = 3.0_f32.sqrt() * side;
        let height = 2.0 * side;
        let step = 1.5 * side;
        let columns = ((self.area.width - width / 2.0) / width).floor();
        let rows = ((self.area.height - side / 2.0) / step).floor();
        if columns < 1.0 || rows < 1.0 {
            return Vec::new();
        }
        let left = self.area.x + (self.area.width - (columns * width + width / 2.0)) / 2.0;
        let top = self.area.y + (self.area.height - (rows * step + side / 2.0)) / 2.0;
        let center = [
            self.area.x + self.area.width / 2.0,
            self.area.y + self.area.height / 2.0,
        ];
        let boxes: Vec<[f32; 2]> = (0..rows as usize)
            .flat_map(|row| {
                let shift = if row % 2 == 1 { width / 2.0 } else { 0.0 };
                (0..columns as usize).map(move |column| {
                    [
                        left + shift + column as f32 * width,
                        top + row as f32 * step,
                    ]
                })
            })
            .collect();
        let distance = |position: &[f32; 2]| {
            let dx = position[0] + width / 2.0 - center[0];
            let dy = position[1] + height / 2.0 - center[1];
            (dx * dx + dy * dy).sqrt()
        };
        let farthest = boxes.iter().map(distance).fold(1.0, f32::max);
        let elapsed = elapsed.as_secs_f32();
        let stroke = (STROKE * scale).max(1.0);
        boxes
            .iter()
            .map(|position| {
                let delay = (WAVE - FADE_IN).as_secs_f32() * distance(position) / farthest;
                let mut color = color;
                color[3] *= alpha(elapsed, delay);
                RectInstance::new(*position, [width, height], color).hexagon(stroke)
            })
            .collect()
    }

    /// When the next frame is due, `None` once the animation is over.
    pub fn deadline(&self, now: Instant) -> Option<Instant> {
        (now.saturating_duration_since(self.started) < DURATION).then(|| now + FRAME)
    }
}

/// Opacity of a hexagon appearing `delay` seconds into the wave, `elapsed` seconds into
/// the animation.
fn alpha(elapsed: f32, delay: f32) -> f32 {
    let fade_out_start = (WAVE + HOLD).as_secs_f32();
    let shown = ((elapsed - delay) / FADE_IN.as_secs_f32()).clamp(0.0, 1.0);
    let left = (1.0 - (elapsed - fade_out_start) / FADE_OUT.as_secs_f32()).clamp(0.0, 1.0);
    shown.min(left)
}

#[cfg(test)]
mod tests;
