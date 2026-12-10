// A capsule from where the cursor was to where it is, fading while its tail catches up.

const DURATION: f32 = 0.25;
const OPACITY: f32 = 0.6;

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let progress = clamp(fx.cursor_changed / DURATION, 0.0, 1.0);
    let ease = 1.0 - (1.0 - progress) * (1.0 - progress);
    let head = fx.cursor.xy + fx.cursor.zw * 0.5;
    let start = fx.previous_cursor.xy + fx.previous_cursor.zw * 0.5;
    let tail = mix(start, head, ease);

    let pixel = uv * fx.resolution;
    let segment = head - tail;
    let along = clamp(dot(pixel - tail, segment) / max(dot(segment, segment), 0.0001), 0.0, 1.0);
    let radius = min(fx.cursor.z, fx.cursor.w) * 0.5;
    // Thinner and fainter towards the tail.
    let distance = length(pixel - tail - segment * along) - radius * mix(0.3, 1.0, along);
    let coverage = clamp(0.5 - distance, 0.0, 1.0);
    // The cursor itself stays as it is drawn.
    let inside = step(fx.cursor.xy, pixel) * step(pixel, fx.cursor.xy + fx.cursor.zw);
    let alpha = coverage * (1.0 - inside.x * inside.y) * (1.0 - progress) * OPACITY * mix(0.2, 1.0, along);
    return vec4<f32>(fx.cursor_color.rgb * alpha, alpha);
}
