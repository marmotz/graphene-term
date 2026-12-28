use super::*;

fn colors() -> ProgressColors {
    ProgressColors {
        normal: Rgb { r: 0, g: 0, b: 255 },
        error: Rgb { r: 255, g: 0, b: 0 },
        paused: Rgb {
            r: 255,
            g: 255,
            b: 0,
        },
        track: Rgb {
            r: 128,
            g: 128,
            b: 128,
        },
    }
}

fn shown(state: ProgressState, value: u8) -> Shown {
    Shown { state, value }
}

#[test]
fn the_track_spans_the_bottom_of_the_tile() {
    let bar = dock_bar(100.0, 200.0, shown(ProgressState::Normal, 0), &colors());
    assert_eq!(
        bar.track,
        Frame {
            x: 12.0,
            y: 16.0,
            width: 76.0,
            height: 20.0,
        }
    );
    assert_eq!(bar.radius, 10.0);
    assert_eq!(
        bar.track_fill,
        Fill {
            rgb: colors().track,
            alpha: TRACK_OPACITY,
        }
    );
}

#[test]
fn the_bar_fills_the_track_up_to_the_value() {
    for (value, width) in [(0, 0.0), (25, 19.0), (100, 76.0), (200, 76.0)] {
        let bar = dock_bar(100.0, 100.0, shown(ProgressState::Normal, value), &colors());
        assert_eq!(bar.bar.x, bar.track.x, "{value}");
        assert_eq!(bar.bar.y, bar.track.y, "{value}");
        assert_eq!(bar.bar.height, bar.track.height, "{value}");
        assert!((bar.bar.width - width).abs() < 1e-9, "{value}");
    }
}

#[test]
fn errors_and_pauses_show_their_value_in_their_color() {
    let error = dock_bar(100.0, 100.0, shown(ProgressState::Error, 50), &colors());
    assert_eq!(
        error.bar_fill,
        Fill {
            rgb: colors().error,
            alpha: 1.0
        }
    );
    assert!((error.bar.width - 38.0).abs() < 1e-9);
    let paused = dock_bar(100.0, 100.0, shown(ProgressState::Paused, 50), &colors());
    assert_eq!(
        paused.bar_fill,
        Fill {
            rgb: colors().paused,
            alpha: 1.0
        }
    );
    let normal = dock_bar(100.0, 100.0, shown(ProgressState::Normal, 50), &colors());
    assert_eq!(
        normal.bar_fill,
        Fill {
            rgb: colors().normal,
            alpha: 1.0
        }
    );
}

#[test]
fn an_indeterminate_progress_is_a_full_dimmed_bar() {
    let bar = dock_bar(
        100.0,
        100.0,
        shown(ProgressState::Indeterminate, 0),
        &colors(),
    );
    assert_eq!(bar.bar, bar.track);
    assert_eq!(
        bar.bar_fill,
        Fill {
            rgb: colors().normal,
            alpha: INDETERMINATE_OPACITY,
        }
    );
}

#[test]
fn fill_components_are_fractions() {
    let fill = Fill {
        rgb: Rgb {
            r: 255,
            g: 0,
            b: 51,
        },
        alpha: 0.5,
    };
    assert_eq!(fill.components(), [1.0, 0.0, 0.2, 0.5]);
}
