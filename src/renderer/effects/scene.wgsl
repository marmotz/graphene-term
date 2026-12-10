
// Window effects only: the scene they read.
@group(0) @binding(1) var scene_texture: texture_2d<f32>;
@group(0) @binding(2) var scene_sampler: sampler;

// Color of the scene at `uv` of the painted zone, the edges of the zone beyond it.
fn sample_scene(uv: vec2<f32>) -> vec4<f32> {
    let pixel = zone_origin + clamp(uv * fx.resolution, vec2<f32>(0.5), fx.resolution - 0.5);
    let size = vec2<f32>(textureDimensions(scene_texture));
    return textureSampleLevel(scene_texture, scene_sampler, pixel / size, 0.0);
}
