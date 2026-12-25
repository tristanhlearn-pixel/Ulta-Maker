struct Sky { sun: vec4<f32>, suncol: vec4<f32>, top: vec4<f32>, horizon: vec4<f32>, ground: vec4<f32>, clouds: vec4<f32>, cloudcol: vec4<f32>, misc: vec4<f32>, user: array<vec4<f32>, 16> };
@group(0) @binding(0) var<uniform> K: Sky;
@group(0) @binding(1) var<storage, read_write> out: array<vec2<u32>>;
//@PHOTO
//@NOISE
//@FUNCTIONS
fn cloud_density(p: vec2<f32>) -> f32 {
    let q = p + vec2<f32>(fbm2(p * 0.7 + 3.0, 3), fbm2(p * 0.7 + 9.0, 3)) * 0.6;
    let n = fbm2(q, 6) * 0.5 + 0.5;
    let cover = K.clouds.x;
    return smoothstep(1.0 - cover, 1.0 - cover + 0.35, n * 0.75 + 0.18);
}
/// Default sky. `dir` is normalised, y up. 1.0 is display white at neutral exposure.
fn base_sky(dir: vec3<f32>) -> vec3<f32> {
    let up = dir.y;
    let t = pow(sat(up), 0.45);
    var c = mix(K.horizon.rgb, K.top.rgb, t);
    let sd = max(dot(dir, K.sun.xyz), 0.0);
    c += K.suncol.rgb * (pow(sd, 6.0) * 0.12 + pow(sd, 48.0) * 0.25) * K.misc.y;
    // Stars
    if K.misc.x > 0.0 && up > 0.0 {
        let g = floor(dir * 220.0); let h = hash33(g + 0.5);
        let d = length(dir * 220.0 - g - h);
        c += vec3<f32>(0.9, 0.95, 1.1) * K.misc.x * smoothstep(0.18, 0.0, d) * step(0.985, h.z) * (0.4 + h.x) * sat(up * 6.0);
    }
    if K.clouds.x > 0.0 && up > 0.005 {
        let p = dir.xz / (up + 0.12) * K.clouds.y;
        let d = cloud_density(p + K.clouds.zw);
        let lit = cloud_density(p + K.clouds.zw + normalize(K.sun.xz + 0.0001) * 0.18);
        let shade = exp(-lit * 1.6);
        let rim = pow(sd, 10.0) * (1.0 - d) * 1.5;
        let col = K.cloudcol.rgb * mix(0.35, 1.0, shade) + K.suncol.rgb * rim * 0.4;
        c = mix(c, col, d * smoothstep(0.005, 0.18, up));
    }
    // The disc itself is left to the sun light; only a soft core is drawn here.
    c += K.suncol.rgb * smoothstep(0.99985, 0.99995, sd) * 30.0 * K.misc.z * step(0.0, up);
    if up < 0.0 { c = mix(K.horizon.rgb, K.ground.rgb, sat(-up * 6.0)); }
    return c;
}
//@LOOK
fn sky(dir: vec3<f32>) -> vec3<f32> {
    var c = base_sky(dir);
//@UNIFORMS
    {
//@CODE
    }
    return max(c, vec3<f32>(0.0));
}
fn half2(a: f32, b: f32) -> u32 { return pack2x16float(vec2<f32>(min(a, 60000.0), min(b, 60000.0))); }
@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let n = u32(K.misc.w);
    if id.x >= n || id.y >= n { return; }
    let uv = (vec2<f32>(id.xy) + 0.5) / f32(n) * 2.0 - 1.0;
    var d: vec3<f32>;
    switch id.z {
        case 0u: { d = vec3<f32>(1.0, -uv.y, -uv.x); }
        case 1u: { d = vec3<f32>(-1.0, -uv.y, uv.x); }
        case 2u: { d = vec3<f32>(uv.x, 1.0, uv.y); }
        case 3u: { d = vec3<f32>(uv.x, -1.0, -uv.y); }
        case 4u: { d = vec3<f32>(uv.x, -uv.y, 1.0); }
        default: { d = vec3<f32>(-uv.x, -uv.y, -1.0); }
    }
    // Cubemaps are sampled left-handed, so mirror Z to get world directions back.
    d.z = -d.z;
    let c = sky(normalize(d));
    out[id.x + id.y * n + id.z * n * n] = vec2<u32>(half2(c.r, c.g), half2(c.b, 1.0));
}
