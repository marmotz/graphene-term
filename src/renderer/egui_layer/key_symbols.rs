//! The symbols of the keys shown in presentation mode, drawn as strokes so that they
//! look the same whatever fonts the system has.

use std::f32::consts::{PI, TAU};

use crate::input::shown_keys::Symbol;

/// Points of a stroke, in a square going from `(0, 0)` at the top left to `(1, 1)`.
pub(super) type Stroke = Vec<(f32, f32)>;

/// An arc of `radius` around `centre`, from `from` to `to` radians, clockwise on screen.
fn arc(centre: (f32, f32), radius: f32, from: f32, to: f32) -> Stroke {
    const STEPS: u8 = 12;
    (0..=STEPS)
        .map(|step| {
            let angle = from + (to - from) * f32::from(step) / f32::from(STEPS);
            (
                centre.0 + radius * angle.cos(),
                centre.1 + radius * angle.sin(),
            )
        })
        .collect()
}

/// The strokes of `symbol`.
pub(super) fn strokes(symbol: Symbol) -> Vec<Stroke> {
    match symbol {
        Symbol::Up => vec![
            vec![(0.5, 0.95), (0.5, 0.08)],
            vec![(0.18, 0.4), (0.5, 0.08), (0.82, 0.4)],
        ],
        Symbol::Down => vec![
            vec![(0.5, 0.05), (0.5, 0.92)],
            vec![(0.18, 0.6), (0.5, 0.92), (0.82, 0.6)],
        ],
        Symbol::Left => vec![
            vec![(0.95, 0.5), (0.08, 0.5)],
            vec![(0.4, 0.18), (0.08, 0.5), (0.4, 0.82)],
        ],
        Symbol::Right => vec![
            vec![(0.05, 0.5), (0.92, 0.5)],
            vec![(0.6, 0.18), (0.92, 0.5), (0.6, 0.82)],
        ],
        Symbol::Enter => vec![
            vec![(0.92, 0.15), (0.92, 0.62), (0.1, 0.62)],
            vec![(0.36, 0.36), (0.1, 0.62), (0.36, 0.88)],
        ],
        Symbol::Tab => vec![
            vec![(0.04, 0.5), (0.8, 0.5)],
            vec![(0.52, 0.22), (0.8, 0.5), (0.52, 0.78)],
            vec![(0.96, 0.18), (0.96, 0.82)],
        ],
        Symbol::Backspace | Symbol::Delete => {
            let mut strokes = vec![
                vec![
                    (0.02, 0.5),
                    (0.3, 0.18),
                    (0.98, 0.18),
                    (0.98, 0.82),
                    (0.3, 0.82),
                    (0.02, 0.5),
                ],
                vec![(0.46, 0.34), (0.76, 0.66)],
                vec![(0.76, 0.34), (0.46, 0.66)],
            ];
            if symbol == Symbol::Delete {
                // Forward delete points the other way.
                for point in strokes.iter_mut().flatten() {
                    point.0 = 1.0 - point.0;
                }
            }
            strokes
        }
        Symbol::Escape => vec![
            arc(
                (0.55, 0.55),
                0.38,
                -0.75 * PI + 0.35,
                -0.75 * PI + TAU - 0.35,
            ),
            vec![(0.55, 0.55), (0.08, 0.08)],
            vec![(0.08, 0.4), (0.08, 0.08), (0.4, 0.08)],
        ],
        Symbol::PageUp => vec![
            vec![(0.5, 0.95), (0.5, 0.08)],
            vec![(0.2, 0.38), (0.5, 0.08), (0.8, 0.38)],
            vec![(0.26, 0.54), (0.74, 0.54)],
            vec![(0.26, 0.72), (0.74, 0.72)],
        ],
        Symbol::PageDown => vec![
            vec![(0.5, 0.05), (0.5, 0.92)],
            vec![(0.2, 0.62), (0.5, 0.92), (0.8, 0.62)],
            vec![(0.26, 0.28), (0.74, 0.28)],
            vec![(0.26, 0.46), (0.74, 0.46)],
        ],
        Symbol::Home => vec![
            vec![(0.9, 0.9), (0.14, 0.14)],
            vec![(0.14, 0.58), (0.14, 0.14), (0.58, 0.14)],
        ],
        Symbol::End => vec![
            vec![(0.1, 0.1), (0.86, 0.86)],
            vec![(0.86, 0.42), (0.86, 0.86), (0.42, 0.86)],
        ],
        Symbol::Space => vec![vec![(0.04, 0.46), (0.04, 0.68), (0.96, 0.68), (0.96, 0.46)]],
        Symbol::Shift => vec![vec![
            (0.5, 0.06),
            (0.95, 0.52),
            (0.7, 0.52),
            (0.7, 0.92),
            (0.3, 0.92),
            (0.3, 0.52),
            (0.05, 0.52),
            (0.5, 0.06),
        ]],
        Symbol::Control => vec![vec![(0.18, 0.45), (0.5, 0.12), (0.82, 0.45)]],
        Symbol::Option => vec![
            vec![(0.04, 0.22), (0.32, 0.22), (0.66, 0.8), (0.96, 0.8)],
            vec![(0.62, 0.22), (0.96, 0.22)],
        ],
        Symbol::Command => vec![command()],
    }
}

/// The looped square of the `Command` key: a square whose corners end in loops.
fn command() -> Stroke {
    let (low, high, radius) = (0.34, 0.66, 0.15);
    let (near, far) = (low - radius, high + radius);
    let mut outline = vec![(low, low), (high, low), (high, near + radius)];
    outline.extend(arc((far, near), radius, PI, PI + 0.75 * TAU));
    outline.push((high, high));
    outline.extend(arc((far, far), radius, -0.5 * PI, -0.5 * PI + 0.75 * TAU));
    outline.push((low, high));
    outline.extend(arc((near, far), radius, 0.0, 0.75 * TAU));
    outline.push((low, low));
    outline.extend(arc((near, near), radius, 0.5 * PI, 0.5 * PI + 0.75 * TAU));
    outline
}

#[cfg(test)]
mod tests;
