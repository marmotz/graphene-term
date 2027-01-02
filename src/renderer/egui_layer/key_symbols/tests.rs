use super::strokes;
use crate::input::shown_keys::Symbol;

const SYMBOLS: [Symbol; 18] = [
    Symbol::Up,
    Symbol::Down,
    Symbol::Left,
    Symbol::Right,
    Symbol::Enter,
    Symbol::Tab,
    Symbol::Backspace,
    Symbol::Delete,
    Symbol::Escape,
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
