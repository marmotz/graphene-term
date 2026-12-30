//! Progress reported by programs with the ConEmu OSC 9;4 sequence:
//!
//! ```text
//! ESC ] 9 ; 4 ; <state> [; <value>] ST
//! ```
//!
//! | State | Meaning       | Value                                          |
//! | ----- | ------------- | ---------------------------------------------- |
//! | `0`   | clear         | ignored                                        |
//! | `1`   | percentage    | 0 to 100, missing = 0                          |
//! | `2`   | error         | optional: missing keeps the previous value     |
//! | `3`   | indeterminate | ignored                                        |
//! | `4`   | paused        | optional: missing keeps the previous value     |
//!
//! The value is capped at 100, a value that is not a number counts as missing, and a
//! sequence with an unknown or missing state is ignored. The sequence is found in the
//! PTY stream by [`crate::timeline::signals::Scanner`]; the resulting state lives in the
//! pane's [`crate::timeline::Timeline`].

use std::time::{Duration, Instant};

use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};

use crate::terminal::layout::Rect;
use crate::theme::palette::Palette;

/// A progress with no new sequence for this long is dropped.
pub const PROGRESS_TIMEOUT: Duration = Duration::from_secs(15);

/// Time between two frames of the indeterminate animation (about 30 fps).
pub const INDETERMINATE_FRAME: Duration = Duration::from_millis(33);

/// Time the indeterminate segment takes to cross the bar once.
pub const INDETERMINATE_PERIOD: Duration = Duration::from_millis(1500);

/// How a progress is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgressState {
    /// A percentage.
    Normal,
    /// The task failed.
    Error,
    /// The task runs, its progress is unknown.
    Indeterminate,
    /// The task is paused.
    Paused,
}

/// One OSC 9;4 sequence, as parsed by [`parse_progress`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgressReport {
    /// State `0`: no progress anymore.
    Clear,
    /// Any other known state, with its value when one was given (capped at 100).
    Set {
        state: ProgressState,
        value: Option<u8>,
    },
}

/// The progress currently shown for a pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub state: ProgressState,
    /// 0 to 100; meaningless for [`ProgressState::Indeterminate`].
    pub value: u8,
    /// When the last sequence was received, for the expiry.
    pub updated: Instant,
}

impl Progress {
    /// The progress after `report`, received at `now`, given the `current` one.
    pub fn apply(current: Option<Progress>, report: ProgressReport, now: Instant) -> Option<Self> {
        let ProgressReport::Set { state, value } = report else {
            return None;
        };
        let previous = current.map_or(0, |progress| progress.value);
        let value = match state {
            ProgressState::Normal => value.unwrap_or(0),
            ProgressState::Error | ProgressState::Paused => value.unwrap_or(previous),
            // The value is ignored; the previous one is kept for a later error or pause
            // without a value.
            ProgressState::Indeterminate => previous,
        };
        Some(Progress {
            state,
            value,
            updated: now,
        })
    }

    /// Whether the progress is still to be shown at `now`.
    pub fn live(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.updated) < PROGRESS_TIMEOUT
    }

    /// When the progress stops being [`live`](Self::live) without a new sequence.
    pub fn expires_at(&self) -> Instant {
        self.updated + PROGRESS_TIMEOUT
    }
}

/// Drops the progress `seen` by the window, and the `timeline`'s if it is the same,
/// once it expired at `now`; whether it did. A newer progress the timeline received
/// meanwhile is kept for the next read.
pub fn expire(seen: &mut Option<Progress>, timeline: &mut Option<Progress>, now: Instant) -> bool {
    let Some(progress) = seen.filter(|progress| !progress.live(now)) else {
        return false;
    };
    *seen = None;
    if *timeline == Some(progress) {
        *timeline = None;
    }
    true
}

/// A progress as drawn in one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProgressView {
    pub state: ProgressState,
    /// 0 to 100; meaningless for [`ProgressState::Indeterminate`].
    pub value: u8,
    /// Start of the animated segment along the bar, from 0 to 1; only meaningful for
    /// [`ProgressState::Indeterminate`] (see [`indeterminate_offset`]).
    pub offset: f32,
}

impl ProgressView {
    /// `progress` drawn `elapsed` after the animation's origin. The offset is 0 outside
    /// [`ProgressState::Indeterminate`], so that a still bar compares equal from one
    /// frame to the next.
    pub fn new(progress: Progress, elapsed: Duration) -> Self {
        let offset = if progress.state == ProgressState::Indeterminate {
            indeterminate_offset(elapsed)
        } else {
            0.0
        };
        Self {
            state: progress.state,
            value: progress.value,
            offset,
        }
    }
}

/// Thickness of a progress bar, in logical pixels.
pub const PROGRESS_THICKNESS: f32 = 2.0;

/// Opacity of the track drawn under a progress bar.
pub const PROGRESS_TRACK_OPACITY: f32 = 0.3;

/// Share of the bar covered by the animated segment of an indeterminate progress.
pub const INDETERMINATE_SEGMENT: f32 = 0.25;

/// Thickness of a progress bar at `scale` physical pixels per logical one, in whole
/// physical pixels, never under one.
pub fn bar_thickness(scale: f32) -> f32 {
    (PROGRESS_THICKNESS * scale).round().max(1.0)
}

/// The band `thickness` pixels high along the bottom edge of `area`, where its
/// progress bar is drawn.
pub fn bottom_band(area: Rect, thickness: f32) -> Rect {
    let height = thickness.min(area.height).max(0.0);
    Rect {
        x: area.x,
        y: area.y + area.height - height,
        width: area.width,
        height,
    }
}

/// A progress bar of the interface laid out: the band it fills, what it shows and its
/// colors.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProgressBar {
    pub rect: Rect,
    pub view: ProgressView,
    pub colors: ProgressColors,
}

impl ProgressBar {
    /// The bar showing `view` along the bottom edge of `area`, `thickness` pixels thick.
    pub fn along_bottom(
        area: Rect,
        thickness: f32,
        view: ProgressView,
        colors: ProgressColors,
    ) -> Self {
        Self {
            rect: bottom_band(area, thickness),
            view,
            colors,
        }
    }
}

/// Colors of the progress bars, taken from the theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProgressColors {
    /// Percentage and indeterminate: the interface accent.
    pub normal: Rgb,
    /// Error: the terminal red.
    pub error: Rgb,
    /// Pause: the terminal yellow.
    pub paused: Rgb,
    /// The track under the bar, drawn translucent.
    pub track: Rgb,
}

impl ProgressColors {
    /// The colors of `palette`: its accent, its red and yellow (with the terminal's
    /// `overrides`), and its inactive tab text for the track.
    pub fn resolve(palette: &Palette, overrides: &Colors) -> Self {
        let named = |color| palette.resolve(Color::Named(color), overrides);
        Self {
            normal: palette.ui.palette_match,
            error: named(NamedColor::Red),
            paused: named(NamedColor::Yellow),
            track: palette.ui.tab_inactive_text,
        }
    }

    /// Color of the bar of a progress in `state`.
    pub fn bar(&self, state: ProgressState) -> Rgb {
        match state {
            ProgressState::Normal | ProgressState::Indeterminate => self.normal,
            ProgressState::Error => self.error,
            ProgressState::Paused => self.paused,
        }
    }

    /// The same colors with `map` applied to each.
    pub fn map(self, map: impl Fn(Rgb) -> Rgb) -> Self {
        Self {
            normal: map(self.normal),
            error: map(self.error),
            paused: map(self.paused),
            track: map(self.track),
        }
    }
}

/// Left edge and width of the filled part of a bar spanning `x` to `x + width`: from
/// the left up to the value for a percentage, error or pause, the animated segment
/// for an indeterminate progress, entering on the left and leaving on the right.
pub fn filled_span(x: f32, width: f32, view: ProgressView) -> (f32, f32) {
    match view.state {
        ProgressState::Indeterminate => {
            let segment = width * INDETERMINATE_SEGMENT;
            // The segment travels from fully left of the bar to fully right of it.
            let start = x - segment + view.offset * (width + segment);
            let left = start.max(x);
            let right = (start + segment).min(x + width);
            (left, (right - left).max(0.0))
        }
        _ => (x, width * f32::from(view.value.min(100)) / 100.0),
    }
}

/// Length of a dash of the fill of an error, and of the gap after it, in bar thicknesses.
const ERROR_DASH: f32 = 4.0;
const ERROR_GAP: f32 = 2.0;

/// Width of a notch of a paused fill, and of the filled parts around the notches, in
/// bar thicknesses.
const PAUSE_NOTCH: f32 = 2.0;

/// The pieces drawn for the filled part of a bar `thickness` pixels thick, as left edge
/// and width, from left to right: the [`filled_span`], dashed after an error and cut by
/// two notches near its end while paused, so that both are told apart without color.
pub fn filled_pieces(x: f32, width: f32, thickness: f32, view: ProgressView) -> Vec<(f32, f32)> {
    let (left, filled) = filled_span(x, width, view);
    let whole = vec![(left, filled)];
    // A bar without thickness has no pattern to repeat.
    if thickness <= 0.0 {
        return whole;
    }
    let end = left + filled;
    match view.state {
        ProgressState::Error => {
            let dash = ERROR_DASH * thickness;
            let step = dash + ERROR_GAP * thickness;
            (0..)
                .map(|index| left + index as f32 * step)
                .take_while(|&start| start < end)
                .map(|start| (start, dash.min(end - start)))
                .collect()
        }
        ProgressState::Paused => {
            let notch = PAUSE_NOTCH * thickness;
            // Before, between and after the notches, each as wide as a notch at least.
            if filled < 5.0 * notch {
                return whole;
            }
            vec![
                (left, end - 4.0 * notch - left),
                (end - 3.0 * notch, notch),
                (end - notch, notch),
            ]
        }
        ProgressState::Normal | ProgressState::Indeterminate => whole,
    }
}

/// Start of the indeterminate segment, from 0 to 1, `elapsed` after the animation's
/// origin: it crosses the bar once per [`INDETERMINATE_PERIOD`], then starts over.
pub fn indeterminate_offset(elapsed: Duration) -> f32 {
    let period = INDETERMINATE_PERIOD.as_nanos();
    let offset = (elapsed.as_nanos() % period) as f64 / period as f64;
    // Just before the end of a period, the rounding to `f32` would reach 1.
    (offset as f32).min(1.0 - f32::EPSILON)
}

/// Parses an OSC payload (what follows `ESC ]`, terminator excluded) as a progress
/// report. `None` when it is not `9;4`, or when its state is unknown or missing.
pub fn parse_progress(payload: &[u8]) -> Option<ProgressReport> {
    let rest = payload.strip_prefix(b"9;4")?;
    let rest = rest.strip_prefix(b";")?;
    let mut parts = rest.split(|&b| b == b';');
    let state = match parts.next()? {
        b"0" => return Some(ProgressReport::Clear),
        b"1" => ProgressState::Normal,
        b"2" => ProgressState::Error,
        b"3" => ProgressState::Indeterminate,
        b"4" => ProgressState::Paused,
        _ => return None,
    };
    let value = parts.next().and_then(parse_value);
    Some(ProgressReport::Set { state, value })
}

/// A decimal value capped at 100; `None` when it is not a number.
fn parse_value(bytes: &[u8]) -> Option<u8> {
    if bytes.is_empty() || !bytes.iter().all(u8::is_ascii_digit) {
        return None;
    }
    // Digits only: a parse failure is an overflow, so over the cap.
    let value = std::str::from_utf8(bytes)
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(u64::MAX);
    Some(value.min(100) as u8)
}

#[cfg(test)]
mod tests;
