// Shape of the cursor in a cell, as the terminal draws it.

// Whether `pixel` is in the rectangle at `origin` of `size`: 1 or 0.
fn in_rect(pixel: vec2<f32>, origin: vec2<f32>, size: vec2<f32>) -> f32 {
    let inside = step(origin, pixel) * step(pixel, origin + size);
    return inside.x * inside.y;
}

// Whether `pixel` is on the cursor drawn in the cell at `origin`.
fn cursor_shape(pixel: vec2<f32>, origin: vec2<f32>) -> f32 {
    let cell = fx.cursor.zw;
    let beam = max(round(cell.x / 8.0), 2.0);
    let full = in_rect(pixel, origin, cell);
    if fx.cursor_style == 1.0 {
        return in_rect(pixel, origin, vec2<f32>(beam, cell.y));
    }
    if fx.cursor_style == 2.0 {
        return in_rect(pixel, origin + vec2<f32>(0.0, cell.y - beam), vec2<f32>(cell.x, beam));
    }
    if fx.cursor_style == 3.0 {
        let line = max(round(cell.y / 16.0), 1.0);
        return full * (1.0 - in_rect(pixel, origin + line, cell - 2.0 * line));
    }
    return full;
}

