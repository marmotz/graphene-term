// Shape of the cursor in a cell, as the terminal draws it.

// Whether `pixel` is in the rectangle at `origin` of `size`: 1 or 0.
fn in_rect(pixel: vec2<f32>, origin: vec2<f32>, size: vec2<f32>) -> f32 {
    let inside = step(origin, pixel) * step(pixel, origin + size);
    return inside.x * inside.y;
}

// Box of the cursor in its cell: offset and size.
fn cursor_box() -> vec4<f32> {
    let cell = fx.cursor.zw;
    let beam = max(round(cell.x / 8.0), 2.0);
    if fx.cursor_style == 1.0 {
        return vec4<f32>(0.0, 0.0, beam, cell.y);
    }
    if fx.cursor_style == 2.0 {
        return vec4<f32>(0.0, cell.y - beam, cell.x, beam);
    }
    return vec4<f32>(0.0, 0.0, cell);
}

// Whether `pixel` is on the cursor drawn in the cell at `origin`.
fn cursor_shape(pixel: vec2<f32>, origin: vec2<f32>) -> f32 {
    let cell = fx.cursor.zw;
    let full = in_rect(pixel, origin, cell);
    if fx.cursor_style == 3.0 {
        let line = max(round(cell.y / 16.0), 1.0);
        return full * (1.0 - in_rect(pixel, origin + line, cell - 2.0 * line));
    }
    let shape = cursor_box();
    return in_rect(pixel, origin + shape.xy, shape.zw);
}

