// A solid shape stretched from where the cursor was to where it is. Its four corners
// travel separately: those leading the move arrive first, those behind drag.

const FAST: f32 = 0.1;
// The duration of the animation, repeated in `state.rs`.
const SLOW: f32 = 0.4;
// Moves of at most this many cells, both ways, leave no trail: typing does not.
const THRESHOLD: f32 = 2.0;

// Distance from `p` to the segment from `a` to `b`.
fn to_edge(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let edge = b - a;
    let along = clamp(dot(p - a, edge) / max(dot(edge, edge), 0.0001), 0.0, 1.0);
    return length(p - a - edge * along);
}

// Whether the horizontal ray from `p` to the right crosses the edge from `a` to `b`.
fn crosses(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> bool {
    if (a.y > p.y) == (b.y > p.y) {
        return false;
    }
    return p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
}

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let moved = round(abs(fx.cursor.xy - fx.previous_cursor.xy) / max(fx.cursor.zw, vec2<f32>(1.0)));
    if fx.cursor_changed >= SLOW || all(moved <= vec2<f32>(THRESHOLD)) {
        return vec4<f32>(0.0);
    }
    let shape = cursor_box();
    let half = shape.zw * 0.5;
    let target_center = fx.cursor.xy + shape.xy + half;
    let travel = fx.cursor.xy - fx.previous_cursor.xy;
    var signs = array<vec2<f32>, 4>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(1.0, -1.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, 1.0),
    );
    // How much each corner is ahead in the direction of the move.
    var ahead: array<f32, 4>;
    var lowest = 1.0;
    var highest = -1.0;
    for (var i = 0u; i < 4u; i++) {
        ahead[i] = dot(normalize(travel), normalize(signs[i] * half));
        lowest = min(lowest, ahead[i]);
        highest = max(highest, ahead[i]);
    }
    var corners: array<vec2<f32>, 4>;
    for (var i = 0u; i < 4u; i++) {
        let rank = (ahead[i] - lowest) / max(highest - lowest, 0.0001);
        let decay = mix(SLOW, FAST, rank);
        let left = exp2(-10.0 * fx.cursor_changed / decay);
        corners[i] = target_center + signs[i] * half - travel * left;
    }

    let pixel = uv * fx.resolution;
    var distance = 1.0e9;
    var inside = false;
    for (var i = 0u; i < 4u; i++) {
        let next = (i + 1u) % 4u;
        distance = min(distance, to_edge(pixel, corners[i], corners[next]));
        if crosses(pixel, corners[i], corners[next]) {
            inside = !inside;
        }
    }
    var coverage = clamp(0.5 - select(distance, -distance, inside), 0.0, 1.0);
    // The cursor itself stays as it is drawn.
    coverage *= 1.0 - in_rect(pixel, fx.cursor.xy + shape.xy, shape.zw);
    return vec4<f32>(fx.cursor_color.rgb * coverage, coverage);
}
