// Manga style bolts bursting out of the cursor at each key.

const DURATION: f32 = 0.4;
const BOLTS: i32 = 7;
const TAU: f32 = 6.2831853;

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let progress = clamp(fx.last_key / DURATION, 0.0, 1.0);
    let pixel = uv * fx.resolution;
    let offset = pixel - fx.cursor.xy - fx.cursor.zw * 0.5;
    // Constant for one key, another burst at the next one.
    let seed = floor((fx.time - fx.last_key) * 10.0) % 997.0;
    let reach = fx.cursor.w * 6.0;
    var core = 0.0;
    var glow = 0.0;
    for (var i = 0; i < BOLTS; i++) {
        let bolt = seed * 13.0 + f32(i);
        let angle = (f32(i) + hash(bolt)) * TAU / f32(BOLTS);
        let direction = vec2<f32>(cos(angle), sin(angle));
        let size = reach * mix(0.5, 1.0, hash(bolt + 0.5));
        let head = size * (1.0 - (1.0 - progress) * (1.0 - progress));
        let tail = size * progress * progress;
        let along = dot(offset, direction);
        let across = dot(offset, vec2<f32>(-direction.y, direction.x));
        let bend = jagged(along / (fx.cursor.z * 1.5), bolt) * fx.cursor.z * 0.6;
        let beyond = max(max(tail - along, along - head), 0.0);
        let distance = length(vec2<f32>(across - bend, beyond));
        let width = 1.8 * (1.0 - clamp(along / size, 0.0, 1.0)) + 0.4;
        core = max(core, clamp(width - distance + 0.5, 0.0, 1.0));
        let halo = pow(max(1.0 - distance / (width * 5.0), 0.0), 2.0);
        glow = max(glow, halo * step(beyond, 0.0));
    }
    // The cursor itself stays as it is drawn.
    let inside = step(fx.cursor.xy, pixel) * step(pixel, fx.cursor.xy + fx.cursor.zw);
    let alpha = max(core, glow * 0.4) * (1.0 - progress * progress) * (1.0 - inside.x * inside.y);
    // A white hot center in a halo of the cursor color.
    let color = mix(fx.cursor_color.rgb, vec3<f32>(1.0), core * 0.7);
    return vec4<f32>(color * alpha, alpha);
}
