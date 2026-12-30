use super::*;

#[test]
fn the_wheel_steps_the_font_up_and_down() {
    let mut accumulator = 0.0;
    let line = |lines| MouseScrollDelta::LineDelta(0.0, lines);
    assert_eq!(font_wheel_steps(line(1.0), &mut accumulator, 20.0), 1);
    assert_eq!(font_wheel_steps(line(2.0), &mut accumulator, 20.0), 2);
    assert_eq!(accumulator, 0.0);
    assert_eq!(font_wheel_steps(line(-1.0), &mut accumulator, 20.0), -1);
    let pixels = MouseScrollDelta::PixelDelta(PhysicalPosition::new(0.0, -40.0));
    assert_eq!(font_wheel_steps(pixels, &mut accumulator, 20.0), -2);
}

#[test]
fn wheel_pixels_add_up_to_a_step_per_cell_height() {
    let mut accumulator = 0.0;
    let pixels = MouseScrollDelta::PixelDelta(PhysicalPosition::new(0.0, 15.0));
    assert_eq!(font_wheel_steps(pixels, &mut accumulator, 20.0), 0);
    assert_eq!(font_wheel_steps(pixels, &mut accumulator, 20.0), 1);
    assert!((accumulator - 0.5).abs() < 1e-9);
}

#[test]
fn only_the_wheel_with_the_font_modifier_changes_the_font() {
    let linux = Platform::Linux;
    assert!(wheel_changes_font(ModifiersState::CONTROL, linux));
    assert!(wheel_changes_font(
        ModifiersState::CONTROL | ModifiersState::SHIFT,
        linux
    ));
    assert!(wheel_changes_font(ModifiersState::SUPER, Platform::Mac));
    assert!(!wheel_changes_font(ModifiersState::CONTROL, Platform::Mac));
    // Otherwise the wheel goes to the pane.
    for platform in [Platform::Linux, Platform::Mac] {
        assert!(!wheel_changes_font(ModifiersState::empty(), platform));
        assert!(!wheel_changes_font(ModifiersState::SHIFT, platform));
        assert!(!wheel_changes_font(ModifiersState::ALT, platform));
    }
}

#[test]
fn a_release_is_outside_the_window_only_past_an_edge() {
    let size = PhysicalSize::new(800, 600);
    for (x, y) in [(0.0, 0.0), (400.0, 300.0), (799.5, 599.5)] {
        assert!(
            !outside_window(PhysicalPosition::new(x, y), size),
            "{x} {y}"
        );
    }
    for (x, y) in [(-1.0, 300.0), (400.0, -0.5), (800.0, 300.0), (400.0, 600.0)] {
        assert!(outside_window(PhysicalPosition::new(x, y), size), "{x} {y}");
    }
}
