use super::*;

#[test]
fn indexed_table_contains_cube_and_grays() {
    let p = Palette::default();
    assert_eq!(p.indexed[16], Rgb { r: 0, g: 0, b: 0 });
    assert_eq!(
        p.indexed[231],
        Rgb {
            r: 255,
            g: 255,
            b: 255
        }
    );
    assert_eq!(p.indexed[196], Rgb { r: 255, g: 0, b: 0 });
    assert_eq!(p.indexed[232], Rgb { r: 8, g: 8, b: 8 });
    assert_eq!(
        p.indexed[255],
        Rgb {
            r: 238,
            g: 238,
            b: 238
        }
    );
}

#[test]
fn resolve_spec_and_named() {
    let p = Palette::default();
    let o = Colors::default();
    let spec = Rgb { r: 1, g: 2, b: 3 };
    assert_eq!(p.resolve(Color::Spec(spec), &o), spec);
    assert_eq!(p.resolve(Color::Named(NamedColor::Red), &o), p.indexed[1]);
    assert_eq!(
        p.resolve(Color::Named(NamedColor::Foreground), &o),
        p.foreground
    );
    assert_eq!(
        p.resolve(Color::Named(NamedColor::Background), &o),
        p.background
    );
}

#[test]
fn resolve_honors_overrides() {
    let p = Palette::default();
    let mut o = Colors::default();
    let custom = Rgb { r: 9, g: 9, b: 9 };
    o[NamedColor::Foreground] = Some(custom);
    o[42] = Some(custom);
    assert_eq!(p.resolve(Color::Named(NamedColor::Foreground), &o), custom);
    assert_eq!(p.resolve(Color::Indexed(42), &o), custom);
}

#[test]
fn by_index_covers_special_colors() {
    let p = Palette::default();
    assert_eq!(p.by_index(3), p.indexed[3]);
    assert_eq!(p.by_index(NamedColor::Foreground as usize), p.foreground);
    assert_eq!(p.by_index(NamedColor::Background as usize), p.background);
    assert_eq!(p.by_index(NamedColor::Cursor as usize), p.cursor);
}

#[test]
fn inverse_swaps_and_hidden_masks() {
    let p = Palette::default();
    let o = Colors::default();
    let fg = Color::Named(NamedColor::Foreground);
    let bg = Color::Named(NamedColor::Background);

    let (f, b) = p.cell_colors(fg, bg, Flags::INVERSE, &o);
    assert_eq!((f, b), (p.background, p.foreground));

    let (f, b) = p.cell_colors(fg, bg, Flags::HIDDEN, &o);
    assert_eq!(f, b);
}

#[test]
fn dim_darkens_foreground() {
    let p = Palette::default();
    let o = Colors::default();
    let white = Color::Spec(Rgb {
        r: 200,
        g: 100,
        b: 0,
    });
    let (f, _) = p.cell_colors(white, Color::Named(NamedColor::Background), Flags::DIM, &o);
    assert_eq!(
        f,
        Rgb {
            r: 132,
            g: 66,
            b: 0
        }
    );
}
