// An old cathode ray tube: a slightly curved screen, color channels bleeding into each
// other, scanlines and darker corners. Nothing moves.

// How far the corners are pulled out.
const CURVATURE: f32 = 0.012;
// What is left of one row of pixels out of 3.
const SCANLINE: f32 = 0.6;
// How much the corners are darkened.
const VIGNETTE: f32 = 0.25;

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let from_center = uv * 2.0 - 1.0;
    let squared = from_center * from_center;
    let bent = from_center * (1.0 + CURVATURE * squared.yx) * 0.5 + 0.5;
    let beside = vec2<f32>(1.0 / fx.resolution.x, 0.0);
    let here = sample_scene(bent);
    var color = vec3<f32>(
        mix(here.r, sample_scene(bent - beside).r, 0.4),
        here.g,
        mix(here.b, sample_scene(bent + beside).b, 0.4),
    );
    if u32(uv.y * fx.resolution.y) % 3u == 0u {
        color *= SCANLINE;
    }
    color *= 1.0 - VIGNETTE * squared.x * squared.y - 0.5 * VIGNETTE * dot(squared, squared);
    // Past the curved edge, the bezel.
    if any(bent < vec2<f32>(0.0)) || any(bent > vec2<f32>(1.0)) {
        color = vec3<f32>(0.0);
    }
    return vec4<f32>(color, here.a);
}
