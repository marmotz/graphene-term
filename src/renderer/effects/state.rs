//! Animation state of the cursor effect (pure, time passed in).

use std::time::{Duration, Instant};

use crate::config::BuiltinEffect;

/// How long the `fade` effect takes to show or hide the cursor.
const FADE: Duration = Duration::from_millis(400);

/// Whether the effect draws the cursor itself, instead of adding to it.
pub fn draws_cursor(effect: BuiltinEffect) -> bool {
    matches!(effect, BuiltinEffect::Glide | BuiltinEffect::Fade)
}

/// How long an effect animates after what triggers it, `None` when it ignores it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Animation {
    pub on_move: Option<Duration>,
    pub on_blink: Option<Duration>,
}

impl Animation {
    /// The animation of a built-in cursor effect, `None` for an effect without one.
    pub fn of(effect: BuiltinEffect) -> Option<Self> {
        match effect {
            // The duration is repeated in `builtin/glide.wgsl`.
            BuiltinEffect::Glide => Some(Self {
                on_move: Some(Duration::from_millis(120)),
                on_blink: None,
            }),
            BuiltinEffect::Fade => Some(Self {
                on_move: None,
                on_blink: Some(FADE),
            }),
            BuiltinEffect::Crt => None,
        }
    }
}

/// What the effects know about the cursor: where it is and was, and when it last moved
/// or a key was last typed. Rectangles are `[x, y, width, height]` in window pixels.
#[derive(Debug, Clone, Copy)]
pub struct EffectClock {
    /// When the effect was turned on.
    started: Instant,
    /// Pane the cursor was last seen in.
    area: [f32; 4],
    cursor: Option<[f32; 4]>,
    previous: [f32; 4],
    moved: Option<Instant>,
    typed: Option<Instant>,
    /// Phase of the cursor blink, and when it last toggled by itself.
    visible: bool,
    toggled: Option<Instant>,
}

/// Age given to the shaders for what never happened, in seconds.
const NEVER: f32 = 1.0e9;

impl EffectClock {
    pub fn new(now: Instant) -> Self {
        Self {
            started: now,
            area: [0.0; 4],
            cursor: None,
            previous: [0.0; 4],
            moved: None,
            typed: None,
            visible: true,
            toggled: None,
        }
    }

    /// A key was typed or text pasted.
    pub fn typed(&mut self, now: Instant) {
        self.typed = Some(now);
        // Typing shows the cursor at once.
        self.visible = true;
        self.toggled = None;
    }

    /// The cursor is drawn at `cursor` in the pane `area`. A change of rectangle is a
    /// movement, unless `animate` is false (the window has no focus, motion is reduced)
    /// or the pane changed (another pane, a resize): the cursor then just appears there.
    pub fn observe(&mut self, now: Instant, area: [f32; 4], cursor: [f32; 4], animate: bool) {
        let same_area = self.area == area;
        match self.cursor {
            Some(last) if same_area && animate => {
                if last != cursor {
                    self.previous = last;
                    self.moved = Some(now);
                }
            }
            _ => {
                self.previous = cursor;
                self.moved = None;
            }
        }
        if !animate {
            self.typed = None;
        }
        self.area = area;
        self.cursor = Some(cursor);
    }

    /// The cursor blink is in its `visible` phase or not. A change is a toggle, unless
    /// `animate` is false.
    pub fn blink(&mut self, now: Instant, visible: bool, animate: bool) {
        if !animate {
            self.toggled = None;
        } else if visible != self.visible {
            self.toggled = Some(now);
        }
        self.visible = visible;
    }

    /// How much of the cursor shows at `now`, from 0 to 1: the blink phase, reached
    /// over the `on_blink` time of `animation`.
    pub fn opacity(&self, now: Instant, animation: Animation) -> f32 {
        let progress = match (self.toggled, animation.on_blink) {
            (Some(toggled), Some(duration)) => {
                (now.saturating_duration_since(toggled).as_secs_f32() / duration.as_secs_f32())
                    .min(1.0)
            }
            _ => 1.0,
        };
        if self.visible {
            progress
        } else {
            1.0 - progress
        }
    }

    /// Current and previous rectangle of the cursor, `None` before it was ever seen.
    pub fn cursor(&self) -> Option<([f32; 4], [f32; 4])> {
        self.cursor.map(|cursor| (cursor, self.previous))
    }

    /// Whether `animation` still runs at `now`.
    pub fn running(&self, now: Instant, animation: Animation) -> bool {
        let runs = |since: Option<Instant>, duration: Option<Duration>| {
            since
                .zip(duration)
                .is_some_and(|(since, duration)| now.saturating_duration_since(since) < duration)
        };
        runs(self.moved, animation.on_move) || runs(self.toggled, animation.on_blink)
    }

    /// Seconds since the effect was turned on, since the last movement and since the
    /// last key.
    pub fn ages(&self, now: Instant) -> (f32, f32, f32) {
        let age = |since: Option<Instant>| {
            since.map_or(NEVER, |since| {
                now.saturating_duration_since(since).as_secs_f32()
            })
        };
        (age(Some(self.started)), age(self.moved), age(self.typed))
    }
}

#[cfg(test)]
mod tests;
