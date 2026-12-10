// The cursor fades out and in with its blink.

fn effect(uv: vec2<f32>) -> vec4<f32> {
    // A block cursor is faded in the colors of its cell, which keeps its character.
    if fx.cursor_style == 0.0 {
        return vec4<f32>(0.0);
    }
    let alpha = cursor_shape(uv * fx.resolution, fx.cursor.xy) * fx.cursor_opacity;
    return vec4<f32>(fx.cursor_color.rgb * alpha, alpha);
}
