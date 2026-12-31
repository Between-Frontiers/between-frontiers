// The map up close, on top of `map.wgsl`, to which this file is joined: the slopes lit from the
// north-west, the shallows along the coast and the moving water. Nothing here runs on the low
// quality, nor from far.

// Heights worked out of the shading (`heights.rs`), and the same spread around.
@group(0) @binding(10) var heights: texture_2d<f32>;
@group(0) @binding(11) var broad: texture_2d<f32>;
// How near the coast is, 1 on it and 0 at `u.shore` texels (`vector.wgsl`); a quarter of the size
// of the map on screen.
@group(1) @binding(3) var near_shore: texture_2d<f32>;
// The map as it was last drawn whole, while nothing on it changes but the water.
@group(2) @binding(0) var still: texture_2d<f32>;

// The light on the ground comes from the north-west, as on any printed map and as in `relief.png`:
// the only slopes the image tells are the ones facing that way, and a sun along a range hides it.
const LAMP: vec3<f32> = vec3<f32>(-0.477, -0.477, 0.74);
const SHALLOWS: vec3<f32> = vec3<f32>(0.400, 0.585, 0.575);
const BEACH_WATER: vec3<f32> = vec3<f32>(0.640, 0.705, 0.610);
const SAND: vec3<f32> = vec3<f32>(0.850, 0.780, 0.600);
const FOAM: vec3<f32> = vec3<f32>(0.930, 0.950, 0.920);

// A hash of whole numbers: the one of `map.wgsl` wears out far from the corner of the map when the
// cells are small.
fn dice(p: vec2<i32>) -> f32 {
    var h = (bitcast<u32>(p.x) * 0x9E3779B1u) ^ (bitcast<u32>(p.y) * 0x85EBCA77u);
    h = (h ^ (h >> 15u)) * 0x2C1B3C6Du;
    h = (h ^ (h >> 12u)) * 0x297A2D39u;
    h ^= h >> 15u;
    return f32(h >> 8u) / 16777216.0;
}

// A direction for a corner of the noise.
fn way(p: vec2<i32>) -> vec2<f32> {
    let a = dice(p) * 6.2831853;
    return vec2<f32>(cos(a), sin(a));
}

// Smooth noise: its two slopes, and its value around 0. Each corner holds a slope and not a height:
// heights at the corners draw the squares of the grid on the ground.
fn sloped(p: vec2<f32>) -> vec3<f32> {
    let i = vec2<i32>(floor(p));
    let f = fract(p);
    let s = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let ds = 30.0 * f * f * (f * (f - 2.0) + 1.0);
    let ga = way(i);
    let gb = way(i + vec2<i32>(1, 0));
    let gc = way(i + vec2<i32>(0, 1));
    let gd = way(i + vec2<i32>(1, 1));
    let a = dot(ga, f);
    let b = dot(gb, f - vec2<f32>(1.0, 0.0));
    let c = dot(gc, f - vec2<f32>(0.0, 1.0));
    let d = dot(gd, f - vec2<f32>(1.0, 1.0));
    let k = a - b - c + d;
    let g = ga + s.x * (gb - ga) + s.y * (gc - ga) + s.x * s.y * (ga - gb - gc + gd);
    return vec3<f32>(
        g + ds * (vec2<f32>(b - a, c - a) + k * s.yx),
        a + (b - a) * s.x + (c - a) * s.y + k * s.x * s.y,
    );
}

// The four weights of a smooth curve through a row of cells, and of its slope.
fn curve(f: f32) -> vec4<f32> {
    let g = 1.0 - f;
    return vec4<f32>(g * g * g, 3.0 * f * f * f - 6.0 * f * f + 4.0, 3.0 * g * g * g - 6.0 * g * g + 4.0, f * f * f) / 6.0;
}

fn curve_slope(f: f32) -> vec4<f32> {
    let g = 1.0 - f;
    return vec4<f32>(-g * g, 3.0 * f * f - 4.0 * f, 4.0 * g - 3.0 * g * g, f * f) * 0.5;
}

// The slope of the ground (x, y) and its height, smooth however close the look.
fn lie_of_land(t: vec2<f32>) -> vec3<f32> {
    let size = vec2<f32>(textureDimensions(heights));
    let p = t / u.map_size * size - 0.5;
    let i = floor(p);
    let f = p - i;
    // Four cells at a time: from the row below, left and right, to the one above, right and left.
    let nw = textureGather(0, heights, field_sampler, i / size);
    let ne = textureGather(0, heights, field_sampler, (i + vec2<f32>(2.0, 0.0)) / size);
    let sw = textureGather(0, heights, field_sampler, (i + vec2<f32>(0.0, 2.0)) / size);
    let se = textureGather(0, heights, field_sampler, (i + vec2<f32>(2.0, 2.0)) / size);
    let r0 = vec4<f32>(nw.w, nw.z, ne.w, ne.z);
    let r1 = vec4<f32>(nw.x, nw.y, ne.x, ne.y);
    let r2 = vec4<f32>(sw.w, sw.z, se.w, se.z);
    let r3 = vec4<f32>(sw.x, sw.y, se.x, se.y);
    let wx = curve(f.x);
    let wy = curve(f.y);
    let across = vec4<f32>(dot(r0, wx), dot(r1, wx), dot(r2, wx), dot(r3, wx));
    let dx = curve_slope(f.x);
    let rise = vec4<f32>(dot(r0, dx), dot(r1, dx), dot(r2, dx), dot(r3, dx));
    return vec3<f32>(dot(rise, wy), dot(across, curve_slope(f.y)), dot(across, wy));
}

// Ridges and gullies finer than the heights know: each finer wave comes in as the look gets close
// enough to show it, and weighs less where the ground is already steep. The slope they add.
fn crags(t: vec2<f32>, px: f32) -> vec2<f32> {
    let most = select(3.0, 7.0, u.quality > 1u);
    let shown = clamp(log2(px / 8.0), 0.0, most);
    let turn = mat2x2<f32>(0.8, 0.6, -0.6, 0.8);
    var p = turn * t * 0.7;
    var back = transpose(turn);
    var d = vec2<f32>(0.0);
    var a = 0.36;
    for (var i = 0; i < 7; i++) {
        let k = min(shown - f32(i), 1.0);
        if (k <= 0.0) { break; }
        let n = sloped(p);
        // Folded at the middle: a crest there.
        let fold = clamp(-n.z * 6.0, -1.0, 1.0);
        d += back * (n.xy * fold) * a * k / (1.0 + dot(d, d) * 6.0);
        p = turn * p * 2.03;
        back = back * transpose(turn);
        a *= 0.72;
    }
    return d;
}

// The land as a body: how lit (-1 to 1, 0 flat), how much is shut off from the sky, how steep, and
// how much of all this has taken the place of the wide shade of `relief.png`.
fn volume(t: vec2<f32>) -> vec4<f32> {
    let k = 1.0 - smoothstep(0.20, 0.667, texel_per_px);
    if (k <= 0.0) { return vec4<f32>(0.0); }
    let px = 1.0 / texel_per_px;
    let land = lie_of_land(t);
    let steep = length(land.xy);
    var slope = land.xy;
    // The other lenses speak through their colours: the body of the hills, and little more.
    let fine = mix(0.35, 1.0, u.ground);
    let rough = 0.025 + 0.42 * smoothstep(0.03, 0.40, steep);
    slope += crags(t, px) * rough * fine;
    slope *= 1.6 * u.relief * mix(0.7, 1.0, u.ground);
    let n = normalize(vec3<f32>(-slope, 1.0));
    let light = dot(n, LAMP) / LAMP.z - 1.0;
    let lit = clamp(select(light * 1.05, light * 1.7, light > 0.0), -1.0, 0.9);
    let around = textureSampleLevel(broad, field_sampler, t / u.map_size, 0.0).r;
    let low = clamp((around - land.z) * 0.16, 0.0, 0.30) * u.relief * mix(0.5, 1.0, u.ground);
    return vec4<f32>(lit, low, min(length(slope) * 0.55, 1.0), k);
}

// The distance from the sea to the land as a smooth curve, for the ripples: `off_coast` goes in
// straight lines from cell to cell.
fn off_coast_smooth(t: vec2<f32>) -> f32 {
    let size = vec2<f32>(textureDimensions(fields));
    let p = t / u.map_size * size - 0.5;
    let i = vec2<i32>(floor(p));
    let f = p - floor(p);
    let last = vec2<i32>(size) - 1;
    let wx = curve(f.x);
    let wy = curve(f.y);
    var sum = 0.0;
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            let c = clamp(i + vec2<i32>(x, y) - 1, vec2<i32>(0), last);
            sum += textureLoad(fields, c, 0).r * wx[x] * wy[y];
        }
    }
    return sum;
}

// The sea along the coast, still: greener and lighter as it shallows. With how wet the place is:
// 0 on land, then from 0.1 far out to 1 on the coast, which is all `stir` needs to know.
fn shallows(t: vec2<f32>, uv: vec2<f32>, sea: vec3<f32>) -> vec4<f32> {
    let near = u.ground * smoothstep(4.0, 14.0, 1.0 / texel_per_px);
    if (near <= 0.0) { return vec4<f32>(sea, 0.0); }
    let away = 1.0 - textureSampleLevel(near_shore, field_sampler, uv, 0.0).r;
    if (away >= 1.0) { return vec4<f32>(sea, 0.1); }
    let off = away * u.shore;
    // The bottom is uneven.
    let bed = (value_noise(t * 0.9 + 5.0) - 0.5) * 1.1 + (value_noise(t * 3.1) - 0.5) * 0.5;
    let deep = off * max(1.0 - bed, 0.25);
    let within = 1.0 - smoothstep(0.55, 1.0, away);
    var c = mix(sea, SHALLOWS, exp(-deep / 0.60) * within * 0.70 * near);
    c = mix(c, BEACH_WATER, exp(-deep / 0.085) * 0.55 * near);
    return vec4<f32>(c, 0.1 + 0.9 * (1.0 - sqrt(away)));
}

// The light the waves gather on the bottom: a net of bright lines, where two drifting noises agree.
fn net(p: vec2<f32>, now: f32) -> f32 {
    let bend = vec2<f32>(value_noise(p * 0.7 + vec2<f32>(now * 0.23, 3.0)), value_noise(p * 0.7 + vec2<f32>(11.0, now * 0.19)));
    let q = p + bend * 1.6;
    let a = value_noise(q + vec2<f32>(now * 0.31, -now * 0.12));
    let b = value_noise(q * 1.23 + vec2<f32>(23.0 - now * 0.17, 7.0 + now * 0.27));
    let line = max(1.0 - abs(a - b) * 4.2, 0.0);
    return line * line * line;
}

// All that moves on the water, laid on the colour `c` of a place `wet` as `shallows` says.
fn stir(c: vec3<f32>, wet: f32, t: vec2<f32>) -> vec3<f32> {
    if (wet < 0.05) { return c; }
    let px = 1.0 / texel_per_px;
    let live = u.ground * smoothstep(12.0, 30.0, px);
    if (live <= 0.0) { return c; }
    let root = 1.0 - clamp((wet - 0.1) / 0.9, 0.0, 1.0);
    let away = root * root;
    let off = away * u.shore;
    let now = u.time;
    var out = c;
    // A low swell from the south-west, with a finer one on it when close enough.
    let bent = t + vec2<f32>(value_noise(t * 0.7 + now * 0.05), value_noise(t * 0.7 + 31.0 - now * 0.04)) * 0.9;
    var swell = sin(dot(bent, vec2<f32>(6.1, -4.6)) - now * 0.9) * 0.5
        + sin(dot(bent, vec2<f32>(3.2, -8.4)) - now * 1.1 + 1.7) * 0.3;
    let finer = smoothstep(60.0, 110.0, px);
    if (finer > 0.0) {
        swell += (sin(dot(bent, vec2<f32>(27.0, -16.0)) - now * 1.7) + sin(dot(bent, vec2<f32>(13.0, -31.0)) - now * 1.9)) * 0.22 * finer;
    }
    out *= 1.0 + 0.035 * swell * live;
    let patchy = smoothstep(0.50, 0.75, value_noise(t * 1.6 + vec2<f32>(now * 0.10, -now * 0.07)));
    out += vec3<f32>(0.80, 0.90, 0.92) * smoothstep(0.55, 0.95, swell) * patchy * 0.07 * live;
    let within = 1.0 - smoothstep(0.55, 1.0, away);
    if (within > 0.0) {
        let shoal = exp(-off / 0.55) * within * smoothstep(0.02, 0.10, off);
        if (shoal > 0.01) {
            let light = net(t * 4.2, now) + 0.5 * net(t * 9.7 + 40.0, now * 1.3) * finer;
            out += vec3<f32>(0.62, 0.78, 0.66) * light * shoal * 0.30 * live;
        }
        // Foam: a thin line that comes and goes along the beach, broken here and there.
        let beat = value_noise(t * 1.3 + 7.0) * 12.0;
        let at = 0.045 + 0.028 * sin(now * 0.75 + beat);
        let thick = max(0.011, texel_per_px * 0.8);
        let lace = smoothstep(0.30, 0.62, value_noise(t * 11.0 + vec2<f32>(now * 0.20, 0.0)) * 0.6 + value_noise(t * 2.3) * 0.4);
        let foam = (1.0 - smoothstep(thick * 0.4, thick * 1.5, abs(off - at))) * lace;
        out = mix(out, FOAM, foam * 0.55 * live);
    }
    return out;
}

// Sand on the land's side of the coast, where it is flat.
fn beach(t: vec2<f32>, uv: vec2<f32>, c: vec3<f32>, steep: f32) -> vec3<f32> {
    let k = u.ground * smoothstep(0.036, 0.016, texel_per_px);
    if (k <= 0.0) { return c; }
    let away = 1.0 - textureSampleLevel(near_shore, field_sampler, uv, 0.0).r;
    let off = away * u.shore;
    let wide = 0.11 * smoothstep(0.30, 0.62, value_noise(t * 0.8 + 13.0)) + 0.03 * value_noise(t * 6.0);
    let sand = (1.0 - smoothstep(wide * 0.6, wide + texel_per_px, off)) * (1.0 - smoothstep(0.15, 0.40, steep));
    return mix(c, SAND * (0.92 + 0.12 * value_noise(t * 37.0)), sand * 0.85 * k);
}

// The grain of the soil, from very close.
fn soil(t: vec2<f32>, c: vec3<f32>) -> vec3<f32> {
    let k = smoothstep(0.024, 0.011, texel_per_px);
    if (k <= 0.0) { return c; }
    let tuft = value_noise(t * 9.0 + 3.0) * 0.6 + value_noise(t * 23.0) * 0.4;
    return c * (1.0 + (tuft - 0.5) * 0.22 * k);
}

// The furrows of a strip `v` (its corner whole, a unit wide), from very close.
fn furrows(v: vec2<f32>, h: f32) -> f32 {
    let k = smoothstep(0.018, 0.009, texel_per_px);
    if (k <= 0.0) { return 1.0; }
    // Along one side in some, along the other in the rest.
    let run = select(v.x * 13.0, v.y * 10.0, h > 0.6);
    return 1.0 - 0.13 * k * (0.5 + 0.5 * sin(run * 6.2831853));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let c = sheet(in.uv, in.pos.xy);
    return vec4<f32>(stir(c.rgb, c.a, spot(in.uv)), 1.0);
}

// The map without its water, into a texture, with how wet each place is.
@fragment
fn fs_still(in: VsOut) -> @location(0) vec4<f32> {
    return sheet(in.uv, in.pos.xy + u.corner);
}

@fragment
fn fs_over_still(in: VsOut) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(still));
    let c = textureLoad(still, vec2<i32>(clamp(in.uv * size, vec2<f32>(0.0), size - 1.0)), 0);
    return vec4<f32>(stir(c.rgb, c.a, spot(in.uv)), 1.0);
}
