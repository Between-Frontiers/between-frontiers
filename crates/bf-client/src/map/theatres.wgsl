// The borders of the theatres, straight onto the map: a strip of paper (`fs_paper`), and the ink
// on it (`fs_ink`). Each instance is a stretch of a line; the points before and after it bend its
// ends, so that two stretches meet without a notch and without covering each other, which would
// show in translucent ink.

struct Uniforms {
    ink: vec4<f32>,     // premultiplied
    paper: vec4<f32>,
    origin: vec2<f32>,  // texel at the top-left corner
    size: vec2<f32>,    // of the map on screen, in pixels
    zoom: f32,          // pixels per texel
    tilt: f32,
    ppp: f32,           // pixels per point
    lit: u32,           // the chosen theatre, plus one
    thin: f32,          // how much of its width every line has
    _pad0: f32,
    _pad1: vec2<f32>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;

// Points to each side of the line, and more along the chosen theatre.
const INK: f32 = 1.2;
const PAPER: f32 = 2.75;
const LIT: f32 = 0.6;

// The same for each weight of line (`Weight`): a theatre, a power system, a country.
fn widths(weight: u32) -> vec2<f32> {
    if (weight == 1u) { return vec2<f32>(1.0, 1.8) * u.thin; }
    if (weight == 2u) { return vec2<f32>(1.9, 2.9) * u.thin; }
    return vec2<f32>(INK, PAPER) * u.thin;
}

struct Stretch {
    @builtin(position) pos: vec4<f32>,
    // Pixels across, from the line.
    @location(0) across: f32,
    // Half the width of the ink and of the paper, in points.
    @location(1) @interpolate(flat) half_width: vec2<f32>,
};

fn to_px(t: vec2<f32>) -> vec2<f32> {
    return (t - u.origin) * u.zoom;
}

// As `lay` in `vector.wgsl` and `Camera::to_screen`.
fn to_clip(px: vec2<f32>) -> vec4<f32> {
    let p = px / u.size * 2.0 - 1.0;
    let w = 1.0 - p.y * sin(u.tilt) * 0.25;
    return vec4<f32>(p.x, -p.y * cos(u.tilt), 0.0, w);
}

// The left of who walks from `a` to `b`, or `other` where they are the same point.
fn side(a: vec2<f32>, b: vec2<f32>, other: vec2<f32>) -> vec2<f32> {
    let d = b - a;
    let len = length(d);
    if (len < 0.0001) { return other; }
    return vec2<f32>(-d.y, d.x) / len;
}

// `mark`: the theatre on each side, plus one, in 8 bits each, and the weight over them; 0 where no
// stretch begins.
@vertex
fn vs_main(
    @builtin(vertex_index) i: u32,
    @location(0) before: vec2<f32>,
    @location(1) head: vec2<f32>,
    @location(2) mark: u32,
    @location(3) next: vec2<f32>,
    @location(4) after: vec2<f32>,
) -> Stretch {
    var out: Stretch;
    out.pos = vec4<f32>(0.0, 0.0, 2.0, 1.0);
    if (mark == 0u) { return out; }
    let chosen = u.lit != 0u && ((mark & 0xFFu) == u.lit || ((mark >> 8u) & 0xFFu) == u.lit);
    out.half_width = widths(mark >> 16u) + select(0.0, LIT, chosen);
    let at_next = i == 1u || i == 4u || i == 5u;
    let to_left = i == 2u || i == 3u || i == 5u;
    let own = side(head, next, vec2<f32>(0.0, 1.0));
    var other: vec2<f32>;
    if (at_next) { other = side(next, after, own); } else { other = side(before, head, own); }
    // The corner lies between the two sides, farther the sharper the bend, up to twice.
    let sum = own + other;
    var corner = own;
    if (dot(sum, sum) > 0.01) {
        let middle = normalize(sum);
        corner = middle / max(dot(middle, own), 0.5);
    }
    out.across = select(-1.0, 1.0, to_left) * (out.half_width.y * u.ppp + 1.0);
    out.pos = to_clip(to_px(select(head, next, at_next)) + corner * out.across);
    return out;
}

fn cover(in: Stretch, half_width: f32) -> f32 {
    return clamp(half_width * u.ppp + 0.5 - abs(in.across), 0.0, 1.0);
}

@fragment
fn fs_paper(in: Stretch) -> @location(0) vec4<f32> {
    return u.paper * cover(in, in.half_width.y);
}

@fragment
fn fs_ink(in: Stretch) -> @location(0) vec4<f32> {
    return u.ink * cover(in, in.half_width.x);
}
