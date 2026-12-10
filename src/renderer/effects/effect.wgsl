// Common part of every effect, put before its source. An effect defines
// `fn effect(uv: vec2<f32>) -> vec4<f32>`, returning a premultiplied color.
// Rectangles are (x, y, width, height) in pixels of the painted zone: the active pane
// for a cursor effect, the zone of `window_scope` for a window effect.

struct Effect {
    resolution: vec2<f32>,
    // Seconds since the effect was turned on.
    time: f32,
    // Seconds since the cursor last moved.
    cursor_changed: f32,
    cursor: vec4<f32>,
    previous_cursor: vec4<f32>,
    cursor_color: vec4<f32>,
    // Live block of the active pane, the whole zone without one.
    block: vec4<f32>,
    // Seconds since the last key.
    last_key: f32,
    // 1 when animations are turned off.
    reduced_motion: f32,
    // 0 block, 1 beam, 2 underline, 3 hollow block.
    cursor_style: f32,
    // How much of the cursor shows with its blink, from 0 to 1.
    cursor_opacity: f32,
};

@group(0) @binding(0) var<uniform> fx: Effect;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOutput {
    // One triangle covering the zone; uv runs from its top-left corner.
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    var out: VertexOutput;
    out.position = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    out.uv = uv;
    return out;
}

// Top-left corner of the zone in the window, in pixels.
var<private> zone_origin: vec2<f32>;

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    zone_origin = in.position.xy - in.uv * fx.resolution;
    return effect(in.uv);
}
