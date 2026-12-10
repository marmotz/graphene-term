//! Animation state of the cursor effect (pure, time passed in).

use std::time::{Duration, Instant};

use crate::config::BuiltinEffect;

/// How long an effect animates after what triggers it, `None` when it ignores it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Animation {
    pub on_move: Option<Duration>,
    pub on_key: Option<Duration>,
}

impl Animation {
    /// The animation of a built-in cursor effect, `None` for an effect without one.
    pub fn of(effect: BuiltinEffect) -> Option<Self> {
        match effect {
            // The duration is repeated in `builtin/trail.wgsl`.
            BuiltinEffect::Trail => Some(Self {
                on_move: Some(Duration::from_millis(250)),
                on_key: None,
            }),
            _ => None,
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
        }
    }

    /// A key was typed or text pasted.
    pub fn typed(&mut self, now: Instant) {
        self.typed = Some(now);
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
        runs(self.moved, animation.on_move) || runs(self.typed, animation.on_key)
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
mod tests {
    use super::*;

    const AREA: [f32; 4] = [0.0, 0.0, 800.0, 600.0];
    const FIRST: [f32; 4] = [10.0, 10.0, 8.0, 16.0];
    const SECOND: [f32; 4] = [90.0, 10.0, 8.0, 16.0];
    const MS: Duration = Duration::from_millis(1);

    fn trail() -> Animation {
        Animation::of(BuiltinEffect::Trail).unwrap()
    }

    #[test]
    fn nothing_runs_before_the_cursor_moves() {
        let now = Instant::now();
        let mut clock = EffectClock::new(now);
        assert_eq!(clock.cursor(), None);
        clock.observe(now, AREA, FIRST, true);
        clock.observe(now + MS, AREA, FIRST, true);
        assert!(!clock.running(now + MS, trail()));
        assert_eq!(clock.cursor(), Some((FIRST, FIRST)));
        assert_eq!(clock.ages(now + MS).1, NEVER);
    }

    #[test]
    fn a_movement_runs_for_the_duration_of_the_effect() {
        let now = Instant::now();
        let mut clock = EffectClock::new(now);
        clock.observe(now, AREA, FIRST, true);
        clock.observe(now, AREA, SECOND, true);
        assert_eq!(clock.cursor(), Some((SECOND, FIRST)));
        assert!(clock.running(now + 249 * MS, trail()));
        assert!(!clock.running(now + 250 * MS, trail()));
        // Drawn again at the same place, the movement keeps its age.
        clock.observe(now + 100 * MS, AREA, SECOND, true);
        assert_eq!(clock.cursor(), Some((SECOND, FIRST)));
        assert_eq!(clock.ages(now + 100 * MS), (0.1, 0.1, NEVER));
    }

    #[test]
    fn a_key_runs_only_the_effects_reacting_to_keys() {
        let now = Instant::now();
        let mut clock = EffectClock::new(now);
        clock.typed(now);
        assert!(!clock.running(now, trail()));
        let keys = Animation {
            on_move: None,
            on_key: Some(400 * MS),
        };
        assert!(clock.running(now + 399 * MS, keys));
        assert!(!clock.running(now + 400 * MS, keys));
    }

    #[test]
    fn without_animation_the_cursor_just_appears() {
        let now = Instant::now();
        let mut clock = EffectClock::new(now);
        clock.observe(now, AREA, FIRST, true);
        clock.typed(now);
        clock.observe(now, AREA, SECOND, false);
        assert!(!clock.running(now, trail()));
        assert_eq!(clock.cursor(), Some((SECOND, SECOND)));
        assert_eq!(clock.ages(now).2, NEVER);
    }

    #[test]
    fn another_pane_is_not_a_movement() {
        let now = Instant::now();
        let mut clock = EffectClock::new(now);
        clock.observe(now, AREA, FIRST, true);
        clock.observe(now, [800.0, 0.0, 800.0, 600.0], SECOND, true);
        assert!(!clock.running(now, trail()));
    }

    #[test]
    fn only_delivered_effects_animate() {
        assert_eq!(Animation::of(BuiltinEffect::Crt), None);
    }
}
