use super::{size, strokes};
use crate::input::shown_keys::Symbol;

const SYMBOLS: [Symbol; 17] = [
    Symbol::Up,
    Symbol::Down,
    Symbol::Left,
    Symbol::Right,
    Symbol::Enter,
    Symbol::Tab,
    Symbol::Backspace,
    Symbol::Delete,
    Symbol::PageUp,
    Symbol::PageDown,
    Symbol::Home,
    Symbol::End,
    Symbol::Space,
    Symbol::Shift,
    Symbol::Control,
    Symbol::Option,
    Symbol::Command,
];

#[test]
fn every_symbol_is_drawn_inside_its_square_and_differs_from_the_others() {
    let mut drawn = Vec::new();
    for symbol in SYMBOLS {
        let strokes = strokes(symbol);
        assert!(!strokes.is_empty(), "{symbol:?}");
        for &(x, y) in strokes.iter().flatten() {
            assert!((0.0..=1.0).contains(&x), "{symbol:?} x {x}");
            assert!((0.0..=1.0).contains(&y), "{symbol:?} y {y}");
        }
        assert!(!drawn.contains(&strokes), "{symbol:?}");
        drawn.push(strokes);
    }
}

#[test]
fn the_page_keys_are_drawn_larger_with_their_parts_apart() {
    for symbol in [Symbol::PageUp, Symbol::PageDown] {
        assert!(size(symbol) > size(Symbol::Up));
        // The head and the two bars, from top to bottom.
        let mut parts: Vec<(f32, f32)> = strokes(symbol)[1..]
            .iter()
            .map(|stroke| {
                stroke
                    .iter()
                    .fold((1.0_f32, 0.0_f32), |(top, bottom), &(_, y)| {
                        (top.min(y), bottom.max(y))
                    })
            })
            .collect();
        parts.sort_by(|a, b| a.0.total_cmp(&b.0));
        for pair in parts.windows(2) {
            assert!(pair[1].0 - pair[0].1 >= 0.2, "{symbol:?}");
        }
    }
}
