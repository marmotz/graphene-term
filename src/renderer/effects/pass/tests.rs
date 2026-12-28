use super::*;

#[test]
fn the_uniform_is_relative_to_the_zone() {
    let frame = EffectFrame {
        zone: Rect::from_size(100, 100),
        cursor: [60.0, 70.0, 8.0, 16.0],
        previous_cursor: [52.0, 70.0, 8.0, 16.0],
        color: [1.0; 4],
        block: [50.0, 20.0, 100.0, 100.0],
        shape: CursorShape::Underline,
        opacity: 0.5,
        time: 2.0,
        cursor_changed: 0.5,
        last_key: 1.5,
    };
    let uniform = Uniform::new(&frame, [50, 20, 200, 300]);
    assert_eq!(uniform.resolution, [200.0, 300.0]);
    assert_eq!(uniform.cursor, [10.0, 50.0, 8.0, 16.0]);
    assert_eq!(uniform.previous_cursor, [2.0, 50.0, 8.0, 16.0]);
    assert_eq!(uniform.block, [0.0, 0.0, 100.0, 100.0]);
    assert_eq!(uniform.cursor_style, 2.0);
    assert_eq!(uniform.cursor_opacity, 0.5);
    // The layout of the WGSL struct.
    assert_eq!(size_of::<Uniform>(), 96);
}
