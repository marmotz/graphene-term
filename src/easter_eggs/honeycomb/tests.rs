use super::*;

const COLOR: [f32; 4] = [0.2, 0.4, 0.6, 1.0];

fn area() -> Rect {
    Rect {
        x: 10.0,
        y: 20.0,
        width: 400.0,
        height: 300.0,
    }
}

#[test]
fn the_phases_add_up_to_the_duration() {
    assert_eq!(WAVE + HOLD + FADE_OUT, DURATION);
}

#[test]
fn whole_hexagons_pave_the_area() {
    let started = Instant::now();
    let honeycomb = Honeycomb::new(started, area());
    let rects = honeycomb.rects(started + WAVE, 1.0, COLOR);
    // 41.57 px wide: 9 columns plus the half width of the shifted rows. Rows every
    // 36 px, 48 px high: 8 rows.
    assert_eq!(rects.len(), 9 * 8);
    assert_eq!(rects[0].size, [3.0_f32.sqrt() * 24.0, 48.0]);
    let area = area();
    let hexagon = RectInstance::new([0.0; 2], [1.0; 2], COLOR)
        .hexagon(1.0)
        .shape;
    for rect in &rects {
        assert_eq!(rect.shape, hexagon);
        assert!(rect.position[0] >= area.x && rect.position[1] >= area.y);
        assert!(rect.position[0] + rect.size[0] <= area.x + area.width + 0.01);
        assert!(rect.position[1] + rect.size[1] <= area.y + area.height + 0.01);
    }
    // At twice the scale, hexagons twice as large: fewer of them.
    assert_eq!(honeycomb.rects(started + WAVE, 2.0, COLOR).len(), 4 * 3);
}

#[test]
fn an_area_too_small_for_a_hexagon_shows_none() {
    let started = Instant::now();
    let small = Rect {
        width: 30.0,
        ..area()
    };
    assert!(
        Honeycomb::new(started, small)
            .rects(started, 1.0, COLOR)
            .is_empty()
    );
}

#[test]
fn hexagons_are_invisible_at_the_start_and_the_end() {
    let started = Instant::now();
    let honeycomb = Honeycomb::new(started, area());
    let alphas = |at: Duration| -> Vec<f32> {
        honeycomb
            .rects(started + at, 1.0, COLOR)
            .iter()
            .map(|rect| rect.color[3])
            .collect()
    };
    assert!(alphas(Duration::ZERO).iter().all(|&a| a == 0.0));
    // Once the wave is over, all shown in full.
    assert!(alphas(WAVE).iter().all(|&a| a == 1.0));
    assert!(alphas(WAVE + HOLD).iter().all(|&a| a == 1.0));
    // Halfway into the wave, the center ones are shown, the far ones not yet.
    let half = alphas(WAVE / 2);
    assert!(half.contains(&1.0));
    assert!(half.contains(&0.0));
    // Fading out together.
    let fading = alphas(WAVE + HOLD + FADE_OUT / 2);
    assert!(fading.iter().all(|&a| (a - 0.5).abs() < 0.01));
    let last = alphas(DURATION - Duration::from_millis(1));
    assert!(last.iter().all(|&a| a < 0.01));
    assert!(alphas(DURATION).is_empty());
}

#[test]
fn deadline_runs_until_the_end() {
    let started = Instant::now();
    let honeycomb = Honeycomb::new(started, area());
    assert_eq!(honeycomb.deadline(started), Some(started + FRAME));
    let late = started + DURATION - Duration::from_millis(1);
    assert_eq!(honeycomb.deadline(late), Some(late + FRAME));
    assert_eq!(honeycomb.deadline(started + DURATION), None);
}
