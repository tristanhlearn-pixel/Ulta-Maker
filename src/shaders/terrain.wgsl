struct Terrain { n: vec4<u32>, m: vec4<f32>, user: array<vec4<f32>, 16> };
struct Stamp { a: vec4<f32>, b: vec4<f32>, k: vec4<f32> };
@group(0) @binding(0) var<uniform> G: Terrain;
@group(0) @binding(1) var<storage, read> tiles: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> out: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read> map: array<vec2<f32>>;
@group(0) @binding(4) var<storage, read> stamps: array<Stamp>;
//@NOISE

fn map_px(p: vec2<i32>) -> vec2<f32> { let r = i32(G.n.w); let q = clamp(p, vec2<i32>(0), vec2<i32>(r - 1)); return map[q.x + q.y * r]; }
/// The eroded map at a world position: x = height, y = how much water has flowed there (0..1).
/// Smooth cubic filtering, so a coarse map does not show its grid.
fn map_at(p: vec2<f32>) -> vec2<f32> {
    if G.n.w == 0u { return vec2<f32>(0.0); }
    let q = (p / G.m.x + 0.5) * f32(G.n.w) - 0.5;
    let i = floor(q); let f = q - i;
    let w0 = (1.0 - f) * (1.0 - f) * (1.0 - f) / 6.0;
    let w1 = (4.0 - 6.0 * f * f + 3.0 * f * f * f) / 6.0;
    let w3 = f * f * f / 6.0;
    let w2 = 1.0 - w0 - w1 - w3;
    var s = vec2<f32>(0.0);
    let wx = array<f32, 4>(w0.x, w1.x, w2.x, w3.x); let wy = array<f32, 4>(w0.y, w1.y, w2.y, w3.y);
    for (var y = 0; y < 4; y++) { for (var x = 0; x < 4; x++) { s += map_px(vec2<i32>(i) + vec2<i32>(x - 1, y - 1)) * wx[x] * wy[y]; } }
    return s;
}
//@FUNCTIONS

fn shape(p: vec2<f32>) -> f32 {
    var h = map_at(p).x;
//@UNIFORMS
    {
//@HEIGHT
    }
    return h;
}

/// Craters, levelled ground and roads added while the game runs.
fn height(p: vec2<f32>) -> f32 {
    var h = shape(p);
    for (var i = 0u; i < G.n.z; i++) {
        let s = stamps[i];
        let ab = s.b.xz - s.a.xz;
        let t = sat(dot(p - s.a.xz, ab) / max(dot(ab, ab), 1e-6));
        let d = distance(p, s.a.xz + ab * t);
        let r = s.k.x; let soft = s.k.y;
        if d >= r + soft { continue; }
        if s.k.z < 0.5 {
            // Bowl with a raised rim.
            let x = d / r;
            h += s.k.w * (select(0.0, -(1.0 - x * x), x < 1.0) + 0.28 * exp(-pow((x - 1.05) * 4.0, 2.0)));
        } else {
            h = mix(h, mix(s.a.y, s.b.y, t), 1.0 - smoothstep(r, r + soft, d));
        }
    }
    return h;
}
fn normal_of(p: vec2<f32>, e: f32) -> vec3<f32> { return normalize(vec3<f32>(height(p - vec2<f32>(e, 0.0)) - height(p + vec2<f32>(e, 0.0)), 2.0 * e, height(p - vec2<f32>(0.0, e)) - height(p + vec2<f32>(0.0, e)))); }

// Heights for grid tiles: four consecutive samples per output element.
@compute @workgroup_size(4, 8)
fn grid(@builtin(global_invocation_id) id: vec3<u32>) {
    let side = G.n.y;
    if id.y >= side || id.x * 4u >= side || id.z >= G.n.x { return; }
    let t = tiles[id.z];
    var v: vec4<f32>;
    for (var k = 0u; k < 4u; k++) { v[k] = height(t.xy + vec2<f32>(f32(id.x * 4u + k), f32(id.y)) * t.z); }
    let row = (side + 3u) / 4u;
    out[id.x + id.y * row + id.z * row * side] = v;
}

//@SCATTER
