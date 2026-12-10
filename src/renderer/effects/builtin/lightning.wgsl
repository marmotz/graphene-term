// Bolts running along the outline of the live block at each key.

const DURATION: f32 = 0.4;

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let progress = clamp(fx.last_key / DURATION, 0.0, 1.0);
    let pixel = uv * fx.resolution;
    let amplitude = fx.cursor.z * 0.6;
    // Inside the block, so a block as large as the pane keeps its bolts in view.
    let half_size = max(fx.block.zw * 0.5 - vec2<f32>(amplitude), vec2<f32>(0.0));
    let away = abs(pixel - fx.block.xy - fx.block.zw * 0.5) - half_size;
    let outline = length(max(away, vec2<f32>(0.0))) + min(max(away.x, away.y), 0.0);
    // Another shape for each key, and every 50 ms while it fades.
    let seed = (floor((fx.time - fx.last_key) * 10.0) + floor(fx.last_key * 20.0) * 31.0) % 997.0;
    // Runs along both the horizontal and the vertical edges.
    let along = (pixel.x + pixel.y) / (fx.cursor.z * 1.5);
    var core = 0.0;
    var glow = 0.0;
    for (var i = 0; i < 2; i++) {
        let bolt = seed + f32(i) * 53.0;
        let bend = jagged(along, bolt) * amplitude + jagged(along * 3.0, bolt + 7.0) * amplitude * 0.3;
        let distance = abs(outline - bend);
        core = max(core, clamp(1.5 - distance, 0.0, 1.0));
        // The halo ends: no veil over the rest of the pane.
        glow = max(glow, pow(max(1.0 - distance / 10.0, 0.0), 2.0));
    }
    let alpha = max(core, glow * 0.4) * (1.0 - progress * progress) * step(fx.last_key, DURATION);
    let color = mix(fx.cursor_color.rgb, vec3<f32>(1.0), core * 0.7);
    return vec4<f32>(color * alpha, alpha);
}
