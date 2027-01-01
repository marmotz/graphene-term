struct Uniforms {
    screen: vec2<f32>,
    _padding: vec2<f32>,
};

@group(0) @binding(0) var<uniform> uniforms: Uniforms;

struct Instance {
    @location(0) position: vec2<f32>,
    @location(1) size: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) radius: f32,
    @location(4) shape: u32,
    @location(5) bend: f32,
};

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
    // Pixel position relative to the rect's top-left corner.
    @location(1) local: vec2<f32>,
    @location(2) @interpolate(flat) size: vec2<f32>,
    @location(3) @interpolate(flat) radius: f32,
    @location(4) @interpolate(flat) shape: u32,
    @location(5) @interpolate(flat) bend: f32,
};

const SHAPE_RECT: u32 = 0u;
const SHAPE_CHEVRON: u32 = 1u;
const SHAPE_HEXAGON: u32 = 2u;
const SHAPE_BOOKMARK: u32 = 4u;
const SHAPE_COPY_COMMAND: u32 = 5u;
const SHAPE_COPY_OUTPUT: u32 = 6u;
const SHAPE_CHECKBOX: u32 = 7u;
const SHAPE_CHECKED_BOX: u32 = 8u;
const SHAPE_RERUN: u32 = 9u;

@vertex
fn vs_main(@builtin(vertex_index) index: u32, instance: Instance) -> VertexOutput {
    let corner = vec2<f32>(f32(index & 1u), f32((index >> 1u) & 1u));
    let local = corner * instance.size;
    let pixel = instance.position + local;
    let ndc = vec2<f32>(
        pixel.x / uniforms.screen.x * 2.0 - 1.0,
        1.0 - pixel.y / uniforms.screen.y * 2.0,
    );
    var out: VertexOutput;
    out.position = vec4<f32>(ndc, 0.0, 1.0);
    out.color = instance.color;
    out.local = local;
    out.size = instance.size;
    out.radius = instance.radius;
    out.shape = instance.shape;
    out.bend = instance.bend;
    return out;
}

// Signed distance to a box of half size `half` centered on the origin, with corners
// rounded by `radius`: negative inside.
fn sd_rounded_box(p: vec2<f32>, half: vec2<f32>, radius: f32) -> f32 {
    let r = min(radius, min(half.x, half.y));
    let q = abs(p) - half + vec2<f32>(r);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

// Distance to the segment a b.
fn sd_segment(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h);
}

// Signed distance to a chevron stroke of half width `half_stroke` filling a box of size
// `size`: two segments from the box's left and right edges to its horizontal center,
// the middle `bend` times the bend room below the ends (above when negative).
fn sd_chevron(p: vec2<f32>, size: vec2<f32>, half_stroke: f32, bend: f32) -> f32 {
    let room = max(size.y - 2.0 * half_stroke, 0.0);
    let center = size.y * 0.5;
    let ends = center - bend * room * 0.5;
    let middle = center + bend * room * 0.5;
    let left = vec2<f32>(half_stroke, ends);
    let mid = vec2<f32>(size.x * 0.5, middle);
    let right = vec2<f32>(size.x - half_stroke, ends);
    return min(sd_segment(p, left, mid), sd_segment(p, mid, right)) - half_stroke;
}

// Signed distance to a regular hexagon of inradius `inradius` centered on the origin,
// its flat sides vertical (a vertex up and one down): negative inside.
fn sd_hexagon(p: vec2<f32>, inradius: f32) -> f32 {
    let k = vec3<f32>(-0.866025404, 0.5, 0.577350269);
    var q = abs(p.yx);
    q = q - 2.0 * min(dot(k.xy, q), 0.0) * k.xy;
    q = q - vec2<f32>(clamp(q.x, -k.z * inradius, k.z * inradius), inradius);
    return length(q) * sign(q.y);
}

// Signed distance to the outline of the hexagon held by a box of size `size`, a
// stroke of half width `half_stroke` inside it.
fn sd_hexagon_outline(p: vec2<f32>, size: vec2<f32>, half_stroke: f32) -> f32 {
    let inradius = size.x * 0.5;
    let middle = max(inradius - half_stroke, 0.0);
    return abs(sd_hexagon(p - size * 0.5, middle)) - half_stroke;
}

// Signed distance to a bookmark ribbon filling a box of size `size`: the box, less a
// triangular notch in its bottom edge, a third of its height.
fn sd_bookmark(p: vec2<f32>, size: vec2<f32>) -> f32 {
    let half = size * 0.5;
    let q = p - half;
    let notch = size.y / 3.0;
    let slope = notch / half.x;
    // Positive below the two edges of the notch.
    let cut = (q.y - (half.y - notch) - abs(q.x) * slope) / sqrt(1.0 + slope * slope);
    return max(sd_rounded_box(q, half, 0.0), cut);
}

// Signed distance to a copy icon filling a box of side `size.x`: the outline of a front
// sheet at the bottom right, the two edges of the sheet behind it showing above and on
// its left, and on the front sheet a prompt (`command`) or lines of text.
fn sd_copy(p: vec2<f32>, size: vec2<f32>, half_stroke: f32, command: bool) -> f32 {
    let s = min(size.x, size.y);
    let h = half_stroke;
    let back = 0.22 * s;
    let front_half = vec2<f32>(s - back) * 0.5;
    let front = p - vec2<f32>(back) - front_half;
    var d = abs(sd_rounded_box(front, front_half, 0.14 * s) + h) - h;
    let top_right = vec2<f32>(s - back - h, h);
    let top_left = vec2<f32>(h, h);
    let bottom_left = vec2<f32>(h, s - back - h);
    d = min(d, sd_segment(p, top_left, top_right) - h);
    d = min(d, sd_segment(p, top_left, bottom_left) - h);
    if command {
        // A chevron and the cursor after it.
        let tip = vec2<f32>(0.55, 0.61) * s;
        d = min(d, sd_segment(p, vec2<f32>(0.42, 0.48) * s, tip) - h);
        d = min(d, sd_segment(p, vec2<f32>(0.42, 0.74) * s, tip) - h);
        d = min(d, sd_segment(p, vec2<f32>(0.64, 0.75) * s, vec2<f32>(0.80, 0.75) * s) - h);
    } else {
        d = min(d, sd_segment(p, vec2<f32>(0.42, 0.45) * s, vec2<f32>(0.80, 0.45) * s) - h);
        d = min(d, sd_segment(p, vec2<f32>(0.42, 0.61) * s, vec2<f32>(0.80, 0.61) * s) - h);
        d = min(d, sd_segment(p, vec2<f32>(0.42, 0.77) * s, vec2<f32>(0.66, 0.77) * s) - h);
    }
    return d;
}

// Signed distance to a checkbox filling a square of side `size.x`: the outline of a
// rounded square, or, `checked`, the filled square with a check mark cut out of it.
fn sd_checkbox(p: vec2<f32>, size: vec2<f32>, half_stroke: f32, checked: bool) -> f32 {
    let s = min(size.x, size.y);
    let h = half_stroke;
    let box = sd_rounded_box(p - size * 0.5, size * 0.5, 0.22 * s);
    if !checked {
        return abs(box + h) - h;
    }
    let low = vec2<f32>(0.43, 0.69) * s;
    var mark = sd_segment(p, vec2<f32>(0.24, 0.51) * s, low);
    mark = min(mark, sd_segment(p, low, vec2<f32>(0.76, 0.34) * s));
    return max(box, h * 1.25 - mark);
}

// Signed distance to the icon running a command again, filling a square of side
// `size.x`: a circle open in its upper right, the arrow head of its upper end there.
fn sd_rerun(p: vec2<f32>, size: vec2<f32>, half_stroke: f32) -> f32 {
    let s = min(size.x, size.y);
    let h = half_stroke;
    let q = p - size * 0.5;
    let r = 0.38 * s;
    // The two ends of the circle, at 3 o'clock and 50 degrees above it.
    let low = vec2<f32>(r, 0.0);
    let high = vec2<f32>(0.64, -0.77) * r;
    var d = abs(length(q) - r) - h;
    if q.x > 0.0 && q.y < 0.0 && -q.y < q.x * 1.19 {
        d = min(length(q - low), length(q - high)) - h;
    }
    let corner = vec2<f32>(r, -0.55 * r);
    d = min(d, sd_segment(q, high, corner) - h);
    d = min(d, sd_segment(q, corner, vec2<f32>(r, -1.15 * r)) - h);
    d = min(d, sd_segment(q, corner, vec2<f32>(0.4 * r, -0.55 * r)) - h);
    return d;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // A plain rect keeps the rasterizer's coverage: no antialiasing on its edges.
    if in.shape == SHAPE_RECT && in.radius <= 0.0 {
        return in.color;
    }
    let size = in.size;
    var d: f32;
    if in.shape == SHAPE_CHEVRON {
        d = sd_chevron(in.local, size, in.radius, in.bend);
    } else if in.shape == SHAPE_HEXAGON {
        d = sd_hexagon_outline(in.local, size, in.radius);
    } else if in.shape == SHAPE_BOOKMARK {
        d = sd_bookmark(in.local, size);
        if in.radius > 0.0 {
            d = abs(d + in.radius) - in.radius;
        }
    } else if in.shape == SHAPE_COPY_COMMAND || in.shape == SHAPE_COPY_OUTPUT {
        d = sd_copy(in.local, size, in.radius, in.shape == SHAPE_COPY_COMMAND);
    } else if in.shape == SHAPE_CHECKBOX || in.shape == SHAPE_CHECKED_BOX {
        d = sd_checkbox(in.local, size, in.radius, in.shape == SHAPE_CHECKED_BOX);
    } else if in.shape == SHAPE_RERUN {
        d = sd_rerun(in.local, size, in.radius);
    } else {
        let half = size * 0.5;
        d = sd_rounded_box(in.local - half, half, in.radius);
    }
    let coverage = clamp(0.5 - d, 0.0, 1.0);
    return vec4<f32>(in.color.rgb, in.color.a * coverage);
}
