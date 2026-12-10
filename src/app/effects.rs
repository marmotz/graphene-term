//! Cursor effect of a window: when it paints, and when it needs its next frame.

use std::time::{Duration, Instant};

use crate::config::{BuiltinEffect, EffectSource, EffectsConfig};
use crate::renderer::effects::{Animation, EffectClock, EffectFrame};
use crate::terminal::layout::Rect;

/// The cursor of the active pane, as an effect sees it.
#[derive(Debug, Clone, Copy)]
pub(super) struct EffectCursor {
    /// Rectangle of the pane, in window pixels.
    pub zone: Rect,
    /// Cell of the cursor, in window pixels.
    pub rect: [f32; 4],
    pub color: [f32; 4],
}

pub(super) struct Effects {
    effect: Option<BuiltinEffect>,
    reduced_motion: bool,
    clock: EffectClock,
    /// When the next frame of the running animation is due.
    next_frame: Option<Instant>,
}

impl Effects {
    pub(super) fn new(config: &EffectsConfig, now: Instant) -> Self {
        let mut effects = Self {
            effect: None,
            reduced_motion: false,
            clock: EffectClock::new(now),
            next_frame: None,
        };
        effects.configure(config, now);
        effects
    }

    /// Applies the configuration. Another effect starts from a fresh state.
    pub(super) fn configure(&mut self, config: &EffectsConfig, now: Instant) {
        let effect = match config.cursor {
            EffectSource::Builtin(effect) => Some(effect),
            EffectSource::Off | EffectSource::File(_) => None,
        };
        if effect != self.effect {
            self.effect = effect;
            self.clock = EffectClock::new(now);
        }
        self.reduced_motion = config.reduced_motion;
    }

    /// Built-in effect the renderer paints the cursor with.
    pub(super) fn effect(&self) -> Option<BuiltinEffect> {
        self.effect
    }

    fn animation(&self) -> Option<Animation> {
        self.effect.and_then(Animation::of)
    }

    /// A key was typed or text pasted. Returns whether the effect reacts to it.
    pub(super) fn typed(&mut self, now: Instant) -> bool {
        self.clock.typed(now);
        !self.reduced_motion
            && self
                .animation()
                .is_some_and(|animation| animation.on_key.is_some())
    }

    /// What to paint over the frame drawn at `now`, `None` when nothing: no effect,
    /// no cursor shown, nothing animating, no focus or reduced motion.
    pub(super) fn frame(
        &mut self,
        now: Instant,
        focused: bool,
        cursor: Option<EffectCursor>,
    ) -> Option<EffectFrame> {
        let animation = self.animation()?;
        let cursor = cursor?;
        let zone = cursor.zone;
        let area = [zone.x, zone.y, zone.width, zone.height];
        let animate = focused && !self.reduced_motion;
        self.clock.observe(now, area, cursor.rect, animate);
        if !animate || !self.clock.running(now, animation) {
            return None;
        }
        let (rect, previous) = self.clock.cursor()?;
        let (time, cursor_changed, last_key) = self.clock.ages(now);
        Some(EffectFrame {
            zone,
            cursor: rect,
            previous_cursor: previous,
            color: cursor.color,
            block: area,
            time,
            cursor_changed,
            last_key,
        })
    }

    /// Returns whether a frame of the animation is due now, and when to wake up for the
    /// next one: every `interval` while it runs, once more to clear it when it ends,
    /// never at rest.
    pub(super) fn tick(
        &mut self,
        now: Instant,
        focused: bool,
        interval: Duration,
    ) -> (bool, Option<Instant>) {
        let running = focused
            && !self.reduced_motion
            && self
                .animation()
                .is_some_and(|animation| self.clock.running(now, animation));
        match self.next_frame {
            Some(due) if now < due => (false, Some(due)),
            previous => {
                self.next_frame = running.then(|| now + interval);
                (running || previous.is_some(), self.next_frame)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);
    const FRAME: Duration = Duration::from_millis(16);

    fn config(reduced_motion: bool) -> EffectsConfig {
        EffectsConfig {
            cursor: EffectSource::Builtin(BuiltinEffect::Trail),
            reduced_motion,
            ..EffectsConfig::default()
        }
    }

    fn cursor(x: f32) -> Option<EffectCursor> {
        Some(EffectCursor {
            zone: Rect::from_size(800, 600),
            rect: [x, 0.0, 8.0, 16.0],
            color: [1.0; 4],
        })
    }

    #[test]
    fn no_effect_paints_nothing_and_never_wakes() {
        let now = Instant::now();
        let mut effects = Effects::new(&EffectsConfig::default(), now);
        assert_eq!(effects.frame(now, true, cursor(0.0)), None);
        assert_eq!(effects.frame(now, true, cursor(80.0)), None);
        assert_eq!(effects.tick(now, true, FRAME), (false, None));
        assert!(!effects.typed(now));
    }

    #[test]
    fn a_movement_animates_frame_by_frame_then_rests() {
        let now = Instant::now();
        let mut effects = Effects::new(&config(false), now);
        assert_eq!(effects.frame(now, true, cursor(0.0)), None);
        assert_eq!(effects.tick(now, true, FRAME), (false, None));

        let frame = effects.frame(now, true, cursor(80.0)).unwrap();
        assert_eq!(frame.previous_cursor[0], 0.0);
        assert_eq!(frame.cursor[0], 80.0);
        assert_eq!(effects.tick(now, true, FRAME), (true, Some(now + FRAME)));
        // Woken by something else before the frame is due.
        assert_eq!(
            effects.tick(now + MS, true, FRAME),
            (false, Some(now + FRAME))
        );

        // Over: one frame to clear the effect, then nothing.
        let end = now + 300 * MS;
        assert_eq!(effects.tick(end, true, FRAME), (true, None));
        assert_eq!(effects.frame(end, true, cursor(80.0)), None);
        assert_eq!(effects.tick(end, true, FRAME), (false, None));
    }

    #[test]
    fn without_focus_or_with_reduced_motion_nothing_animates() {
        let now = Instant::now();
        for (focused, reduced) in [(false, false), (true, true)] {
            let mut effects = Effects::new(&config(reduced), now);
            assert_eq!(effects.frame(now, focused, cursor(0.0)), None);
            assert_eq!(effects.frame(now, focused, cursor(80.0)), None);
            assert_eq!(effects.tick(now, focused, FRAME), (false, None));
        }
    }

    #[test]
    fn a_hidden_cursor_paints_nothing() {
        let now = Instant::now();
        let mut effects = Effects::new(&config(false), now);
        assert_eq!(effects.frame(now, true, None), None);
    }
}
