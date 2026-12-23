/// Decides one candidate: writes position and size, then normal and yaw. Size 0 means "nothing here".
@compute @workgroup_size(64)
fn place(@builtin(global_invocation_id) id: vec3<u32>) {
    let n = G.n.y;
    if id.x >= n || id.y >= G.n.x { return; }
    let t = tiles[id.y];
    // Jittered grid: random, but never clumped or gapped the way pure noise is.
    let side = u32(ceil(sqrt(f32(n))));
    let g = vec2<f32>(f32(id.x % side), f32(id.x / side));
    let seed = vec3<f32>(g + t.xy / t.z * 911.0, t.w);
    let r = hash33(seed + 0.5); let r2 = hash33(seed + 7.5);
    let p = t.xy + (g + mix(vec2<f32>(0.5), r.xy, 0.92)) / f32(side) * t.z;
    let h = height(p);
    let normal = normal_of(p, 0.6);
    let slope = 1.0 - normal.y;
    let flow = map_at(p).y;
    var k = 1.0; var size = 1.0;
//@UNIFORMS
    {
//@RULE
    }
    let i = (id.x + id.y * n) * 2u;
    if r.z >= k { out[i] = vec4<f32>(0.0); return; }
    out[i] = vec4<f32>(p.x, h, p.y, size * mix(G.m.y, G.m.z, r2.x));
    out[i + 1u] = vec4<f32>(normal, r2.y * TAU);
}
