struct Particle { pos: vec3<f32>, age: f32, vel: vec3<f32>, life: f32, color: vec4<f32>, size: f32, rot: f32, spin: f32, seed: f32, custom: vec4<f32> };
struct Emitter {
    world: mat4x4<f32>, prev: vec4<f32>, evel: vec4<f32>,
    time: f32, dt: f32, first: u32, count: u32,
    max: u32, seed: u32, shape: u32, flags: u32,
    shape_a: vec4<f32>, life: vec2<f32>, speed: vec2<f32>,
    size: vec2<f32>, spin: vec2<f32>, spread: f32, drag: f32, bounce: f32, inherit: f32,
    gravity: vec4<f32>, turb: vec4<f32>, attract: vec4<f32>,
    clip: mat4x4<f32>, unclip: mat4x4<f32>,
    user: array<vec4<f32>, 16>,
//@ROOF
};
@group(0) @binding(0) var<uniform> E: Emitter;
@group(0) @binding(1) var<storage, read_write> P: array<Particle>;
@group(0) @binding(2) var depth_tex: texture_depth_2d;
//@NOISE
var<private> rng_state: vec3<f32>;
/// A new random number in 0..1 each call.
fn rand() -> f32 { rng_state = hash33(rng_state * 4096.0 + vec3<f32>(17.0, 59.0, 83.0)); return rng_state.x; }
fn rand_range(a: f32, b: f32) -> f32 { return mix(a, b, rand()); }
fn rand_dir() -> vec3<f32> { let z = rand() * 2.0 - 1.0; let a = rand() * TAU; let r = sqrt(max(1.0 - z * z, 0.0)); return vec3<f32>(r * cos(a), z, r * sin(a)); }
//@ROOF_AT
//@FUNCTIONS

/// Where new particles appear and which way they head, in emitter space.
fn shape_point(dir: ptr<function, vec3<f32>>) -> vec3<f32> {
    let a = E.shape_a;
    switch E.shape {
        case 1u: { let d = rand_dir(); *dir = d; return d * a.x * pow(rand(), mix(0.3333, 0.0, a.w)); }
        case 2u: { *dir = vec3<f32>(0.0, 1.0, 0.0); return (vec3<f32>(rand(), rand(), rand()) - 0.5) * a.xyz; }
        case 3u: { let t = rand() * TAU; let d = vec3<f32>(cos(t), 0.0, sin(t)); *dir = d; return d * a.x + rand_dir() * a.y * rand(); }
        case 4u: { let t = rand() * TAU; let r = sqrt(rand()) * a.x; *dir = vec3<f32>(0.0, 1.0, 0.0); return vec3<f32>(cos(t) * r, 0.0, sin(t) * r); }
        case 5u: { *dir = vec3<f32>(0.0, 1.0, 0.0); return vec3<f32>(0.0, 0.0, -1.0) * a.x * rand(); }
        default: { *dir = vec3<f32>(0.0, 1.0, 0.0); return vec3<f32>(0.0); }
    }
}

fn spawn(i: u32, k: u32) -> Particle {
    var p: Particle;
    rng_state = hash33(vec3<f32>(f32(i) + 0.5, f32(E.seed % 65536u) + 0.5, f32(k % 65536u) * 0.37 + fract(E.time) * 911.0));
    p.seed = rand();
    var dir: vec3<f32>;
    let lp = shape_point(&dir);
    if E.spread > 0.0 {
        // Cone around the shape's direction.
        let c = mix(1.0, cos(E.spread), rand()); let s = sqrt(1.0 - c * c); let t = rand() * TAU;
        let up = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(dir.y) > 0.99);
        let u = normalize(cross(up, dir)); let v = cross(dir, u);
        dir = dir * c + (u * cos(t) + v * sin(t)) * s;
    }
    // Spread births along the emitter's path this step so fast movers leave a continuous stream.
    let f = rand();
    p.life = mix(E.life.x, E.life.y, rand());
    p.size = mix(E.size.x, E.size.y, rand());
    p.spin = mix(E.spin.x, E.spin.y, rand());
    p.rot = select(0.0, rand() * TAU, (E.flags & 4u) != 0u);
    p.color = vec4<f32>(1.0);
    let speed = mix(E.speed.x, E.speed.y, rand());
    if (E.flags & 1u) != 0u {
        p.pos = lp; p.vel = dir * speed;
    } else {
        let m = mat3x3<f32>(E.world[0].xyz, E.world[1].xyz, E.world[2].xyz);
        p.pos = m * lp + mix(E.prev.xyz, E.world[3].xyz, f);
        p.vel = normalize(m * dir) * speed * length(E.world[1].xyz) + E.evel.xyz * E.inherit;
    }
    p.age = (1.0 - f) * E.dt;
    let time = E.time;
//@UNIFORMS
    {
//@INIT
    }
    if (E.flags & 8u) != 0u && p.pos.y < roof_at(p.pos) - 0.7 { p.life = 0.0; }
    return p;
}

fn world_at(uv: vec2<f32>, d: f32) -> vec3<f32> { let q = E.unclip * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, max(d, 1e-7), 1.0); return q.xyz / q.w; }

/// Bounces off whatever the camera can see.
fn collide(p: ptr<function, Particle>, dt: f32) {
    let q = E.clip * vec4<f32>((*p).pos, 1.0);
    if q.w <= 0.0 { return; }
    let uv = vec2<f32>(q.x / q.w * 0.5 + 0.5, 0.5 - q.y / q.w * 0.5);
    if any(uv <= vec2<f32>(0.0)) || any(uv >= vec2<f32>(1.0)) { return; }
    let dim = vec2<f32>(textureDimensions(depth_tex));
    let px = vec2<i32>(uv * dim);
    let d = textureLoad(depth_tex, px, 0);
    if d <= q.z / q.w { return; }
    let s = world_at(uv, d);
    // Behind a thin object rather than inside it: ignore.
    if distance(s, (*p).pos) > 0.3 + length((*p).vel) * dt * 2.0 { return; }
    let t = 1.0 / dim;
    let sx = world_at(uv + vec2<f32>(t.x, 0.0), textureLoad(depth_tex, px + vec2<i32>(1, 0), 0));
    let sy = world_at(uv + vec2<f32>(0.0, t.y), textureLoad(depth_tex, px + vec2<i32>(0, 1), 0));
    var n = normalize(cross(sy - s, sx - s));
    if dot(n, (*p).vel) > 0.0 { return; }
    (*p).pos = s + n * 0.01;
    let vn = n * dot((*p).vel, n);
    (*p).vel = ((*p).vel - vn) * 0.85 - vn * E.bounce;
    (*p).spin *= 0.5;
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i >= E.max { return; }
    let k = (i + E.max - E.first) % E.max;
    if k < E.count { P[i] = spawn(i, E.first + k); return; }
    var p = P[i];
    if p.life <= 0.0 || p.age >= p.life { return; }
    let dt = E.dt; let time = E.time; let t = p.age / p.life;
    rng_state = vec3<f32>(p.seed, fract(p.age * 7.31), fract(p.seed * 91.7));
    p.age += dt;
    p.vel += E.gravity.xyz * dt;
    if E.turb.x > 0.0 { p.vel += curl3(p.pos * E.turb.y + vec3<f32>(0.0, time * E.turb.z, 0.0)) * E.turb.x * dt; }
    if E.attract.w != 0.0 { let d = E.attract.xyz - p.pos; p.vel += normalize(d + 0.0001) * E.attract.w * dt; }
    p.vel *= exp(-E.drag * dt);
//@UNIFORMS
    {
//@UPDATE
    }
    p.pos += p.vel * dt;
    p.rot += p.spin * dt;
    if (E.flags & 2u) != 0u { collide(&p, dt); }
    if (E.flags & 8u) != 0u && p.pos.y < roof_at(p.pos) - 0.7 { p.life = 0.0; }
    P[i] = p;
}
