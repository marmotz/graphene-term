use super::*;

const AREA: [f32; 4] = [0.0, 0.0, 800.0, 600.0];
const FIRST: [f32; 4] = [10.0, 10.0, 8.0, 16.0];
const SECOND: [f32; 4] = [90.0, 10.0, 8.0, 16.0];
const MS: Duration = Duration::from_millis(1);

fn glide() -> Animation {
    Animation::of(BuiltinEffect::Glide).unwrap()
}

#[test]
fn nothing_runs_before_the_cursor_moves() {
    let now = Instant::now();
    let mut clock = EffectClock::new(now);
    assert_eq!(clock.cursor(), None);
    clock.observe(now, AREA, FIRST, true);
    clock.observe(now + MS, AREA, FIRST, true);
    assert!(!clock.running(now + MS, glide()));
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
    assert!(clock.running(now + 119 * MS, glide()));
    assert!(!clock.running(now + 120 * MS, glide()));
    // Drawn again at the same place, the movement keeps its age.
    clock.observe(now + 100 * MS, AREA, SECOND, true);
    assert_eq!(clock.cursor(), Some((SECOND, FIRST)));
    assert_eq!(clock.ages(now + 100 * MS), (0.1, 0.1, NEVER));
}

#[test]
fn without_animation_the_cursor_just_appears() {
    let now = Instant::now();
    let mut clock = EffectClock::new(now);
    clock.observe(now, AREA, FIRST, true);
    clock.typed(now);
    clock.observe(now, AREA, SECOND, false);
    assert!(!clock.running(now, glide()));
    assert_eq!(clock.cursor(), Some((SECOND, SECOND)));
    assert_eq!(clock.ages(now).2, NEVER);
}

#[test]
fn another_pane_is_not_a_movement() {
    let now = Instant::now();
    let mut clock = EffectClock::new(now);
    clock.observe(now, AREA, FIRST, true);
    clock.observe(now, [800.0, 0.0, 800.0, 600.0], SECOND, true);
    assert!(!clock.running(now, glide()));
}

#[test]
fn a_blink_fades_the_cursor_out_then_in() {
    let now = Instant::now();
    let fade = Animation::of(BuiltinEffect::Fade).unwrap();
    let mut clock = EffectClock::new(now);
    clock.blink(now, true, true);
    assert_eq!(clock.opacity(now, fade), 1.0);
    assert!(!clock.running(now, fade));

    clock.blink(now, false, true);
    assert_eq!(clock.opacity(now, fade), 1.0);
    assert_eq!(clock.opacity(now + 200 * MS, fade), 0.5);
    assert_eq!(clock.opacity(now + 450 * MS, fade), 0.0);
    assert!(clock.running(now + 399 * MS, fade));
    assert!(!clock.running(now + 400 * MS, fade));

    clock.blink(now + 500 * MS, true, true);
    assert_eq!(clock.opacity(now + 700 * MS, fade), 0.5);
    // An effect without a fade follows the phase at once.
    assert_eq!(clock.opacity(now + 500 * MS, glide()), 1.0);
}

#[test]
fn typing_shows_the_cursor_at_once() {
    let now = Instant::now();
    let fade = Animation::of(BuiltinEffect::Fade).unwrap();
    let mut clock = EffectClock::new(now);
    clock.blink(now, false, true);
    clock.typed(now);
    clock.blink(now, true, true);
    assert_eq!(clock.opacity(now, fade), 1.0);
    assert!(!clock.running(now, fade));
}

#[test]
fn only_delivered_effects_animate() {
    assert_eq!(Animation::of(BuiltinEffect::Crt), None);
}
