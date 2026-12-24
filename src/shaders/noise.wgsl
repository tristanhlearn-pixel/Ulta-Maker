// ---- Ultra noise library: available in every shader, texture, particle and terrain program ----
const TAU: f32 = 6.28318530718;
fn hash_u(q: vec3<u32>) -> vec3<u32> {
    var v = q * 1664525u + 1013904223u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    v ^= v >> vec3<u32>(16u);
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    return v;
}
fn hash33(p: vec3<f32>) -> vec3<f32> { return vec3<f32>(hash_u(vec3<u32>(vec3<i32>(floor(p))))) / 4294967295.0; }
fn hash31(p: vec3<f32>) -> f32 { return hash33(p).x; }
fn hash21(p: vec2<f32>) -> f32 { return hash33(vec3<f32>(p, 17.0)).x; }
fn hash22(p: vec2<f32>) -> vec2<f32> { return hash33(vec3<f32>(p, 17.0)).xy; }
fn hash11(p: f32) -> f32 { return hash33(vec3<f32>(p, 5.0, 17.0)).x; }
fn sat(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }
fn remap(x: f32, a: f32, b: f32, c: f32, d: f32) -> f32 { return c + (d - c) * sat((x - a) / (b - a)); }
fn rot2(a: f32) -> mat2x2<f32> { let s = sin(a); let c = cos(a); return mat2x2<f32>(c, s, -s, c); }
fn smin(a: f32, b: f32, k: f32) -> f32 { let h = max(k - abs(a - b), 0.0) / k; return min(a, b) - h * h * k * 0.25; }
fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)); }
fn srgb(r: f32, g: f32, b: f32) -> vec3<f32> { return pow(vec3<f32>(r, g, b), vec3<f32>(2.2)); }
fn hsv(h: f32, s: f32, v: f32) -> vec3<f32> {
    let k = abs(fract(vec3<f32>(h) + vec3<f32>(1.0, 2.0 / 3.0, 1.0 / 3.0)) * 6.0 - 3.0);
    return v * mix(vec3<f32>(1.0), clamp(k - 1.0, vec3<f32>(0.0), vec3<f32>(1.0)), s);
}
fn palette(t: f32, a: vec3<f32>, b: vec3<f32>, c: vec3<f32>, d: vec3<f32>) -> vec3<f32> { return a + b * cos(TAU * (c * t + d)); }

// Gradient noise in 3D, about -1..1. `per` > 0 makes it repeat every `per` cells.
fn wrap3(p: vec3<f32>, per: f32) -> vec3<f32> { if per > 0.0 { return p - per * floor(p / per); } return p; }
fn grad3(i: vec3<f32>, f: vec3<f32>, per: f32) -> f32 { return dot(hash33(wrap3(i, per) + 0.5) * 2.0 - 1.0, f); }
fn noise3p(p: vec3<f32>, per: f32) -> f32 {
    let i = floor(p); let f = p - i;
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let e = vec2<f32>(0.0, 1.0);
    let a = mix(mix(grad3(i, f, per), grad3(i + e.yxx, f - e.yxx, per), u.x), mix(grad3(i + e.xyx, f - e.xyx, per), grad3(i + e.yyx, f - e.yyx, per), u.x), u.y);
    let b = mix(mix(grad3(i + e.xxy, f - e.xxy, per), grad3(i + e.yxy, f - e.yxy, per), u.x), mix(grad3(i + e.xyy, f - e.xyy, per), grad3(i + e.yyy, f - e.yyy, per), u.x), u.y);
    return mix(a, b, u.z) * 1.3;
}
fn noise3(p: vec3<f32>) -> f32 { return noise3p(p, 0.0); }
fn fbm3(p: vec3<f32>, oct: i32) -> f32 {
    var a = 0.5; var s = 0.0; var q = p;
    for (var i = 0; i < oct; i++) { s += a * noise3(q); q = q * 2.03 + 11.7; a *= 0.5; }
    return s;
}
// 2D gradient noise with an optional integer period.
fn grad2(i: vec2<f32>, f: vec2<f32>, per: vec2<f32>) -> f32 {
    var c = i;
    if per.x > 0.0 { c = i - per * floor(i / per); }
    let a = hash21(c + 0.5) * TAU;
    return dot(vec2<f32>(cos(a), sin(a)), f);
}
fn noise2p(p: vec2<f32>, per: vec2<f32>) -> f32 {
    let i = floor(p); let f = p - i;
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let e = vec2<f32>(0.0, 1.0);
    return 1.4 * mix(mix(grad2(i, f, per), grad2(i + e.yx, f - e.yx, per), u.x), mix(grad2(i + e.xy, f - e.xy, per), grad2(i + e.yy, f - e.yy, per), u.x), u.y);
}
fn noise2(p: vec2<f32>) -> f32 { return noise2p(p, vec2<f32>(0.0)); }
fn fbm2(p: vec2<f32>, oct: i32) -> f32 {
    var a = 0.5; var s = 0.0; var q = p;
    for (var i = 0; i < oct; i++) { s += a * noise2(q); q = rot2(0.6) * q * 2.03 + 7.3; a *= 0.5; }
    return s;
}
fn ridged2(p: vec2<f32>, oct: i32) -> f32 {
    var a = 0.5; var s = 0.0; var q = p; var w = 1.0;
    for (var i = 0; i < oct; i++) { let n = 1.0 - abs(noise2(q)); let r = n * n * w; s += a * r; w = sat(r * 1.6); q = rot2(0.6) * q * 2.03 + 7.3; a *= 0.5; }
    return s;
}
// Tiling versions for textures: `uv` in 0..1, `freq` whole cells across the texture.
fn tnoise(uv: vec2<f32>, freq: f32) -> f32 { return noise2p(uv * freq, vec2<f32>(freq)); }
fn tfbm(uv: vec2<f32>, freq: f32, oct: i32) -> f32 {
    var a = 0.5; var s = 0.0; var f = freq;
    for (var i = 0; i < oct; i++) { s += a * noise2p(uv * f + f32(i) * 3.0, vec2<f32>(f)); f *= 2.0; a *= 0.5; }
    return s;
}
fn tridged(uv: vec2<f32>, freq: f32, oct: i32) -> f32 {
    var a = 0.5; var s = 0.0; var f = freq;
    for (var i = 0; i < oct; i++) { let n = 1.0 - abs(noise2p(uv * f + f32(i) * 3.0, vec2<f32>(f))); s += a * n * n; f *= 2.0; a *= 0.5; }
    return s;
}
// Cellular noise: x = distance to nearest point, y = distance to the cell border, zw = random per cell.
fn cells2p(p: vec2<f32>, per: vec2<f32>, jitter: f32) -> vec4<f32> {
    let i = floor(p); let f = p - i;
    var best = vec2<f32>(0.0); var off = vec2<f32>(0.0); var d = 9.0;
    for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
        let g = vec2<f32>(f32(x), f32(y));
        var c = i + g; if per.x > 0.0 { c = c - per * floor(c / per); }
        let r = g + mix(vec2<f32>(0.5), hash22(c + 0.5), jitter) - f;
        let k = dot(r, r);
        if k < d { d = k; best = r; off = g; }
    } }
    var e = 9.0;
    for (var y = -2; y <= 2; y++) { for (var x = -2; x <= 2; x++) {
        let g = off + vec2<f32>(f32(x), f32(y));
        var c = i + g; if per.x > 0.0 { c = c - per * floor(c / per); }
        let r = g + mix(vec2<f32>(0.5), hash22(c + 0.5), jitter) - f;
        if dot(best - r, best - r) > 0.00001 { e = min(e, dot(0.5 * (best + r), normalize(r - best))); }
    } }
    var id = i + off; if per.x > 0.0 { id = id - per * floor(id / per); }
    return vec4<f32>(sqrt(d), e, hash22(id + 0.5 + 91.0));
}
fn cells2(p: vec2<f32>) -> vec4<f32> { return cells2p(p, vec2<f32>(0.0), 1.0); }
fn tcells(uv: vec2<f32>, freq: f32) -> vec4<f32> { return cells2p(uv * freq, vec2<f32>(freq), 1.0); }
// Running-bond bricks. xy = position inside the brick 0..1, z = distance to the mortar in cell units, w = random per brick.
fn bricks(uv: vec2<f32>, cols: f32, rows: f32, mortar: f32) -> vec4<f32> {
    var p = uv * vec2<f32>(cols, rows);
    let row = floor(p.y);
    p.x += 0.5 * (row - 2.0 * floor(row / 2.0));
    let id = vec2<f32>(floor(p.x) - cols * floor(floor(p.x) / cols), row - rows * floor(row / rows));
    let f = fract(p);
    let asp = rows / cols;
    let e = min(min(f.x, 1.0 - f.x) * asp, min(f.y, 1.0 - f.y));
    return vec4<f32>(f, e - mortar * 0.5, hash21(id + 0.5));
}
// Hexagon tiles. xy = offset from centre, z = distance to edge, w = random per tile.
fn hexes(uv: vec2<f32>, freq: f32) -> vec4<f32> {
    let s = vec2<f32>(1.0, 1.7320508);
    let p = uv * vec2<f32>(freq, round(freq / 1.7320508) * 1.7320508);
    let a = (p / s - floor(p / s)) * s - s * 0.5;
    let q = p - s * 0.5;
    let b = (q / s - floor(q / s)) * s - s * 0.5;
    var g = b; if dot(a, a) < dot(b, b) { g = a; }
    let id = round((p - g) * 2.0) / 2.0;
    let per = vec2<f32>(freq, round(freq / 1.7320508) * 1.7320508);
    let k = abs(g);
    return vec4<f32>(g, 0.5 - max(dot(k, normalize(s)), k.x), hash21(round((id - per * floor(id / per + 0.0001)) * 4.0) + 0.5));
}
// The same noises from 0 to 1, spread over the whole range.
fn noise2u(p: vec2<f32>) -> f32 { return sat(noise2(p) * 0.72 + 0.5); }
fn noise3u(p: vec3<f32>) -> f32 { return sat(noise3(p) * 0.72 + 0.5); }
fn fbm2u(p: vec2<f32>, oct: i32) -> f32 { return sat(fbm2(p, oct) * 0.95 + 0.5); }
fn fbm3u(p: vec3<f32>, oct: i32) -> f32 { return sat(fbm3(p, oct) * 0.95 + 0.5); }
fn curl3(p: vec3<f32>) -> vec3<f32> {
    let e = vec2<f32>(0.05, 0.0);
    let o = vec3<f32>(31.4, 57.1, 13.7);
    let dx = vec3<f32>(noise3(p + e.xyy), noise3(p + e.xyy + o), noise3(p + e.xyy + o.yzx)) - vec3<f32>(noise3(p - e.xyy), noise3(p - e.xyy + o), noise3(p - e.xyy + o.yzx));
    let dy = vec3<f32>(noise3(p + e.yxy), noise3(p + e.yxy + o), noise3(p + e.yxy + o.yzx)) - vec3<f32>(noise3(p - e.yxy), noise3(p - e.yxy + o), noise3(p - e.yxy + o.yzx));
    let dz = vec3<f32>(noise3(p + e.yyx), noise3(p + e.yyx + o), noise3(p + e.yyx + o.yzx)) - vec3<f32>(noise3(p - e.yyx), noise3(p - e.yyx + o), noise3(p - e.yyx + o.yzx));
    return vec3<f32>(dy.z - dz.y, dz.x - dx.z, dx.y - dy.x) / 0.1;
}
// 2D shape distances for drawing decals, trims and UI-like detail.
fn sd_box(p: vec2<f32>, b: vec2<f32>) -> f32 { let d = abs(p) - b; return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0); }
fn sd_line(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 { let q = p - a; let e = b - a; return length(q - e * sat(dot(q, e) / dot(e, e))); }
fn fill(d: f32, soft: f32) -> f32 { return 1.0 - smoothstep(-soft, soft, d); }
// ---- end of noise library ----
