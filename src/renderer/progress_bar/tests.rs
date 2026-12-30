use super::*;
use crate::terminal::progress::ProgressState;
use alacritty_terminal::vte::ansi::Rgb;

const RECT: Rect = Rect {
    x: 10.0,
    y: 40.0,
    width: 200.0,
    height: 2.0,
};

fn colors() -> ProgressColors {
    let gray = |v| Rgb { r: v, g: v, b: v };
    ProgressColors {
        normal: gray(10),
        error: gray(20),
        paused: gray(30),
        track: gray(255),
    }
}

fn view(state: ProgressState, value: u8) -> ProgressView {
    ProgressView {
        state,
        value,
        offset: 0.5,
    }
}

#[test]
fn track_covers_the_band_translucently() {
    let track = progress_rects(RECT, view(ProgressState::Normal, 50), &colors(), false)[0];
    assert_eq!(track.position, [10.0, 40.0]);
    assert_eq!(track.size, [200.0, 2.0]);
    assert_eq!(track.color, [1.0, 1.0, 1.0, PROGRESS_TRACK_OPACITY]);
}

/// Left edge and width of each piece of the fill, and their color checked.
fn pieces(state: ProgressState, value: u8, color: u8) -> Vec<(f32, f32)> {
    let color = gpu_color(
        Rgb {
            r: color,
            g: color,
            b: color,
        },
        false,
    );
    progress_rects(RECT, view(state, value), &colors(), false)[1..]
        .iter()
        .map(|piece| {
            assert_eq!(piece.color, color);
            assert_eq!([piece.position[1], piece.size[1]], [40.0, 2.0]);
            (piece.position[0], piece.size[0])
        })
        .collect()
}

#[test]
fn bar_fills_up_to_the_value_in_the_state_color() {
    assert_eq!(pieces(ProgressState::Normal, 50, 10), [(10.0, 100.0)]);
}

#[test]
fn error_fill_is_dashed() {
    // Dashes of 8 pixels, gaps of 4, the last one cut at the end of the fill.
    assert_eq!(
        pieces(ProgressState::Error, 15, 20),
        [(10.0, 8.0), (22.0, 8.0), (34.0, 6.0)]
    );
}

#[test]
fn paused_fill_has_two_notches_near_its_end() {
    // Notches of 4 pixels at 94 and 102, 4 pixels apart.
    assert_eq!(
        pieces(ProgressState::Paused, 50, 30),
        [(10.0, 84.0), (98.0, 4.0), (106.0, 4.0)]
    );
}

#[test]
fn indeterminate_bar_is_the_animated_segment_in_the_accent() {
    let bar = progress_rects(
        RECT,
        view(ProgressState::Indeterminate, 0),
        &colors(),
        false,
    )[1];
    assert_eq!(bar.position, [85.0, 40.0]);
    assert_eq!(bar.size, [50.0, 2.0]);
    assert_eq!(bar.color, gpu_color(colors().normal, false));
}
