// The cursor slides from where it was to where it is, slowing down as it arrives.

const DURATION: f32 = 0.12;

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let progress = clamp(fx.cursor_changed / DURATION, 0.0, 1.0);
    let ease = 1.0 - (1.0 - progress) * (1.0 - progress);
    let origin = mix(fx.previous_cursor.xy, fx.cursor.xy, ease);

    let pixel = uv * fx.resolution;
    var alpha = cursor_shape(pixel, origin) * fx.cursor_opacity;
    // A block cursor is already drawn in its cell, with its character.
    if fx.cursor_style == 0.0 {
        alpha *= 1.0 - in_rect(pixel, fx.cursor.xy, fx.cursor.zw);
    }
    return vec4<f32>(fx.cursor_color.rgb * alpha, alpha);
}
